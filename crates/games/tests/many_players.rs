//! Dice with more than two players.

use gf_components::dice::DiceCounts;
use gf_core::{Game, Turn};
use gf_games::dice_game::{DiceGame, DiceGameAction, DiceGameSettings, DiceGameState, Offer, Then};

fn table(players: usize, stealing: bool) -> DiceGame {
    let settings = DiceGameSettings {
        stealing,
        ..DiceGameSettings::default()
    };
    DiceGame::for_players(settings, players).unwrap()
}

/// The current player rolls `faces` and banks everything that scores.
fn banks(game: &DiceGame, state: &mut DiceGameState, faces: &[u8]) {
    state.dice = faces.len() as u8;
    game.resolve(state, &DiceCounts::from_faces(faces));
    let banks = game.actions(state).into_iter().rfind(|action| {
        let score = action.score();
        score.is_some_and(|(_, then)| then == Then::Bank)
    });
    game.apply(state, &banks.expect("may bank"));
}

/// Each player's score in turn, with the first about to roll.
fn scores(game: &DiceGame, scores: &[u32]) -> DiceGameState {
    DiceGameState {
        scores: scores.to_vec(),
        ..game.start()
    }
}

#[test]
fn two_to_eight_can_play() {
    for players in 2..=8 {
        let game = table(players, false);
        assert_eq!(game.seats(), players);
        assert_eq!(game.start().scores, vec![0; players]);
    }
    for players in [0, 1, 9] {
        let error = DiceGame::for_players(DiceGameSettings::default(), players).unwrap_err();
        let expected = format!("players must be between 2 and 8, not {players}");
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn the_turn_goes_round_the_table() {
    let game = table(3, false);
    let mut state = game.start();
    for seat in [0, 1, 2, 0] {
        assert_eq!(state.current, seat);
        game.resolve(&mut state, &DiceCounts::from_faces(&[2, 2, 3, 3, 4, 6]));
    }
}

#[test]
fn any_seat_can_win_and_that_ends_the_game() {
    let game = table(4, false);
    let mut state = scores(&game, &[9_950, 9_950, 9_950, 9_950]);
    state.current = 2;
    banks(&game, &mut state, &[5, 2, 3]);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(game.result(&state), Some(vec![0.0, 0.0, 1.0, 0.0]));
}

#[test]
fn only_the_next_player_may_steal() {
    let game = table(3, true);
    let mut state = scores(&game, &[2_000, 3_000, 4_000]);
    banks(&game, &mut state, &[1, 2, 3, 4]);
    let offer = Offer {
        points: 100,
        dice: 3,
    };
    assert_eq!((state.current, state.offer), (1, Some(offer)));

    game.apply(&mut state, &DiceGameAction::Fresh);
    game.resolve(&mut state, &DiceCounts::from_faces(&[2, 2, 3, 3, 4, 6]));
    assert_eq!((state.current, state.offer), (2, None));
}

#[test]
fn an_offer_does_not_skip_a_player_who_is_not_on_the_board() {
    let game = table(3, true);
    let mut state = scores(&game, &[2_000, 0, 4_000]);
    banks(&game, &mut state, &[1, 2, 3, 4]);
    assert_eq!((state.current, state.offer), (1, None));
}

#[test]
fn the_last_player_leaves_dice_for_the_first() {
    let game = table(3, true);
    let mut state = scores(&game, &[2_000, 3_000, 4_000]);
    state.current = 2;
    banks(&game, &mut state, &[1, 2, 3, 4]);
    assert_eq!(state.current, 0);
    assert!(state.offer.is_some());
}

#[test]
fn opponents_are_seen_in_the_order_they_play() {
    let game = table(4, false);
    let state = scores(&game, &[1_000, 2_000, 3_000, 4_000]);
    let view = game.view(&state, 2);
    assert_eq!(view.me, 3_000);
    assert_eq!(view.opponents, [4_000, 1_000, 2_000]);
}

#[test]
fn the_best_opponent_is_recorded() {
    let game = table(4, false);
    let mut state = scores(&game, &[1_000, 2_000, 4_000, 3_000]);
    state.current = 2;
    let fields = game.fields(&state);
    assert!(fields.contains(&("score", 4_000.0)), "{fields:?}");
    assert!(fields.contains(&("opponent_score", 3_000.0)), "{fields:?}");
}
