//! The contracts every game and strategy implements, and the runner that plays one game.
//!
//! Games describe rules only. The runner supplies all randomness from a [`GameSeed`], so the
//! same seed always gives the same game.

mod game;
mod replay;
mod runner;
mod seed;
mod strategy;

pub use game::{Game, Seat, Turn};
pub use replay::{ReplayError, Step, replay};
pub use runner::{Event, GameReport, Observer, RunError, play};
pub use seed::{GameRng, GameSeed};
pub use strategy::Strategy;
