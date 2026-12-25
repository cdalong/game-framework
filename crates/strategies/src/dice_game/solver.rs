use std::sync::OnceLock;

use gf_games::dice_game::{DiceGame, DiceGameSettings, Keep, SettingsError, Then};
use rayon::prelude::*;

use super::exact::Habits;
use super::groups::{Group, groups};
use super::steps;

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
    let mut starts = vec![0.5; target * target];
    for total in (0..=2 * (target - 1)).rev() {
        let lowest = total.saturating_sub(target - 1);
        let solved: Vec<_> = (lowest..=total / 2)
            .into_par_iter()
            .map(|low| {
                let (a, b) = (low, total - low);
                let (for_a, for_b) = solve_pair(settings, &groups, &starts, a, b);
                (a, b, for_a, for_b)
            })
            .collect();
        for (a, b, for_a, for_b) in solved {
            starts[a * target + b] = for_a;
            starts[b * target + a] = for_b;
        }
    }
    Ok(Solution {
        settings: *settings,
        groups,
        target,
        starts,
        turns: (0..target * target).map(|_| OnceLock::new()).collect(),
        habits: OnceLock::new(),
    })
}

fn solve_pair(
    settings: &DiceGameSettings,
    groups: &[Vec<Group>],
    starts: &[f64],
    a: usize,
    b: usize,
) -> (f64, f64) {
    let bank_a = bank_values(settings, starts, a, b);
    let bank_b = bank_values(settings, starts, b, a);
    let start =
        |bank: &[f64], nothing| TurnTable::new(settings, groups, bank.to_vec(), nothing).start();
    // Guess `b`'s value, work out `a`'s from it, then `b`'s again. The right guess comes back
    // unchanged. How far it moves is close to a straight line in the guess, so each new guess is
    // where the line through the last two reaches zero.
    let round = |guess: f64| {
        let for_a = start(&bank_a, 1.0 - guess);
        (for_a, start(&bank_b, 1.0 - for_a) - guess)
    };
    // Start from the value one step away, which is already solved and close.
    let target = steps(settings.target);
    let mut guess = if a + 1 < target {
        starts[b * target + a + 1]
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

/// What banking is worth by turn total, up to the total that wins. Zero where it isn't allowed,
/// which is never better than rolling.
fn bank_values(
    settings: &DiceGameSettings,
    starts: &[f64],
    me: usize,
    opponent: usize,
) -> Vec<f64> {
    let target = steps(settings.target);
    let entry = steps(settings.entry);
    let row = &starts[opponent * target..][..target];
    (0..=target - me)
        .map(|turn| match me + turn {
            _ if me == 0 && turn < entry => 0.0,
            score if score == target => 1.0,
            score => 1.0 - row[score],
        })
        .collect()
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
        self.turns[self.index(me, opponent)].get_or_init(|| {
            let bank = bank_values(&self.settings, &self.starts, steps(me), steps(opponent));
            let nothing = 1.0 - self.start_value(opponent, me);
            TurnTable::new(&self.settings, &self.groups, bank, nothing)
        })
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
    /// Values of banking, by turn total.
    bank: Vec<f64>,
    /// The lowest turn total that may be banked.
    first_bank: usize,
    /// The value of a turn that scores nothing.
    nothing: f64,
    full_set: u8,
}

impl TurnTable {
    fn new(
        settings: &DiceGameSettings,
        groups: &[Vec<Group>],
        bank: Vec<f64>,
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
                    let mut best = if group.keeps.is_empty() { nothing } else { 0.0 };
                    for keep in &group.keeps {
                        let turn = turn + steps(keep.points);
                        best = f64::max(best, ready[turn][usize::from(keep.next_dice) - 1]);
                    }
                    value += group.probability * best;
                }
                table.rolls[turn][dice] = value;
                ready[turn][dice] = f64::max(value, table.bank[turn]);
            }
        }
        table
    }

    fn start(&self) -> f64 {
        self.rolls[0][usize::from(self.full_set) - 1]
    }

    fn after(&self, turn: usize, keep: &Keep, then: Then) -> f64 {
        let turn = turn + steps(keep.points);
        match then {
            _ if turn >= self.bank.len() => self.nothing,
            Then::Bank => self.bank[turn],
            Then::Roll => self.rolls[turn][usize::from(keep.next_dice) - 1],
        }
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
