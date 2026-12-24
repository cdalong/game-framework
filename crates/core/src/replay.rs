use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Game, Turn};

/// One recorded event that changed the state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step<A, O> {
    Choice(A),
    Chance(O),
}

/// Why a recording does not fit the game. `step` counts from 0.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ReplayError {
    #[error("step {step} is a choice where a chance event was due, or the reverse")]
    WrongKind { step: usize },
    #[error("step {step} is an illegal action: {action}")]
    IllegalAction { step: usize, action: String },
    #[error("step {step} comes after the end of the game")]
    AfterEnd { step: usize },
}

/// Rebuilds the state reached after `steps`. Stopping partway through a game is allowed.
pub fn replay<G: Game>(
    game: &G,
    steps: &[Step<G::Action, G::Outcome>],
) -> Result<G::State, ReplayError> {
    let mut state = game.start();
    for (index, step) in steps.iter().enumerate() {
        match (game.turn(&state), step) {
            (Turn::Over, _) => return Err(ReplayError::AfterEnd { step: index }),
            (Turn::Choose(_), Step::Choice(action)) => {
                if !game.actions(&state).contains(action) {
                    return Err(ReplayError::IllegalAction {
                        step: index,
                        action: format!("{action:?}"),
                    });
                }
                game.apply(&mut state, action);
            }
            (Turn::Chance, Step::Chance(outcome)) => game.resolve(&mut state, outcome),
            _ => return Err(ReplayError::WrongKind { step: index }),
        }
    }
    Ok(state)
}
