use gf_components::cards::Card;

/// What a card counts towards 15 and 31.
pub fn pips(rank: u8) -> u8 {
    (rank + 1).min(10)
}

/// The points in a hand or crib, by what they are for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowScore {
    pub fifteens: u8,
    pub pairs: u8,
    pub runs: u8,
    pub flush: u8,
    /// One for the jack of the starter's suit.
    pub nobs: u8,
}

impl ShowScore {
    pub fn total(&self) -> u8 {
        self.fifteens + self.pairs + self.runs + self.flush + self.nobs
    }
}

/// Counts four cards with the starter. In a crib, only a flush of all five cards scores.
pub fn show(four: &[Card; 4], starter: Card, crib: bool) -> ShowScore {
    let mut counts = [0_u8; 13];
    // How many ways each total can be made, from 0 to 50.
    let mut ways = [0_u8; 51];
    ways[0] = 1;
    for card in four.iter().chain([&starter]) {
        counts[usize::from(card.rank())] += 1;
        let value = usize::from(pips(card.rank()));
        for total in (value..ways.len()).rev() {
            ways[total] += ways[total - value];
        }
    }

    let mut runs = 0;
    let (mut length, mut copies) = (0, 1);
    for count in counts.iter().chain([&0]) {
        if *count > 0 {
            length += 1;
            copies *= count;
        } else {
            if length >= 3 {
                runs += length * copies;
            }
            (length, copies) = (0, 1);
        }
    }

    let suit = starter.suit();
    let same_suit = four.iter().all(|card| card.suit() == four[0].suit());
    let flush = match (same_suit, suit == four[0].suit()) {
        (true, true) => 5,
        (true, false) if !crib => 4,
        _ => 0,
    };
    ShowScore {
        fifteens: 2 * ways[15],
        pairs: counts.iter().map(|n| n * n.saturating_sub(1)).sum(),
        runs,
        flush,
        nobs: u8::from(four.contains(&Card::new(JACK, suit))),
    }
}

pub(super) const JACK: u8 = 10;

/// The points for playing a card, by what they are for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PegScore {
    pub fifteen: u8,
    pub thirty_one: u8,
    pub pairs: u8,
    pub run: u8,
}

impl PegScore {
    pub fn total(&self) -> u8 {
        self.fifteen + self.thirty_one + self.pairs + self.run
    }
}

/// Scores a card of rank `card` played after the ranks in `before`, the cards of this count.
pub fn peg(before: &[u8], card: u8) -> PegScore {
    let count = before.iter().map(|r| pips(*r)).sum::<u8>() + pips(card);
    let same = before.iter().rev().take_while(|r| **r == card).count() as u8;

    let mut run = 0;
    let (mut seen, mut low, mut high) = (1_u16 << card, card, card);
    for (length, rank) in (2..).zip(before.iter().rev()) {
        if seen & 1 << rank != 0 {
            break;
        }
        seen |= 1 << rank;
        (low, high) = (low.min(*rank), high.max(*rank));
        if length >= 3 && high - low + 1 == length {
            run = length;
        }
    }
    PegScore {
        fifteen: if count == 15 { 2 } else { 0 },
        thirty_one: if count == 31 { 2 } else { 0 },
        pairs: same * (same + 1),
        run,
    }
}
