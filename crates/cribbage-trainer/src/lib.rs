//! Coaches a person playing cribbage: every throw and card, with its chance of winning.
//!
//! The page in `trainer/cribbage` runs this crate as WebAssembly, through [`browser`].

pub mod browser;
mod coach;
mod table;

pub use coach::handle;
