//! Bots for Dice.

use gf_games::dice_game::POINT_STEP;

mod exact;
mod groups;
mod optimal;
mod policy;
mod saved;
mod search;
mod solver;
mod stealing;
mod threshold;

pub use exact::{cost, exact_win_rate};
pub use optimal::Optimal;
pub use policy::{DiceGamePolicy, PolicyBot};
pub use saved::{Banked, Ends, Saved, SavedError};
pub use search::{best_rule, improve_rule};
pub use solver::{Solution, TurnTable, solve};
pub use threshold::{KeepRule, Threshold};

/// Points counted in steps of 50, which every score is a multiple of.
fn steps(points: u32) -> usize {
    (points / POINT_STEP) as usize
}

fn points(steps: usize) -> u32 {
    steps as u32 * POINT_STEP
}
