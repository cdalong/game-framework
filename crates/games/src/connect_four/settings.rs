use gf_components::board::{Grid, MAX_SIDE};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The size of the board and what wins on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectFourSettings {
    pub columns: u8,
    pub rows: u8,
    /// Pieces in a row that win.
    pub connect: u8,
}

impl Default for ConnectFourSettings {
    fn default() -> Self {
        Self {
            columns: 7,
            rows: 6,
            connect: 4,
        }
    }
}

/// Settings that no game can be played with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    #[error("the board must be between 1 and {MAX_SIDE} squares each way, not {columns} by {rows}")]
    Board { columns: u8, rows: u8 },
    #[error("{connect} in a row must be at least 2 and fit on a board of {columns} by {rows}")]
    Connect { connect: u8, columns: u8, rows: u8 },
}

impl ConnectFourSettings {
    /// The board, if a game can be played with these settings.
    pub(super) fn grid(&self) -> Result<Grid, SettingsError> {
        let Self {
            columns,
            rows,
            connect,
        } = *self;
        let grid = Grid::new(columns, rows).ok_or(SettingsError::Board { columns, rows })?;
        if !(2..=columns.max(rows)).contains(&connect) {
            return Err(SettingsError::Connect {
                connect,
                columns,
                rows,
            });
        }
        Ok(grid)
    }
}
