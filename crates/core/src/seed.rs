use rand::SeedableRng;
use serde::{Deserialize, Serialize};

use crate::Seat;

/// The generator behind every random draw. Its output is stable across versions.
pub type GameRng = rand_chacha::ChaCha8Rng;

/// Streams set aside for each game: one for chance, the rest for strategies.
const STREAMS_PER_GAME: u64 = 64;

/// Identifies one game within a run, and fixes everything random about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameSeed {
    pub run: u64,
    pub game: u64,
}

impl GameSeed {
    /// The generator for chance events. Strategies cannot affect it.
    pub fn chance_rng(&self) -> GameRng {
        self.stream(0)
    }

    /// The private generator for the strategy in `seat`.
    pub fn strategy_rng(&self, seat: Seat) -> GameRng {
        self.stream(seat as u64 + 1)
    }

    fn stream(&self, index: u64) -> GameRng {
        assert!(index < STREAMS_PER_GAME, "at most 63 seats are supported");
        let mut rng = GameRng::seed_from_u64(self.run);
        rng.set_stream(self.game.wrapping_mul(STREAMS_PER_GAME).wrapping_add(index));
        rng
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rand::Rng;

    use super::*;

    /// If two generators shared a stream, a strategy could see the dice before they are rolled.
    #[test]
    fn every_generator_is_separate() {
        let mut first_draws = HashSet::new();
        for game in 0..3 {
            let seed = GameSeed { run: 9, game };
            first_draws.insert(seed.chance_rng().next_u64());
            for seat in 0..63 {
                first_draws.insert(seed.strategy_rng(seat).next_u64());
            }
        }
        assert_eq!(first_draws.len(), 3 * 64);
    }
}
