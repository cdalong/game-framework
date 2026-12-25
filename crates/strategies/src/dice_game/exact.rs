//! Exact win rates between fixed policies, with no simulation and so no noise.

use std::sync::Arc;

use gf_games::dice_game::{DiceGameSettings, POINT_STEP, Then};
use rayon::prelude::*;

use super::groups::{Group, groups};
use super::{DiceGamePolicy, Optimal, Solution, stealing, steps};

/// How a policy's turn can end, from one pair of scores.
struct TurnEnds {
    /// The chance of banking each turn total, in steps of 50.
    banked: Vec<f64>,
    /// The chance of scoring nothing.
    nothing: f64,
}

/// How a policy's turns end from every pair of scores.
pub(super) struct Habits {
    target: usize,
    /// By own score, and then by the opponent's if the policy looks at it.
    ends: Vec<TurnEnds>,
    watches_opponent: bool,
}

impl Habits {
    pub(super) fn of(settings: &DiceGameSettings, policy: &dyn DiceGamePolicy) -> Self {
        let target = steps(settings.target);
        let groups = groups(settings);
        let watches_opponent = policy.watches_opponent();
        let opponents = if watches_opponent { target } else { 1 };
        let ends = (0..target * opponents)
            .into_par_iter()
            .map(|index| {
                let (me, opponent) = (index / opponents, index % opponents);
                turn_ends(settings, &groups, policy, me, opponent)
            })
            .collect();
        Self {
            target,
            ends,
            watches_opponent,
        }
    }

    fn at(&self, me: usize, opponent: usize) -> &TurnEnds {
        if self.watches_opponent {
            &self.ends[me * self.target + opponent]
        } else {
            &self.ends[me]
        }
    }
}

/// Follows one turn forwards, tracking the chance of reaching each turn total and dice.
fn turn_ends(
    settings: &DiceGameSettings,
    groups: &[Vec<Group>],
    policy: &dyn DiceGamePolicy,
    me: usize,
    opponent: usize,
) -> TurnEnds {
    let points = |steps: usize| steps as u32 * POINT_STEP;
    let most = steps(settings.target) - me;
    let mut reached = vec![[0.0; 6]; most + 1];
    reached[0][usize::from(settings.dice) - 1] = 1.0;
    let mut ends = TurnEnds {
        banked: vec![0.0; most + 1],
        nothing: 0.0,
    };
    // Every keep adds points, so by the time a turn total comes up it is complete.
    for turn in 0..=most {
        for (dice, groups) in groups.iter().enumerate() {
            let here = reached[turn][dice];
            if here == 0.0 {
                continue;
            }
            for group in groups {
                let chance = here * group.probability;
                if group.keeps.is_empty() {
                    ends.nothing += chance;
                    continue;
                }
                let (index, then) = policy.decide(
                    settings,
                    points(me),
                    points(opponent),
                    points(turn),
                    &group.keeps,
                );
                let keep = &group.keeps[index];
                let total = turn + steps(keep.points);
                match then {
                    _ if total > most => ends.nothing += chance,
                    Then::Roll => reached[total][usize::from(keep.next_dice) - 1] += chance,
                    Then::Bank => {
                        let allowed = me > 0 || points(total) >= settings.entry;
                        assert!(
                            allowed,
                            "banked {} before getting on the board",
                            points(total)
                        );
                        ends.banked[total] += chance;
                    }
                }
            }
        }
    }
    ends
}

/// The chance that `a` beats `b`, averaged over who goes first.
/// If neither can ever finish a game, each gets half.
pub fn exact_win_rate(s: &DiceGameSettings, a: &dyn DiceGamePolicy, b: &dyn DiceGamePolicy) -> f64 {
    if s.stealing {
        return stealing::win_rate(s, a, b);
    }
    win_rate(&Habits::of(s, a), &Habits::of(s, b))
}

/// How far a policy falls short of an even match against perfect play.
pub fn cost(solution: &Arc<Solution>, policy: &dyn DiceGamePolicy) -> f64 {
    let settings = solution.settings();
    if settings.stealing {
        return 0.5 - stealing::win_rate(settings, policy, &Optimal(Arc::clone(solution)));
    }
    0.5 - win_rate(&Habits::of(settings, policy), prepare(solution))
}

/// Works out how perfect play's turns end, unless that is already done. Call it before taking
/// costs in parallel: work that waits here while using up the threads it needs would never end.
pub(super) fn prepare(solution: &Arc<Solution>) -> &Habits {
    solution
        .habits
        .get_or_init(|| Habits::of(solution.settings(), &Optimal(Arc::clone(solution))))
}

fn win_rate(a: &Habits, b: &Habits) -> f64 {
    let target = a.target;
    // Each player's chance of winning when starting a turn, by own score and then opponent's.
    let mut a_starts = vec![0.0; target * target];
    let mut b_starts = vec![0.0; target * target];
    // Banking raises the total, so every pair needs only itself and pairs already done.
    for total in (0..=2 * (target - 1)).rev() {
        for a_score in total.saturating_sub(target - 1)..=total.min(target - 1) {
            let b_score = total - a_score;
            let a_ends = a.at(a_score, b_score);
            let b_ends = b.at(b_score, a_score);
            let a_banks = after_banking(a_ends, a_score, &b_starts[b_score * target..][..target]);
            let b_banks = after_banking(b_ends, b_score, &a_starts[a_score * target..][..target]);

            // Scoring nothing passes the turn at the same scores, so the two chances depend on
            // each other: a = a_banks + a_nothing * (1 - b), and the same with the names swapped.
            let repeat = a_ends.nothing * b_ends.nothing;
            let (a_wins, b_wins) = if 1.0 - repeat < 1e-12 {
                (0.5, 0.5)
            } else {
                let a_wins = a_banks + a_ends.nothing * (1.0 - b_banks - b_ends.nothing);
                let a_wins = a_wins / (1.0 - repeat);
                (a_wins, b_banks + b_ends.nothing * (1.0 - a_wins))
            };
            a_starts[a_score * target + b_score] = a_wins;
            b_starts[b_score * target + a_score] = b_wins;
        }
    }
    (a_starts[0] + 1.0 - b_starts[0]) / 2.0
}

/// The chance of banking and going on to win. `replies` is the opponent's chance of winning from
/// each score this player might reach.
fn after_banking(ends: &TurnEnds, score: usize, replies: &[f64]) -> f64 {
    let (win, others) = ends.banked.split_last().expect("at least one total");
    let others = others.iter().zip(&replies[score..]);
    win + others
        .map(|(chance, reply)| chance * (1.0 - reply))
        .sum::<f64>()
}
