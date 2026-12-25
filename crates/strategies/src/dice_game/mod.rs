//! Bots for Dice.

mod policy;
mod threshold;

pub use policy::{DiceGamePolicy, PolicyBot};
pub use threshold::{KeepRule, Threshold};
