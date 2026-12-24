use gf_components::dice::{self, DiceCounts};
use gf_core::{Game, GameRng, Seat, Turn};
use serde::{Deserialize, Serialize};

use super::{FarkleSettings, Keep, SettingsError, keeps};

/// Two-player Farkle, won by reaching the target exactly.
#[derive(Clone, Debug)]
pub struct Farkle {
    settings: FarkleSettings,
}

impl Farkle {
    pub fn new(settings: FarkleSettings) -> Result<Self, SettingsError> {
        settings.check()?;
        Ok(Self { settings })
    }

    pub fn settings(&self) -> &FarkleSettings {
        &self.settings
    }

    fn pass_turn(&self, s: &mut FarkleState) {
        s.current = 1 - s.current;
        s.turn_points = 0;
        s.dice = self.settings.dice;
        s.roll = None;
    }
}

/// What to do after setting dice aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Then {
    Bank,
    Roll,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarkleAction {
    pub keep: Keep,
    pub then: Then,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarkleState {
    pub scores: [u32; 2],
    pub current: Seat,
    /// Points set aside this turn and not yet banked.
    pub turn_points: u32,
    /// Dice in the next roll, or in the current one if there is one.
    pub dice: u8,
    /// A roll waiting for a choice. It always contains something that scores.
    pub roll: Option<DiceCounts>,
}

/// Farkle hides nothing, so this is the whole position from one seat's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarkleView {
    pub me: u32,
    pub opponent: u32,
    pub turn_points: u32,
    pub roll: DiceCounts,
}

impl Game for Farkle {
    type State = FarkleState;
    type Action = FarkleAction;
    type Outcome = DiceCounts;
    type View = FarkleView;

    fn seats(&self) -> usize {
        2
    }

    fn start(&self) -> FarkleState {
        FarkleState {
            scores: [0, 0],
            current: 0,
            turn_points: 0,
            dice: self.settings.dice,
            roll: None,
        }
    }

    fn turn(&self, s: &FarkleState) -> Turn {
        if s.scores.contains(&self.settings.target) {
            Turn::Over
        } else if s.roll.is_some() {
            Turn::Choose(s.current)
        } else {
            Turn::Chance
        }
    }

    fn actions(&self, s: &FarkleState) -> Vec<FarkleAction> {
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
                actions.push(FarkleAction {
                    keep,
                    then: Then::Bank,
                });
            }
            if !past_target {
                actions.push(FarkleAction {
                    keep,
                    then: Then::Roll,
                });
            }
        }
        actions
    }

    fn apply(&self, s: &mut FarkleState, a: &FarkleAction) {
        let turn_total = s.turn_points + a.keep.points;
        match a.then {
            Then::Roll => {
                s.turn_points = turn_total;
                s.dice = a.keep.next_dice;
                s.roll = None;
            }
            Then::Bank => {
                let score = s.scores[s.current] + turn_total;
                if score <= self.settings.target {
                    s.scores[s.current] = score;
                }
                self.pass_turn(s);
            }
        }
    }

    fn sample(&self, s: &FarkleState, rng: &mut GameRng) -> DiceCounts {
        dice::roll(s.dice, rng)
    }

    fn outcomes(&self, s: &FarkleState) -> Option<Vec<(DiceCounts, f64)>> {
        Some(dice::all_rolls(s.dice))
    }

    fn resolve(&self, s: &mut FarkleState, o: &DiceCounts) {
        if keeps(&self.settings, o).is_empty() {
            self.pass_turn(s);
        } else {
            s.roll = Some(*o);
        }
    }

    fn view(&self, s: &FarkleState, seat: Seat) -> FarkleView {
        FarkleView {
            me: s.scores[seat],
            opponent: s.scores[1 - seat],
            turn_points: s.turn_points,
            roll: s.roll.unwrap_or_default(),
        }
    }

    fn result(&self, s: &FarkleState) -> Option<Vec<f64>> {
        let winner = s.scores.iter().position(|p| *p == self.settings.target)?;
        Some(if winner == 0 {
            vec![1.0, 0.0]
        } else {
            vec![0.0, 1.0]
        })
    }

    fn fields(&self, s: &FarkleState) -> Vec<(&'static str, f64)> {
        vec![
            ("score", f64::from(s.scores[s.current])),
            ("opponent_score", f64::from(s.scores[1 - s.current])),
            ("turn_points", f64::from(s.turn_points)),
            ("dice", f64::from(s.dice)),
        ]
    }
}
