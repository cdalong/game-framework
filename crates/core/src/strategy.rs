use crate::{Game, GameRng};

/// Makes one seat's choices. It sees only that seat's view, never the full state.
pub trait Strategy<G: Game>: Send {
    /// Returns one of `legal`. The runner treats anything else as an error.
    fn choose(&mut self, view: &G::View, legal: &[G::Action], rng: &mut GameRng) -> G::Action;
}
