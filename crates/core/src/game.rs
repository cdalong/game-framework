use std::fmt::Debug;

use serde::{Serialize, de::DeserializeOwned};

use crate::GameRng;

/// A player's position at the table, counted from 0.
pub type Seat = usize;

/// What has to happen next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// This seat picks one of [`Game::actions`].
    Choose(Seat),
    /// Something random happens.
    Chance,
    Over,
}

/// The rules of a game. Implementations never create randomness of their own.
pub trait Game: Sync {
    type State: Clone + Send;
    type Action: Clone + Eq + Debug + Serialize + DeserializeOwned + Send;
    /// The result of a chance event.
    type Outcome: Clone + Debug + Serialize + DeserializeOwned + Send;
    /// What one seat is allowed to see.
    type View;

    fn seats(&self) -> usize;
    fn start(&self) -> Self::State;
    fn turn(&self, s: &Self::State) -> Turn;

    /// Every legal choice. Never empty when [`Game::turn`] is [`Turn::Choose`].
    fn actions(&self, s: &Self::State) -> Vec<Self::Action>;
    fn apply(&self, s: &mut Self::State, a: &Self::Action);

    /// Draws one chance outcome from the generator passed in.
    fn sample(&self, s: &Self::State, rng: &mut GameRng) -> Self::Outcome;
    /// Every chance outcome with its probability, or `None` when there are too many to list.
    fn outcomes(&self, s: &Self::State) -> Option<Vec<(Self::Outcome, f64)>>;
    fn resolve(&self, s: &mut Self::State, o: &Self::Outcome);

    fn view(&self, s: &Self::State, seat: Seat) -> Self::View;
    /// One value per seat, summing to 1. `Some` exactly when [`Game::turn`] is [`Turn::Over`].
    fn result(&self, s: &Self::State) -> Option<Vec<f64>>;
    /// Named numbers describing the position, for recorded data.
    fn fields(&self, s: &Self::State) -> Vec<(&'static str, f64)>;
}
