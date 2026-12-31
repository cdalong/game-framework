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
