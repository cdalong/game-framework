use gf_components::dice::DiceCounts;
use gf_games::dice_game::{DiceGameSettings, DiceGameState, Offer, POINT_STEP, keeps};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Where a game stands. The page holds this, and sends it back with every request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub scores: [u32; 2],
    pub current: usize,
    pub turn_points: u32,
    pub dice: u8,
    pub roll: Option<DiceCounts>,
    pub offer: Option<Offer>,
}

/// Why a position can't come up in a game. The page shows these as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum PositionError {
    #[error("There are two players")]
    Seat,
    #[error("Scores are 0, or from 1,000 to 9,950 in steps of 50")]
    Scores,
    #[error("Turn points go up in steps of 50 and stay below what you need to win")]
    TurnPoints,
    #[error("Roll 1 to 6 dice")]
    Dice,
    #[error("A turn starts with all 6 dice")]
    TurnStart,
    #[error("That roll can't happen here")]
    Roll,
    #[error("That offer can't happen here")]
    Offer,
}

impl Position {
    pub fn state(&self) -> DiceGameState {
        DiceGameState {
            scores: self.scores.to_vec(),
            current: self.current,
            turn_points: self.turn_points,
            dice: self.dice,
            roll: self.roll,
            offer: self.offer,
        }
    }

    pub fn of(s: &DiceGameState) -> Self {
        Self {
            scores: [s.scores[0], s.scores[1]],
            current: s.current,
            turn_points: s.turn_points,
            dice: s.dice,
            roll: s.roll,
            offer: s.offer,
        }
    }

    /// Checks that this could come up in a game with these rules, or be the end of one.
    pub fn check(&self, rules: &DiceGameSettings) -> Result<(), PositionError> {
        let stepped = |points: u32| points.is_multiple_of(POINT_STEP);
        if self.current > 1 {
            return Err(PositionError::Seat);
        }
        let possible = |score: u32| {
            score == 0 || stepped(score) && (rules.entry..=rules.target).contains(&score)
        };
        if !self.scores.iter().all(|score| possible(*score)) || self.scores == [rules.target; 2] {
            return Err(PositionError::Scores);
        }
        let new_turn = self.turn_points == 0 && self.dice == rules.dice;
        if self.scores.contains(&rules.target) {
            let ended = new_turn && self.roll.is_none() && self.offer.is_none();
            return ended.then_some(()).ok_or(PositionError::TurnPoints);
        }
        let needed = rules.target - self.scores[self.current];
        if !stepped(self.turn_points) || self.turn_points >= needed {
            return Err(PositionError::TurnPoints);
        }
        if !(1..=rules.dice).contains(&self.dice) {
            return Err(PositionError::Dice);
        }
        if self.turn_points == 0 && !new_turn {
            return Err(PositionError::TurnStart);
        }
        if let Some(roll) = &self.roll {
            let dice: u32 = roll.0.iter().map(|n| u32::from(*n)).sum();
            if dice != u32::from(self.dice)
                || rules.loses_turn(&keeps(rules, roll), needed - self.turn_points)
            {
                return Err(PositionError::Roll);
            }
        }
        if let Some(offer) = self.offer {
            let fits = new_turn
                && self.roll.is_none()
                && self.scores[self.current] > 0
                && offer.points > 0
                && stepped(offer.points)
                && offer.points < needed
                && offer.points <= self.scores[1 - self.current]
                && (1..=rules.dice).contains(&offer.dice);
            if !fits {
                return Err(PositionError::Offer);
            }
        }
        Ok(())
    }
}
