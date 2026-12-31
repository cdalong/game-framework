use std::sync::LazyLock;

use gf_games::cribbage::TARGET;

use super::counting::{FOURS, FourRanks};

const PAIRS: usize = 91;
const SCORES: usize = TARGET as usize;

/// What the bots know from playing against themselves. The first index of each table is 1 for the
/// dealer and 0 for the other player.
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    /// Average points in the crib, for each pair of ranks thrown.
    pub(super) crib: [[f32; PAIRS]; 2],
    /// Average points in the card play for each four ranks kept: the player's, then the other's.
    pub(super) pegs: [Vec<[f32; 2]>; 2],
    /// How often a card of each rank is kept rather than thrown.
    pub(super) kept: [[f32; 13]; 2],
    pub(super) board: Board,
}

/// The chance of winning from every pair of scores.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// The dealer's chance before the cards are dealt, by the dealer's score, then the other's.
    pub(super) dealer: Vec<f32>,
}

static SAVED: LazyLock<Tables> = LazyLock::new(|| {
    Tables::from_bytes(include_bytes!("tables.bin")).expect("the saved tables have the right size")
});

fn pair(a: u8, b: u8) -> usize {
    let (low, high) = (usize::from(a.min(b)), usize::from(a.max(b)));
    high * (high + 1) / 2 + low
}

impl Board {
    /// Scores have to be below 121.
    pub fn dealer_wins(&self, dealer: u8, other: u8) -> f64 {
        f64::from(self.dealer[usize::from(dealer) * SCORES + usize::from(other)])
    }
}

impl Tables {
    /// The tables that `cribbage-tables` made.
    pub fn saved() -> &'static Self {
        &SAVED
    }

    /// Tables that know nothing, for training to start from.
    pub(super) fn blank() -> Self {
        Self {
            crib: [[0.0; PAIRS]; 2],
            pegs: [vec![[0.0; 2]; FOURS], vec![[0.0; 2]; FOURS]],
            kept: [[1.0; 13]; 2],
            board: Board {
                dealer: vec![0.5; SCORES * SCORES],
            },
        }
    }

    /// Average points in a crib that these two ranks were thrown to.
    pub fn crib(&self, dealer: bool, a: u8, b: u8) -> f64 {
        f64::from(self.crib[usize::from(dealer)][pair(a, b)])
    }

    pub(super) fn crib_mut(&mut self, dealer: bool, a: u8, b: u8) -> &mut f32 {
        &mut self.crib[usize::from(dealer)][pair(a, b)]
    }

    /// Average points in the card play for a player who kept these ranks, and for the other.
    pub fn pegs(&self, dealer: bool, four: FourRanks) -> [f64; 2] {
        self.pegs[usize::from(dealer)][four.index()].map(f64::from)
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    fn numbers(&mut self) -> impl Iterator<Item = &mut f32> {
        let crib = self.crib.iter_mut().flatten();
        let pegs = self.pegs.iter_mut().flatten().flatten();
        let kept = self.kept.iter_mut().flatten();
        crib.chain(pegs).chain(kept).chain(&mut self.board.dealer)
    }

    /// Every number in order, four bytes each.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut copy = self.clone();
        copy.numbers().flat_map(|n| n.to_le_bytes()).collect()
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut tables = Self::blank();
        let (numbers, rest) = bytes.as_chunks();
        if !rest.is_empty() || tables.numbers().count() != numbers.len() {
            return None;
        }
        for (number, bytes) in tables.numbers().zip(numbers) {
            *number = f32::from_le_bytes(*bytes);
        }
        Some(tables)
    }
}
