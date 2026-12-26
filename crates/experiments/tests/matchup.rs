#[allow(dead_code)]
mod common;

use common::{SharedWin, dice_game, never_banks, random, threshold};
use gf_core::RunError;
use gf_experiments::{Entrant, MatchConfig, run_match, wilson};

fn config(games: u64) -> MatchConfig {
    MatchConfig {
        games,
        run_seed: 1,
        max_choices: 2_000,
    }
}

#[test]
fn wilson_intervals() {
    let close = |(low, high): (f64, f64), expected: (f64, f64)| {
        assert!((low - expected.0).abs() < 0.00005, "{low}");
        assert!((high - expected.1).abs() < 0.00005, "{high}");
    };
    close(wilson(0.5, 10_000), (0.4902, 0.5098));
    close(wilson(0.0, 100), (0.0, 0.0370));
    close(wilson(1.0, 100), (0.9630, 1.0));
}

#[test]
fn thread_count_does_not_matter() {
    let rows = |threads| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            run_match(&dice_game(), &[threshold(1.0), random()], &config(400))
                .unwrap()
                .rows
        })
    };
    let one = rows(1);
    assert_eq!(one, rows(8));
    assert!(
        one.iter()
            .zip(0..)
            .all(|(row, index)| row.report.seed.game == index)
    );
}

#[test]
fn identical_bots_are_even() {
    let result = run_match(
        &dice_game(),
        &[threshold(1.0), threshold(1.0)],
        &config(40_000),
    )
    .unwrap();
    let rate = &result.rates[0];
    assert!(rate.low < 0.5 && 0.5 < rate.high, "{rate:?}");
    assert_eq!(rate.games, 40_000);
    assert!((rate.mean + result.rates[1].mean - 1.0).abs() < 1e-9);
}

#[test]
fn rates_belong_to_the_entrant_and_not_the_seat() {
    let result = run_match(&dice_game(), &[random(), threshold(1.0)], &config(400)).unwrap();
    assert!(result.rates[0].mean < 0.1, "{:?}", result.rates);
    assert!(result.rates[1].mean > 0.9, "{:?}", result.rates);
}

#[test]
fn odd_games_round_up() {
    let result = run_match(&dice_game(), &[random(), random()], &config(1_001)).unwrap();
    assert_eq!(result.rows.len(), 1_002);
    assert_eq!(result.rates[0].games, 1_002);
    let first_in_seat_0 = result.rows.iter().filter(|row| row.seats[0] == 0).count();
    assert_eq!(first_in_seat_0, 501);
}

#[test]
fn asking_for_no_games_still_plays_a_full_rotation() {
    let result = run_match(&dice_game(), &[random(), random()], &config(0)).unwrap();
    assert_eq!(result.rows.len(), 2);
}

#[test]
fn never_finishing_is_flagged() {
    let config = MatchConfig {
        max_choices: 200,
        ..config(100)
    };
    let result = run_match(&dice_game(), &[never_banks(), never_banks()], &config).unwrap();
    for rate in &result.rates {
        assert_eq!(rate.mean, 0.5);
        assert_eq!(rate.unfinished, 1.0);
        assert!(rate.flagged());
    }
    let finishing = run_match(
        &dice_game(),
        &[threshold(1.0), random()],
        &self::config(100),
    );
    assert!(!finishing.unwrap().rates[0].flagged());
}

#[test]
fn three_seats_can_share_a_win() {
    let result = run_match(&SharedWin, &[random(), random(), random()], &config(7)).unwrap();
    assert_eq!(result.rows.len(), 9);
    let orders: Vec<_> = result.rows[..3]
        .iter()
        .map(|row| row.seats.clone())
        .collect();
    assert_eq!(orders, [[0, 1, 2], [1, 2, 0], [2, 0, 1]]);
    for rate in &result.rates {
        assert!((rate.mean - 1.0 / 3.0).abs() < 1e-12, "{rate:?}");
    }
    let by_seat: Vec<_> = result.seat_rates.iter().map(|rate| rate.mean).collect();
    assert_eq!(by_seat, [0.5, 0.5, 0.0], "whoever sat there");
}

#[test]
fn wrong_number_of_entrants() {
    let entrants: [Entrant<_>; 1] = [random()];
    let error = run_match(&dice_game(), &entrants, &config(10)).unwrap_err();
    assert_eq!(
        error,
        RunError::SeatCount {
            expected: 2,
            got: 1
        }
    );
    assert!(run_match(&dice_game(), &[], &config(10)).is_err());
}
