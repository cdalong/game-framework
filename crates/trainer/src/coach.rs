use gf_components::dice::{DiceCounts, all_rolls};
use gf_core::{Game, GameSeed, Turn};
use gf_games::dice_game::{
    DiceGame, DiceGameAction, DiceGameSettings, DiceGameState, Keep, Then, keeps,
};
use gf_strategies::dice_game::{Banked, Saved};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::position::{Position, PositionError};

/// The rules that the trainer teaches.
pub fn table_rules() -> DiceGameSettings {
    DiceGameSettings {
        stealing: true,
        strict_finish: true,
        ..DiceGameSettings::default()
    }
}

/// Answers questions about positions, using saved perfect play. It keeps no record of the game.
pub struct Coach {
    game: DiceGame,
    saved: Saved,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Request {
    /// What the player can do, and what each choice is worth.
    Look { position: Position },
    /// Rolls the dice. The same seed always gives the same roll.
    Roll { position: Position, seed: [u32; 2] },
    /// Makes a choice. `dice` says which to keep, if there is a roll.
    Act {
        position: Position,
        kind: Kind,
        #[serde(default)]
        dice: DiceCounts,
    },
    /// What is behind the win chance of a choice, by its place in the reply to `Look`.
    Explain { position: Position, choice: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Bank,
    Roll,
    Steal,
    Fresh,
}

#[derive(Serialize)]
struct Reply {
    position: Position,
    phase: Phase,
    winner: Option<usize>,
    /// The current player's chance of winning with perfect play, if the tables for it are here.
    win: Option<f64>,
    /// The score whose table of steals has to be added first.
    needs: Option<u32>,
    /// Best first.
    choices: Vec<Choice>,
    /// What came up, after a request to roll.
    rolled: Option<DiceCounts>,
    result: Option<RollResult>,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Roll,
    Choose,
    Offer,
    Over,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum RollResult {
    Scored,
    /// No die scored.
    Nothing,
    /// All the scoring dice together went past the target.
    Past,
}

#[derive(Serialize)]
struct Choice {
    kind: Kind,
    /// Every way to pick dice that comes to this choice.
    dice: Vec<DiceCounts>,
    /// The turn total afterwards.
    turn_points: u32,
    /// Dice not yet used, which is all of them once every die has scored.
    dice_left: u8,
    win: Option<f64>,
}

/// What a choice's win chance is made of.
#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Detail {
    Roll(RollDetail),
    Bank(BankDetail),
}

/// The win chance is `lost * lost_win + (1 - lost) * bank_win`.
#[derive(Serialize)]
struct RollDetail {
    /// The chance that the next roll loses the turn.
    lost_now: f64,
    /// The chance that this roll or a later one does, with perfect play.
    lost: f64,
    /// The chance of winning the game after losing the turn.
    lost_win: f64,
    /// The average turn banked, leaving out lost turns.
    average: f64,
    /// The chance of winning the game after banking, on average.
    bank_win: f64,
    banks: Vec<BankChance>,
}

#[derive(Serialize)]
struct BankChance {
    points: u32,
    chance: f64,
}

#[derive(Serialize)]
struct BankDetail {
    /// Whether banking wins the game.
    wins: bool,
    /// What the opponent may steal.
    offer: Option<OfferDetail>,
}

#[derive(Serialize)]
struct OfferDetail {
    dice: u8,
    /// The chance that the opponent's first roll with these dice keeps their turn going.
    scores: f64,
    /// The opponent's chance of winning if they steal, and if they start fresh.
    steal: f64,
    fresh: f64,
}

#[derive(Debug, Error)]
enum RequestError {
    #[error(transparent)]
    Unreadable(#[from] serde_json::Error),
    #[error(transparent)]
    Position(#[from] PositionError),
    #[error("Those dice weren't rolled")]
    NotRolled,
    #[error("Those dice don't all score")]
    NoScore,
    #[error("The saved play for these scores isn't here yet")]
    NotLoaded,
    #[error("That isn't allowed here")]
    NotAllowed,
}

/// Every part of a roll in which each die scores, with what it comes to.
fn picks(rules: &DiceGameSettings, roll: &DiceCounts) -> Vec<(DiceCounts, Keep)> {
    let mut parts = vec![DiceCounts::default()];
    for face in 0..6 {
        for index in 0..parts.len() {
            for count in 1..=roll.0[face] {
                let mut part = parts[index];
                part.0[face] = count;
                parts.push(part);
            }
        }
    }
    parts
        .into_iter()
        .filter_map(|part| pick(rules, roll, &part).map(|keep| (part, keep)))
        .collect()
}

/// The choice that keeping exactly `dice` comes to. Choices worth the same with the same number of
/// dice are listed by the game only once, so the one returned may keep other dice.
fn pick(rules: &DiceGameSettings, roll: &DiceCounts, dice: &DiceCounts) -> Option<Keep> {
    // The last keep takes every scoring die.
    let all = keeps(rules, dice).pop()?;
    if all.dice.total() != dice.total() {
        return None;
    }
    keeps(rules, roll)
        .into_iter()
        .find(|k| (k.points, k.dice.total()) == (all.points, dice.total()))
}

impl Coach {
    /// `saved` has to be for [`table_rules`].
    pub fn new(saved: Saved) -> Self {
        let game = DiceGame::new(*saved.settings()).expect("checked when saved");
        Self { game, saved }
    }

    /// Adds the steals for a player on `score`. Says whether they fit.
    pub fn add_steals(&mut self, score: u32, steals: Vec<u16>) -> bool {
        self.saved.add_steals(score, steals).is_ok()
    }

    /// Answers a request in JSON. A request that makes no sense gets `{"error": "..."}`.
    pub fn handle(&self, request: &str) -> String {
        self.answer(request)
            .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
    }

    fn answer(&self, request: &str) -> Result<String, RequestError> {
        let reply = match serde_json::from_str(request)? {
            Request::Look { position } => self.look(&self.state(&position)?),
            Request::Roll { position, seed } => self.roll(self.state(&position)?, seed)?,
            Request::Act {
                position,
                kind,
                dice,
            } => self.act(self.state(&position)?, kind, dice)?,
            Request::Explain { position, choice } => {
                let detail = self.explain(&self.state(&position)?, choice)?;
                return Ok(serde_json::to_string(&detail)?);
            }
        };
        Ok(serde_json::to_string(&reply)?)
    }

    fn state(&self, position: &Position) -> Result<DiceGameState, PositionError> {
        position.check(self.game.settings())?;
        Ok(position.state())
    }

    fn roll(&self, mut state: DiceGameState, [run, game]: [u32; 2]) -> Result<Reply, RequestError> {
        if self.game.turn(&state) != Turn::Chance {
            return Err(RequestError::NotAllowed);
        }
        let seed = GameSeed {
            run: run.into(),
            game: game.into(),
        };
        let rolled = self.game.sample(&state, &mut seed.chance_rng());
        self.game.resolve(&mut state, &rolled);
        let result = if state.roll.is_some() {
            RollResult::Scored
        } else if keeps(self.game.settings(), &rolled).is_empty() {
            RollResult::Nothing
        } else {
            RollResult::Past
        };
        Ok(Reply {
            rolled: Some(rolled),
            result: Some(result),
            ..self.look(&state)
        })
    }

    fn act(
        &self,
        mut state: DiceGameState,
        kind: Kind,
        dice: DiceCounts,
    ) -> Result<Reply, RequestError> {
        let action = match (kind, state.roll) {
            (Kind::Steal, _) => DiceGameAction::Steal,
            (Kind::Fresh, _) => DiceGameAction::Fresh,
            (_, None) => return Err(RequestError::NotAllowed),
            (_, Some(roll)) => {
                if dice
                    .0
                    .iter()
                    .zip(roll.0)
                    .any(|(kept, rolled)| *kept > rolled)
                {
                    return Err(RequestError::NotRolled);
                }
                let rules = self.game.settings();
                let keep = pick(rules, &roll, &dice).ok_or(RequestError::NoScore)?;
                let then = if kind == Kind::Bank {
                    Then::Bank
                } else {
                    Then::Roll
                };
                DiceGameAction::Score { keep, then }
            }
        };
        if !self.game.actions(&state).contains(&action) {
            return Err(RequestError::NotAllowed);
        }
        self.game.apply(&mut state, &action);
        Ok(self.look(&state))
    }

    fn explain(&self, state: &DiceGameState, choice: usize) -> Result<Detail, RequestError> {
        let reply = self.look(state);
        let choice = reply.choices.get(choice).ok_or(RequestError::NotAllowed)?;
        let (me, opponent) = (state.scores[state.current], state.scores[1 - state.current]);
        let table = self.saved.turn(me, opponent);
        let table = table.ok_or(RequestError::NotLoaded)?;
        if choice.kind == Kind::Bank {
            let score = me + choice.turn_points;
            let (points, dice) = (choice.turn_points, choice.dice_left);
            let wins = score == self.game.settings().target;
            let offer = if wins {
                None
            } else {
                self.saved.offer(score, opponent, points, dice)
            };
            return Ok(Detail::Bank(BankDetail {
                wins,
                offer: offer.map(|(steal, fresh)| OfferDetail {
                    dice,
                    scores: self.scores(dice, self.game.settings().target - opponent - points),
                    steal,
                    fresh,
                }),
            }));
        }
        let ends = self
            .saved
            .ends(&table, choice.turn_points, choice.dice_left);
        let banked: f64 = ends.banks.iter().map(|b| b.chance).sum();
        let average = |of: &dyn Fn(&Banked) -> f64| {
            let total: f64 = ends.banks.iter().map(|b| b.chance * of(b)).sum();
            if banked > 0.0 { total / banked } else { 0.0 }
        };
        Ok(Detail::Roll(RollDetail {
            lost_now: ends.lost_now,
            lost: ends.lost,
            lost_win: 1.0 - self.saved.start_value(opponent, me),
            average: average(&|b| f64::from(b.points)),
            bank_win: average(&|b| b.win),
            banks: ends
                .banks
                .iter()
                .map(|b| BankChance {
                    points: b.points,
                    chance: b.chance,
                })
                .collect(),
        }))
    }

    /// The chance that a roll of `dice` dice keeps the turn going for a player who needs `needed`.
    fn scores(&self, dice: u8, needed: u32) -> f64 {
        let rules = self.game.settings();
        let rolls = all_rolls(dice).into_iter();
        rolls
            .filter(|(roll, _)| !rules.loses_turn(&keeps(rules, roll), needed))
            .map(|(_, chance)| chance)
            .sum()
    }

    fn look(&self, state: &DiceGameState) -> Reply {
        let turn = self.game.turn(state);
        let phase = match turn {
            Turn::Over => Phase::Over,
            Turn::Chance => Phase::Roll,
            Turn::Choose(_) if state.offer.is_some() => Phase::Offer,
            Turn::Choose(_) => Phase::Choose,
        };
        let mut reply = Reply {
            position: Position::of(state),
            phase,
            winner: None,
            win: None,
            needs: None,
            choices: Vec::new(),
            rolled: None,
            result: None,
        };
        if turn == Turn::Over {
            let target = self.game.settings().target;
            reply.winner = state.scores.iter().position(|score| *score == target);
            return reply;
        }
        let (me, opponent) = (state.scores[state.current], state.scores[1 - state.current]);
        let table = self.saved.turn(me, opponent);
        if table.is_none() {
            reply.needs = Some(opponent);
        }
        let picks = state.roll.map(|roll| picks(self.game.settings(), &roll));
        let choice = |action| match action {
            DiceGameAction::Score { keep, then } => {
                let same = picks.iter().flatten().filter(|(_, k)| *k == keep);
                Choice {
                    kind: match then {
                        Then::Bank => Kind::Bank,
                        Then::Roll => Kind::Roll,
                    },
                    dice: same.map(|(dice, _)| *dice).collect(),
                    turn_points: state.turn_points + keep.points,
                    dice_left: keep.next_dice,
                    win: table
                        .as_ref()
                        .map(|t| t.value(state.turn_points, &keep, then)),
                }
            }
            DiceGameAction::Fresh => Choice {
                kind: Kind::Fresh,
                dice: Vec::new(),
                turn_points: 0,
                dice_left: self.game.settings().dice,
                win: Some(self.saved.start_value(me, opponent)),
            },
            DiceGameAction::Steal => {
                let offer = state.offer.expect("stealing is only legal with an offer");
                Choice {
                    kind: Kind::Steal,
                    dice: Vec::new(),
                    turn_points: offer.points,
                    dice_left: offer.dice,
                    win: table
                        .as_ref()
                        .map(|t| t.before_roll(offer.points, offer.dice)),
                }
            }
        };
        reply.choices = self.game.actions(state).into_iter().map(choice).collect();
        let worth = |choice: &Choice| choice.win.unwrap_or(0.0);
        reply.choices.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        reply.win = match (&table, reply.choices.first()) {
            (None, _) => None,
            (Some(_), Some(best)) => best.win,
            (Some(table), None) => Some(table.before_roll(state.turn_points, state.dice)),
        };
        reply
    }
}
