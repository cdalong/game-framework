use gf_core::Seat;

use super::scoring::{peg, pips};

const LIMIT: u8 = 31;

/// The card play after the throw: whose turn it is, and the points for each card. Suits don't
/// matter here, so cards are ranks, from 0 for an ace to 12 for a king. Small and quick to copy,
/// for searching.
#[derive(Clone, Copy, Debug)]
pub struct Pegging {
    /// Each player's cards that are still to be played, at the front.
    hands: [[u8; 4]; 2],
    left: [u8; 2],
    /// The cards of this count.
    pile: [u8; 8],
    piled: u8,
    count: u8,
    turn: Seat,
}

impl Pegging {
    /// `leader` plays first, which is the player who isn't dealing.
    pub fn new(hands: [[u8; 4]; 2], leader: Seat) -> Self {
        Self {
            hands,
            left: [4; 2],
            pile: [0; 8],
            piled: 0,
            count: 0,
            turn: leader,
        }
    }

    /// Whose turn it is, or `None` when every card has been played.
    pub fn turn(&self) -> Option<Seat> {
        (self.left != [0; 2]).then_some(self.turn)
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    /// The cards of this count, in the order they were played.
    pub fn pile(&self) -> &[u8] {
        &self.pile[..usize::from(self.piled)]
    }

    /// The cards that `seat` has still to play.
    pub fn hand(&self, seat: Seat) -> &[u8] {
        &self.hands[seat][..usize::from(self.left[seat])]
    }

    pub fn fits(&self, rank: u8) -> bool {
        self.count + pips(rank) <= LIMIT
    }

    /// What the player whose turn it is may play. Never empty while there are cards left.
    pub fn playable(&self) -> Vec<u8> {
        let hand = self.hand(self.turn).iter().copied();
        hand.filter(|rank| self.fits(*rank)).collect()
    }

    fn can_go(&self, seat: Seat) -> bool {
        self.hand(seat).iter().any(|rank| self.fits(*rank))
    }

    /// Plays a card for the player whose turn it is, and returns their points for it, with the one
    /// for a go or the last card.
    pub fn play(&mut self, rank: u8) -> u8 {
        let me = self.turn;
        let place = self.hand(me).iter().position(|r| *r == rank);
        let place = place.expect("the card is in the hand");
        assert!(self.fits(rank), "the card would go past {LIMIT}");
        let mut points = peg(self.pile(), rank).total();

        self.left[me] -= 1;
        self.hands[me].swap(place, usize::from(self.left[me]));
        self.pile[usize::from(self.piled)] = rank;
        self.piled += 1;
        self.count += pips(rank);

        let other = 1 - me;
        if self.can_go(other) {
            self.turn = other;
        } else if !self.can_go(me) {
            if self.count != LIMIT {
                points += 1;
            }
            self.piled = 0;
            self.count = 0;
            self.turn = if self.left[other] > 0 { other } else { me };
        }
        points
    }
}
