use gf_components::dice::DiceCounts;
use gf_core::{Event, Game, GameRng, GameSeed, Observer, Strategy, Turn, play};
use gf_games::farkle::{Farkle, FarkleAction, FarkleSettings, FarkleState, FarkleView, Then};
use rand::RngExt;

fn farkle() -> Farkle {
    Farkle::new(FarkleSettings::default()).unwrap()
}

/// The first player's turn, waiting for a roll.
fn waiting(score: u32, turn_points: u32, dice: u8) -> FarkleState {
    FarkleState {
        scores: [score, 3_000],
        current: 0,
        turn_points,
        dice,
        roll: None,
    }
}

fn rolled(game: &Farkle, mut state: FarkleState, faces: &[u8]) -> FarkleState {
    game.resolve(&mut state, &DiceCounts::from_faces(faces));
    state
}

fn pick(game: &Farkle, state: &FarkleState, points: u32, then: Then) -> Option<FarkleAction> {
    game.actions(state)
        .into_iter()
        .find(|a| a.keep.points == points && a.then == then)
}

fn act(game: &Farkle, state: &mut FarkleState, points: u32, then: Then) {
    let action = pick(game, state, points, then).expect("offered");
    game.apply(state, &action);
}

#[test]
fn cannot_bank_below_entry() {
    let game = farkle();
    let state = rolled(&game, waiting(0, 850, 3), &[1, 2, 3]);
    assert!(pick(&game, &state, 100, Then::Roll).is_some());
    assert!(pick(&game, &state, 100, Then::Bank).is_none());

    let state = rolled(&game, waiting(0, 900, 3), &[1, 2, 3]);
    assert!(pick(&game, &state, 100, Then::Bank).is_some());
    assert!(pick(&game, &state, 100, Then::Roll).is_some());
}

#[test]
fn can_bank_small_once_on_board() {
    let game = farkle();
    let mut state = rolled(&game, waiting(1_000, 0, 6), &[5, 2, 3, 3, 4, 4]);
    act(&game, &mut state, 50, Then::Bank);
    assert_eq!(state.scores, [1_050, 3_000]);
    assert_eq!((state.current, state.turn_points, state.dice), (1, 0, 6));
}

#[test]
fn overshoot_scores_nothing() {
    let game = farkle();
    let mut state = rolled(&game, waiting(9_950, 0, 6), &[1, 2, 3, 3, 4, 4]);
    let offered = game.actions(&state);
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].then, Then::Bank);
    act(&game, &mut state, 100, Then::Bank);
    assert_eq!(state.scores, [9_950, 3_000]);
    assert_eq!((state.current, state.turn_points, state.dice), (1, 0, 6));
}

#[test]
fn overshoot_counts_points_from_earlier_in_the_turn() {
    let game = farkle();
    let state = rolled(&game, waiting(9_000, 950, 2), &[1, 5]);
    let offered: Vec<_> = game
        .actions(&state)
        .iter()
        .map(|a| (a.keep.points, a.then))
        .collect();
    assert_eq!(
        offered,
        [
            (50, Then::Bank),
            (50, Then::Roll),
            (100, Then::Bank),
            (150, Then::Bank)
        ]
    );
}

#[test]
fn exact_target_wins() {
    let game = farkle();
    let mut state = rolled(&game, waiting(9_950, 0, 6), &[5, 2, 3, 3, 4, 4]);
    assert_eq!(game.result(&state), None);
    act(&game, &mut state, 50, Then::Bank);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(game.result(&state), Some(vec![1.0, 0.0]));
}

#[test]
fn second_player_can_win() {
    let game = farkle();
    let mut state = waiting(2_000, 0, 6);
    state.scores[1] = 9_950;
    state.current = 1;
    let mut state = rolled(&game, state, &[5, 2, 3, 3, 4, 4]);
    act(&game, &mut state, 50, Then::Bank);
    assert_eq!(game.result(&state), Some(vec![0.0, 1.0]));
}

#[test]
fn hot_dice_keeps_points() {
    let game = farkle();
    let mut state = rolled(&game, waiting(0, 0, 6), &[1, 2, 3, 4, 5, 6]);
    act(&game, &mut state, 1_500, Then::Roll);
    assert_eq!(
        (state.current, state.turn_points, state.dice),
        (0, 1_500, 6)
    );
    assert_eq!(game.turn(&state), Turn::Chance);
}

#[test]
fn bust_loses_turn_points() {
    let game = farkle();
    let state = rolled(&game, waiting(2_000, 700, 3), &[2, 3, 4]);
    assert_eq!(
        state,
        FarkleState {
            scores: [2_000, 3_000],
            current: 1,
            turn_points: 0,
            dice: 6,
            roll: None,
        }
    );
}

#[test]
fn each_seat_sees_its_own_score_as_me() {
    let game = farkle();
    let state = rolled(&game, waiting(2_000, 700, 1), &[5]);
    let view = game.view(&state, 1);
    assert_eq!((view.me, view.opponent), (3_000, 2_000));
    assert_eq!(view.turn_points, 700);
    assert_eq!(view.roll, DiceCounts::from_faces(&[5]));
}

#[test]
fn bad_settings_rejected() {
    let good = FarkleSettings::default();
    for (setting, bad) in [
        (
            "target",
            FarkleSettings {
                target: 10_025,
                ..good
            },
        ),
        (
            "target",
            FarkleSettings {
                target: 0,
                entry: 0,
                ..good
            },
        ),
        (
            "entry",
            FarkleSettings {
                entry: 11_000,
                ..good
            },
        ),
        (
            "entry",
            FarkleSettings {
                entry: 1_010,
                ..good
            },
        ),
        (
            "straight",
            FarkleSettings {
                straight: 1_510,
                ..good
            },
        ),
        ("dice", FarkleSettings { dice: 7, ..good }),
        ("dice", FarkleSettings { dice: 0, ..good }),
    ] {
        let message = Farkle::new(bad).expect_err(setting).to_string();
        assert!(message.starts_with(setting), "{message}");
    }
}

struct AnyLegal;

impl Strategy<Farkle> for AnyLegal {
    fn choose(
        &mut self,
        _: &FarkleView,
        legal: &[FarkleAction],
        rng: &mut GameRng,
    ) -> FarkleAction {
        legal[rng.random_range(0..legal.len())].clone()
    }
}

/// Follows the game alongside the runner and checks every state on the way.
struct Checks(FarkleState);

impl Observer<Farkle> for Checks {
    fn on_event(&mut self, game: &Farkle, event: &Event<'_, Farkle>) {
        match event {
            Event::Chance { outcome } => {
                let total: f64 = game.outcomes(&self.0).unwrap().iter().map(|(_, p)| p).sum();
                assert!((total - 1.0).abs() < 1e-12);
                game.resolve(&mut self.0, outcome);
            }
            Event::Choice { before, action, .. } => {
                assert_eq!(self.0, **before);
                game.apply(&mut self.0, action);
            }
            _ => {}
        }
        assert!(self.0.scores.iter().all(|s| *s <= game.settings().target));
    }
}

#[test]
fn random_play_is_sane() {
    let game = Farkle::new(FarkleSettings {
        target: 2_000,
        ..FarkleSettings::default()
    })
    .unwrap();
    let mut finished = 0;
    for index in 0..2_000 {
        let mut players: Vec<Box<dyn Strategy<Farkle>>> =
            vec![Box::new(AnyLegal), Box::new(AnyLegal)];
        let seed = GameSeed {
            run: 11,
            game: index,
        };
        let mut checks = Checks(game.start());
        let report = play(&game, &mut players, seed, 5_000, &mut checks).unwrap();
        if let Some(result) = report.result {
            finished += 1;
            assert_eq!(result.iter().sum::<f64>(), 1.0);
        }
    }
    assert!(finished > 1_900, "only {finished} games finished");
}
