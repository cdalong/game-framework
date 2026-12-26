//! Dice, the game usually called Farkle: roll dice, keep the ones that score, and decide whether to risk rolling the rest.

mod rules;
mod scoring;
mod settings;

pub use rules::{DiceGame, DiceGameAction, DiceGameState, DiceGameView, Offer, PLAYERS, Then};
pub use scoring::{Keep, keeps};
pub use settings::{DiceGameSettings, POINT_STEP, SettingsError};
