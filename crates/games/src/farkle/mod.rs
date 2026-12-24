//! Farkle: roll dice, keep the ones that score, and decide whether to risk rolling the rest.

mod scoring;
mod settings;

pub use scoring::{Keep, keeps};
pub use settings::FarkleSettings;
