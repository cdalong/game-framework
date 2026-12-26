use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::Track;

/// How many can play.
pub const PLAYERS: RangeInclusive<usize> = 2..=8;

/// Camels start on spaces 1 to 3, so a shorter track could be over before anyone plays.
const SHORTEST: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CamelUpSettings {
    pub players: usize,
    /// Spaces before the finish line.
    pub spaces: u8,
}

impl Default for CamelUpSettings {
    fn default() -> Self {
        Self {
            players: 4,
            spaces: 16,
        }
    }
}

/// Settings that no game can be played with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    #[error("Camel Up needs {} to {} players, not {players}", PLAYERS.start(), PLAYERS.end())]
    Players { players: usize },
    #[error(
        "the track must have {SHORTEST} to {} spaces, not {spaces}",
        Track::MAX_SPACE
    )]
    Spaces { spaces: u8 },
}

impl CamelUpSettings {
    pub(super) fn check(&self) -> Result<(), SettingsError> {
        let Self { players, spaces } = *self;
        if !PLAYERS.contains(&players) {
            return Err(SettingsError::Players { players });
        }
        if !(SHORTEST..=Track::MAX_SPACE).contains(&spaces) {
            return Err(SettingsError::Spaces { spaces });
        }
        Ok(())
    }
}
