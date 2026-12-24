//! Exercises the runner with a tiny three-player game: each turn a chance event draws 1-3,
//! the player takes it or passes, and the first to reach 5 wins.

use gf_core::{
    Event, Game, GameReport, GameRng, GameSeed, Observer, ReplayError, RunError, Seat, Step,
    Strategy, Turn, play, replay,
};
use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};

const TARGET: u32 = 5;

struct Draw;

#[derive(Clone, Debug, PartialEq)]
struct State {
    totals: [u32; 3],
    current: Seat,
    drawn: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Action {
    Take,
    Pass,
    /// Never offered, so choosing it is always illegal.
    Cheat,
}

impl Game for Draw {
    type State = State;
    type Action = Action;
    type Outcome = u32;
    type View = u32;

    fn seats(&self) -> usize {
        3
    }
    fn start(&self) -> State {
        State {
            totals: [0; 3],
            current: 0,
            drawn: None,
        }
    }
    fn turn(&self, s: &State) -> Turn {
        if s.totals.iter().any(|t| *t >= TARGET) {
            Turn::Over
        } else if s.drawn.is_some() {
            Turn::Choose(s.current)
        } else {
            Turn::Chance
        }
    }
    fn actions(&self, _: &State) -> Vec<Action> {
        vec![Action::Take, Action::Pass]
    }
    fn apply(&self, s: &mut State, a: &Action) {
        let drawn = s.drawn.take().expect("a choice follows a draw");
        if *a == Action::Take {
            s.totals[s.current] += drawn;
        }
        s.current = (s.current + 1) % 3;
    }
    fn sample(&self, _: &State, rng: &mut GameRng) -> u32 {
        rng.random_range(1..=3)
    }
    fn outcomes(&self, _: &State) -> Option<Vec<(u32, f64)>> {
        Some((1..=3).map(|n| (n, 1.0 / 3.0)).collect())
    }
    fn resolve(&self, s: &mut State, o: &u32) {
        s.drawn = Some(*o);
    }
    fn view(&self, s: &State, _: Seat) -> u32 {
        s.drawn.unwrap_or(0)
    }
    fn result(&self, s: &State) -> Option<Vec<f64>> {
        let winner = s.totals.iter().position(|t| *t >= TARGET)?;
        Some((0..3).map(|i| f64::from(u8::from(i == winner))).collect())
    }
    fn fields(&self, _: &State) -> Vec<(&'static str, f64)> {
        vec![]
    }
}

/// Always makes the same choice, after drawing `draws` numbers from its own generator.
struct Always {
    action: Action,
    draws: u32,
}

impl Strategy<Draw> for Always {
    fn choose(&mut self, _: &u32, _: &[Action], rng: &mut GameRng) -> Action {
        for _ in 0..self.draws {
            rng.next_u32();
        }
        self.action.clone()
    }
}

/// Takes or passes at random.
struct Coin;

impl Strategy<Draw> for Coin {
    fn choose(&mut self, _: &u32, legal: &[Action], rng: &mut GameRng) -> Action {
        legal[rng.random_range(0..legal.len())].clone()
    }
}

#[derive(Default)]
struct Log {
    lines: Vec<String>,
    steps: Vec<Step<Action, u32>>,
    last: Option<State>,
}

impl Observer<Draw> for Log {
    fn on_event(&mut self, game: &Draw, event: &Event<'_, Draw>) {
        match event {
            Event::Start { seed } => self.lines.push(format!("start {seed:?}")),
            Event::Chance { outcome } => {
                self.lines.push(format!("chance {outcome}"));
                self.steps.push(Step::Chance(**outcome));
            }
            Event::Choice {
                seat,
                before,
                action,
            } => {
                self.lines
                    .push(format!("choice {seat} {before:?} {action:?}"));
                self.steps.push(Step::Choice((*action).clone()));
                let mut after = (*before).clone();
                game.apply(&mut after, action);
                self.last = Some(after);
            }
            Event::End { report } => self.lines.push(format!("end {report:?}")),
        }
    }
}

fn always(action: Action, draws: u32) -> Vec<Box<dyn Strategy<Draw>>> {
    (0..3)
        .map(|_| {
            Box::new(Always {
                action: action.clone(),
                draws,
            }) as Box<dyn Strategy<Draw>>
        })
        .collect()
}

fn coins() -> Vec<Box<dyn Strategy<Draw>>> {
    (0..3).map(|_| Box::new(Coin) as _).collect()
}

fn run(mut players: Vec<Box<dyn Strategy<Draw>>>, seed: GameSeed) -> (GameReport, Log) {
    let mut log = Log::default();
    let report = play(&Draw, &mut players, seed, 1_000, &mut log).expect("legal play");
    (report, log)
}

fn seed(run: u64, game: u64) -> GameSeed {
    GameSeed { run, game }
}

#[test]
fn same_seed_same_game() {
    let (first, first_log) = run(coins(), seed(7, 3));
    let (second, second_log) = run(coins(), seed(7, 3));
    assert_eq!(first, second);
    assert_eq!(first_log.lines, second_log.lines);
    assert!(first.result.is_some());
}

#[test]
fn different_games_differ() {
    // The seed itself appears in the start and end events, so compare only the play.
    let games: Vec<String> = (0..20)
        .map(|game| {
            let lines = run(coins(), seed(7, game)).1.lines;
            lines[1..lines.len() - 1].join("\n")
        })
        .collect();
    assert!(games.iter().any(|g| *g != games[0]));
}

#[test]
fn strategy_randomness_does_not_change_chance() {
    let chances = |draws| -> Vec<String> {
        let lines = run(always(Action::Take, draws), seed(7, 3)).1.lines;
        lines
            .into_iter()
            .filter(|l| l.starts_with("chance"))
            .collect()
    };
    assert!(!chances(0).is_empty());
    assert_eq!(chances(0), chances(100));
}

#[test]
fn illegal_action_is_an_error() {
    let mut players = always(Action::Pass, 0);
    players[1] = Box::new(Always {
        action: Action::Cheat,
        draws: 0,
    });
    let error = play(&Draw, &mut players, seed(7, 3), 50, &mut ()).unwrap_err();
    assert_eq!(
        error,
        RunError::IllegalAction {
            seed: seed(7, 3),
            seat: 1,
            action: "Cheat".into()
        }
    );
}

#[test]
fn limit_gives_unfinished() {
    let report = play(&Draw, &mut always(Action::Pass, 0), seed(7, 3), 50, &mut ()).unwrap();
    assert_eq!(report.result, None);
    assert_eq!(report.choices, 50);
}

#[test]
fn wrong_player_count() {
    let mut players = always(Action::Take, 0);
    players.pop();
    let error = play(&Draw, &mut players, seed(7, 3), 50, &mut ()).unwrap_err();
    assert_eq!(
        error,
        RunError::SeatCount {
            expected: 3,
            got: 2
        }
    );
}

#[test]
fn replay_reaches_same_state() {
    let (_, log) = run(coins(), seed(7, 3));
    assert_eq!(replay(&Draw, &log.steps).ok(), log.last);

    let wrong_kind = [Step::Choice(Action::Take)];
    assert_eq!(
        replay(&Draw, &wrong_kind),
        Err(ReplayError::WrongKind { step: 0 })
    );

    let illegal = [Step::Chance(1), Step::Choice(Action::Cheat)];
    assert_eq!(
        replay(&Draw, &illegal),
        Err(ReplayError::IllegalAction {
            step: 1,
            action: "Cheat".into()
        })
    );

    let mut too_long = log.steps;
    too_long.push(Step::Chance(1));
    assert_eq!(
        replay(&Draw, &too_long),
        Err(ReplayError::AfterEnd {
            step: too_long.len() - 1
        })
    );
}
