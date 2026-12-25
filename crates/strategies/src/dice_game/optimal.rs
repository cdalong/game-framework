use std::sync::Arc;

use gf_games::dice_game::{DiceGameSettings, Keep, Then};

use super::{DiceGamePolicy, Solution};

/// Plays perfectly, by looking up each choice in a [`Solution`] for the same settings.
#[derive(Clone)]
pub struct Optimal(pub Arc<Solution>);

impl DiceGamePolicy for Optimal {
    fn decide(
        &self,
        s: &DiceGameSettings,
        me: u32,
        opponent: u32,
        turn_points: u32,
        keeps: &[Keep],
    ) -> (usize, Then) {
        debug_assert_eq!(s, self.0.settings(), "solved for other settings");
        self.0.turn(me, opponent).best(turn_points, keeps)
    }
}
