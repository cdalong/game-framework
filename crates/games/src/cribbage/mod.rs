//! Cribbage for two: throw two cards to the crib, play the rest, then count the hands.

mod pegging;
mod rules;
mod scoring;

pub use pegging::Pegging;
pub use rules::{
    Cribbage, CribbageAction, CribbageOutcome, CribbageState, CribbageView, TARGET, count_order,
};
pub use scoring::{PegScore, ShowScore, peg, pips, show};
