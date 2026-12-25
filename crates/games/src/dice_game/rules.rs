use gf_components::dice::{self, DiceCounts};
use gf_core::{Game, GameRng, Seat, Turn};
use serde::{Deserialize, Serialize};

use super::{DiceGameSettings, Keep, SettingsError, keeps};

/// The rules of two-player Dice, won by reaching the target exactly.
#[derive(Clone, Debug)]
pub struct DiceGame {
    settings: DiceGameSettings,
}

impl DiceGame {
    pub fn new(settings: DiceGameSettings) -> Result<Self, SettingsError> {
        settings.check()?;
        Ok(Self { settings })
    }

    pub fn settings(&self) -> &DiceGameSettings {
        &self.settings
    }

    fn pass_turn(&self, s: &mut DiceGameState) {
        s.current = 1 - s.current;
        s.turn_points = 0;
        s.dice = self.settings.dice;
        s.roll = None;
        s.offer = None;
    }

    /// Ends the turn with `turn_total` points and `dice_left` dice not yet used.
    fn bank(&self, s: &mut DiceGameState, turn_total: u32, dice_left: u8) {
        let score = s.scores[s.current] + turn_total;
        let scored = score <= self.settings.target;
        if scored {
            s.scores[s.current] = score;
        }
        self.pass_turn(s);
        if score < self.settings.target {
            s.offer = self.offer(s, turn_total, dice_left);
        }
    }

    /// What the current player may steal from a turn just banked. There has to be room to score
    /// at least once more, because stealing means rolling.
    fn offer(&self, s: &DiceGameState, points: u32, dice: u8) -> Option<Offer> {
        let score = s.scores[s.current];
        let allowed = self.settings.stealing && score > 0 && score + points < self.settings.target;
        allowed.then_some(Offer { points, dice })
    }
}

/// What to do after setting dice aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Then {
    Bank,
    Roll,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiceGameAction {
    /// Set scoring dice aside after a roll.
    Score { keep: Keep, then: Then },
    /// Turn down an offer, and start with no points and every die.
    Fresh,
    /// Take up an offer.
    Steal,
}

impl DiceGameAction {
    /// The dice kept and what follows, if this is a choice about a roll.
    pub fn score(&self) -> Option<(&Keep, Then)> {
        match self {
            Self::Score { keep, then } => Some((keep, *then)),
            Self::Fresh | Self::Steal => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiceGameState {
    pub scores: [u32; 2],
    pub current: Seat,
    /// Points set aside this turn and not yet banked.
    pub turn_points: u32,
    /// Dice in the next roll, or in the current one if there is one.
    pub dice: u8,
    /// A roll waiting for a choice. It always contains something that scores.
    pub roll: Option<DiceCounts>,
    /// What the current player may steal, until they choose.
    pub offer: Option<Offer>,
}

/// The points an opponent just banked and the dice they had left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Offer {
    pub points: u32,
    pub dice: u8,
}

/// Dice hides nothing, so this is the whole position from one seat's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiceGameView {
    pub me: u32,
    pub opponent: u32,
    pub turn_points: u32,
    pub roll: DiceCounts,
    /// Set when the choice is whether to steal, and then there is no roll.
    pub offer: Option<Offer>,
}

impl Game for DiceGame {
    type State = DiceGameState;
    type Action = DiceGameAction;
    type Outcome = DiceCounts;
    type View = DiceGameView;

    fn seats(&self) -> usize {
        2
    }

    fn start(&self) -> DiceGameState {
        DiceGameState {
            scores: [0, 0],
            current: 0,
            turn_points: 0,
            dice: self.settings.dice,
            roll: None,
            offer: None,
        }
    }

    fn turn(&self, s: &DiceGameState) -> Turn {
        if s.scores.contains(&self.settings.target) {
            Turn::Over
        } else if s.roll.is_some() || s.offer.is_some() {
            Turn::Choose(s.current)
        } else {
            Turn::Chance
        }
    }

    fn actions(&self, s: &DiceGameState) -> Vec<DiceGameAction> {
        if s.offer.is_some() {
            return vec![DiceGameAction::Fresh, DiceGameAction::Steal];
        }
        let Some(roll) = &s.roll else {
            return Vec::new();
        };
        let score = s.scores[s.current];
        let mut actions = Vec::new();
        for keep in keeps(&self.settings, roll) {
            let turn_total = s.turn_points + keep.points;
            let past_target = score + turn_total > self.settings.target;
            // Going past the target ends the turn whatever the player does, so it is offered once.
            if past_target || score > 0 || turn_total >= self.settings.entry {
                actions.push(DiceGameAction::Score {
                    keep,
                    then: Then::Bank,
                });
            }
            if !past_target {
                actions.push(DiceGameAction::Score {
                    keep,
                    then: Then::Roll,
                });
            }
        }
        actions
    }

    fn apply(&self, s: &mut DiceGameState, a: &DiceGameAction) {
        let offer = s.offer.take();
        match a {
            DiceGameAction::Fresh => {}
            DiceGameAction::Steal => {
                let offer = offer.expect("stealing is only legal with an offer");
                s.turn_points = offer.points;
                s.dice = offer.dice;
            }
            DiceGameAction::Score { keep, then } => {
                let turn_total = s.turn_points + keep.points;
                match then {
                    Then::Roll => {
                        s.turn_points = turn_total;
                        s.dice = keep.next_dice;
                        s.roll = None;
                    }
                    Then::Bank => self.bank(s, turn_total, keep.next_dice),
                }
            }
        }
    }

    fn sample(&self, s: &DiceGameState, rng: &mut GameRng) -> DiceCounts {
        dice::roll(s.dice, rng)
    }

    fn outcomes(&self, s: &DiceGameState) -> Option<Vec<(DiceCounts, f64)>> {
        Some(dice::all_rolls(s.dice))
    }

    fn resolve(&self, s: &mut DiceGameState, o: &DiceCounts) {
        let needed = self.settings.target - s.scores[s.current] - s.turn_points;
        if self.settings.loses_turn(&keeps(&self.settings, o), needed) {
            self.pass_turn(s);
        } else {
            s.roll = Some(*o);
        }
    }

    fn view(&self, s: &DiceGameState, seat: Seat) -> DiceGameView {
        DiceGameView {
            me: s.scores[seat],
            opponent: s.scores[1 - seat],
            turn_points: s.turn_points,
            roll: s.roll.unwrap_or_default(),
            offer: s.offer,
        }
    }

    fn result(&self, s: &DiceGameState) -> Option<Vec<f64>> {
        let winner = s.scores.iter().position(|p| *p == self.settings.target)?;
        Some(if winner == 0 {
            vec![1.0, 0.0]
        } else {
            vec![0.0, 1.0]
        })
    }

    fn fields(&self, s: &DiceGameState) -> Vec<(&'static str, f64)> {
        vec![
            ("score", f64::from(s.scores[s.current])),
            ("opponent_score", f64::from(s.scores[1 - s.current])),
            ("turn_points", f64::from(s.turn_points)),
            ("dice", f64::from(s.dice)),
            ("offered_points", f64::from(s.offer.map_or(0, |o| o.points))),
            ("offered_dice", f64::from(s.offer.map_or(0, |o| o.dice))),
        ]
    }
}
