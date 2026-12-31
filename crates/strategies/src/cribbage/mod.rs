//! Bots and advice for cribbage.
//!
//! Hidden cards make cribbage too large to solve. The [`Expert`] plays for the most points, using
//! tables made by playing against itself. The advice works out the chance of winning the game
//! against an expert whose cards are drawn at random, from those that fit what has been seen.

mod advice;
mod counting;
mod expert;
mod tables;
mod train;

pub use advice::{Adviser, CardAdvice, Reply, ThrowAdvice, advise_card, advise_throw};
pub use counting::FourRanks;
pub use expert::{Expert, Sight, expert_card, expert_throw};
pub use tables::{Board, Tables};
pub use train::train;
