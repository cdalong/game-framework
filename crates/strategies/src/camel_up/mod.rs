//! Bots for Camel Up, and the odds they bet on.

mod bettor;
mod odds;

pub use bettor::{Bettor, Roller};
pub use odds::{LegOdds, RaceOdds, leg_odds, race_odds};
