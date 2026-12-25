//! The `match` and `sweep` commands.

use std::env;
use std::error::Error;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use clap::Args;
use gf_core::{Game, RunError};
use gf_experiments::{Entrant, Manifest, MatchConfig, RecordOptions, RunFolder, WinRate, sweep};
use gf_games::dice_game::{DiceGame, DiceGameSettings};

use crate::MAX_CHOICES;
use crate::spec::{Grid, SpecError, parse_strategy, split_players};

/// Options shared by every command that plays many games.
#[derive(Args)]
pub struct BulkArgs {
    /// Games in each match, rounded up so that everyone plays every seat equally often.
    #[arg(long, default_value_t = 10_000, value_parser = clap::value_parser!(u64).range(1..))]
    games: u64,
    /// The same seed always gives the same results.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// A new or empty folder for the results.
    #[arg(long)]
    out: PathBuf,
}

#[derive(Args)]
pub struct MatchArgs {
    /// One strategy per seat, separated by commas, such as threshold:1.0,random
    #[arg(long)]
    players: String,
    /// Also save every choice made.
    #[arg(long)]
    decisions: bool,
    /// Also save this many games step by step.
    #[arg(long, default_value_t = 0)]
    replays: u32,
    #[command(flatten)]
    bulk: BulkArgs,
}

#[derive(Args)]
pub struct SweepArgs {
    /// The aggression settings to try, as from:to:step, such as 0:3:0.25
    #[arg(long)]
    aggression: Grid,
    /// The strategy that every setting plays against.
    #[arg(long, default_value = "threshold:1.0")]
    baseline: String,
    /// How many of the best settings to test again, and to play against each other.
    #[arg(long, default_value_t = 3)]
    top: usize,
    #[command(flatten)]
    bulk: BulkArgs,
}

/// Plays one match and returns the text to print.
pub fn match_dice(args: &MatchArgs) -> Result<String, Box<dyn Error>> {
    let game = DiceGame::new(DiceGameSettings::default())?;
    let names = split_players(&args.players);
    let entrants: Vec<_> = names
        .iter()
        .map(|name| entrant(name, &game))
        .collect::<Result<_, _>>()?;
    // Checked here as well as by the engine, so that a slip doesn't leave a folder behind.
    if entrants.len() != game.seats() {
        let (expected, got) = (game.seats(), entrants.len());
        return Err(RunError::SeatCount { expected, got }.into());
    }

    let mut folder = args.bulk.start(&game)?;
    let options = RecordOptions {
        decisions: args.decisions,
        replays: args.replays,
    };
    let result = folder.write_match("match", &game, &entrants, &args.bulk.config(), &options)?;
    folder.finish()?;

    let mut text = String::new();
    for (name, rate) in names.iter().zip(&result.rates) {
        writeln!(text, "{}", describe(name, rate))?;
    }
    Ok(text)
}

/// Runs a sweep and returns the text to print.
pub fn sweep_dice(args: &SweepArgs) -> Result<String, Box<dyn Error>> {
    let game = DiceGame::new(DiceGameSettings::default())?;
    let baseline = entrant(&args.baseline, &game)?;
    let settings: Vec<_> = args
        .aggression
        .values()
        .iter()
        .map(|a| entrant(&format!("threshold:{a}"), &game))
        .collect::<Result<_, _>>()?;

    let mut folder = args.bulk.start(&game)?;
    let config = args.bulk.config();
    let result = sweep(&game, &settings, &baseline, &config, args.top, &mut folder)?;
    folder.finish()?;

    let mut text = String::new();
    writeln!(text, "Every setting against {}", baseline.name)?;
    for (setting, rate) in settings.iter().zip(&result.first) {
        writeln!(text, "{}", describe(&setting.name, rate))?;
    }
    if !result.retest.is_empty() {
        writeln!(text, "\nThe best again, on fresh seeds")?;
    }
    for (index, rate) in &result.retest {
        writeln!(text, "{}", describe(&settings[*index].name, rate))?;
    }
    if !result.round_robin.is_empty() {
        writeln!(text, "\nThe best against each other")?;
    }
    for (a, b, rate) in &result.round_robin {
        let pair = format!("{} vs {}", settings[*a].name, settings[*b].name);
        writeln!(text, "{}", describe(&pair, rate))?;
    }
    Ok(text)
}

fn entrant(name: &str, game: &DiceGame) -> Result<Entrant<DiceGame>, SpecError> {
    let spec = parse_strategy(name)?;
    let settings = *game.settings();
    Ok(Entrant {
        name: name.into(),
        make: Arc::new(move || spec.build(&settings)),
    })
}

fn describe(name: &str, rate: &WinRate) -> String {
    let warning = if rate.flagged() { ", not reliable" } else { "" };
    format!(
        "  {name:<32} {:5.1}%  ({:.1}% to {:.1}%)  {} games, {:.1}% unfinished{warning}",
        rate.mean * 100.0,
        rate.low * 100.0,
        rate.high * 100.0,
        rate.games,
        rate.unfinished * 100.0,
    )
}

impl BulkArgs {
    fn config(&self) -> MatchConfig {
        MatchConfig {
            games: self.games,
            run_seed: self.seed,
            max_choices: MAX_CHOICES,
        }
    }

    fn start(&self, game: &DiceGame) -> Result<RunFolder, Box<dyn Error>> {
        let manifest = Manifest {
            game: "dice".into(),
            settings: serde_json::to_value(game.settings())?,
            run_seed: self.seed,
            games: self.games,
            max_choices: MAX_CHOICES,
            code_version: env!("GF_CODE_VERSION").into(),
            command: env::args().collect(),
        };
        Ok(RunFolder::create(&self.out, &manifest)?)
    }
}
