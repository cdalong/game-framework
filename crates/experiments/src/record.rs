use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{ArrayRef, Float64Array, RecordBatch, StringArray, UInt32Array, UInt64Array};
use arrow::datatypes::{Field, Schema};
use arrow::error::ArrowError;
use gf_core::{Event, Game, GameSeed, Observer, RunError, Step};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::errors::ParquetError;
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::matchup::{game_count, play_games};
use crate::{Entrant, GameRow, MatchConfig, MatchResult};

/// Games played between writes, which bounds the memory that recorded choices take up.
const GAMES_PER_WRITE: u64 = 10_000;

/// Describes a run well enough to repeat it. Saved as `run.json`.
#[derive(Clone, Debug, Serialize)]
pub struct Manifest {
    pub game: String,
    pub settings: serde_json::Value,
    pub run_seed: u64,
    pub games: u64,
    pub max_choices: u32,
    pub code_version: String,
    pub command: Vec<String>,
}

/// What to save beyond the summary and rates.
#[derive(Clone, Copy, Debug, Default)]
pub struct RecordOptions {
    /// Save every choice made.
    pub decisions: bool,
    /// Save this many games from the start of each match, step by step.
    pub replays: u32,
}

/// One saved game. Together with the rules it rebuilds every position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replay<A, O> {
    pub settings: serde_json::Value,
    pub seed: GameSeed,
    /// The entrants in seat order.
    pub players: Vec<String>,
    pub steps: Vec<Step<A, O>>,
}

#[derive(Debug, Error)]
pub enum RecordError {
    #[error("{} already has files in it; choose a new folder", path.display())]
    NotEmpty { path: PathBuf },
    #[error("could not write to {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Run(#[from] RunError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Arrow(#[from] ArrowError),
    #[error(transparent)]
    Parquet(#[from] ParquetError),
}

/// A folder holding the results of one run. The tables can be read once [`RunFolder::finish`]
/// has been called.
pub struct RunFolder {
    path: PathBuf,
    settings: serde_json::Value,
    matches: u32,
    summary: Table,
    rates: Table,
    decisions: Table,
}

impl RunFolder {
    /// Starts a run in a new or empty folder. Existing files are never touched.
    pub fn create(path: &Path, manifest: &Manifest) -> Result<Self, RecordError> {
        fs::create_dir_all(path).map_err(at(path))?;
        if fs::read_dir(path).map_err(at(path))?.next().is_some() {
            return Err(RecordError::NotEmpty { path: path.into() });
        }
        write_json(&path.join("run.json"), manifest)?;
        Ok(Self {
            path: path.into(),
            settings: manifest.settings.clone(),
            matches: 0,
            summary: Table::new(path.join("summary.parquet")),
            rates: Table::new(path.join("rates.parquet")),
            decisions: Table::new(path.join("decisions.parquet")),
        })
    }

    /// Plays a match and records it. `stage` says which part of the run it belongs to.
    pub fn write_match<G: Game>(
        &mut self,
        stage: &str,
        game: &G,
        entrants: &[Entrant<G>],
        config: &MatchConfig,
        options: &RecordOptions,
    ) -> Result<MatchResult, RecordError> {
        let games = game_count(game, entrants, config)?;
        let mut rows = Vec::new();
        for start in (0..games).step_by(GAMES_PER_WRITE as usize) {
            let range = start..games.min(start + GAMES_PER_WRITE);
            let played = play_games(game, entrants, config, range, |index| Recorder::<G> {
                decisions: options.decisions.then(Vec::new),
                steps: (index < u64::from(options.replays)).then(Vec::new),
            })?;
            self.write_summary(entrants, &played)?;
            if options.decisions {
                self.write_decisions(game, &played)?;
            }
            for (row, recorder) in played {
                if let Some(steps) = recorder.steps {
                    self.write_replay::<G>(entrants, &row, steps)?;
                }
                rows.push(row);
            }
        }
        let result = MatchResult::new(rows, entrants.len());
        self.write_rates(stage, entrants, config, &result)?;
        self.matches += 1;
        Ok(result)
    }

    /// Saves something else about the run as JSON. Existing files are never replaced.
    pub fn save(&self, name: &str, value: &impl Serialize) -> Result<(), RecordError> {
        write_json(&self.path.join(name), value)
    }

    /// Completes the tables.
    pub fn finish(self) -> Result<(), RecordError> {
        self.summary.finish()?;
        self.rates.finish()?;
        self.decisions.finish()
    }

    fn write_summary<G: Game>(
        &mut self,
        entrants: &[Entrant<G>],
        played: &[(GameRow, Recorder<G>)],
    ) -> Result<(), RecordError> {
        let seats = || {
            played.iter().flat_map(|(row, _)| {
                let seats = row.seats.iter().enumerate();
                seats.map(move |(seat, entrant)| (row, seat, *entrant))
            })
        };
        self.summary.write(vec![
            ("match", whole(seats().map(|_| self.matches))),
            ("game", long(seats().map(|(row, ..)| row.report.seed.game))),
            ("seat", whole(seats().map(|(_, seat, _)| seat as u32))),
            (
                "entrant",
                words(seats().map(|(_, _, entrant)| &entrants[entrant].name)),
            ),
            (
                "result",
                Arc::new(Float64Array::from_iter(seats().map(|(row, seat, _)| {
                    row.report.result.as_ref().map(|result| result[seat])
                }))),
            ),
            (
                "choices",
                whole(seats().map(|(row, ..)| row.report.choices)),
            ),
        ])
    }

    fn write_rates<G: Game>(
        &mut self,
        stage: &str,
        entrants: &[Entrant<G>],
        config: &MatchConfig,
        result: &MatchResult,
    ) -> Result<(), RecordError> {
        let opponents = (0..entrants.len()).map(|index| {
            let others = entrants.iter().enumerate().filter(|(i, _)| *i != index);
            let names: Vec<_> = others.map(|(_, e)| e.name.as_str()).collect();
            names.join(" + ")
        });
        let rates = &result.rates;
        self.rates.write(vec![
            ("stage", words(rates.iter().map(|_| stage))),
            ("match", whole(rates.iter().map(|_| self.matches))),
            ("run_seed", long(rates.iter().map(|_| config.run_seed))),
            ("entrant", words(entrants.iter().map(|e| &e.name))),
            ("opponents", words(opponents)),
            ("mean", decimal(rates.iter().map(|r| r.mean))),
            ("low", decimal(rates.iter().map(|r| r.low))),
            ("high", decimal(rates.iter().map(|r| r.high))),
            ("games", long(rates.iter().map(|r| r.games))),
            ("unfinished", decimal(rates.iter().map(|r| r.unfinished))),
        ])
    }

    fn write_decisions<G: Game>(
        &mut self,
        game: &G,
        played: &[(GameRow, Recorder<G>)],
    ) -> Result<(), RecordError> {
        let choices = || {
            played.iter().flat_map(|(row, recorder)| {
                let decisions = recorder.decisions.iter().flatten();
                decisions.map(move |decision| (row.report.seed.game, decision))
            })
        };
        let actions: Vec<String> = choices()
            .map(|(_, d)| serde_json::to_string(&d.action))
            .collect::<Result<_, _>>()?;
        let mut columns = vec![
            ("match", whole(choices().map(|_| self.matches))),
            ("game", long(choices().map(|(game, _)| game))),
            ("seat", whole(choices().map(|(_, d)| d.seat as u32))),
            ("action", words(actions)),
        ];
        for (index, (name, _)) in game.fields(&game.start()).into_iter().enumerate() {
            columns.push((name, decimal(choices().map(|(_, d)| d.fields[index]))));
        }
        self.decisions.write(columns)
    }

    fn write_replay<G: Game>(
        &self,
        entrants: &[Entrant<G>],
        row: &GameRow,
        steps: Vec<Step<G::Action, G::Outcome>>,
    ) -> Result<(), RecordError> {
        let folder = self.path.join("replays");
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let seed = row.report.seed;
        let replay = Replay {
            settings: self.settings.clone(),
            seed,
            players: row
                .seats
                .iter()
                .map(|e| entrants[*e].name.clone())
                .collect(),
            steps,
        };
        let name = format!("{}-{}.json", self.matches, seed.game);
        write_json(&folder.join(name), &replay)
    }
}

struct Decision<A> {
    seat: usize,
    action: A,
    fields: Vec<f64>,
}

/// Remembers what was asked for about one game.
struct Recorder<G: Game> {
    decisions: Option<Vec<Decision<G::Action>>>,
    steps: Option<Vec<Step<G::Action, G::Outcome>>>,
}

impl<G: Game> Observer<G> for Recorder<G> {
    fn on_event(&mut self, game: &G, event: &Event<'_, G>) {
        match event {
            Event::Chance { outcome } => {
                if let Some(steps) = &mut self.steps {
                    steps.push(Step::Chance((*outcome).clone()));
                }
            }
            Event::Choice {
                seat,
                before,
                action,
            } => {
                if let Some(steps) = &mut self.steps {
                    steps.push(Step::Choice((*action).clone()));
                }
                if let Some(decisions) = &mut self.decisions {
                    decisions.push(Decision {
                        seat: *seat,
                        action: (*action).clone(),
                        fields: game.fields(before).into_iter().map(|(_, v)| v).collect(),
                    });
                }
            }
            Event::Start { .. } | Event::End { .. } => {}
        }
    }
}

/// A Parquet file that is created by the first write, which also fixes its columns.
struct Table {
    path: PathBuf,
    writer: Option<ArrowWriter<File>>,
}

impl Table {
    fn new(path: PathBuf) -> Self {
        Self { path, writer: None }
    }

    fn write(&mut self, columns: Vec<(&str, ArrayRef)>) -> Result<(), RecordError> {
        let fields: Vec<Field> = columns
            .iter()
            .map(|(name, column)| {
                // Only unfinished games have gaps, and only in this column.
                Field::new(*name, column.data_type().clone(), *name == "result")
            })
            .collect();
        let columns = columns.into_iter().map(|(_, column)| column).collect();
        let batch = RecordBatch::try_new(Arc::new(Schema::new(fields)), columns)?;
        let writer = match &mut self.writer {
            Some(writer) => writer,
            None => {
                let file = File::create_new(&self.path).map_err(at(&self.path))?;
                let properties = WriterProperties::builder()
                    .set_compression(Compression::SNAPPY)
                    .build();
                let writer = ArrowWriter::try_new(file, batch.schema(), Some(properties))?;
                self.writer.insert(writer)
            }
        };
        Ok(writer.write(&batch)?)
    }

    fn finish(self) -> Result<(), RecordError> {
        if let Some(writer) = self.writer {
            writer.close()?;
        }
        Ok(())
    }
}

fn whole(values: impl Iterator<Item = u32>) -> ArrayRef {
    Arc::new(UInt32Array::from_iter_values(values))
}

fn long(values: impl Iterator<Item = u64>) -> ArrayRef {
    Arc::new(UInt64Array::from_iter_values(values))
}

fn decimal(values: impl Iterator<Item = f64>) -> ArrayRef {
    Arc::new(Float64Array::from_iter_values(values))
}

fn words<T: AsRef<str>>(values: impl IntoIterator<Item = T>) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(values))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), RecordError> {
    let mut file = BufWriter::new(File::create_new(path).map_err(at(path))?);
    serde_json::to_writer_pretty(&mut file, value)?;
    file.flush().map_err(at(path))
}

/// Adds the path to a file error.
fn at(path: &Path) -> impl FnOnce(io::Error) -> RecordError {
    let path = path.to_owned();
    move |source| RecordError::Io { path, source }
}
