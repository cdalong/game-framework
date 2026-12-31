//! Coaches a person playing Dice: every legal choice, with its chance of winning.
//!
//! The page in `trainer/` runs this crate as WebAssembly, through the functions in [`browser`].

pub mod browser;
mod coach;
mod position;

pub use coach::{Coach, table_rules};
pub use position::{Position, PositionError};
