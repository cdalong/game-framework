use std::collections::HashSet;

use gf_components::cards::Card;
use gf_core::{Game, Seat, Turn};
use gf_games::cribbage::{
    Cribbage, CribbageAction, CribbageOutcome, CribbageState, PegScore, ShowScore, TARGET,
    count_order, peg, pips,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One deal, as the page holds it. Everything else about the game follows from this.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deal {
    /// Before the deal.
    pub scores: [u8; 2],
    pub dealer: Seat,
    /// All six cards each.
    pub hands: [[Card; 6]; 2],
    pub thrown: [Option<[Card; 2]>; 2],
    pub starter: Option<Card>,
    pub plays: Vec<Card>,
}

/// The page shows these as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("That deal can’t happen")]
pub struct Impossible;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Throw,
    Cut,
    Play,
    Counted,
    Over,
}

/// A card played.
#[derive(Clone, Debug, Serialize)]
pub struct Played {
    seat: Seat,
    card: Card,
    count: u8,
    points: u8,
    /// What the points were for.
    #[serde(rename = "for")]
    reasons: Vec<String>,
    /// Whether the count starts again after it.
    ends: bool,
}

/// A hand or crib, counted.
#[derive(Clone, Debug, Serialize)]
pub struct Counted {
    seat: Seat,
    #[serde(rename = "crib")]
    is_crib: bool,
    cards: Vec<Card>,
    parts: Vec<(&'static str, u8)>,
    points: u8,
}

/// Where a deal stands.
pub struct Table {
    /// The position in the engine, or the one before the last card if every card is played.
    pub state: CribbageState,
    pub scores: [u8; 2],
    pub log: Vec<Played>,
    /// Hands counted before anyone won.
    pub counts: Vec<Counted>,
    finished: bool,
}

impl Table {
    /// Replays a deal from its start, by the rules.
    pub fn new(deal: &Deal) -> Result<Self, Impossible> {
        let cards = deal.hands.iter().flatten().chain(&deal.starter);
        let distinct: HashSet<&Card> = cards.clone().collect();
        let possible = deal.dealer < 2
            && deal.scores.iter().all(|score| *score < TARGET)
            && distinct.len() == cards.count();
        if !possible {
            return Err(Impossible);
        }
        let mut table = Self {
            state: CribbageState::before_deal(deal.scores, deal.dealer),
            scores: deal.scores,
            log: Vec::new(),
            counts: Vec::new(),
            finished: false,
        };
        Cribbage.resolve(&mut table.state, &CribbageOutcome::Deal(deal.hands));
        let throws = [1 - deal.dealer, deal.dealer].map(|seat| deal.thrown[seat]);
        if throws[0].is_none() && throws[1].is_some() {
            return Err(Impossible);
        }
        for thrown in throws.into_iter().flatten() {
            table.act(&CribbageAction::throw(thrown))?;
        }
        if let Some(starter) = deal.starter {
            if Cribbage.turn(&table.state) != Turn::Chance {
                return Err(Impossible);
            }
            Cribbage.resolve(&mut table.state, &CribbageOutcome::Starter(starter));
            table.scores = table.state.scores;
        }
        for card in &deal.plays {
            table.act(&CribbageAction::Play(*card))?;
        }
        Ok(table)
    }

    pub fn act(&mut self, action: &CribbageAction) -> Result<(), Impossible> {
        if self.finished || !Cribbage.actions(&self.state).contains(action) {
            return Err(Impossible);
        }
        let before = self.state.clone();
        Cribbage.apply(&mut self.state, action);
        self.scores = self.state.scores;
        if let CribbageAction::Play(card) = action {
            self.log.push(Played::new(&before, *card));
            if self.log.len() == 8 {
                self.finished = true;
                self.count(before);
            }
        }
        Ok(())
    }

    /// Lists what was counted after the last card, stopping when someone wins.
    fn count(&mut self, before: CribbageState) {
        let last = self.log.last().expect("the last card was just played");
        let mut scores = before.scores;
        scores[last.seat] += last.points;
        let counts = before.counts().expect("every card has been played");
        for ((seat, is_crib), score) in count_order(before.dealer).into_iter().zip(counts) {
            if scores.iter().any(|score| *score >= TARGET) {
                break;
            }
            let crib = before.thrown.iter().flatten().flatten().copied();
            scores[seat] += score.total();
            self.counts.push(Counted {
                seat,
                is_crib,
                cards: if is_crib {
                    crib.collect()
                } else {
                    before.hands[seat].clone()
                },
                parts: parts(&score),
                points: score.total(),
            });
        }
        self.state = before;
    }

    pub fn winner(&self) -> Option<Seat> {
        self.scores.iter().position(|score| *score >= TARGET)
    }

    pub fn phase(&self) -> Phase {
        if self.winner().is_some() {
            return Phase::Over;
        }
        if self.finished {
            return Phase::Counted;
        }
        match Cribbage.turn(&self.state) {
            Turn::Choose(_) if self.state.pegging.is_some() => Phase::Play,
            Turn::Choose(_) => Phase::Throw,
            _ => Phase::Cut,
        }
    }

    /// Who has a choice to make.
    pub fn turn(&self) -> Option<Seat> {
        match Cribbage.turn(&self.state) {
            Turn::Choose(seat) if matches!(self.phase(), Phase::Throw | Phase::Play) => Some(seat),
            _ => None,
        }
    }

    /// The cards each player has still to throw or play.
    pub fn left(&self) -> [Vec<Card>; 2] {
        let played = |card: &Card| self.log.iter().any(|played| played.card == *card);
        [0, 1].map(|seat: Seat| {
            let hand = self.state.hands[seat].iter().copied();
            hand.filter(|card| !played(card)).collect()
        })
    }

    /// The cards of the current count.
    pub fn pile(&self) -> Vec<Card> {
        let since = self.log.iter().rposition(|played| played.ends);
        let current = &self.log[since.map_or(0, |index| index + 1)..];
        current.iter().map(|played| played.card).collect()
    }
}

impl Played {
    fn new(before: &CribbageState, card: Card) -> Self {
        let mut pegging = before.pegging.expect("the card play has begun");
        let seat = pegging.turn().expect("someone can play");
        let score = peg(pegging.pile(), card.rank());
        let count = pegging.count() + pips(card.rank());
        let points = pegging.play(card.rank());
        let mut reasons = reasons(&score);
        if points > score.total() {
            let last = pegging.turn().is_none();
            reasons.push(if last { "last card" } else { "go" }.into());
        }
        Self {
            seat,
            card,
            count,
            points,
            reasons,
            ends: pegging.pile().is_empty(),
        }
    }
}

fn reasons(score: &PegScore) -> Vec<String> {
    let mut reasons = Vec::new();
    if score.fifteen > 0 {
        reasons.push("fifteen".into());
    }
    if score.thirty_one > 0 {
        reasons.push("thirty-one".into());
    }
    match score.pairs {
        0 => {}
        2 => reasons.push("a pair".into()),
        6 => reasons.push("three of a kind".into()),
        _ => reasons.push("four of a kind".into()),
    }
    if score.run > 0 {
        reasons.push(format!("a run of {}", score.run));
    }
    reasons
}

fn parts(score: &ShowScore) -> Vec<(&'static str, u8)> {
    let parts = [
        ("Fifteens", score.fifteens),
        ("Pairs", score.pairs),
        ("Runs", score.runs),
        ("Flush", score.flush),
        ("Jack of the starter’s suit", score.nobs),
    ];
    parts
        .into_iter()
        .filter(|(_, points)| *points > 0)
        .collect()
}
