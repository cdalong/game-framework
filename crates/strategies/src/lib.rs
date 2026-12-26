//! Bots: generic ones that play any game, and one module of bots per game.

pub mod connect_four;
pub mod dice_game;
mod random;

pub use random::RandomBot;
