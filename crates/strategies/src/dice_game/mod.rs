//! Bots for Dice.

mod groups;
mod policy;
mod solver;
mod threshold;

pub use policy::{DiceGamePolicy, PolicyBot};
pub use solver::{Solution, TurnTable, solve};
pub use threshold::{KeepRule, Threshold};
