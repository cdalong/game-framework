//! Farkle: roll dice, keep the ones that score, and decide whether to risk rolling the rest.

mod rules;
mod scoring;
mod settings;

pub use rules::{Farkle, FarkleAction, FarkleState, FarkleView, Then};
pub use scoring::{Keep, keeps};
pub use settings::{FarkleSettings, SettingsError};
