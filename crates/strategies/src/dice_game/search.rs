use std::sync::Arc;

use rayon::prelude::*;

use super::exact::prepare;
use super::{KeepRule, Solution, Threshold, cost};

/// How far from its current value to look for a better score.
const REACH: u32 = 300;
const REACH_WITH_STEALING: u32 = 100;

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

/// Changes one score at a time for as long as that lowers the cost. Costs are exact, so even the
/// smallest gain is real. A different start can lead to a different result.
///
/// With stealing on this also adjusts the scores to steal at. Each cost is then far slower to
/// work out, so it looks less far, and carries on in larger steps when that pays off.
pub fn improve_rule(solution: &Arc<Solution>, start: &Threshold) -> (Threshold, f64) {
    let stealing = solution.settings().stealing;
    if !stealing {
        prepare(solution);
    }
    let (reach, scores) = if stealing {
        (REACH_WITH_STEALING, 12)
    } else {
        (REACH, 6)
    };
    let price = |rule: Threshold| (rule, cost(solution, &rule));
    let mut best = price(*start);
    loop {
        let before = best.1;
        for index in 0..scores {
            let current = *score(&mut best.0, index);
            let nearby: Vec<Threshold> = (current.saturating_sub(reach)..=current + reach)
                .step_by(50)
                .filter(|new| *new != current)
                .map(|new| {
                    let mut rule = best.0;
                    *score(&mut rule, index) = new;
                    rule
                })
                .collect();
            // With stealing, each cost keeps every core busy by itself and needs a lot of memory.
            let tried: Vec<_> = if stealing {
                nearby.into_iter().map(price).collect()
            } else {
                nearby.into_par_iter().map(price).collect()
            };
            for candidate in tried {
                if candidate.1 < best.1 {
                    best = candidate;
                }
            }
            let mut change = i64::from(*score(&mut best.0, index)) - i64::from(current);
            while stealing && change != 0 {
                change *= 2;
                let mut further = best.0;
                let new = i64::from(*score(&mut further, index)) + change;
                *score(&mut further, index) = new.max(0) as u32;
                let further = price(further);
                if further.1 >= best.1 {
                    break;
                }
                best = further;
            }
        }
        if best.1 >= before {
            return best;
        }
    }
}

/// The six stopping scores, and then the six to steal at.
fn score(rule: &mut Threshold, index: usize) -> &mut u32 {
    match index {
        0..6 => &mut rule.stop_at[index],
        _ => &mut rule.steal_at[index - 6],
    }
}
