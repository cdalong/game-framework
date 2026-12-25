use std::sync::Arc;

use rayon::prelude::*;

use super::exact::prepare;
use super::{KeepRule, Solution, Threshold, cost};

/// How far from its current value to look for a better stopping score.
const REACH: u32 = 300;

/// The cheapest rule found from any of `starts` with either way of keeping dice, and its cost.
pub fn best_rule(solution: &Arc<Solution>, starts: &[Threshold]) -> (Threshold, f64) {
    starts
        .iter()
        .flat_map(|start| {
            [KeepRule::All, KeepRule::Fewest].map(|keep| Threshold { keep, ..*start })
        })
        .map(|start| improve_rule(solution, &start))
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .expect("at least one start")
}

/// Changes one stopping score at a time for as long as that lowers the cost. Costs are exact, so
/// even the smallest gain is real. A different start can lead to a different result.
pub fn improve_rule(solution: &Arc<Solution>, start: &Threshold) -> (Threshold, f64) {
    prepare(solution);
    let mut best = (*start, cost(solution, start));
    loop {
        let before = best.1;
        for index in 0..best.0.stop_at.len() {
            let current = best.0.stop_at[index];
            let nearby: Vec<u32> = (current.saturating_sub(REACH)..=current + REACH)
                .step_by(50)
                .filter(|score| *score != current)
                .collect();
            let tried: Vec<_> = nearby
                .into_par_iter()
                .map(|score| {
                    let mut rule = best.0;
                    rule.stop_at[index] = score;
                    (rule, cost(solution, &rule))
                })
                .collect();
            for candidate in tried {
                if candidate.1 < best.1 {
                    best = candidate;
                }
            }
        }
        if best.1 >= before {
            return best;
        }
    }
}
