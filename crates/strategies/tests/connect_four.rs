use gf_core::{Game, GameSeed, Strategy, Turn};
use gf_games::connect_four::{Column, ConnectFour, ConnectFourSettings, ConnectFourState};
use gf_strategies::connect_four::Lookahead;
use rand::RngExt;

fn standard() -> ConnectFour {
    ConnectFour::new(ConnectFourSettings::default()).unwrap()
}

fn bot(moves: u8) -> Lookahead {
    Lookahead {
        game: standard(),
        moves,
        prefer_centre: false,
    }
}

fn after(game: &ConnectFour, columns: &[u8]) -> ConnectFourState {
    let mut state = game.start();
    for column in columns {
        game.apply(&mut state, &Column(*column));
    }
    state
}

/// The columns that a bot thinks are equally good after these moves.
fn best(moves: u8, columns: &[u8]) -> Vec<u8> {
    let state = after(&standard(), columns);
    bot(moves).best(&state).iter().map(|c| c.0).collect()
}

const ANY: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];

#[test]
fn looking_no_moves_ahead_sees_nothing() {
    assert_eq!(best(0, &[]), ANY);
    // A win is there to be taken in column 0.
    assert_eq!(best(0, &[0, 1, 0, 1, 0, 1]), ANY);
}

#[test]
fn looking_one_move_ahead_takes_a_win_but_does_not_block() {
    assert_eq!(best(1, &[0, 1, 0, 1, 0, 1]), [0]);
    // The opponent is about to win in column 0.
    assert_eq!(best(1, &[0, 1, 0, 1, 0]), ANY);
}

#[test]
fn looking_two_moves_ahead_blocks() {
    assert_eq!(best(2, &[0, 1, 0, 1, 0]), [0]);
}

#[test]
fn looking_three_moves_ahead_sets_up_two_wins_at_once() {
    // Pieces in columns 2 and 3 become three with both ends open.
    let columns = [2, 2, 3, 3];
    assert_eq!(best(2, &columns), ANY);
    assert_eq!(best(3, &columns), [1, 4]);
}

#[test]
fn a_quicker_win_is_better() {
    // Column 0 wins at once. Without counting moves, others that win later would be as good.
    assert_eq!(best(5, &[0, 1, 0, 1, 0, 1]), [0]);
}

#[test]
fn a_lost_position_is_held_as_long_as_possible() {
    // The opponent is about to win in column 0. After a block they still win, by getting three in
    // a row along the bottom with both ends open.
    let columns = [0, 6, 0, 6, 3, 3, 4, 4, 0];
    let values = slow_values(&standard(), &after(&standard(), &columns), 5);
    assert!(values.iter().all(|(_, value)| *value < 0), "{values:?}");
    assert_eq!(best(5, &columns), [0]);
}

/// The value of a position to the player about to move, by trying everything. Quicker wins are
/// worth more.
fn slow_value(game: &ConnectFour, s: &ConnectFourState, moves: u8) -> i32 {
    if s.winner().is_some() {
        return -(100 - i32::from(s.played()));
    }
    if moves == 0 || game.turn(s) == Turn::Over {
        return 0;
    }
    let values = slow_values(game, s, moves);
    values.into_iter().map(|(_, value)| value).max().unwrap()
}

fn slow_values(game: &ConnectFour, s: &ConnectFourState, moves: u8) -> Vec<(Column, i32)> {
    let actions = game.actions(s).into_iter();
    let value = |column: Column| {
        let mut next = s.clone();
        game.apply(&mut next, &column);
        (column, -slow_value(game, &next, moves - 1))
    };
    actions.map(value).collect()
}

#[test]
fn best_columns_match_trying_everything() {
    let game = standard();
    let mut rng = GameSeed { run: 1, game: 0 }.chance_rng();
    let mut narrowed = 0;
    let mut checked = 0;
    while checked < 300 {
        let mut state = game.start();
        for _ in 0..rng.random_range(0..42) {
            let actions = game.actions(&state);
            if game.turn(&state) == Turn::Over {
                break;
            }
            game.apply(&mut state, &actions[rng.random_range(0..actions.len())]);
        }
        if game.turn(&state) == Turn::Over {
            continue;
        }
        let moves = rng.random_range(1..=5);
        let values = slow_values(&game, &state, moves);
        let most = values.iter().map(|(_, value)| *value).max().unwrap();
        let best = values.iter().filter(|(_, value)| *value == most);
        let expected: Vec<_> = best.map(|(column, _)| *column).collect();
        assert_eq!(bot(moves).best(&state), expected, "{moves} from {state:?}");
        narrowed += u32::from(expected.len() < values.len());
        checked += 1;
    }
    assert!(narrowed > 100, "only {narrowed} had a choice to get wrong");
}

/// How often each column is chosen after these moves.
fn picks(mut bot: Lookahead, columns: &[u8]) -> [u32; 7] {
    let state = after(&bot.game, columns);
    let legal = bot.game.actions(&state);
    let mut rng = GameSeed { run: 1, game: 0 }.strategy_rng(0);
    let mut picked = [0; 7];
    for _ in 0..700 {
        picked[usize::from(bot.choose(&state, &legal, &mut rng).0)] += 1;
    }
    picked
}

#[test]
fn equally_good_columns_are_picked_equally_often() {
    let picked = picks(bot(2), &[]);
    assert!(picked.iter().all(|n| (70..130).contains(n)), "{picked:?}");
    assert_eq!(picks(bot(2), &[0, 1, 0, 1, 0]), [700, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn preferring_the_centre_breaks_ties() {
    let central = |columns: &[u8]| {
        let bot = Lookahead {
            prefer_centre: true,
            ..bot(2)
        };
        picks(bot, columns)
    };
    assert_eq!(central(&[]), [0, 0, 0, 700, 0, 0, 0]);
    // With the middle full, the columns on either side are equally central.
    let [0, 0, left, 0, right, 0, 0] = central(&[3; 6]) else {
        panic!("picked a column further out");
    };
    assert!((280..420).contains(&left) && left + right == 700, "{left}");
    // A win or a block still comes first.
    assert_eq!(central(&[0, 1, 0, 1, 0]), [700, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn boards_with_an_even_number_of_columns_have_two_central_ones() {
    let settings = ConnectFourSettings {
        columns: 6,
        ..ConnectFourSettings::default()
    };
    let bot = Lookahead {
        game: ConnectFour::new(settings).unwrap(),
        moves: 1,
        prefer_centre: true,
    };
    let picked = picks(bot, &[]);
    assert!(picked[2] > 280 && picked[3] > 280, "{picked:?}");
    assert_eq!(picked[2] + picked[3], 700);
}
