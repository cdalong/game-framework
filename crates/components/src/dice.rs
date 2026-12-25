//! Six-sided dice, tracked as how many show each face.

use gf_core::GameRng;
use rand::RngExt;
use serde::{Deserialize, Serialize};

/// How many dice show each face. Index 0 counts the ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DiceCounts(pub [u8; 6]);

impl DiceCounts {
    /// Counts faces numbered 1 to 6. Panics on any other number.
    pub fn from_faces(faces: &[u8]) -> Self {
        let mut counts = [0; 6];
        for face in faces {
            assert!((1..=6).contains(face), "no die face is numbered {face}");
            counts[usize::from(face - 1)] += 1;
        }
        Self(counts)
    }

    pub fn total(&self) -> u8 {
        self.0.iter().sum()
    }
}

/// Rolls `n` dice.
pub fn roll(n: u8, rng: &mut GameRng) -> DiceCounts {
    let mut counts = [0; 6];
    for _ in 0..n {
        counts[rng.random_range(0..6usize)] += 1;
    }
    DiceCounts(counts)
}

/// Every distinct roll of `n` dice with its probability.
pub fn all_rolls(n: u8) -> Vec<(DiceCounts, f64)> {
    let mut rolls = Vec::new();
    add_rolls(&mut [0; 6], 0, n, 1.0, &mut rolls);
    rolls
}

/// Fills in the counts from `face` onwards. `p` is the probability built up so far: each count `k`
/// contributes (1/6)^k times the ways to choose which `k` of the `left` dice show that face.
fn add_rolls(
    counts: &mut [u8; 6],
    face: usize,
    left: u8,
    p: f64,
    rolls: &mut Vec<(DiceCounts, f64)>,
) {
    if face == 5 {
        counts[5] = left;
        rolls.push((DiceCounts(*counts), p / 6f64.powi(i32::from(left))));
        return;
    }
    let mut p = p;
    for count in 0..=left {
        counts[face] = count;
        add_rolls(counts, face + 1, left - count, p, rolls);
        p *= f64::from(left - count) / f64::from(count + 1) / 6.0;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gf_core::GameSeed;

    use super::*;

    fn probability(faces: &[u8]) -> f64 {
        let wanted = DiceCounts::from_faces(faces);
        let rolls = all_rolls(faces.len() as u8);
        rolls
            .iter()
            .find(|(counts, _)| *counts == wanted)
            .unwrap()
            .1
    }

    #[test]
    fn all_rolls_lists_every_distinct_roll() {
        for (n, expected) in (1..=6).zip([6, 21, 56, 126, 252, 462]) {
            let rolls = all_rolls(n);
            assert_eq!(rolls.len(), expected, "{n} dice");
            let total: f64 = rolls.iter().map(|(_, p)| p).sum();
            assert!((total - 1.0).abs() < 1e-12, "{n} dice sum to {total}");
            assert!(rolls.iter().all(|(counts, _)| counts.total() == n));
        }
    }

    #[test]
    fn known_probabilities() {
        assert!((probability(&[4; 6]) - 1.0 / 46_656.0).abs() < 1e-15);
        assert!((probability(&[1, 2, 3, 4, 5, 6]) - 720.0 / 46_656.0).abs() < 1e-15);
    }

    #[test]
    fn roll_matches_all_rolls() {
        const ROLLS: u32 = 600_000;
        let mut rng = GameSeed { run: 5, game: 0 }.chance_rng();
        let mut seen: HashMap<DiceCounts, u32> = HashMap::new();
        for _ in 0..ROLLS {
            *seen.entry(roll(2, &mut rng)).or_default() += 1;
        }
        for (counts, p) in all_rolls(2) {
            let frequency = f64::from(seen[&counts]) / f64::from(ROLLS);
            assert!(
                (frequency - p).abs() < 0.003,
                "{counts:?}: {frequency} vs {p}"
            );
        }
    }

    /// Fails if a change to the random libraries would make recorded seeds play out differently.
    #[test]
    fn golden_roll() {
        let mut rng = GameSeed { run: 1, game: 0 }.chance_rng();
        let rolls: Vec<[u8; 6]> = (0..5).map(|_| roll(6, &mut rng).0).collect();
        assert_eq!(
            rolls,
            [
                [1, 1, 1, 2, 0, 1],
                [0, 2, 1, 0, 2, 1],
                [2, 0, 2, 0, 1, 1],
                [1, 1, 1, 1, 1, 1],
                [1, 1, 2, 0, 0, 2],
            ]
        );
    }
}
