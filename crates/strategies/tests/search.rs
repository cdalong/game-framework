use std::sync::{Arc, OnceLock};

use gf_games::dice_game::DiceGameSettings;
use gf_strategies::dice_game::{
    KeepRule, Solution, Threshold, best_rule, cost, improve_rule, solve,
};

/// A game small enough to search quickly.
fn small_game() -> &'static Arc<Solution> {
    static SOLUTION: OnceLock<Arc<Solution>> = OnceLock::new();
    SOLUTION.get_or_init(|| {
        let settings = DiceGameSettings {
            dice: 3,
            entry: 200,
            target: 1_000,
            ..DiceGameSettings::default()
        };
        Arc::new(solve(&settings).unwrap())
    })
}

fn small_game_with_stealing() -> Arc<Solution> {
    let settings = DiceGameSettings {
        stealing: true,
        ..*small_game().settings()
    };
    Arc::new(solve(&settings).unwrap())
}

#[test]
fn steal_scores_are_improved_too() {
    let solution = small_game_with_stealing();
    let start = Threshold {
        steal_at: [0; 6],
        ..Threshold::default_rule()
    };
    let (rule, improved) = improve_rule(&solution, &start);
    assert!(improved < cost(&solution, &start));
    assert_ne!(rule.steal_at, start.steal_at);
    for index in 0..12 {
        for change in [-50, 50] {
            let mut other = rule;
            let score = match index {
                0..6 => &mut other.stop_at[index],
                _ => &mut other.steal_at[index - 6],
            };
            *score = score.saturating_add_signed(change);
            assert!(cost(&solution, &other) >= improved, "{other:?}");
        }
    }
    let (without, _) = improve_rule(small_game(), &start);
    assert_eq!(without.steal_at, start.steal_at, "they mean nothing here");
}

fn starts() -> [Threshold; 3] {
    [0.5, 1.0, 1.5].map(|a| Threshold::default_rule().with_aggression(a))
}

#[test]
fn never_worse_than_start() {
    let solution = small_game();
    let (rule, best) = best_rule(solution, &starts());
    assert_eq!(best, cost(solution, &rule));
    assert!(best >= -1e-9);
    for start in starts() {
        for keep in [KeepRule::All, KeepRule::Fewest] {
            assert!(best <= cost(solution, &Threshold { keep, ..start }));
        }
    }
    assert!(
        best < cost(solution, &Threshold::default_rule()),
        "nothing improved"
    );
}

#[test]
fn is_a_local_best() {
    let solution = small_game();
    let (rule, best) = best_rule(solution, &starts());
    for index in 0..6 {
        for change in [-50, 50] {
            let mut near = rule;
            near.stop_at[index] = near.stop_at[index].saturating_add_signed(change);
            let near = cost(solution, &near);
            assert!(
                near >= best,
                "score {index} by {change}: {near} beats {best}"
            );
        }
    }
}

#[test]
fn improving_a_rule_leaves_its_keep_rule_alone() {
    let solution = small_game();
    for keep in [KeepRule::All, KeepRule::Fewest] {
        let start = Threshold {
            keep,
            ..Threshold::default_rule()
        };
        let (rule, improved) = improve_rule(solution, &start);
        assert_eq!(rule.keep, keep);
        assert!(improved <= cost(solution, &start));
    }
}

#[test]
fn scores_that_never_matter_are_left_alone() {
    // With three dice, the scores for four or more dice left are never looked at.
    let start = Threshold::default_rule();
    let (rule, _) = improve_rule(small_game(), &start);
    assert_eq!(rule.stop_at[3..], start.stop_at[3..]);
}
