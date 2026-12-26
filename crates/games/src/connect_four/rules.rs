use gf_components::board::{Grid, MAX_SIDE, Squares};
use gf_core::{Game, GameRng, Seat, Turn};
use serde::{Deserialize, Serialize};

use super::{ConnectFourSettings, SettingsError};

/// The rules of Connect Four.
#[derive(Clone, Debug)]
pub struct ConnectFour {
    settings: ConnectFourSettings,
    grid: Grid,
}

/// The column to drop a piece into, counted from 0 on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column(pub u8);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ConnectFourState {
    /// The squares each seat has a piece on.
    pieces: [Squares; 2],
    /// How many pieces are in each column.
    heights: [u8; MAX_SIDE as usize],
    /// Who plays next, or would if the game were not over.
    current: Seat,
    winner: Option<Seat>,
}

impl ConnectFourState {
    /// How many pieces have been played.
    pub fn played(&self) -> u8 {
        self.heights.iter().sum()
    }

    pub fn winner(&self) -> Option<Seat> {
        self.winner
    }
}

impl ConnectFour {
    pub fn new(settings: ConnectFourSettings) -> Result<Self, SettingsError> {
        let grid = settings.grid()?;
        Ok(Self { settings, grid })
    }

    pub fn settings(&self) -> &ConnectFourSettings {
        &self.settings
    }

    /// Whose piece is on a square, with rows counted from 0 at the bottom.
    pub fn piece(&self, s: &ConnectFourState, column: u8, row: u8) -> Option<Seat> {
        let square = self.grid.square(column, row);
        s.pieces.iter().position(|pieces| pieces.overlaps(square))
    }

    fn over(&self, s: &ConnectFourState) -> bool {
        s.winner.is_some() || s.played() == self.settings.columns * self.settings.rows
    }
}

impl Game for ConnectFour {
    type State = ConnectFourState;
    type Action = Column;
    /// Nothing in this game is random.
    type Outcome = ();
    /// Nothing is hidden, so a seat sees the whole position.
    type View = ConnectFourState;

    fn seats(&self) -> usize {
        2
    }

    fn start(&self) -> ConnectFourState {
        ConnectFourState {
            pieces: Default::default(),
            heights: Default::default(),
            current: 0,
            winner: None,
        }
    }

    fn turn(&self, s: &ConnectFourState) -> Turn {
        if self.over(s) {
            Turn::Over
        } else {
            Turn::Choose(s.current)
        }
    }

    fn actions(&self, s: &ConnectFourState) -> Vec<Column> {
        if s.winner.is_some() {
            return Vec::new();
        }
        let open = |column: &u8| s.heights[usize::from(*column)] < self.settings.rows;
        let columns = 0..self.settings.columns;
        columns.filter(open).map(Column).collect()
    }

    fn apply(&self, s: &mut ConnectFourState, a: &Column) {
        let height = &mut s.heights[usize::from(a.0)];
        let pieces = &mut s.pieces[s.current];
        pieces.insert(self.grid.square(a.0, *height));
        *height += 1;
        if self.grid.has_line(*pieces, self.settings.connect) {
            s.winner = Some(s.current);
        }
        s.current = 1 - s.current;
    }

    fn sample(&self, _: &ConnectFourState, _: &mut GameRng) {}

    fn outcomes(&self, _: &ConnectFourState) -> Option<Vec<((), f64)>> {
        Some(vec![((), 1.0)])
    }

    fn resolve(&self, _: &mut ConnectFourState, (): &()) {}

    fn view(&self, s: &ConnectFourState, _: Seat) -> ConnectFourState {
        s.clone()
    }

    fn result(&self, s: &ConnectFourState) -> Option<Vec<f64>> {
        match s.winner {
            Some(0) => Some(vec![1.0, 0.0]),
            Some(_) => Some(vec![0.0, 1.0]),
            None => self.over(s).then(|| vec![0.5, 0.5]),
        }
    }

    fn fields(&self, s: &ConnectFourState) -> Vec<(&'static str, f64)> {
        vec![("pieces", f64::from(s.played()))]
    }
}
