use gf_components::cards::Card;
use gf_core::{GameRng, Strategy};
use gf_games::cribbage::{Cribbage, CribbageAction, CribbageView, peg, pips};

use super::counting::FourRanks;
use super::tables::Tables;

/// Plays for the most points on average, without looking at the score.
pub struct Expert {
    tables: &'static Tables,
}

impl Expert {
    pub fn new() -> Self {
        Self {
            tables: Tables::saved(),
        }
    }
}

impl Default for Expert {
    fn default() -> Self {
        Self::new()
    }
}

/// Every way to throw two of six cards: the two thrown, then the four kept.
pub(super) fn throws(six: &[Card; 6]) -> impl Iterator<Item = ([Card; 2], [Card; 4])> {
    (0..6).flat_map(move |a| {
        (a + 1..6).map(move |b| {
            let mut kept = (0..6).filter(|i| *i != a && *i != b).map(|i| six[i]);
            let kept = std::array::from_fn(|_| kept.next().expect("four are kept"));
            ([six[a], six[b]], kept)
        })
    })
}

/// The pair that leaves the most points on average, counting the hand, the crib and the card play.
pub fn expert_throw(tables: &Tables, six: &[Card; 6], dealer: bool) -> [Card; 2] {
    let mut unseen = [4_u8; 13];
    let mut suits = [13_u8; 4];
    for card in six {
        unseen[usize::from(card.rank())] -= 1;
        suits[usize::from(card.suit())] -= 1;
    }
    let mut best = (f64::MIN, [six[0], six[1]]);
    for (thrown, kept) in throws(six) {
        let four = FourRanks::new(kept.map(Card::rank));
        let points: u32 = (0..13)
            .map(|rank| u32::from(unseen[usize::from(rank)]) * u32::from(four.points(rank)))
            .sum();
        let mut extra = 0;
        let suit = kept[0].suit();
        if kept.iter().all(|card| card.suit() == suit) {
            extra += 4 * 46 + u32::from(suits[usize::from(suit)]);
        }
        for jack in kept.iter().filter(|card| card.rank() == 10) {
            extra += u32::from(suits[usize::from(jack.suit())]);
        }
        let hand = f64::from(points + extra) / 46.0;
        let crib = tables.crib(dealer, thrown[0].rank(), thrown[1].rank());
        let [mine, theirs] = tables.pegs(dealer, four);
        let value = hand + if dealer { crib } else { -crib } + mine - theirs;
        if value > best.0 + 1e-9 {
            best = (value, thrown);
        }
    }
    best.1
}

/// How much a point the expert may score on the card after next counts.
const FOLLOW: f64 = 0.5;

/// What a player can see when they have a card to play. Cards are ranks.
#[derive(Clone, Copy, Debug)]
pub struct Sight<'a> {
    /// The cards of this count.
    pub pile: &'a [u8],
    /// The cards the player has still to play.
    pub hand: &'a [u8],
    /// How many cards the other player has still to play.
    pub others: usize,
    /// How many of each rank the player hasn't seen.
    pub unseen: [u8; 13],
    pub dealer: bool,
}

/// The rank with the best [`card_values`].
pub fn expert_card(tables: &Tables, sight: &Sight) -> u8 {
    let mut best = (0, f64::MIN);
    for (card, value) in card_values(tables, sight).into_iter().flatten() {
        // Of equals, the highest card is the hardest to get rid of later.
        if value > best.1 + 1e-9 || (value > best.1 - 1e-9 && card > best.0) {
            best = (card, value);
        }
    }
    best.0
}

/// What each rank that can be played is worth: the points now, less what the other player is likely
/// to score in reply, plus half of what the card after that may bring.
pub(super) fn card_values(tables: &Tables, sight: &Sight) -> [Option<(u8, f64)>; 4] {
    let count: u8 = sight.pile.iter().map(|rank| pips(*rank)).sum();
    // The chance that one hidden card has each rank.
    let kept = &tables.kept[usize::from(!sight.dealer)];
    let mut chance = [0.0; 13];
    let mut total = 0.0;
    for (rank, chance) in chance.iter_mut().enumerate() {
        *chance = f64::from(sight.unseen[rank]) * f64::from(kept[rank]);
        total += *chance;
    }
    let others = sight.others as f64;

    let mut values = [None; 4];
    let mut tried = 0_u16;
    let mut pile = [0; 10];
    let length = sight.pile.len();
    pile[..length].copy_from_slice(sight.pile);
    for (&card, place) in sight.hand.iter().zip(&mut values) {
        let count = count + pips(card);
        if count > 31 || tried & 1 << card != 0 {
            continue;
        }
        tried |= 1 << card;
        let mut value = f64::from(peg(sight.pile, card).total());
        if count < 31 {
            pile[length] = card;
            let mut stuck = 1.0;
            for reply in 0..13_u8 {
                let after = count + pips(reply);
                let share = chance[usize::from(reply)] / total;
                if after > 31 || share == 0.0 || others == 0.0 {
                    continue;
                }
                stuck -= share;
                let holds = (others * share).min(1.0);
                value -= holds * f64::from(peg(&pile[..=length], reply).total());
                pile[length + 1] = reply;
                let next = sight.hand.iter().filter(|next| **next != card);
                let next = next.filter(|next| after + pips(**next) <= 31);
                let next = next.map(|next| peg(&pile[..length + 2], *next).total());
                value += FOLLOW * share * f64::from(next.max().unwrap_or(0));
            }
            // Nobody can follow, so the player gets at least the point for a go.
            value += stuck.max(0.0).powi(sight.others as i32);
        }
        *place = Some((card, value));
    }
    values
}

/// How many of each rank are left once these have been seen.
pub(super) fn unseen(seen: impl IntoIterator<Item = u8>) -> [u8; 13] {
    let mut left = [4_u8; 13];
    for rank in seen {
        left[usize::from(rank)] -= 1;
    }
    left
}

impl Strategy<Cribbage> for Expert {
    fn choose(
        &mut self,
        view: &CribbageView,
        legal: &[CribbageAction],
        _: &mut GameRng,
    ) -> CribbageAction {
        let dealer = view.me == view.dealer;
        if let Ok(six) = view.hand.as_slice().try_into() {
            return CribbageAction::throw(expert_throw(self.tables, six, dealer));
        }
        let theirs = view.plays.iter().filter(|(seat, _)| *seat != view.me);
        let theirs: Vec<Card> = theirs.map(|(_, card)| *card).collect();
        let played = |card: &&Card| !view.plays.contains(&(view.me, **card));
        let hand: Vec<u8> = view.hand.iter().filter(played).map(|c| c.rank()).collect();
        let pile: Vec<u8> = view.pile.iter().map(|card| card.rank()).collect();
        let seen = view.hand.iter().chain(&view.starter).chain(&theirs);
        let rank = expert_card(
            self.tables,
            &Sight {
                pile: &pile,
                hand: &hand,
                others: 4 - theirs.len(),
                unseen: unseen(seen.map(|card| card.rank())),
                dealer,
            },
        );
        let wanted = |action: &&CribbageAction| matches!(action, CribbageAction::Play(card) if card.rank() == rank);
        *legal
            .iter()
            .find(wanted)
            .expect("the expert plays a legal card")
    }
}
