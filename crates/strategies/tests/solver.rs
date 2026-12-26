use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gf_components::dice::all_rolls;
use gf_core::{Game, GameSeed, Strategy, Turn, play};
use gf_games::dice_game::{
    DiceGame, DiceGameSettings, DiceGameState, Keep, Offer, SettingsError, Then, keeps,
};
use gf_strategies::dice_game::{
    DiceGamePolicy, KeepRule, Optimal, PolicyBot, Solution, Threshold, cost, exact_win_rate, solve,
};
use rand::RngExt;
use rayon::prelude::*;

/// Solved once and shared, because it takes a while.
fn default_solution() -> &'static Arc<Solution> {
    static SOLUTION: OnceLock<Arc<Solution>> = OnceLock::new();
    SOLUTION.get_or_init(|| Arc::new(solve(&DiceGameSettings::default()).unwrap()))
}

fn stealing_solution() -> &'static Arc<Solution> {
    static SOLUTION: OnceLock<Arc<Solution>> = OnceLock::new();
    SOLUTION.get_or_init(|| Arc::new(solve(&stealing()).unwrap()))
}

fn stealing() -> DiceGameSettings {
    DiceGameSettings {
        stealing: true,
        ..DiceGameSettings::default()
    }
}

#[test]
fn one_five_needed() {
    // At 9,950 each only a single 5 wins, and any roll with a 5 in it offers one.
    let p = 31_031.0 / 46_656.0;
    let value = default_solution().start_value(9_950, 9_950);
    assert!((value - 1.0 / (2.0 - p)).abs() < 1e-9, "{value}");
}

/// A position between rolls: scores, whose turn, turn points, dice and any offer to steal.
type Position = ([u32; 2], usize, u32, u8, Option<Offer>);

fn position(s: &DiceGameState) -> Position {
    (
        [s.scores[0], s.scores[1]],
        s.current,
        s.turn_points,
        s.dice,
        s.offer,
    )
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
        // An offer to steal is a choice with no roll before it.
        let rolls = if state.offer.is_some() {
            vec![(state.clone(), 1.0)]
        } else {
            let outcomes = game.outcomes(&state).unwrap().into_iter();
            let resolve = |(outcome, p)| {
                let mut rolled = state.clone();
                game.resolve(&mut rolled, &outcome);
                (rolled, p)
            };
            outcomes.map(resolve).collect()
        };
        for (rolled, p) in rolls {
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

fn agrees_with_simple_solver(dice: u8, entry: u32, target: u32, stealing: bool) {
    let settings = DiceGameSettings {
        dice,
        entry,
        target,
        stealing,
        ..DiceGameSettings::default()
    };
    for strict_finish in [false, true] {
        settings_agree_with_simple_solver(DiceGameSettings {
            strict_finish,
            ..settings
        });
    }
}

fn settings_agree_with_simple_solver(settings: DiceGameSettings) {
    let DiceGameSettings { dice, stealing, .. } = settings;
    let solution = solve(&settings).unwrap();
    let simple = solve_simply(&DiceGame::new(settings).unwrap());
    let mut compared = 0;
    let mut offers = 0;
    for ((scores, current, turn_points, dice_left, offer), first_wins) in simple {
        if turn_points > 0 || dice_left != dice {
            continue;
        }
        let expected = if current == 0 {
            first_wins
        } else {
            1.0 - first_wins
        };
        let (me, opponent) = (scores[current], scores[1 - current]);
        let mut value = solution.start_value(me, opponent);
        if let Some(offer) = offer {
            let table = solution.turn(me, opponent);
            value = value.max(table.before_roll(offer.points, offer.dice));
            offers += 1;
        }
        assert!(
            (value - expected).abs() < 1e-9,
            "{scores:?}, seat {current}: {value} but expected {expected}"
        );
        compared += 1;
    }
    assert!(compared > 50, "only {compared} positions");
    assert_eq!(offers > 50, stealing, "{offers} offers");
}

#[test]
fn matches_simple_solver_with_two_dice() {
    agrees_with_simple_solver(2, 100, 500, false);
}

#[test]
fn matches_simple_solver_with_three_dice() {
    agrees_with_simple_solver(3, 200, 600, false);
}

#[test]
fn matches_simple_solver_with_stealing() {
    agrees_with_simple_solver(2, 100, 500, true);
    agrees_with_simple_solver(3, 200, 600, true);
}

/// What a position is worth to the player in seat 0, reading the solution's own tables.
fn worth(solution: &Solution, game: &DiceGame, state: &DiceGameState) -> f64 {
    let (me, opponent) = (state.scores[0], state.scores[1]);
    if let Some(result) = game.result(state) {
        result[0]
    } else if state.current == 1 {
        let fresh = solution.start_value(opponent, me);
        let stolen = state.offer.map_or(0.0, |offer| {
            let table = solution.turn(opponent, me);
            table.before_roll(offer.points, offer.dice)
        });
        1.0 - fresh.max(stolen)
    } else {
        solution
            .turn(me, opponent)
            .before_roll(state.turn_points, state.dice)
    }
}

fn check_every_choice(solution: &Solution) {
    let game = DiceGame::new(*solution.settings()).unwrap();
    let mut rng = GameSeed { run: 8, game: 0 }.chance_rng();
    let score = |rng: &mut _| match RngExt::random_range(rng, 0..=180u32) {
        0 => 0,
        steps => 950 + steps * 50,
    };
    for _ in 0..2_000 {
        let me = score(&mut rng);
        let state = DiceGameState {
            scores: vec![me, score(&mut rng)],
            current: 0,
            turn_points: rng.random_range(0..(10_000 - me) / 50) * 50,
            dice: rng.random_range(1..=6),
            roll: None,
            offer: None,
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
                if action.score() == Some((&options[index], then)) {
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
fn no_better_choice() {
    check_every_choice(default_solution());
}

#[test]
fn no_better_choice_with_stealing() {
    check_every_choice(stealing_solution());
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

fn threshold(aggression: f64, keep: KeepRule) -> Threshold {
    Threshold {
        keep,
        ..Threshold::default_rule().with_aggression(aggression)
    }
}

/// Plays many games and returns the share won by `first`, who always goes first.
fn simulated_rate(
    settings: DiceGameSettings,
    games: u64,
    run: u64,
    first: impl DiceGamePolicy + Clone + Send + 'static,
    second: impl DiceGamePolicy + Clone + Send + 'static,
) -> f64 {
    let game = DiceGame::new(settings).unwrap();
    let won: f64 = (0..games)
        .into_par_iter()
        .map(|index| {
            let mut players: [Box<dyn Strategy<DiceGame>>; 2] = [
                Box::new(PolicyBot {
                    policy: first.clone(),
                    settings,
                }),
                Box::new(PolicyBot {
                    policy: second.clone(),
                    settings,
                }),
            ];
            let seed = GameSeed { run, game: index };
            let report = play(&game, &mut players, seed, 2_000, &mut ()).unwrap();
            report.result.expect("finished")[0]
        })
        .sum();
    won / games as f64
}

fn within_4_standard_errors(simulated: f64, exact: f64, games: u64) {
    let error = (exact * (1.0 - exact) / games as f64).sqrt();
    assert!(
        (simulated - exact).abs() < 4.0 * error,
        "simulated {simulated}, exact {exact}"
    );
}

#[test]
fn optimal_against_itself() {
    let optimal = Optimal(Arc::clone(default_solution()));
    let rate = exact_win_rate(&DiceGameSettings::default(), &optimal, &optimal);
    assert!((rate - 0.5).abs() < 1e-9, "{rate}");
}

#[test]
fn first_player_rate_matches_simulation() {
    let solution = default_solution();
    let optimal = Optimal(Arc::clone(solution));
    let simulated = simulated_rate(
        DiceGameSettings::default(),
        200_000,
        21,
        optimal.clone(),
        optimal,
    );
    within_4_standard_errors(simulated, solution.first_player_win(), 200_000);
}

#[test]
fn exact_matches_simulation() {
    let optimal = Optimal(Arc::clone(default_solution()));
    let rule = threshold(1.0, KeepRule::All);
    let exact = exact_win_rate(&DiceGameSettings::default(), &rule, &optimal);
    let going_first = simulated_rate(
        DiceGameSettings::default(),
        100_000,
        22,
        rule,
        optimal.clone(),
    );
    let going_second =
        1.0 - simulated_rate(DiceGameSettings::default(), 100_000, 23, optimal, rule);
    within_4_standard_errors((going_first + going_second) / 2.0, exact, 200_000);
}

#[test]
fn exact_rates_of_two_simple_rules_match_simulation() {
    let (bold, careful) = (
        threshold(1.5, KeepRule::Fewest),
        threshold(0.5, KeepRule::All),
    );
    let exact = exact_win_rate(&DiceGameSettings::default(), &bold, &careful);
    let going_first = simulated_rate(DiceGameSettings::default(), 100_000, 24, bold, careful);
    let going_second =
        1.0 - simulated_rate(DiceGameSettings::default(), 100_000, 25, careful, bold);
    within_4_standard_errors((going_first + going_second) / 2.0, exact, 200_000);
    let other_way = exact_win_rate(&DiceGameSettings::default(), &careful, &bold);
    assert!((exact + other_way - 1.0).abs() < 1e-9);
}

#[test]
fn nothing_beats_optimal() {
    let solution = default_solution();
    for keep in [KeepRule::All, KeepRule::Fewest] {
        for step in 0..=12 {
            let aggression = f64::from(step) * 0.25;
            let cost = cost(solution, &threshold(aggression, keep));
            assert!(
                (-1e-9..=0.5).contains(&cost),
                "{aggression} {keep:?}: {cost}"
            );
        }
    }
}

/// Never banks unless it must, so it can't finish a game.
struct NeverBanks;

impl DiceGamePolicy for NeverBanks {
    fn decide(
        &self,
        s: &DiceGameSettings,
        me: u32,
        _: u32,
        turn_points: u32,
        keeps: &[Keep],
    ) -> (usize, Then) {
        let safe = |k: &Keep| me + turn_points + k.points <= s.target;
        match keeps.iter().position(safe) {
            Some(index) => (index, Then::Roll),
            None => (0, Then::Bank),
        }
    }
}

#[test]
fn a_game_that_cannot_end_is_shared() {
    let settings = DiceGameSettings::default();
    assert_eq!(exact_win_rate(&settings, &NeverBanks, &NeverBanks), 0.5);
    let losing = exact_win_rate(&settings, &NeverBanks, &threshold(1.0, KeepRule::All));
    assert!(losing.abs() < 1e-9, "{losing}");
}

/// The default rule, but it stops at anything once the opponent is one good turn from winning.
struct Nervous;

impl DiceGamePolicy for Nervous {
    fn decide(
        &self,
        s: &DiceGameSettings,
        me: u32,
        opponent: u32,
        turn_points: u32,
        keeps: &[Keep],
    ) -> (usize, Then) {
        let aggression = if opponent >= 9_000 { 0.0 } else { 1.0 };
        threshold(aggression, KeepRule::All).decide(s, me, opponent, turn_points, keeps)
    }
}

#[test]
fn a_policy_may_react_to_the_opponents_score() {
    let settings = DiceGameSettings::default();
    let steady = threshold(1.0, KeepRule::All);
    let rate = exact_win_rate(&settings, &Nervous, &steady);
    assert!(
        (rate - 0.5).abs() > 1e-4,
        "the reaction made no difference: {rate}"
    );
}

/// A shorter game with stealing. Exact rates for the full one take many seconds each.
fn short_game() -> DiceGameSettings {
    DiceGameSettings {
        target: 4_000,
        ..stealing()
    }
}

fn short_solution() -> Arc<Solution> {
    static SOLUTION: OnceLock<Arc<Solution>> = OnceLock::new();
    let solution = SOLUTION.get_or_init(|| Arc::new(solve(&short_game()).unwrap()));
    Arc::clone(solution)
}

#[test]
fn stealing_solution_matches_simulation() {
    let solution = short_solution();
    let optimal = Optimal(Arc::clone(&solution));
    let simulated = simulated_rate(short_game(), 200_000, 26, optimal.clone(), optimal.clone());
    within_4_standard_errors(simulated, solution.first_player_win(), 200_000);
    let rate = exact_win_rate(&short_game(), &optimal, &optimal);
    assert!((rate - 0.5).abs() < 1e-9, "{rate}");
}

#[test]
fn exact_rates_with_stealing_match_simulation() {
    let optimal = Optimal(short_solution());
    let rule = threshold(1.0, KeepRule::All);
    let never = Threshold {
        steal_at: [u32::MAX; 6],
        ..rule
    };
    let mut rates = Vec::new();
    for (run, rule) in [(27, rule), (29, never)] {
        let exact = exact_win_rate(&short_game(), &rule, &optimal);
        let going_first = simulated_rate(short_game(), 100_000, run, rule, optimal.clone());
        let going_second =
            1.0 - simulated_rate(short_game(), 100_000, run + 1, optimal.clone(), rule);
        within_4_standard_errors((going_first + going_second) / 2.0, exact, 200_000);
        assert!((0.5 - cost(&short_solution(), &rule) - exact).abs() < 1e-9);
        rates.push(exact);
    }
    assert!(rates[0] > rates[1], "stealing should pay: {rates:?}");
}

/// A shorter game where a roll that scores too much near the target loses the turn.
fn short_strict_game(stealing: bool) -> DiceGameSettings {
    DiceGameSettings {
        target: 2_000,
        strict_finish: true,
        stealing,
        ..DiceGameSettings::default()
    }
}

#[test]
fn exact_rates_with_a_strict_finish_match_simulation() {
    for (run, stealing) in [(31, false), (33, true)] {
        let settings = short_strict_game(stealing);
        let solution = Arc::new(solve(&settings).unwrap());
        let optimal = Optimal(Arc::clone(&solution));
        let rule = threshold(1.0, KeepRule::All);
        let exact = 0.5 - cost(&solution, &rule);
        let going_first = simulated_rate(settings, 100_000, run, rule, optimal.clone());
        let going_second = 1.0 - simulated_rate(settings, 100_000, run + 1, optimal.clone(), rule);
        within_4_standard_errors((going_first + going_second) / 2.0, exact, 200_000);
        let even = exact_win_rate(&settings, &optimal, &optimal);
        assert!((even - 0.5).abs() < 1e-9, "{even}");
    }
}

#[test]
fn default_game_with_a_strict_finish() {
    // At 9,950 each, winning takes one 5 among six dice, and the other five from 2, 3, 4 and 6 with no three alike.
    let p = 6.0 * 600.0 / 46_656.0;
    let solution = solve(&DiceGameSettings {
        strict_finish: true,
        ..DiceGameSettings::default()
    });
    let solution = solution.unwrap();
    let value = solution.start_value(9_950, 9_950);
    assert!((value - 1.0 / (2.0 - p)).abs() < 1e-9, "{value}");
    check_every_choice(&solution);
}

#[test]
fn an_offer_nobody_takes_changes_nothing() {
    let never = Threshold {
        steal_at: [u32::MAX; 6],
        ..threshold(1.0, KeepRule::All)
    };
    let bold = Threshold {
        stop_at: never.stop_at.map(|score| score * 2),
        ..never
    };
    let with = exact_win_rate(&stealing(), &never, &bold);
    let without = exact_win_rate(&DiceGameSettings::default(), &never, &bold);
    assert!((with - without).abs() < 1e-9, "{with} vs {without}");
}

#[test]
fn the_default_rule_steals_when_perfect_play_would() {
    let optimal = Optimal(Arc::clone(stealing_solution()));
    let rule = Threshold::default_rule();
    // With one die left the right score to steal at varies too much to pin down.
    for dice in 2..=6 {
        for points in (50..=2_000).step_by(50) {
            let offer = Offer { points, dice };
            let steals =
                |policy: &dyn DiceGamePolicy| policy.steals(&stealing(), 3_000, 3_000, offer);
            assert_eq!(steals(&rule), steals(&optimal), "{offer:?}");
        }
    }
}

#[test]
fn a_threshold_rule_steals_by_points_and_dice() {
    let rule = Threshold {
        steal_at: [1_300, 700, 450, 300, 150, 0],
        ..Threshold::default_rule()
    };
    let steals = |points, dice| rule.steals(&stealing(), 2_000, 2_000, Offer { points, dice });
    assert!(steals(700, 2) && steals(1_300, 1) && steals(50, 6));
    assert!(!steals(650, 2) && !steals(1_250, 1));
}
