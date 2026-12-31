//! A standard pack of 52 playing cards.

use std::fmt;
use std::str::FromStr;

use gf_core::GameRng;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const RANKS: &[u8; 13] = b"A23456789TJQK";
const SUITS: &[u8; 4] = b"CDHS";

/// One card. Its name is a rank and a suit, such as `TH` for the ten of hearts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Card(u8);

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{0:?} is not a card. A card is a rank and a suit, such as 5H or TS")]
pub struct CardError(String);

impl Card {
    /// `rank` is 0 for an ace up to 12 for a king, and `suit` is 0 to 3.
    pub fn new(rank: u8, suit: u8) -> Self {
        assert!(
            rank < 13 && suit < 4,
            "no card has rank {rank}, suit {suit}"
        );
        Self(rank * 4 + suit)
    }

    /// 0 for an ace up to 12 for a king.
    pub fn rank(self) -> u8 {
        self.0 / 4
    }

    pub fn suit(self) -> u8 {
        self.0 % 4
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rank = RANKS[usize::from(self.rank())];
        let suit = SUITS[usize::from(self.suit())];
        write!(f, "{}{}", char::from(rank), char::from(suit))
    }
}

impl FromStr for Card {
    type Err = CardError;

    fn from_str(name: &str) -> Result<Self, CardError> {
        let place = |names: &[u8], name| names.iter().position(|n| *n == name);
        let card = match *name.as_bytes() {
            [rank, suit] => place(RANKS, rank).zip(place(SUITS, suit)),
            _ => None,
        };
        card.map(|(rank, suit)| Self::new(rank as u8, suit as u8))
            .ok_or_else(|| CardError(name.into()))
    }
}

impl TryFrom<String> for Card {
    type Error = CardError;

    fn try_from(name: String) -> Result<Self, CardError> {
        name.parse()
    }
}

impl From<Card> for String {
    fn from(card: Card) -> Self {
        card.to_string()
    }
}

/// All 52 cards, lowest rank first.
pub fn pack() -> impl Iterator<Item = Card> {
    (0..52).map(Card)
}

/// Deals `N` cards at random from the pack without the ones in `seen`.
pub fn deal<const N: usize>(seen: &[Card], rng: &mut GameRng) -> [Card; N] {
    let mut left = [Card(0); 52];
    let mut count = 0;
    for card in pack().filter(|card| !seen.contains(card)) {
        left[count] = card;
        count += 1;
    }
    assert!(count >= N, "only {count} cards are left");
    std::array::from_fn(|dealt| {
        let place = rng.random_range(dealt..count);
        left.swap(dealt, place);
        left[dealt]
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gf_core::GameSeed;

    use super::*;

    #[test]
    fn every_card_reads_back_from_its_name() {
        let names: HashSet<String> = pack().map(|card| card.to_string()).collect();
        assert_eq!(names.len(), 52);
        for card in pack() {
            assert_eq!(card.to_string().parse(), Ok(card));
        }
        let card: Card = "TH".parse().unwrap();
        assert_eq!((card.rank(), card.suit()), (9, 2));
        assert_eq!(card, Card::new(9, 2));
    }

    #[test]
    fn other_names_are_refused() {
        for name in ["", "5", "1H", "5X", "5HH", "10H", "5h"] {
            assert!(name.parse::<Card>().is_err(), "{name}");
        }
    }

    #[test]
    fn dealt_cards_are_different_and_leave_out_the_ones_seen() {
        let seen: Vec<Card> = pack().take(40).collect();
        let mut rng = GameSeed { run: 3, game: 0 }.chance_rng();
        let mut first = HashSet::new();
        for _ in 0..500 {
            let cards: [Card; 12] = deal(&seen, &mut rng);
            first.insert(cards[0]);
            let all: HashSet<Card> = cards.into_iter().chain(seen.iter().copied()).collect();
            assert_eq!(all.len(), 52);
        }
        assert_eq!(first.len(), 12, "any card can come first");
    }
}
