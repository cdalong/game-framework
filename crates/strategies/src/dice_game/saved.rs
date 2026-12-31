//! Perfect play, saved small enough to look up where solving would take too long.
//!
//! Two tables are enough to rebuild any turn: the value of starting a turn, and the value of every
//! turn that could be stolen. The second is far larger, so it is split by the stealer's score.

use gf_games::dice_game::{DiceGame, DiceGameSettings, SettingsError};
use thiserror::Error;

use super::groups::{Group, groups};
use super::solver::bank_values;
use super::{Solution, TurnTable, steps};

/// Steals are kept as whole numbers up to this, to halve their size.
const ONE: f64 = u16::MAX as f64;

/// Part of a [`Solution`], which gives the same turns to within about 0.00001.
pub struct Saved {
    settings: DiceGameSettings,
    groups: Vec<Vec<Group>>,
    target: usize,
    starts: Vec<f32>,
    /// By the stealer's score, in steps.
    steals: Vec<Option<Vec<u16>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SavedError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("the table is the wrong size for these settings")]
    WrongSize,
    #[error("nobody can steal from that score")]
    NoSuchScore,
}

/// Where a stolen turn of `turn` points begins in the table for one stealer's score. Each holds
/// a value for every number of dice and every score the banker could have after banking it.
fn offset(target: usize, turn: usize) -> usize {
    (1..turn).map(|earlier| 6 * (target - earlier)).sum()
}

impl Solution {
    /// The value of starting a turn, by own score and then the opponent's, in steps of 50.
    pub fn starts(&self) -> Vec<f32> {
        let scores = || (0..self.settings().target).step_by(50);
        scores()
            .flat_map(|me| scores().map(move |opponent| self.start_value(me, opponent) as f32))
            .collect()
    }

    /// The value of every turn that a player on `score` could steal, by points, then dice, then the
    /// banker's score after banking.
    pub fn steals(&self, score: u32) -> Vec<u16> {
        let target = self.settings().target;
        let mut steals = Vec::new();
        for points in (50..target - score).step_by(50) {
            for dice in 1..=6 {
                for banker in (points..target).step_by(50) {
                    let value = self.turn(score, banker).before_roll(points, dice);
                    steals.push((value * ONE).round() as u16);
                }
            }
        }
        steals
    }
}

impl Saved {
    /// `starts` comes from [`Solution::starts`] for the same settings.
    pub fn new(settings: DiceGameSettings, starts: Vec<f32>) -> Result<Self, SavedError> {
        DiceGame::new(settings)?;
        let target = steps(settings.target);
        if starts.len() != target * target {
            return Err(SavedError::WrongSize);
        }
        Ok(Self {
            settings,
            groups: groups(&settings),
            target,
            starts,
            steals: vec![None; target],
        })
    }

    pub fn settings(&self) -> &DiceGameSettings {
        &self.settings
    }

    /// Adds what a player on `score` could steal, from [`Solution::steals`].
    pub fn add_steals(&mut self, score: u32, steals: Vec<u16>) -> Result<(), SavedError> {
        let score = steps(score);
        if score == 0 || score >= self.target {
            return Err(SavedError::NoSuchScore);
        }
        if steals.len() != offset(self.target, self.target - score) {
            return Err(SavedError::WrongSize);
        }
        self.steals[score] = Some(steals);
        Ok(())
    }

    /// The chance of winning for a player about to start a turn.
    pub fn start_value(&self, me: u32, opponent: u32) -> f64 {
        self.start(steps(me), steps(opponent))
    }

    fn start(&self, me: usize, opponent: usize) -> f64 {
        f64::from(self.starts[me * self.target + opponent])
    }

    /// Everything about a turn taken at these scores, or `None` until the steals for `opponent`
    /// have been added.
    pub fn turn(&self, me: u32, opponent: u32) -> Option<TurnTable> {
        let (me, opponent) = (steps(me), steps(opponent));
        let steals = match &self.steals[opponent] {
            Some(steals) => steals.as_slice(),
            None if self.settings.stealing && opponent > 0 => return None,
            None => &[],
        };
        let stolen = |score: usize, turn: usize| {
            let first = offset(self.target, turn);
            let scores = self.target - turn;
            std::array::from_fn(|dice| {
                f64::from(steals[first + dice * scores + score - turn]) / ONE
            })
        };
        let fresh = |score| self.start(opponent, score);
        let bank = bank_values(&self.settings, me, opponent, fresh, stolen);
        let nothing = 1.0 - self.start(opponent, me);
        Some(TurnTable::new(&self.settings, &self.groups, bank, nothing))
    }
}
