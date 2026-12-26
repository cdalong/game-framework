use gf_core::{Game, GameRng, Strategy, Turn};
use gf_games::connect_four::{Column, ConnectFour, ConnectFourState};
use rand::RngExt;

/// Tries every line of play a few moves ahead. It heads for the quickest win it can force, and
/// puts off a loss for as long as it can. Everything else it sees as equally good.
#[derive(Clone, Debug)]
pub struct Lookahead {
    pub game: ConnectFour,
    /// Moves to look ahead, counting both players' moves. One is enough to take a win, and two to
    /// block one.
    pub moves: u8,
    /// Whether to choose the most central of the columns that look equally good, rather than any
    /// of them.
    pub prefer_centre: bool,
}

/// Worth more than any position.
const BOUND: i32 = 1_000;

impl Lookahead {
    /// The columns that look equally good and better than the rest, from the left.
    pub fn best(&self, s: &ConnectFourState) -> Vec<Column> {
        let actions = self.game.actions(s);
        if self.moves == 0 {
            return actions;
        }
        let mut most = -BOUND;
        let mut best = Vec::new();
        for column in actions {
            // Anything below the best so far needs no exact value, but a tie does.
            let value = -self.value(&self.after(s, &column), self.moves - 1, -BOUND, 1 - most);
            if value > most {
                most = value;
                best.clear();
            }
            if value == most {
                best.push(column);
            }
        }
        best
    }

    /// What a position is worth to the player about to move: above 0 if they can force a win, and
    /// more the sooner it comes. Values are exact between `low` and `high`. Outside them, the
    /// answer is only sure to be on the same side.
    fn value(&self, s: &ConnectFourState, moves: u8, mut low: i32, high: i32) -> i32 {
        if s.winner().is_some() {
            // The other player has just won. This is never 0, as at most 100 pieces fit.
            return i32::from(s.played()) - BOUND / 2;
        }
        if moves == 0 || self.game.turn(s) == Turn::Over {
            return 0;
        }
        let mut most = -BOUND;
        for column in self.game.actions(s) {
            let value = -self.value(&self.after(s, &column), moves - 1, -high, -low);
            most = most.max(value);
            low = low.max(value);
            if low >= high {
                break;
            }
        }
        most
    }

    fn after(&self, s: &ConnectFourState, column: &Column) -> ConnectFourState {
        let mut next = s.clone();
        self.game.apply(&mut next, column);
        next
    }

    /// How far a column is from the middle, in half columns.
    fn off_centre(&self, column: &Column) -> u8 {
        (2 * column.0 + 1).abs_diff(self.game.settings().columns)
    }
}

impl Strategy<ConnectFour> for Lookahead {
    fn choose(&mut self, view: &ConnectFourState, _: &[Column], rng: &mut GameRng) -> Column {
        let mut best = self.best(view);
        if self.prefer_centre {
            let nearest = best.iter().map(|column| self.off_centre(column)).min();
            best.retain(|column| Some(self.off_centre(column)) == nearest);
        }
        best[rng.random_range(0..best.len())]
    }
}
