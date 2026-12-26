use std::collections::HashSet;

use gf_core::{Game, GameRng, GameSeed, Strategy, Turn, play};
use gf_games::connect_four::{Column, ConnectFour, ConnectFourSettings, ConnectFourState};
use rand::RngExt;

fn standard() -> ConnectFour {
    ConnectFour::new(ConnectFourSettings::default()).unwrap()
}

fn sized(columns: u8, rows: u8, connect: u8) -> ConnectFour {
    let settings = ConnectFourSettings {
        columns,
        rows,
        connect,
    };
    ConnectFour::new(settings).unwrap()
}

/// The position after dropping pieces into these columns, checking that each was legal.
fn after(game: &ConnectFour, columns: &[u8]) -> ConnectFourState {
    let mut state = game.start();
    for column in columns {
        let column = Column(*column);
        assert!(game.actions(&state).contains(&column), "{column:?}");
        game.apply(&mut state, &column);
    }
    state
}

#[test]
fn the_board_is_seven_by_six_and_four_wins() {
    let settings = ConnectFourSettings::default();
    let sizes = (settings.columns, settings.rows, settings.connect);
    assert_eq!(sizes, (7, 6, 4));
}

#[test]
fn players_take_turns_and_may_start_anywhere() {
    let game = standard();
    let mut state = game.start();
    for seat in [0, 1, 0] {
        assert_eq!(game.turn(&state), Turn::Choose(seat));
        assert_eq!(game.actions(&state), (0..7).map(Column).collect::<Vec<_>>());
        game.apply(&mut state, &Column(2));
    }
}

#[test]
fn pieces_stack_up() {
    let game = standard();
    let state = after(&game, &[2, 2, 5]);
    assert_eq!(game.piece(&state, 2, 0), Some(0));
    assert_eq!(game.piece(&state, 2, 1), Some(1));
    assert_eq!(game.piece(&state, 2, 2), None);
    assert_eq!(game.piece(&state, 5, 0), Some(0));
}

#[test]
fn a_full_column_is_closed() {
    let game = standard();
    let state = after(&game, &[3; 6]);
    let open: Vec<_> = [0, 1, 2, 4, 5, 6].map(Column).into();
    assert_eq!(game.actions(&state), open);
}

#[test]
fn four_in_a_row_wins_in_any_direction() {
    let game = standard();
    for (line, moves) in [
        ("up", vec![0, 1, 0, 1, 0, 1, 0]),
        ("across", vec![0, 0, 1, 1, 2, 2, 3]),
        ("diagonally up", vec![0, 1, 1, 2, 3, 2, 2, 3, 3, 6, 3]),
        ("diagonally down", vec![6, 5, 5, 4, 3, 4, 4, 3, 3, 0, 3]),
    ] {
        let (_, before) = moves.split_last().unwrap();
        let state = after(&game, before);
        assert_eq!(game.turn(&state), Turn::Choose(0), "{line}");
        assert_eq!(game.result(&state), None, "{line}");

        let state = after(&game, &moves);
        assert_eq!(game.turn(&state), Turn::Over, "{line}");
        assert_eq!(game.result(&state), Some(vec![1.0, 0.0]), "{line}");
    }
}

#[test]
fn the_second_player_can_win() {
    let game = standard();
    let state = after(&game, &[6, 0, 1, 0, 1, 0, 1, 0]);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(game.result(&state), Some(vec![0.0, 1.0]));
}

#[test]
fn a_full_board_with_no_line_is_shared() {
    let game = sized(2, 2, 2);
    // Any two pieces on this board touch, so a line of two can't be avoided. Three can't fit.
    assert_eq!(game.result(&after(&game, &[0, 0, 1])), Some(vec![1.0, 0.0]));

    let game = sized(3, 1, 2);
    let state = after(&game, &[0, 1, 2]);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(game.result(&state), Some(vec![0.5, 0.5]));
}

#[test]
fn a_line_on_the_last_square_wins() {
    let game = sized(3, 1, 2);
    let state = after(&game, &[0, 2, 1]);
    assert_eq!(game.result(&state), Some(vec![1.0, 0.0]));
}

#[test]
fn settings_that_cannot_be_played_are_refused() {
    for (columns, rows, connect, message) in [
        (
            0,
            6,
            4,
            "the board must be between 1 and 10 squares each way, not 0 by 6",
        ),
        (
            7,
            11,
            4,
            "the board must be between 1 and 10 squares each way, not 7 by 11",
        ),
        (
            7,
            6,
            1,
            "1 in a row must be at least 2 and fit on a board of 7 by 6",
        ),
        (
            7,
            6,
            8,
            "8 in a row must be at least 2 and fit on a board of 7 by 6",
        ),
    ] {
        let settings = ConnectFourSettings {
            columns,
            rows,
            connect,
        };
        let error = ConnectFour::new(settings).unwrap_err();
        assert_eq!(error.to_string(), message);
    }
    // A line that only fits one way is allowed.
    sized(7, 6, 7);
    sized(1, 4, 4);
}

#[test]
fn both_seats_see_the_whole_position() {
    let game = standard();
    let state = after(&game, &[3, 3, 4]);
    for seat in [0, 1] {
        assert_eq!(game.view(&state, seat), state);
    }
}

#[test]
fn recorded_data_says_how_far_the_game_has_got() {
    let game = standard();
    assert_eq!(game.fields(&game.start()), [("pieces", 0.0)]);
    assert_eq!(game.fields(&after(&game, &[3, 3, 4])), [("pieces", 3.0)]);
}

struct Random;

impl Strategy<ConnectFour> for Random {
    fn choose(&mut self, _: &ConnectFourState, legal: &[Column], rng: &mut GameRng) -> Column {
        legal[rng.random_range(0..legal.len())]
    }
}

#[test]
fn random_games_always_end_by_the_time_the_board_is_full() {
    let game = standard();
    let mut results = [0; 3];
    for index in 0..5_000 {
        let seed = GameSeed {
            run: 1,
            game: index,
        };
        let mut players: Vec<Box<dyn Strategy<_>>> = vec![Box::new(Random), Box::new(Random)];
        let report = play(&game, &mut players, seed, 42, &mut ()).unwrap();
        let result = report.result.expect("42 choices fill the board");
        assert_eq!(result.iter().sum::<f64>(), 1.0);
        assert!(report.choices >= 7);
        results[(result[0] * 2.0) as usize] += 1;
    }
    let [second, shared, first] = results;
    assert!(
        first > second && second > shared && shared > 0,
        "{results:?}"
    );
}

/// The number of different positions after each number of moves is published at
/// <https://oeis.org/A212693>. Matching it takes the right moves, wins and endings.
#[test]
fn positions_match_the_published_counts() {
    let game = standard();
    let mut positions = HashSet::from([game.start()]);
    for (moves, expected) in [1, 7, 49, 238, 1120, 4263, 16422, 54859, 184275, 558186]
        .into_iter()
        .enumerate()
    {
        assert_eq!(positions.len(), expected, "after {moves} moves");
        let mut next = HashSet::new();
        for state in &positions {
            for column in game.actions(state) {
                let mut state = state.clone();
                game.apply(&mut state, &column);
                next.insert(state);
            }
        }
        positions = next;
    }
}

#[test]
fn a_finished_game_offers_no_moves() {
    let game = standard();
    assert_eq!(game.actions(&after(&game, &[0, 1, 0, 1, 0, 1, 0])), []);
}
