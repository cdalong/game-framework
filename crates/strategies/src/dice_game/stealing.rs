//! Exact win rates when players may steal.
//!
//! What banking is worth then depends on the points and dice left behind, so each turn is worked
//! backwards from every stage it could be taken over at. That is far slower than following it
//! forwards from the start, which is enough when nobody can steal.

use gf_games::dice_game::{DiceGameSettings, Offer, POINT_STEP, Then};
use rayon::prelude::*;

use super::groups::{Group, groups};
use super::solver::offered;
use super::{DiceGamePolicy, steps};

/// What a policy does with each roll at one stage of a turn.
struct Stage {
    /// The chance of scoring nothing.
    nothing: f64,
    moves: Vec<Move>,
}

struct Move {
    chance: f64,
    /// The turn total and dice (less one) that follow.
    turn: usize,
    dice: usize,
    then: Then,
}

/// A value that depends on what a turn that scores nothing is worth: `fixed + nothing * that`.
#[derive(Clone, Copy, Default)]
struct Line {
    fixed: f64,
    nothing: f64,
}

/// A player's chance of winning from each stage of a turn, by turn total and then dice less one.
type Stages = Vec<[f64; 6]>;

struct Player<'a> {
    settings: &'a DiceGameSettings,
    groups: &'a [Vec<Group>],
    policy: &'a dyn DiceGamePolicy,
    /// By own score, if the opponent's doesn't matter.
    plans: Option<Vec<Vec<Stage>>>,
    /// Filled in as pairs are solved, by own score and then the opponent's.
    solved: Vec<Stages>,
}

impl<'a> Player<'a> {
    fn new(
        settings: &'a DiceGameSettings,
        groups: &'a [Vec<Group>],
        policy: &'a dyn DiceGamePolicy,
    ) -> Self {
        let target = steps(settings.target);
        let mut player = Self {
            settings,
            groups,
            policy,
            plans: None,
            solved: vec![Vec::new(); target * target],
        };
        if !policy.watches_opponent() {
            let plans = (0..target).into_par_iter().map(|me| player.plan(me, 0));
            player.plans = Some(plans.collect());
        }
        player
    }

    /// Every stage of a turn at these scores, by turn total and then dice.
    fn plan(&self, me: usize, opponent: usize) -> Vec<Stage> {
        let most = steps(self.settings.target) - me;
        (0..=most)
            .flat_map(|turn| self.groups.iter().map(move |groups| (turn, groups)))
            .map(|(turn, groups)| self.stage(me, opponent, turn, groups))
            .collect()
    }

    fn stage(&self, me: usize, opponent: usize, turn: usize, groups: &[Group]) -> Stage {
        let mut stage = Stage {
            nothing: 0.0,
            moves: Vec::new(),
        };
        self.each_move(me, opponent, turn, groups, |chance, next| {
            let Some((turn, dice, then)) = next else {
                stage.nothing += chance;
                return;
            };
            let same = |m: &&mut Move| (m.turn, m.dice, m.then) == (turn, dice, then);
            match stage.moves.iter_mut().find(same) {
                Some(found) => found.chance += chance,
                None => stage.moves.push(Move {
                    chance,
                    turn,
                    dice,
                    then,
                }),
            }
        });
        stage
    }

    /// Passes on each move the policy might make at one stage, as its chance and then the turn
    /// total, dice (less one) and choice that follow. Scoring nothing is `None`.
    fn each_move(
        &self,
        me: usize,
        opponent: usize,
        turn: usize,
        groups: &[Group],
        mut found: impl FnMut(f64, Option<(usize, usize, Then)>),
    ) {
        let most = steps(self.settings.target) - me;
        for group in groups {
            let next = (!group.keeps.is_empty()).then(|| {
                let (index, then) = self.policy.decide(
                    self.settings,
                    points(me),
                    points(opponent),
                    points(turn),
                    &group.keeps,
                );
                let keep = &group.keeps[index];
                let total = turn + steps(keep.points);
                (total, usize::from(keep.next_dice) - 1, then)
            });
            found(group.probability, next.filter(|(total, ..)| *total <= most));
        }
    }

    /// The value of each stage of a turn, once what banking leads to is known.
    fn lines(&self, me: usize, opponent: usize, replies: &Player) -> Vec<[Line; 6]> {
        let most = steps(self.settings.target) - me;
        let banked: Stages = (0..=most)
            .map(|turn| replies.after_bank(opponent, me, turn))
            .collect();
        let mut lines: Vec<[Line; 6]> = vec![[Line::default(); 6]; most + 1];
        // Every keep adds points, so each turn total needs only higher ones.
        for turn in (0..=most).rev() {
            for (dice, groups) in self.groups.iter().enumerate() {
                let mut line = Line::default();
                let mut add = |chance: f64, next: Option<(usize, usize, Then)>| match next {
                    None => line.nothing += chance,
                    Some((turn, dice, Then::Bank)) => {
                        let banked = &banked[turn];
                        line.fixed += chance * banked[dice];
                    }
                    Some((turn, dice, Then::Roll)) => {
                        let after = lines[turn][dice];
                        line.fixed += chance * after.fixed;
                        line.nothing += chance * after.nothing;
                    }
                };
                match &self.plans {
                    Some(plans) => {
                        let stage = &plans[me][turn * self.groups.len() + dice];
                        add(stage.nothing, None);
                        for m in &stage.moves {
                            add(m.chance, Some((m.turn, m.dice, m.then)));
                        }
                    }
                    None => self.each_move(me, opponent, turn, groups, add),
                }
                lines[turn][dice] = line;
            }
        }
        lines
    }

    /// The other player's chance of winning after banking `turn` on top of `banker`, by dice
    /// left. This player is on `me` and moves next.
    fn after_bank(&self, me: usize, banker: usize, turn: usize) -> [f64; 6] {
        let target = steps(self.settings.target);
        let score = banker + turn;
        if score == target {
            return [1.0; 6];
        }
        if turn == 0 {
            return [0.0; 6]; // nobody can bank nothing
        }
        let stages = &self.solved[me * target + score];
        let fresh = stages[0][self.groups.len() - 1];
        std::array::from_fn(|dice| {
            let offer = Offer {
                points: points(turn),
                dice: dice as u8 + 1,
            };
            let steals = dice < self.groups.len()
                && offered(target, me, turn)
                && self
                    .policy
                    .steals(self.settings, points(me), points(score), offer);
            1.0 - if steals { stages[turn][dice] } else { fresh }
        })
    }
}

/// The chance that `a` beats `b`, averaged over who goes first.
pub(super) fn win_rate(
    settings: &DiceGameSettings,
    a: &dyn DiceGamePolicy,
    b: &dyn DiceGamePolicy,
) -> f64 {
    let groups = groups(settings);
    let target = steps(settings.target);
    let mut a = Player::new(settings, &groups, a);
    let mut b = Player::new(settings, &groups, b);
    let full_set = groups.len() - 1;
    for total in (0..=2 * (target - 1)).rev() {
        let scores = total.saturating_sub(target - 1)..=total.min(target - 1);
        let solved: Vec<_> = scores
            .into_par_iter()
            .map(|a_score| {
                let b_score = total - a_score;
                let a_lines = a.lines(a_score, b_score, &b);
                let b_lines = b.lines(b_score, a_score, &a);
                let (a_start, b_start) = settle(a_lines[0][full_set], b_lines[0][full_set]);
                let values = |lines: Vec<[Line; 6]>, nothing: f64| -> Stages {
                    let value = |line: Line| line.fixed + line.nothing * nothing;
                    lines.into_iter().map(|line| line.map(value)).collect()
                };
                let a_values = values(a_lines, 1.0 - b_start);
                (a_score, a_values, values(b_lines, 1.0 - a_start))
            })
            .collect();
        for (a_score, a_values, b_values) in solved {
            let b_score = total - a_score;
            a.solved[a_score * target + b_score] = a_values;
            b.solved[b_score * target + a_score] = b_values;
        }
    }
    (a.solved[0][0][full_set] + 1.0 - b.solved[0][0][full_set]) / 2.0
}

/// Solves `a = a.fixed + a.nothing * (1 - b)` together with the same for `b`: scoring nothing
/// passes the turn at the same scores. If neither player can ever finish, each gets half.
fn settle(a: Line, b: Line) -> (f64, f64) {
    let repeat = a.nothing * b.nothing;
    if 1.0 - repeat < 1e-12 {
        return (0.5, 0.5);
    }
    let a_wins = (a.fixed + a.nothing * (1.0 - b.fixed - b.nothing)) / (1.0 - repeat);
    (a_wins, b.fixed + b.nothing * (1.0 - a_wins))
}

fn points(steps: usize) -> u32 {
    steps as u32 * POINT_STEP
}
