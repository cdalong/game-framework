//! The house rule where a player may carry on from the dice and points their opponent banked.

use gf_components::dice::DiceCounts;
use gf_core::{Game, Turn};
use gf_games::dice_game::{DiceGame, DiceGameAction, DiceGameSettings, DiceGameState, Offer, Then};

fn stealing() -> DiceGame {
    DiceGame::new(DiceGameSettings {
        stealing: true,
        ..DiceGameSettings::default()
    })
    .unwrap()
}

/// The first player banks after this roll, and the second has `opponent` points.
fn banks(
    game: &DiceGame,
    scores: [u32; 2],
    turn_points: u32,
    faces: &[u8],
    points: u32,
) -> DiceGameState {
    let mut state = DiceGameState {
        scores: scores.to_vec(),
        turn_points,
        dice: faces.len() as u8,
        ..game.start()
    };
    game.resolve(&mut state, &DiceCounts::from_faces(faces));
    let action = game.actions(&state).into_iter().find(|a| {
        a.score()
            .is_some_and(|(keep, then)| keep.points == points && then == Then::Bank)
    });
    game.apply(&mut state, &action.expect("may bank"));
    state
}

#[test]
fn the_next_player_is_offered_the_points_and_dice() {
    let game = stealing();
    let mut state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    assert_eq!(state.scores, [2_400, 3_000], "the points are still banked");
    let offer = Offer {
        points: 400,
        dice: 3,
    };
    assert_eq!(state.offer, Some(offer));
    assert_eq!(game.turn(&state), Turn::Choose(1));
    assert_eq!(
        game.actions(&state),
        [DiceGameAction::Fresh, DiceGameAction::Steal]
    );
    assert_eq!(game.view(&state, 1).offer, Some(offer));

    game.apply(&mut state, &DiceGameAction::Steal);
    assert_eq!((state.current, state.turn_points, state.dice), (1, 400, 3));
    assert_eq!((state.offer, state.roll), (None, None));
    assert_eq!(game.turn(&state), Turn::Chance);
}

#[test]
fn a_fresh_start_leaves_the_offer_behind() {
    let game = stealing();
    let mut state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    game.apply(&mut state, &DiceGameAction::Fresh);
    let fresh = DiceGameState {
        scores: vec![2_400, 3_000],
        current: 1,
        ..game.start()
    };
    assert_eq!(state, fresh);
}

#[test]
fn stolen_points_can_be_built_on_and_banked() {
    let game = stealing();
    let mut state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    game.apply(&mut state, &DiceGameAction::Steal);
    game.resolve(&mut state, &DiceCounts::from_faces(&[5, 2, 3]));
    let bank = game
        .actions(&state)
        .into_iter()
        .find(|a| a.score().is_some_and(|(_, then)| then == Then::Bank));
    game.apply(&mut state, &bank.unwrap());
    assert_eq!(state.scores, [2_400, 3_450]);
    // And now the first player may take over in turn.
    let offer = Offer {
        points: 450,
        dice: 2,
    };
    assert_eq!((state.current, state.offer), (0, Some(offer)));
}

#[test]
fn losing_a_stolen_turn_costs_the_first_player_nothing() {
    let game = stealing();
    let mut state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    game.apply(&mut state, &DiceGameAction::Steal);
    game.resolve(&mut state, &DiceCounts::from_faces(&[2, 3, 4]));
    assert_eq!(state.scores, [2_400, 3_000]);
    assert_eq!(
        (state.current, state.offer),
        (0, None),
        "nothing was banked"
    );
}

#[test]
fn a_player_not_on_the_board_gets_no_offer() {
    let game = stealing();
    let state = banks(&game, [2_000, 0], 300, &[1, 2, 3, 4], 100);
    assert_eq!((state.current, state.offer), (1, None));
    assert_eq!(game.turn(&state), Turn::Chance);
}

#[test]
fn using_every_die_offers_the_full_set() {
    let game = stealing();
    let state = banks(&game, [2_000, 3_000], 300, &[1], 100);
    assert_eq!(state.offer.map(|offer| offer.dice), Some(6));
}

#[test]
fn an_offer_that_leaves_no_room_to_score_is_not_made() {
    let game = stealing();
    let state = banks(&game, [2_000, 9_600], 300, &[1, 2, 3, 4], 100);
    assert_eq!(state.offer, None, "9,600 and 400 is already the target");
    let state = banks(&game, [2_000, 9_550], 300, &[1, 2, 3, 4], 100);
    assert!(state.offer.is_some(), "a 5 would win");
}

#[test]
fn a_turn_lost_by_going_too_far_offers_nothing() {
    let game = stealing();
    let state = banks(&game, [9_950, 3_000], 0, &[1, 2, 3, 3, 4, 4], 100);
    assert_eq!(state.scores, [9_950, 3_000]);
    assert_eq!(state.offer, None);
}

#[test]
fn winning_ends_the_game_without_an_offer() {
    let game = stealing();
    let state = banks(&game, [9_600, 3_000], 300, &[1, 2, 3, 4], 100);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(state.offer, None);
}

#[test]
fn the_rule_is_off_unless_asked_for() {
    let game = DiceGame::new(DiceGameSettings::default()).unwrap();
    let state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    assert_eq!((state.current, state.offer), (1, None));
    assert_eq!(game.turn(&state), Turn::Chance);
}

#[test]
fn offers_are_recorded() {
    let game = stealing();
    let state = banks(&game, [2_000, 3_000], 300, &[1, 2, 3, 4], 100);
    let fields = game.fields(&state);
    assert!(fields.contains(&("offered_points", 400.0)) && fields.contains(&("offered_dice", 3.0)));
    let names = |state| -> Vec<_> { game.fields(state).iter().map(|f| f.0).collect() };
    assert_eq!(
        names(&state),
        names(&game.start()),
        "the columns never change"
    );
}
