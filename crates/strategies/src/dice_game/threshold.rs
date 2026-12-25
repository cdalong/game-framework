use std::cmp::Reverse;

use gf_games::dice_game::{DiceGameSettings, Keep, Offer, Then};

use super::DiceGamePolicy;

/// Which scoring dice to set aside before rolling again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepRule {
    /// As many as possible.
    All,
    /// As few as possible, leaving more dice to roll.
    Fewest,
}

/// Banks once the turn is worth enough for the number of dice left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threshold {
    /// The turn total to stop at, by dice left to roll. Index 0 is one die.
    pub stop_at: [u32; 6],
    pub keep: KeepRule,
    /// The points that make an offer worth stealing, by dice left. Only used with stealing on.
    pub steal_at: [u32; 6],
}

impl Threshold {
    pub fn default_rule() -> Self {
        Self {
            stop_at: [300, 250, 400, 1_000, 2_000, 10_000],
            keep: KeepRule::All,
            steal_at: [2_000, 750, 550, 400, 250, 50],
        }
    }

    /// Scales every stopping score, rounding to the nearest 50. Above 1 is bolder, below 1 more
    /// cautious, and 0 banks at the first chance.
    pub fn with_aggression(&self, a: f64) -> Self {
        Self {
            stop_at: self
                .stop_at
                .map(|score| ((f64::from(score) * a / 50.0).round() * 50.0) as u32),
            ..*self
        }
    }
}

impl DiceGamePolicy for Threshold {
    fn decide(
        &self,
        s: &DiceGameSettings,
        me: u32,
        _opponent: u32,
        turn_points: u32,
        keeps: &[Keep],
    ) -> (usize, Then) {
        let total = |keep: &Keep| turn_points + keep.points;
        if let Some(win) = keeps.iter().position(|k| me + total(k) == s.target) {
            return (win, Then::Bank);
        }

        let safe = || {
            keeps
                .iter()
                .enumerate()
                .filter(|(_, k)| me + total(k) < s.target)
        };
        let Some((richest, keep)) = safe().max_by_key(|(_, k)| (k.points, Reverse(k.dice.total())))
        else {
            // Every choice goes past the target, so the turn is lost whichever is taken.
            return (0, Then::Bank);
        };

        let may_bank = me > 0 || total(keep) >= s.entry;
        if may_bank && total(keep) >= self.stop_at[usize::from(keep.next_dice) - 1] {
            return (richest, Then::Bank);
        }

        let kept = match self.keep {
            KeepRule::All => safe().max_by_key(|(_, k)| (k.dice.total(), k.points)),
            KeepRule::Fewest => safe().max_by_key(|(_, k)| (Reverse(k.dice.total()), k.points)),
        };
        (kept.map_or(richest, |(index, _)| index), Then::Roll)
    }

    fn steals(&self, _: &DiceGameSettings, _: u32, _: u32, offer: Offer) -> bool {
        offer.points >= self.steal_at[usize::from(offer.dice) - 1]
    }

    fn watches_opponent(&self) -> bool {
        false
    }
}
