use std::collections::HashMap;
use std::sync::OnceLock;

use gf_components::dice::all_rolls;
use gf_core::{Game, GameSeed, Turn};
use gf_games::dice_game::{DiceGame, DiceGameSettings, DiceGameState, SettingsError, keeps};
use gf_strategies::dice_game::{Solution, solve};
use rand::RngExt;

/// Solved once and shared, because it takes a while.
fn default_solution() -> &'static Solution {
    static SOLUTION: OnceLock<Solution> = OnceLock::new();
    SOLUTION.get_or_init(|| solve(&DiceGameSettings::default()).unwrap())
}

#[test]
fn one_five_needed() {
    // At 9,950 each only a single 5 wins, and any roll with a 5 in it offers one.
    let p = 31_031.0 / 46_656.0;
    let value = default_solution().start_value(9_950, 9_950);
    assert!((value - 1.0 / (2.0 - p)).abs() < 1e-9, "{value}");
}

/// A position between rolls: scores, whose turn, turn points and dice.
type Position = ([u32; 2], usize, u32, u8);

fn position(s: &DiceGameState) -> Position {
    (s.scores, s.current, s.turn_points, s.dice)
}

/// Where a chance event leads: its probability, and the positions the player can choose between.
/// `Err` is a finished game with the first player's result.
type Branch = (f64, Vec<Result<Position, f64>>);

/// Finds the first player's chance of winning from every position, by listing them all through
/// the `Game` trait and updating each in turn until nothing changes.
fn solve_simply(game: &DiceGame) -> HashMap<Position, f64> {
    let mut branches: HashMap<Position, Vec<Branch>> = HashMap::new();
    let mut waiting = vec![game.start()];
    while let Some(state) = waiting.pop() {
        if branches.contains_key(&position(&state)) {
            continue;
        }
        let mut found = Vec::new();
        for (outcome, p) in game.outcomes(&state).unwrap() {
            let mut rolled = state.clone();
            game.resolve(&mut rolled, &outcome);
            let mut nexts = Vec::new();
            if game.turn(&rolled) == Turn::Chance {
                nexts.push(rolled);
            } else {
                for action in game.actions(&rolled) {
                    let mut next = rolled.clone();
                    game.apply(&mut next, &action);
                    nexts.push(next);
                }
            }
            let ends = nexts.iter().map(|next| match game.result(next) {
                Some(result) => Err(result[0]),
                None => Ok(position(next)),
            });
            found.push((p, ends.collect()));
            waiting.extend(nexts.into_iter().filter(|n| game.result(n).is_none()));
        }
        branches.insert(position(&state), found);
    }

    let mut values: HashMap<Position, f64> = branches.keys().map(|p| (*p, 0.5)).collect();
    loop {
        let mut change = 0f64;
        for (position, branches) in &branches {
            let value = branches
                .iter()
                .map(|(p, nexts)| {
                    let nexts = nexts.iter().map(|next| match next {
                        Ok(position) => values[position],
                        Err(result) => *result,
                    });
                    // The second player picks what is worst for the first.
                    p * if position.1 == 0 {
                        nexts.fold(0.0, f64::max)
                    } else {
                        nexts.fold(1.0, f64::min)
                    }
                })
                .sum();
            let old = values.insert(*position, value).unwrap();
            change = change.max((value - old).abs());
        }
        if change < 1e-13 {
            return values;
        }
    }
}

fn agrees_with_simple_solver(dice: u8, entry: u32, target: u32) {
    let settings = DiceGameSettings {
        dice,
        entry,
        target,
        ..DiceGameSettings::default()
    };
    let solution = solve(&settings).unwrap();
    let simple = solve_simply(&DiceGame::new(settings).unwrap());
    let mut compared = 0;
    for ((scores, current, turn_points, dice_left), first_wins) in simple {
        if turn_points > 0 || dice_left != dice {
            continue;
        }
        let expected = if current == 0 {
            first_wins
        } else {
            1.0 - first_wins
        };
        let value = solution.start_value(scores[current], scores[1 - current]);
        assert!(
            (value - expected).abs() < 1e-9,
            "{scores:?}, seat {current}: {value} but expected {expected}"
        );
        compared += 1;
    }
    assert!(compared > 50, "only {compared} positions");
}

#[test]
fn matches_simple_solver_with_two_dice() {
    agrees_with_simple_solver(2, 100, 500);
}

#[test]
fn matches_simple_solver_with_three_dice() {
    agrees_with_simple_solver(3, 200, 600);
}

/// What a position is worth to the player in seat 0, reading the solution's own tables.
fn worth(solution: &Solution, game: &DiceGame, state: &DiceGameState) -> f64 {
    let [me, opponent] = state.scores;
    if let Some(result) = game.result(state) {
        result[0]
    } else if state.current == 1 {
        1.0 - solution.start_value(opponent, me)
    } else {
        solution
            .turn(me, opponent)
            .before_roll(state.turn_points, state.dice)
    }
}

#[test]
fn no_better_choice() {
    let solution = default_solution();
    let game = DiceGame::new(DiceGameSettings::default()).unwrap();
    let mut rng = GameSeed { run: 8, game: 0 }.chance_rng();
    let score = |rng: &mut _| match RngExt::random_range(rng, 0..=180u32) {
        0 => 0,
        steps => 950 + steps * 50,
    };
    for _ in 0..2_000 {
        let me = score(&mut rng);
        let state = DiceGameState {
            scores: [me, score(&mut rng)],
            current: 0,
            turn_points: rng.random_range(0..(10_000 - me) / 50) * 50,
            dice: rng.random_range(1..=6),
            roll: None,
        };
        // Play out every roll, checking the choice made, and that the choices add up to the value.
        let table = solution.turn(state.scores[0], state.scores[1]);
        let mut total = 0.0;
        for (roll, p) in all_rolls(state.dice) {
            let mut rolled = state.clone();
            game.resolve(&mut rolled, &roll);
            if rolled.current == 1 {
                total += p * worth(solution, &game, &rolled);
                continue;
            }
            let options = keeps(game.settings(), &roll);
            let (index, then) = table.best(state.turn_points, &options);
            let mut chosen = None;
            let mut best = 0f64;
            for action in game.actions(&rolled) {
                let mut next = rolled.clone();
                game.apply(&mut next, &action);
                let value = worth(solution, &game, &next);
                best = best.max(value);
                if action.keep == options[index] && action.then == then {
                    chosen = Some(value);
                }
            }
            let chosen = chosen.expect("a legal choice");
            assert!(
                best - chosen < 1e-9,
                "{rolled:?}: {chosen} but could have {best}"
            );
            total += p * chosen;
        }
        let value = table.before_roll(state.turn_points, state.dice);
        assert!(
            (total - value).abs() < 1e-9,
            "{state:?}: {value} vs {total}"
        );
    }
}

#[test]
fn a_new_game_starts_level_and_favours_the_first_player() {
    let solution = default_solution();
    let first = solution.first_player_win();
    assert_eq!(first, solution.start_value(0, 0));
    assert!(first > 0.5 && first < 0.6, "{first}");
}

#[test]
fn bad_settings_rejected() {
    let settings = DiceGameSettings {
        target: 10_025,
        ..DiceGameSettings::default()
    };
    let error = solve(&settings).err().unwrap();
    assert!(matches!(
        error,
        SettingsError::NotAMultiple { value: 10_025, .. }
    ));
}
