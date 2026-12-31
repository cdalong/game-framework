use gf_components::cards::{Card, deal, pack};
use gf_core::{Game, GameRng, Seat, Turn};
use serde::{Deserialize, Serialize};

use super::pegging::Pegging;
use super::scoring::{JACK, ShowScore, show};

/// The score that wins.
pub const TARGET: u8 = 121;

/// Cribbage for two players. Seat 0 deals first. Points are always counted in full.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cribbage;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CribbageOutcome {
    /// Six cards for each seat.
    Deal([[Card; 6]; 2]),
    Starter(Card),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CribbageAction {
    /// Two cards for the crib, lowest first.
    Throw([Card; 2]),
    Play(Card),
}

impl CribbageAction {
    pub fn throw(mut cards: [Card; 2]) -> Self {
        cards.sort();
        Self::Throw(cards)
    }
}

#[derive(Clone, Debug)]
pub struct CribbageState {
    pub scores: [u8; 2],
    pub dealer: Seat,
    /// Six cards each once dealt, then the four kept. Cards already played stay here.
    pub hands: [Vec<Card>; 2],
    pub thrown: [Option<[Card; 2]>; 2],
    pub starter: Option<Card>,
    /// Every card played in this deal, in order.
    pub plays: Vec<(Seat, Card)>,
    /// The card play, once it has begun.
    pub pegging: Option<Pegging>,
}

/// What one player knows. Two positions that look the same to them have the same view.
#[derive(Clone, Debug)]
pub struct CribbageView {
    pub me: Seat,
    pub dealer: Seat,
    pub scores: [u8; 2],
    /// Six cards before throwing, then the four kept, including those already played.
    pub hand: Vec<Card>,
    pub thrown: Option<[Card; 2]>,
    pub starter: Option<Card>,
    pub plays: Vec<(Seat, Card)>,
    /// The cards of the current count, which are the last of `plays`.
    pub pile: Vec<Card>,
}

/// Who counts what, in order: the non-dealer's hand, the dealer's hand, then the crib.
pub fn count_order(dealer: Seat) -> [(Seat, bool); 3] {
    [(1 - dealer, false), (dealer, false), (dealer, true)]
}

impl CribbageState {
    /// The moment before the cards are dealt.
    pub fn before_deal(scores: [u8; 2], dealer: Seat) -> Self {
        Self {
            scores,
            dealer,
            hands: [Vec::new(), Vec::new()],
            thrown: [None; 2],
            starter: None,
            plays: Vec::new(),
            pegging: None,
        }
    }

    pub fn winner(&self) -> Option<Seat> {
        self.scores.iter().position(|score| *score >= TARGET)
    }

    /// The two hands and the crib, in [`count_order`]. `None` until there is a starter.
    pub fn counts(&self) -> Option<[ShowScore; 3]> {
        let starter = self.starter?;
        let crib = [self.thrown[0]?, self.thrown[1]?].concat();
        Some(count_order(self.dealer).map(|(seat, is_crib)| {
            let cards = if is_crib { &crib } else { &self.hands[seat] };
            let four = cards.as_slice().try_into().expect("four cards are kept");
            show(four, starter, is_crib)
        }))
    }

    fn add(&mut self, seat: Seat, points: u8) {
        if self.winner().is_none() {
            self.scores[seat] = (self.scores[seat] + points).min(TARGET);
        }
    }

    /// The non-dealer throws first.
    fn to_throw(&self) -> Option<Seat> {
        [1 - self.dealer, self.dealer]
            .into_iter()
            .find(|seat| self.thrown[*seat].is_none())
    }
}

impl Game for Cribbage {
    type State = CribbageState;
    type Action = CribbageAction;
    type Outcome = CribbageOutcome;
    type View = CribbageView;

    fn seats(&self) -> usize {
        2
    }

    fn start(&self) -> CribbageState {
        CribbageState::before_deal([0; 2], 0)
    }

    fn turn(&self, s: &CribbageState) -> Turn {
        if s.winner().is_some() {
            return Turn::Over;
        }
        if s.hands[0].is_empty() {
            return Turn::Chance;
        }
        if let Some(seat) = s.to_throw() {
            return Turn::Choose(seat);
        }
        match &s.pegging {
            Some(pegging) => {
                Turn::Choose(pegging.turn().expect("the deal ends with the last card"))
            }
            None => Turn::Chance,
        }
    }

    fn actions(&self, s: &CribbageState) -> Vec<CribbageAction> {
        let Turn::Choose(seat) = self.turn(s) else {
            return Vec::new();
        };
        let hand = &s.hands[seat];
        match &s.pegging {
            None => (0..hand.len())
                .flat_map(|a| (a + 1..hand.len()).map(move |b| (a, b)))
                .map(|(a, b)| CribbageAction::throw([hand[a], hand[b]]))
                .collect(),
            Some(pegging) => hand
                .iter()
                .filter(|card| !s.plays.contains(&(seat, **card)) && pegging.fits(card.rank()))
                .map(|card| CribbageAction::Play(*card))
                .collect(),
        }
    }

    fn apply(&self, s: &mut CribbageState, a: &CribbageAction) {
        let Turn::Choose(seat) = self.turn(s) else {
            panic!("nobody has a choice to make");
        };
        match a {
            CribbageAction::Throw(cards) => {
                s.hands[seat].retain(|card| !cards.contains(card));
                s.thrown[seat] = Some(*cards);
            }
            CribbageAction::Play(card) => {
                let pegging = s.pegging.as_mut().expect("the card play has begun");
                let points = pegging.play(card.rank());
                let ended = pegging.turn().is_none();
                s.plays.push((seat, *card));
                s.add(seat, points);
                if ended {
                    let counts = s.counts().expect("there is a starter");
                    for ((seat, _), count) in count_order(s.dealer).into_iter().zip(counts) {
                        s.add(seat, count.total());
                    }
                    *s = CribbageState::before_deal(s.scores, 1 - s.dealer);
                }
            }
        }
    }

    fn sample(&self, s: &CribbageState, rng: &mut GameRng) -> CribbageOutcome {
        if s.hands[0].is_empty() {
            let cards: [Card; 12] = deal(&[], rng);
            let six = |from| std::array::from_fn(|i| cards[from + i]);
            return CribbageOutcome::Deal([six(0), six(6)]);
        }
        let [starter] = deal(&dealt(s), rng);
        CribbageOutcome::Starter(starter)
    }

    fn outcomes(&self, s: &CribbageState) -> Option<Vec<(CribbageOutcome, f64)>> {
        if s.hands[0].is_empty() {
            return None;
        }
        let dealt = dealt(s);
        let left: Vec<Card> = pack().filter(|card| !dealt.contains(card)).collect();
        let chance = 1.0 / left.len() as f64;
        let starters = left.into_iter().map(CribbageOutcome::Starter);
        Some(starters.map(|starter| (starter, chance)).collect())
    }

    fn resolve(&self, s: &mut CribbageState, o: &CribbageOutcome) {
        match o {
            CribbageOutcome::Deal(hands) => s.hands = hands.map(Vec::from),
            CribbageOutcome::Starter(starter) => {
                s.starter = Some(*starter);
                let ranks = |seat: Seat| std::array::from_fn(|i| s.hands[seat][i].rank());
                s.pegging = Some(Pegging::new([ranks(0), ranks(1)], 1 - s.dealer));
                if starter.rank() == JACK {
                    s.add(s.dealer, 2);
                }
            }
        }
    }

    fn view(&self, s: &CribbageState, seat: Seat) -> CribbageView {
        let piled = s.pegging.map_or(0, |pegging| pegging.pile().len());
        CribbageView {
            me: seat,
            dealer: s.dealer,
            scores: s.scores,
            hand: s.hands[seat].clone(),
            thrown: s.thrown[seat],
            starter: s.starter,
            plays: s.plays.clone(),
            pile: s.plays[s.plays.len() - piled..]
                .iter()
                .map(|(_, card)| *card)
                .collect(),
        }
    }

    fn result(&self, s: &CribbageState) -> Option<Vec<f64>> {
        let winner = s.winner()?;
        Some((0..2).map(|seat| f64::from(seat == winner)).collect())
    }

    /// Described for the player with the choice.
    fn fields(&self, s: &CribbageState) -> Vec<(&'static str, f64)> {
        let seat = match self.turn(s) {
            Turn::Choose(seat) => seat,
            _ => s.dealer,
        };
        vec![
            ("score", f64::from(s.scores[seat])),
            ("opponent_score", f64::from(s.scores[1 - seat])),
            ("dealer", f64::from(seat == s.dealer)),
            ("count", f64::from(s.pegging.map_or(0, |p| p.count()))),
            ("cards_played", s.plays.len() as f64),
        ]
    }
}

fn dealt(s: &CribbageState) -> Vec<Card> {
    let thrown = s.thrown.iter().flatten().flatten();
    s.hands.iter().flatten().chain(thrown).copied().collect()
}
