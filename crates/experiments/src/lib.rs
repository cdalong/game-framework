//! Plays many games between strategies, and measures and records how they did.

mod matchup;
mod stats;

pub use matchup::{Entrant, Factory, GameRow, MatchConfig, MatchResult, run_match};
pub use stats::{WinRate, wilson};
