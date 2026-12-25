use std::ops::Range;
use std::sync::Arc;

use gf_core::{Game, GameReport, GameSeed, Observer, RunError, Strategy, play};
use rayon::prelude::*;

use crate::{WinRate, wilson};

/// Makes a fresh copy of a strategy for each game.
pub type Factory<G> = Arc<dyn Fn() -> Box<dyn Strategy<G>> + Send + Sync>;

/// A strategy taking part in a match.
pub struct Entrant<G: Game> {
    pub name: String,
    pub make: Factory<G>,
}

impl<G: Game> Clone for Entrant<G> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            make: Arc::clone(&self.make),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MatchConfig {
    /// Rounded up so that every entrant plays every seat equally often.
    pub games: u64,
    pub run_seed: u64,
    pub max_choices: u32,
}

/// One game of a match.
#[derive(Clone, Debug, PartialEq)]
pub struct GameRow {
    /// `seats[i]` is the entrant in seat `i`.
    pub seats: Vec<usize>,
    pub report: GameReport,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchResult {
    pub rows: Vec<GameRow>,
    /// One per entrant, in the order they were given.
    pub rates: Vec<WinRate>,
    /// One per seat, whoever sat there.
    pub seat_rates: Vec<WinRate>,
}

/// Plays a match with one entrant per seat. The result doesn't depend on how many threads run it.
///
/// Entrants move round one seat each game, so with three or more of them the same entrant always
/// sits after the same neighbour.
pub fn run_match<G: Game>(
    game: &G,
    entrants: &[Entrant<G>],
    config: &MatchConfig,
) -> Result<MatchResult, RunError> {
    let games = game_count(game, entrants, config)?;
    let played = play_games(game, entrants, config, 0..games, |_| ())?;
    Ok(MatchResult::new(
        played.into_iter().map(|(row, ())| row).collect(),
        entrants.len(),
    ))
}

/// How many games to play so that each entrant has every seat equally often.
pub(crate) fn game_count<G: Game>(
    game: &G,
    entrants: &[Entrant<G>],
    config: &MatchConfig,
) -> Result<u64, RunError> {
    let seats = game.seats();
    if entrants.len() != seats {
        return Err(RunError::SeatCount {
            expected: seats,
            got: entrants.len(),
        });
    }
    Ok(config.games.max(1).next_multiple_of(seats as u64))
}

/// Plays the games numbered `range` in parallel, each with an observer of its own, and returns
/// them in order.
pub(crate) fn play_games<G: Game, O: Observer<G> + Send>(
    game: &G,
    entrants: &[Entrant<G>],
    config: &MatchConfig,
    range: Range<u64>,
    observer: impl Fn(u64) -> O + Sync,
) -> Result<Vec<(GameRow, O)>, RunError> {
    let count = entrants.len();
    range
        .into_par_iter()
        .map(|index| {
            let shift = (index % count as u64) as usize;
            let seats: Vec<usize> = (0..count).map(|seat| (seat + shift) % count).collect();
            let mut players: Vec<_> = seats.iter().map(|e| (entrants[*e].make)()).collect();
            let seed = GameSeed {
                run: config.run_seed,
                game: index,
            };
            let mut observer = observer(index);
            let report = play(game, &mut players, seed, config.max_choices, &mut observer)?;
            Ok((GameRow { seats, report }, observer))
        })
        .collect()
}

impl MatchResult {
    pub(crate) fn new(rows: Vec<GameRow>, entrants: usize) -> Self {
        let rates = win_rates(&rows, entrants, |row, seat| row.seats[seat]);
        let seat_rates = win_rates(&rows, entrants, |_, seat| seat);
        Self {
            rows,
            rates,
            seat_rates,
        }
    }
}

/// Averages the results of `count` groups. `group` says which one a seat in a game belongs to.
fn win_rates(
    rows: &[GameRow],
    count: usize,
    group: impl Fn(&GameRow, usize) -> usize,
) -> Vec<WinRate> {
    let games = rows.len() as u64;
    let mut totals = vec![0.0; count];
    let mut unfinished = 0;
    for row in rows {
        match &row.report.result {
            Some(result) => {
                for (seat, value) in result.iter().enumerate() {
                    totals[group(row, seat)] += value;
                }
            }
            None => unfinished += 1,
        }
    }
    let shared = f64::from(unfinished) / count as f64;
    totals
        .iter()
        .map(|total| {
            let mean = (total + shared) / games as f64;
            let (low, high) = wilson(mean, games);
            WinRate {
                mean,
                low,
                high,
                games,
                unfinished: f64::from(unfinished) / games as f64,
            }
        })
        .collect()
}
