//! The house rule where a roll that scores too much near the target loses the turn.

use gf_components::dice::DiceCounts;
use gf_core::Game;
use gf_games::dice_game::{DiceGame, DiceGameSettings, DiceGameState};

fn game(strict_finish: bool) -> DiceGame {
    DiceGame::new(DiceGameSettings {
        strict_finish,
        ..DiceGameSettings::default()
    })
    .unwrap()
}

fn rolled(game: &DiceGame, score: u32, turn_points: u32, faces: &[u8]) -> DiceGameState {
    let mut state = DiceGameState {
        scores: vec![score, 3_000],
        turn_points,
        dice: faces.len() as u8,
        ..game.start()
    };
    game.resolve(&mut state, &DiceCounts::from_faces(faces));
    state
}

/// The points on offer, or `None` if the turn was lost.
fn choices(strict: bool, score: u32, turn_points: u32, faces: &[u8]) -> Option<Vec<u32>> {
    let game = game(strict);
    let state = rolled(&game, score, turn_points, faces);
    if state.current == 1 {
        assert_eq!(state.scores, [score, 3_000], "the banked score stays");
        assert_eq!((state.turn_points, state.roll), (0, None));
        return None;
    }
    let mut points: Vec<_> = game
        .actions(&state)
        .iter()
        .map(|action| action.score().unwrap().0.points)
        .collect();
    points.dedup();
    Some(points)
}

#[test]
fn a_roll_that_scores_too_much_loses_the_turn() {
    assert_eq!(choices(true, 9_950, 0, &[1, 5, 2, 3]), None);
    assert_eq!(choices(true, 9_950, 0, &[5, 5, 2, 3]), None);
    assert_eq!(choices(true, 9_900, 0, &[2, 2, 2, 5]), None);
}

#[test]
fn a_roll_that_lands_on_the_target_is_safe() {
    assert_eq!(choices(true, 9_950, 0, &[5, 2, 3, 3]), Some(vec![50]));
    assert_eq!(
        choices(true, 9_850, 0, &[1, 5, 2, 3]),
        Some(vec![50, 100, 150])
    );
}

#[test]
fn points_from_earlier_in_the_turn_count() {
    assert_eq!(choices(true, 9_000, 900, &[1, 5, 2]), None);
    assert_eq!(
        choices(true, 9_000, 850, &[1, 5, 2]),
        Some(vec![50, 100, 150])
    );
}

#[test]
fn dice_are_chosen_freely_further_from_the_target() {
    let faces = [1, 5, 2, 3, 3, 4];
    assert_eq!(
        choices(true, 5_000, 0, &faces),
        choices(false, 5_000, 0, &faces)
    );
}

#[test]
fn the_rule_is_off_unless_asked_for() {
    assert_eq!(
        choices(false, 9_950, 0, &[1, 5, 2, 3]),
        Some(vec![50, 100, 150])
    );
}
