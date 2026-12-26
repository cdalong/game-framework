//! Camel Up, first edition: bet on a race between camels that ride on each other's backs.

mod rules;
mod settings;
mod track;

pub use rules::{
    CamelUp, CamelUpAction, CamelUpState, CamelUpView, DesertTile, LEG_TILES, LegTile, Player,
    RACE_PAYOUTS, RaceBet, RollOutcome, STEPS,
};
pub use settings::{CamelUpSettings, PLAYERS, SettingsError};
pub use track::{CAMELS, Camel, Camels, Side, Track};
