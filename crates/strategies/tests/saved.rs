use gf_components::dice::all_rolls;
use gf_games::dice_game::{DiceGameSettings, Then, keeps};
use gf_strategies::dice_game::{Saved, SavedError, Solution, solve};

/// A short game, which solves quickly.
fn settings(stealing: bool, strict_finish: bool) -> DiceGameSettings {
    DiceGameSettings {
        target: 3_000,
        stealing,
        strict_finish,
        ..DiceGameSettings::default()
    }
}

fn save(solution: &Solution) -> Saved {
    let settings = *solution.settings();
    let mut saved = Saved::new(settings, solution.starts()).unwrap();
    if settings.stealing {
        for score in (50..settings.target).step_by(50) {
            saved.add_steals(score, solution.steals(score)).unwrap();
        }
    }
    saved
}

#[test]
fn rebuilt_turns_match_the_solution() {
    for (stealing, strict_finish) in [(false, false), (false, true), (true, false), (true, true)] {
        let settings = settings(stealing, strict_finish);
        let solution = solve(&settings).unwrap();
        let saved = save(&solution);
        for me in [0, 1_000, 1_450, 2_200, 2_950] {
            for opponent in [0, 1_000, 1_900, 2_950] {
                let exact = solution.turn(me, opponent);
                let rebuilt = saved.turn(me, opponent).unwrap();
                let close = |a: f64, b: f64| assert!((a - b).abs() < 2e-5, "{a} vs {b}");
                close(
                    saved.start_value(me, opponent),
                    solution.start_value(me, opponent),
                );
                for turn in (0..settings.target - me).step_by(50) {
                    for dice in 1..=6 {
                        close(
                            rebuilt.before_roll(turn, dice),
                            exact.before_roll(turn, dice),
                        );
                        for (roll, _) in all_rolls(dice) {
                            for keep in keeps(&settings, &roll) {
                                for then in [Then::Bank, Then::Roll] {
                                    let value = rebuilt.value(turn, &keep, then);
                                    close(value, exact.value(turn, &keep, then));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_turn_needs_the_steals_for_the_opponents_score() {
    let settings = settings(true, true);
    let solution = solve(&settings).unwrap();
    let mut saved = Saved::new(settings, solution.starts()).unwrap();
    assert!(saved.turn(1_000, 0).is_some(), "nobody on 0 can steal");
    assert!(saved.turn(1_000, 1_200).is_none());
    saved.add_steals(1_200, solution.steals(1_200)).unwrap();
    assert!(saved.turn(1_000, 1_200).is_some());
}

#[test]
fn tables_of_the_wrong_size_are_refused() {
    let settings = settings(true, true);
    let solution = solve(&settings).unwrap();
    let mut starts = solution.starts();
    let mut saved = Saved::new(settings, starts.clone()).unwrap();
    starts.pop();
    assert_eq!(
        Saved::new(settings, starts).err(),
        Some(SavedError::WrongSize)
    );
    let steals = solution.steals(1_200);
    assert_eq!(saved.add_steals(1_250, steals), Err(SavedError::WrongSize));
    assert_eq!(saved.add_steals(0, vec![]), Err(SavedError::NoSuchScore));
    assert_eq!(
        saved.add_steals(3_000, vec![]),
        Err(SavedError::NoSuchScore)
    );
}

#[test]
fn the_ways_a_turn_can_end_add_up_to_its_value() {
    let settings = settings(true, true);
    let solution = solve(&settings).unwrap();
    let saved = save(&solution);
    for (me, opponent) in [(0, 0), (0, 1_900), (1_450, 1_000), (2_800, 2_200)] {
        let turn = saved.turn(me, opponent).unwrap();
        for points in (0..settings.target - me).step_by(150) {
            for dice in 1..=6 {
                let ends = saved.ends(&turn, points, dice);
                let banked: f64 = ends.banks.iter().map(|b| b.chance).sum();
                assert!((ends.lost + banked - 1.0).abs() < 1e-9);
                assert!(ends.lost >= ends.lost_now);
                let value: f64 = ends.banks.iter().map(|b| b.chance * b.win).sum();
                let value = value + ends.lost * (1.0 - saved.start_value(opponent, me));
                assert!((value - turn.before_roll(points, dice)).abs() < 1e-9);
                assert!(ends.banks.is_sorted_by(|a, b| a.points < b.points));
            }
        }
    }
}

#[test]
fn the_chance_of_a_roll_with_nothing_in_it() {
    let settings = settings(true, true);
    let solution = solve(&settings).unwrap();
    let saved = save(&solution);
    let turn = saved.turn(1_000, 1_000).unwrap();
    // With one or two dice only 1s and 5s score, and with three a triple does too.
    for (dice, expected) in [(1, 4.0 / 6.0), (2, 16.0 / 36.0), (3, 60.0 / 216.0)] {
        assert!((saved.ends(&turn, 100, dice).lost_now - expected).abs() < 1e-12);
    }
    // At 2,950 only a single 5 fits, so any other scoring die loses the turn too.
    let turn = saved.turn(2_950, 1_000).unwrap();
    assert!((saved.ends(&turn, 0, 1).lost_now - 5.0 / 6.0).abs() < 1e-12);
}

#[test]
fn what_the_next_player_can_do_with_a_bank() {
    let settings = settings(true, true);
    let solution = solve(&settings).unwrap();
    let saved = save(&solution);
    // Someone on 1,900 is offered 600 points and 2 dice by a player who now has 1,600.
    let (steal, fresh) = saved.offer(1_600, 1_900, 600, 2).unwrap();
    assert!((steal - solution.turn(1_900, 1_600).before_roll(600, 2)).abs() < 2e-5);
    assert!((fresh - solution.start_value(1_900, 1_600)).abs() < 2e-5);
    assert!(saved.offer(1_600, 0, 600, 2).is_none(), "not on the board");
    assert!(saved.offer(1_600, 2_500, 600, 2).is_none(), "no room");
}
