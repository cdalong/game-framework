use thiserror::Error;

use crate::{Game, GameSeed, Seat, Strategy, Turn};

/// How one game went.
#[derive(Clone, Debug, PartialEq)]
pub struct GameReport {
    pub seed: GameSeed,
    /// One value per seat, or `None` if the game hit its limit on choices.
    pub result: Option<Vec<f64>>,
    pub choices: u32,
}

/// Something that happened while a game was played.
pub enum Event<'a, G: Game> {
    Start {
        seed: GameSeed,
    },
    Chance {
        outcome: &'a G::Outcome,
    },
    Choice {
        seat: Seat,
        before: &'a G::State,
        action: &'a G::Action,
    },
    /// `state` is the final position, so nothing has to be replayed to read it.
    End {
        report: &'a GameReport,
        state: &'a G::State,
    },
}

/// Watches a game as it is played. `()` ignores everything.
pub trait Observer<G: Game> {
    fn on_event(&mut self, game: &G, event: &Event<'_, G>);
}

impl<G: Game> Observer<G> for () {
    fn on_event(&mut self, _: &G, _: &Event<'_, G>) {}
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RunError {
    #[error(
        "seat {seat} chose an illegal action in run {}, game {}: {action}",
        seed.run,
        seed.game
    )]
    IllegalAction {
        seed: GameSeed,
        seat: Seat,
        action: String,
    },
    #[error("this game needs {expected} players, but got {got}")]
    SeatCount { expected: usize, got: usize },
}

/// Plays one game to its end, or until `max_choices` choices have been made.
pub fn play<G: Game>(
    game: &G,
    players: &mut [Box<dyn Strategy<G>>],
    seed: GameSeed,
    max_choices: u32,
    observer: &mut dyn Observer<G>,
) -> Result<GameReport, RunError> {
    if players.len() != game.seats() {
        return Err(RunError::SeatCount {
            expected: game.seats(),
            got: players.len(),
        });
    }

    let mut chance_rng = seed.chance_rng();
    let mut strategy_rngs: Vec<_> = (0..players.len()).map(|s| seed.strategy_rng(s)).collect();
    let mut state = game.start();
    let mut choices = 0;
    observer.on_event(game, &Event::Start { seed });

    let result = loop {
        match game.turn(&state) {
            Turn::Over => break game.result(&state),
            Turn::Chance => {
                let outcome = game.sample(&state, &mut chance_rng);
                observer.on_event(game, &Event::Chance { outcome: &outcome });
                game.resolve(&mut state, &outcome);
            }
            Turn::Choose(_) if choices == max_choices => break None,
            Turn::Choose(seat) => {
                let legal = game.actions(&state);
                let view = game.view(&state, seat);
                let action = players[seat].choose(&view, &legal, &mut strategy_rngs[seat]);
                if !legal.contains(&action) {
                    return Err(RunError::IllegalAction {
                        seed,
                        seat,
                        action: format!("{action:?}"),
                    });
                }
                observer.on_event(
                    game,
                    &Event::Choice {
                        seat,
                        before: &state,
                        action: &action,
                    },
                );
                game.apply(&mut state, &action);
                choices += 1;
            }
        }
    };

    let report = GameReport {
        seed,
        result,
        choices,
    };
    observer.on_event(
        game,
        &Event::End {
            report: &report,
            state: &state,
        },
    );
    Ok(report)
}
