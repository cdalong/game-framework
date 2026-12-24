//! Turns the strategy names typed on the command line into bots.

use gf_core::Strategy;
use gf_games::dice_game::{DiceGame, DiceGameSettings};
use gf_strategies::RandomBot;
use gf_strategies::dice_game::{KeepRule, PolicyBot, Threshold};
use thiserror::Error;

/// A strategy named on the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrategySpec {
    Random,
    Threshold(Threshold),
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error(
    "{text:?} is not a strategy. Valid forms:
  random
  threshold:<aggression>          a number, 0 or above; 1.0 is the default rule
  threshold:<aggression>:fewest   the same, keeping as few dice as possible
  rule:<six comma-separated scores>:<all|fewest>
                                  scores to stop at with 1 to 6 dice left"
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

impl StrategySpec {
    pub fn build(&self, settings: &DiceGameSettings) -> Box<dyn Strategy<DiceGame>> {
        match self {
            Self::Random => Box::new(RandomBot),
            Self::Threshold(policy) => Box::new(PolicyBot {
                policy: *policy,
                settings: *settings,
            }),
        }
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
