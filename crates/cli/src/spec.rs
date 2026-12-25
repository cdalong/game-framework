//! Reads the strategies and settings typed on the command line.

use std::str::FromStr;

use gf_strategies::dice_game::{KeepRule, Threshold};
use thiserror::Error;

/// A strategy named on the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategySpec {
    Random,
    Threshold(Threshold),
    Optimal,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error(
    "{text:?} is not a strategy. Valid forms:
  random
  threshold:<aggression>          a number, 0 or above; 1.0 is the default rule
  threshold:<aggression>:fewest   the same, keeping as few dice as possible
  rule:<six comma-separated scores>:<all|fewest>
                                  scores to stop at with 1 to 6 dice left
  optimal                         perfect play"
)]
pub struct SpecError {
    text: String,
}

pub fn parse_strategy(text: &str) -> Result<StrategySpec, SpecError> {
    parse(text).ok_or_else(|| SpecError { text: text.into() })
}

fn parse(text: &str) -> Option<StrategySpec> {
    let parts: Vec<&str> = text.split(':').collect();
    match parts[..] {
        ["random"] => Some(StrategySpec::Random),
        ["optimal"] => Some(StrategySpec::Optimal),
        ["threshold", aggression] => threshold(aggression, KeepRule::All),
        ["threshold", aggression, "fewest"] => threshold(aggression, KeepRule::Fewest),
        ["rule", scores, "all"] => rule(scores, KeepRule::All),
        ["rule", scores, "fewest"] => rule(scores, KeepRule::Fewest),
        _ => None,
    }
}

fn threshold(aggression: &str, keep: KeepRule) -> Option<StrategySpec> {
    let aggression: f64 = aggression.parse().ok()?;
    if !aggression.is_finite() || aggression < 0.0 {
        return None;
    }
    let rule = Threshold {
        keep,
        ..Threshold::default_rule()
    };
    Some(StrategySpec::Threshold(rule.with_aggression(aggression)))
}

fn rule(scores: &str, keep: KeepRule) -> Option<StrategySpec> {
    let scores: Option<Vec<u32>> = scores.split(',').map(|s| s.parse().ok()).collect();
    Some(StrategySpec::Threshold(Threshold {
        stop_at: scores?.try_into().ok()?,
        keep,
    }))
}

/// The name that `parse_strategy` reads back as this rule.
pub fn rule_name(rule: &Threshold) -> String {
    let scores = rule.stop_at.map(|score| score.to_string()).join(",");
    let keep = match rule.keep {
        KeepRule::All => "all",
        KeepRule::Fewest => "fewest",
    };
    format!("rule:{scores}:{keep}")
}

/// Splits a comma-separated list of strategies. A rule has commas of its own, so a piece that
/// starts with a digit belongs to the strategy before it.
pub fn split_players(list: &str) -> Vec<String> {
    let mut players: Vec<String> = Vec::new();
    for piece in list.split(',') {
        match players.last_mut() {
            Some(last) if piece.starts_with(|c: char| c.is_ascii_digit()) => {
                last.push(',');
                last.push_str(piece);
            }
            _ => players.push(piece.trim().into()),
        }
    }
    players
}

/// Evenly spaced settings, typed as `from:to:step`. Both ends are included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    from: f64,
    step: f64,
    count: u32,
}

/// Stops a mistyped step from starting a sweep that would never end.
const MAX_GRID: f64 = 1_000.0;

impl FromStr for Grid {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        parse_grid(text).ok_or_else(|| {
            format!("expected from:to:step, from 0 upwards and with at most {MAX_GRID} settings")
        })
    }
}

fn parse_grid(text: &str) -> Option<Grid> {
    let numbers: Option<Vec<f64>> = text.split(':').map(|n| n.parse().ok()).collect();
    let [from, to, step] = numbers?.try_into().ok()?;
    // The small addition stops rounding from losing the last setting.
    let count = ((to - from) / step + 1e-9).floor() + 1.0;
    let valid = from >= 0.0 && to >= from && step > 0.0 && (1.0..=MAX_GRID).contains(&count);
    valid.then_some(Grid {
        from,
        step,
        count: count as u32,
    })
}

impl Grid {
    pub fn values(&self) -> Vec<f64> {
        let value = |index| self.from + f64::from(index) * self.step;
        // Rounding turns 0.30000000000000004 back into 0.3.
        let clean = |value: f64| (value * 1e9).round() / 1e9;
        (0..self.count).map(value).map(clean).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_forms() {
        let default = Threshold::default_rule();
        let fewest = Threshold {
            keep: KeepRule::Fewest,
            ..default
        };
        for (text, expected) in [
            ("random", StrategySpec::Random),
            ("optimal", StrategySpec::Optimal),
            ("threshold:1", StrategySpec::Threshold(default)),
            ("threshold:1.0:fewest", StrategySpec::Threshold(fewest)),
            (
                "rule:300,250,400,1000,2000,10000:fewest",
                StrategySpec::Threshold(fewest),
            ),
        ] {
            assert_eq!(parse_strategy(text), Ok(expected), "{text}");
        }
    }

    #[test]
    fn rule_names_read_back_as_the_same_rule() {
        for keep in [KeepRule::All, KeepRule::Fewest] {
            let rule = Threshold {
                keep,
                ..Threshold::default_rule()
            };
            let name = rule_name(&rule);
            assert_eq!(
                parse_strategy(&name),
                Ok(StrategySpec::Threshold(rule)),
                "{name}"
            );
        }
    }

    #[test]
    fn invalid_forms() {
        for text in [
            "",
            "Random",
            "random:1",
            "threshold",
            "threshold:",
            "threshold:inf",
            "threshold:1.0:most",
            "rule:1,2,3,4,5:all",
            "rule:1,2,3,4,5,6,7:all",
            "rule:1,2,3,4,5,-6:all",
            "rule:1,2,3,4,5,6",
        ] {
            assert!(parse_strategy(text).is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn rules_stay_whole_when_split() {
        assert_eq!(
            split_players("random,rule:1,2,3,4,5,6:all,threshold:1.0"),
            ["random", "rule:1,2,3,4,5,6:all", "threshold:1.0"]
        );
    }
}
