use gf_core::{Game, GameRng, Strategy};
use rand::RngExt;

/// Picks any legal action with equal chance. A baseline, and a test of a game's rules.
#[derive(Clone, Copy, Debug)]
pub struct RandomBot;

impl<G: Game> Strategy<G> for RandomBot {
    fn choose(&mut self, _: &G::View, legal: &[G::Action], rng: &mut GameRng) -> G::Action {
        legal[rng.random_range(0..legal.len())].clone()
    }
}
