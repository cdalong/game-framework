use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Keep, PLAYERS};

/// The house rules in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceGameSettings {
    /// Dice rolled at the start of a turn, 1 to 6.
    pub dice: u8,
    /// Points needed in one turn to get on the board.
    pub entry: u32,
    /// The score that wins, which must be reached exactly.
    pub target: u32,
    /// Points for 1-2-3-4-5-6 in one roll, or 0 to leave the straight out.
    pub straight: u32,
    /// Whether a player on the board may carry on from what the player before them just banked,
    /// starting with the same points and the dice that were left.
    pub stealing: bool,
    /// Whether every scoring die in a roll has to fit under the target. If together they would go
    /// past it, the roll loses the turn, even if keeping only some of them would have been safe.
    pub strict_finish: bool,
}

impl Default for DiceGameSettings {
    fn default() -> Self {
        Self {
            dice: 6,
            entry: 1_000,
            target: 10_000,
            straight: 1_500,
            stealing: false,
            strict_finish: false,
        }
    }
}

/// Every score is a multiple of this.
pub const POINT_STEP: u32 = 50;

/// Settings that no game can be played with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    #[error("dice must be between 1 and 6, not {0}")]
    Dice(u8),
    #[error("{setting} must be a multiple of {POINT_STEP}, not {value}")]
    NotAMultiple { setting: &'static str, value: u32 },
    #[error("target must be above 0")]
    ZeroTarget,
    #[error("entry ({entry}) must not be above the target ({target})")]
    EntryAboveTarget { entry: u32, target: u32 },
    #[error("players must be between {} and {}, not {got}", PLAYERS.start(), PLAYERS.end())]
    Players { got: usize },
}

impl DiceGameSettings {
    /// Whether a roll offering `keeps` loses the turn, for a player who needs `needed` more points
    /// to win.
    pub fn loses_turn(&self, keeps: &[Keep], needed: u32) -> bool {
        // The keep with the most points, listed last, is the one that takes every scoring die.
        keeps
            .last()
            .is_none_or(|all| self.strict_finish && all.points > needed)
    }

    pub(super) fn check(&self) -> Result<(), SettingsError> {
        if !(1..=6).contains(&self.dice) {
            return Err(SettingsError::Dice(self.dice));
        }
        for (setting, value) in [
            ("entry", self.entry),
            ("target", self.target),
            ("straight", self.straight),
        ] {
            if !value.is_multiple_of(POINT_STEP) {
                return Err(SettingsError::NotAMultiple { setting, value });
            }
        }
        if self.target == 0 {
            return Err(SettingsError::ZeroTarget);
        }
        if self.entry > self.target {
            return Err(SettingsError::EntryAboveTarget {
                entry: self.entry,
                target: self.target,
            });
        }
        Ok(())
    }
}
