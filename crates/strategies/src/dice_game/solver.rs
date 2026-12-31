use std::sync::OnceLock;

use gf_games::dice_game::{DiceGame, DiceGameSettings, Keep, SettingsError, Then};
use rayon::prelude::*;

use super::exact::Habits;
use super::groups::{Group, groups};
use super::{points, steps};

/// A value that moves less than this in a round has settled.
const SETTLED: f64 = 1e-13;

/// Perfect play: each player's best chance of winning from every position.
///
/// Scores are counted in steps of 50 throughout this file.
pub struct Solution {
    settings: DiceGameSettings,
    groups: Vec<Vec<Group>>,
    target: usize,
    /// The chance of winning for a player starting a turn, by `me * target + opponent`.
    starts: Vec<f64>,
    /// Filled in as they are asked for.
    turns: Vec<OnceLock<TurnTable>>,
    /// How perfect play's turns end, for pricing other policies against it.
    pub(super) habits: OnceLock<Habits>,
}

/// Works out perfect play. With the default settings this keeps every core busy for a while.
///
/// Banking always raises a score, so pairs of scores are solved from the highest total down, and
/// each pair needs only pairs already solved. The exception is a turn that scores nothing, which
/// leads to the same pair with the seats swapped, so those two are solved together.
pub fn solve(settings: &DiceGameSettings) -> Result<Solution, SettingsError> {
    DiceGame::new(*settings)?;
    let groups = groups(settings);
    let target = steps(settings.target);
    let mut solution = Solution {
        settings: *settings,
        groups,
        target,
        starts: vec![0.5; target * target],
        turns: (0..target * target).map(|_| OnceLock::new()).collect(),
        habits: OnceLock::new(),
    };
    for total in (0..=2 * (target - 1)).rev() {
        let lowest = total.saturating_sub(target - 1);
        let solved: Vec<_> = (lowest..=total / 2)
            .into_par_iter()
            .map(|low| (low, solution.solve_pair(low, total - low)))
            .collect();
        for (low, (for_low, for_high)) in solved {
            let high = total - low;
            solution.starts[low * target + high] = for_low;
            solution.starts[high * target + low] = for_high;
        }
        if settings.stealing {
            // Pairs still to come need these, to know what an offer is worth to the opponent.
            (lowest..=total.min(target - 1))
                .into_par_iter()
                .for_each(|me| {
                    solution.turn_at(me, total - me);
                });
        }
    }
    Ok(solution)
}

impl Solution {
    /// The value of starting a turn, for a player on `a` facing `b` and for one on `b` facing `a`.
    fn solve_pair(&self, a: usize, b: usize) -> (f64, f64) {
        let bank_a = self.bank_values(a, b);
        let bank_b = self.bank_values(b, a);
        let start = |bank: &[[f64; 6]], nothing| {
            TurnTable::new(&self.settings, &self.groups, bank.to_vec(), nothing).start()
        };
        // Guess `b`'s value, work out `a`'s from it, then `b`'s again. The right guess comes back
        // unchanged. How far it moves is close to a straight line in the guess, so each new guess is
        // where the line through the last two reaches zero.
        let round = |guess: f64| {
            let for_a = start(&bank_a, 1.0 - guess);
            (for_a, start(&bank_b, 1.0 - for_a) - guess)
        };
        // Start from the value one step away, which is already solved and close.
        let target = self.target;
        let mut guess = if a + 1 < target {
            self.starts[b * target + a + 1]
        } else {
            0.5
        };
        let (mut for_a, mut moved) = round(guess);
        let mut next = guess + moved;
        while moved.abs() >= SETTLED {
            let (last_guess, last_moved) = (guess, moved);
            guess = next;
            (for_a, moved) = round(guess);
            let slope = (moved - last_moved) / (guess - last_guess);
            // The slope is always below zero. Rounding can hide that only once the guess has settled.
            next = guess + if slope < 0.0 { -moved / slope } else { moved };
        }
        (for_a, guess)
    }

    fn bank_values(&self, me: usize, opponent: usize) -> Vec<[f64; 6]> {
        let fresh = |score| self.starts[opponent * self.target + score];
        let stolen = |score, turn: usize| self.turn_at(opponent, score).rolls[turn];
        bank_values(&self.settings, me, opponent, fresh, stolen)
    }

    fn turn_at(&self, me: usize, opponent: usize) -> &TurnTable {
        self.turns[me * self.target + opponent].get_or_init(|| {
            let nothing = 1.0 - self.starts[opponent * self.target + me];
            let bank = self.bank_values(me, opponent);
            TurnTable::new(&self.settings, &self.groups, bank, nothing)
        })
    }
}

/// What banking is worth by turn total, up to the total that wins, and by dice left less one.
/// Zero where it isn't allowed, which is never better than rolling.
///
/// `fresh` is the opponent's chance of winning from a new turn once this player has the score given,
/// and `stolen` is the same for carrying on from the turn total given, by dice less one.
pub(super) fn bank_values(
    settings: &DiceGameSettings,
    me: usize,
    opponent: usize,
    fresh: impl Fn(usize) -> f64,
    stolen: impl Fn(usize, usize) -> [f64; 6],
) -> Vec<[f64; 6]> {
    let target = steps(settings.target);
    let entry = steps(settings.entry);
    (0..=target - me)
        .map(|turn| match me + turn {
            _ if me == 0 && turn < entry => [0.0; 6],
            score if score == target => [1.0; 6],
            score if settings.stealing && offered(target, opponent, turn) => {
                let fresh = fresh(score);
                stolen(score, turn).map(|stolen| 1.0 - f64::max(stolen, fresh))
            }
            score => [1.0 - fresh(score); 6],
        })
        .collect()
}

/// Whether the rules let a player on `score` steal a turn of `points`. All are in steps. A turn of
/// no points can't be banked, so there is never one to steal.
pub(super) fn offered(target: usize, score: usize, points: usize) -> bool {
    score > 0 && points > 0 && score + points < target
}

impl Solution {
    pub fn settings(&self) -> &DiceGameSettings {
        &self.settings
    }

    /// The first player's chance of winning when both play perfectly.
    pub fn first_player_win(&self) -> f64 {
        self.start_value(0, 0)
    }

    /// The chance of winning for a player about to start a turn.
    pub fn start_value(&self, me: u32, opponent: u32) -> f64 {
        self.starts[self.index(me, opponent)]
    }

    /// Everything about a turn taken at these scores.
    pub fn turn(&self, me: u32, opponent: u32) -> &TurnTable {
        self.turn_at(steps(me), steps(opponent))
    }

    fn index(&self, me: u32, opponent: u32) -> usize {
        let (me, opponent) = (steps(me), steps(opponent));
        assert!(
            me < self.target && opponent < self.target,
            "the game is over"
        );
        me * self.target + opponent
    }
}

/// The value of each stage of one player's turn, as that player's chance of winning.
pub struct TurnTable {
    /// Values before rolling, by turn total and then by dice less one.
    rolls: Vec<[f64; 6]>,
    /// Values of banking, by turn total and then by dice left less one.
    bank: Vec<[f64; 6]>,
    /// The lowest turn total that may be banked.
    first_bank: usize,
    /// The value of a turn that scores nothing.
    nothing: f64,
    full_set: u8,
}

impl TurnTable {
    pub(super) fn new(
        settings: &DiceGameSettings,
        groups: &[Vec<Group>],
        bank: Vec<[f64; 6]>,
        nothing: f64,
    ) -> Self {
        let on_board = bank.len() <= steps(settings.target);
        let mut table = Self {
            rolls: vec![[0.0; 6]; bank.len()],
            bank,
            first_bank: if on_board { 0 } else { steps(settings.entry) },
            nothing,
            full_set: settings.dice,
        };
        // The better of banking and rolling, by turn total and dice. Totals past the target are
        // filled in with the value of losing the turn, which saves checking for them below.
        let totals = table.bank.len();
        let most_points = groups.iter().flatten().flat_map(|group| &group.keeps);
        let most_points = most_points.map(|keep| keep.points).max().unwrap_or(0);
        let mut ready = vec![[nothing; 6]; totals + steps(most_points)];
        // Every keep adds points, so each turn total needs only higher ones.
        for turn in (0..totals).rev() {
            for (dice, groups) in groups.iter().enumerate() {
                let mut value = 0.0;
                for group in groups {
                    if settings.loses_turn(&group.keeps, points(totals - 1 - turn)) {
                        value += group.probability * nothing;
                        continue;
                    }
                    let mut best = 0.0;
                    for keep in &group.keeps {
                        let turn = turn + steps(keep.points);
                        best = f64::max(best, ready[turn][usize::from(keep.next_dice) - 1]);
                    }
                    value += group.probability * best;
                }
                table.rolls[turn][dice] = value;
                ready[turn][dice] = f64::max(value, table.bank[turn][dice]);
            }
        }
        table
    }

    fn start(&self) -> f64 {
        self.rolls[0][usize::from(self.full_set) - 1]
    }

    /// The turn total that wins the game, in steps.
    pub(super) fn most(&self) -> usize {
        self.bank.len() - 1
    }

    fn after(&self, turn: usize, keep: &Keep, then: Then) -> f64 {
        let turn = turn + steps(keep.points);
        match then {
            _ if turn >= self.bank.len() => self.nothing,
            Then::Bank => self.bank[turn][usize::from(keep.next_dice) - 1],
            Then::Roll => self.rolls[turn][usize::from(keep.next_dice) - 1],
        }
    }

    /// The chance of winning after keeping `keep` on top of `turn_points` and then banking or rolling.
    pub fn value(&self, turn_points: u32, keep: &Keep, then: Then) -> f64 {
        self.after(steps(turn_points), keep, then)
    }

    /// The chance of winning when about to roll `dice` dice with `turn_points` set aside.
    pub fn before_roll(&self, turn_points: u32, dice: u8) -> f64 {
        self.rolls[steps(turn_points)][usize::from(dice) - 1]
    }

    /// The best choice for a roll offering `keeps`: which to take, by index, and what to do next.
    pub fn best(&self, turn_points: u32, keeps: &[Keep]) -> (usize, Then) {
        let turn = steps(turn_points);
        let mut best = (0, Then::Bank);
        let mut best_value = f64::NEG_INFINITY;
        for (index, keep) in keeps.iter().enumerate() {
            let total = turn + steps(keep.points);
            let past_target = total >= self.bank.len();
            for then in [Then::Bank, Then::Roll] {
                let legal = match then {
                    Then::Bank => past_target || total >= self.first_bank,
                    Then::Roll => !past_target,
                };
                let value = self.after(turn, keep, then);
                if legal && value > best_value {
                    best = (index, then);
                    best_value = value;
                }
            }
        }
        best
    }
}
