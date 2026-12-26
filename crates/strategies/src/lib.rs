//! Bots: generic ones that play any game, and one module of bots per game.

pub mod camel_up;
pub mod connect_four;
pub mod dice_game;
mod random;

pub use random::RandomBot;
