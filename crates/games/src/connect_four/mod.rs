//! Connect Four: take turns to drop a piece into a column, and be first to get four in a row.

mod rules;
mod settings;

pub use rules::{Column, ConnectFour, ConnectFourState};
pub use settings::{ConnectFourSettings, SettingsError};
