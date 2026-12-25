//! Writes out a game of Dice, one line per roll.

use gf_components::dice::DiceCounts;
use gf_core::{Event, Game, Observer};
use gf_games::dice_game::{DiceGame, DiceGameAction, DiceGameState, Then, keeps};

/// Follows a game and builds up its text.
pub struct Transcript {
    names: Vec<String>,
    /// Kept in step with the game, because chance events don't say whose turn it is.
    state: DiceGameState,
    text: String,
}

impl Transcript {
    pub fn new(game: &DiceGame, names: Vec<String>) -> Self {
        Self {
            names,
            state: game.start(),
            text: String::new(),
        }
    }

    pub fn into_text(self) -> String {
        self.text
    }

    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// How a line starts: who is playing, the score they hold, and the roll.
    fn opening(&self, roll: &DiceCounts) -> String {
        format!("{} | rolled {}", self.player(), faces(roll))
    }

    fn player(&self) -> String {
        let seat = self.state.current;
        format!("P{} {:>5}", seat + 1, self.state.scores[seat])
    }

    fn choice(
        &self,
        target: u32,
        seat: usize,
        before: &DiceGameState,
        action: &DiceGameAction,
    ) -> String {
        let leftover = before.offer.map_or(String::new(), |offer| {
            format!("{} dice and {} points", offer.dice, offer.points)
        });
        let (keep, then) = match action {
            DiceGameAction::Steal => return format!("{} | steals {leftover}", self.player()),
            DiceGameAction::Fresh => {
                return format!("{} | starts fresh, leaving {leftover}", self.player());
            }
            DiceGameAction::Score { keep, then } => (keep, then),
        };
        let turn_total = before.turn_points + keep.points;
        let score = before.scores[seat] + turn_total;
        let then = match then {
            Then::Roll => format!("roll {}, turn total {turn_total}", keep.next_dice),
            Then::Bank if score > target => format!("past {target}, loses {turn_total}"),
            Then::Bank => format!("bank -> {score}"),
        };
        format!(
            "{} | kept {} ({}) | {then}",
            self.opening(&before.roll.unwrap_or_default()),
            faces(&keep.dice),
            keep.points
        )
    }
}

impl Observer<DiceGame> for Transcript {
    fn on_event(&mut self, game: &DiceGame, event: &Event<'_, DiceGame>) {
        match event {
            Event::Start { seed } => {
                self.line(&format!("Dice, seed {}", seed.run));
                for (index, name) in self.names.clone().iter().enumerate() {
                    self.line(&format!("P{}: {name}", index + 1));
                }
                self.line("");
            }
            Event::Chance { outcome } => {
                let opening = self.opening(outcome);
                let lost = self.state.turn_points;
                game.resolve(&mut self.state, outcome);
                if self.state.roll.is_none() {
                    let why = if keeps(game.settings(), outcome).is_empty() {
                        "nothing scores"
                    } else {
                        "scores too much"
                    };
                    self.line(&format!("{opening} | {why}, loses {lost}"));
                }
            }
            Event::Choice {
                seat,
                before,
                action,
            } => {
                let line = self.choice(game.settings().target, *seat, before, action);
                self.line(&line);
                game.apply(&mut self.state, action);
            }
            Event::End { report, state } => {
                self.line("");
                let scores = state.scores.iter().enumerate();
                let scores: Vec<_> = scores
                    .map(|(seat, score)| format!("P{} {score}", seat + 1))
                    .collect();
                self.line(&format!("Final score: {}", scores.join(", ")));
                let winner = report
                    .result
                    .as_ref()
                    .and_then(|result| result.iter().position(|value| *value == 1.0));
                self.line(&match winner {
                    Some(seat) => format!("Winner: P{} ({})", seat + 1, self.names[seat]),
                    None => format!("Unfinished: stopped after {} choices", report.choices),
                });
            }
        }
    }
}

/// The dice in order of face, such as `1 1 5`.
fn faces(dice: &DiceCounts) -> String {
    let faces: Vec<String> = (1..=6)
        .zip(dice.0)
        .flat_map(|(face, count)| (0..count).map(move |_| face.to_string()))
        .collect();
    faces.join(" ")
}
