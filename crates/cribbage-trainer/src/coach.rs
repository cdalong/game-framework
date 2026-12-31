use gf_components::cards::{Card, deal as deal_cards};
use gf_core::{Game, GameRng, GameSeed, Seat};
use gf_games::cribbage::{Cribbage, CribbageAction, CribbageOutcome, pips};
use gf_strategies::cribbage::{CardAdvice, Tables, ThrowAdvice, advise_card, advise_throw};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::table::{Counted, Deal, Impossible, Phase, Played, Table};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Request {
    /// Deals new hands. The same seed always gives the same cards.
    Deal {
        scores: [u8; 2],
        dealer: Seat,
        seed: [u32; 2],
        /// Six cards for the first player, instead of random ones.
        #[serde(default)]
        hand: Option<[Card; 6]>,
    },
    /// Where a deal stands.
    Look { deal: Deal },
    /// Turns up the starter.
    Cut { deal: Deal, seed: [u32; 2] },
    /// Throws two cards or plays one, for the player whose turn it is.
    Act { deal: Deal, action: Action },
    /// Deals the next hands, once a deal has been counted.
    Next { deal: Deal, seed: [u32; 2] },
    /// What each choice is worth to the player whose turn it is. `hands` is how many hands to
    /// draw for the other player.
    Advise { deal: Deal, hands: usize },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Throw([Card; 2]),
    Play(Card),
}

#[derive(Serialize)]
struct Position {
    deal: Deal,
    phase: Phase,
    turn: Option<Seat>,
    scores: [u8; 2],
    winner: Option<Seat>,
    left: [Vec<Card>; 2],
    count: u8,
    pile: Vec<Card>,
    log: Vec<Played>,
    counts: Vec<Counted>,
}

/// Choices, best first.
#[derive(Serialize)]
struct Advice {
    choices: Vec<Choice>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Choice {
    Throw {
        throw: [Card; 2],
        win: f64,
        hand: Hand,
        crib: Chances,
        my_crib: bool,
        /// Average points in the card play, for the player and the other.
        pegs: [f64; 2],
    },
    Play {
        play: Card,
        win: f64,
        points: u8,
        pegs: [f64; 2],
        replies: Vec<Reply>,
    },
}

#[derive(Serialize)]
struct Chances {
    average: f64,
    /// The chance of each number of points, from 0 to 29.
    chances: Vec<f64>,
}

#[derive(Serialize)]
struct Hand {
    #[serde(flatten)]
    chances: Chances,
    /// Points with a starter of each rank.
    starters: [u8; 13],
}

#[derive(Serialize)]
struct Reply {
    rank: char,
    chance: f64,
    points: u8,
}

#[derive(Debug, Error)]
enum RequestError {
    #[error(transparent)]
    Unreadable(#[from] serde_json::Error),
    #[error(transparent)]
    Impossible(#[from] Impossible),
    #[error("Pick six different cards")]
    SameCard,
    #[error("That isn’t allowed here")]
    NotAllowed,
    #[error("Nobody has a choice to make")]
    NoChoice,
}

/// Answers a request in JSON. A request that makes no sense gets `{"error": "..."}`.
pub fn handle(request: &str) -> String {
    let reply = answer(request).map_or_else(
        |error| serde_json::to_string(&serde_json::json!({ "error": error.to_string() })),
        |reply| serde_json::to_string(&reply),
    );
    reply.expect("replies are plain data")
}

#[derive(Serialize)]
#[serde(untagged)]
enum Answer {
    Position(Box<Position>),
    Advice(Advice),
}

fn answer(request: &str) -> Result<Answer, RequestError> {
    let position = |deal| look(deal).map(|position| Answer::Position(Box::new(position)));
    match serde_json::from_str(request)? {
        Request::Deal {
            scores,
            dealer,
            seed,
            hand,
        } => position(new_deal(scores, dealer, seed, hand)?),
        Request::Look { deal } => position(deal),
        Request::Cut { mut deal, seed } => {
            let table = Table::new(&deal)?;
            if table.phase() != Phase::Cut {
                return Err(RequestError::NotAllowed);
            }
            let outcome = Cribbage.sample(&table.state, &mut generator(seed));
            if let CribbageOutcome::Starter(card) = outcome {
                deal.starter = Some(card);
            }
            position(deal)
        }
        Request::Act { mut deal, action } => {
            let mut table = Table::new(&deal)?;
            let seat = table.turn().ok_or(RequestError::NotAllowed)?;
            let action = match action {
                Action::Throw(cards) => CribbageAction::throw(cards),
                Action::Play(card) => CribbageAction::Play(card),
            };
            table.act(&action).map_err(|_| RequestError::NotAllowed)?;
            match action {
                CribbageAction::Throw(cards) => deal.thrown[seat] = Some(cards),
                CribbageAction::Play(card) => deal.plays.push(card),
            }
            position(deal)
        }
        Request::Next { deal, seed } => {
            let table = Table::new(&deal)?;
            if table.phase() != Phase::Counted {
                return Err(RequestError::NotAllowed);
            }
            position(new_deal(table.scores, 1 - deal.dealer, seed, None)?)
        }
        Request::Advise { deal, hands } => advise(&Table::new(&deal)?, hands).map(Answer::Advice),
    }
}

fn generator([run, game]: [u32; 2]) -> GameRng {
    let seed = GameSeed {
        run: run.into(),
        game: game.into(),
    };
    seed.chance_rng()
}

fn new_deal(
    scores: [u8; 2],
    dealer: Seat,
    seed: [u32; 2],
    hand: Option<[Card; 6]>,
) -> Result<Deal, RequestError> {
    let given = hand.as_ref().map_or(&[][..], |hand| &hand[..]);
    if (1..given.len()).any(|i| given[..i].contains(&given[i])) {
        return Err(RequestError::SameCard);
    }
    let cards: [Card; 12] = deal_cards(given, &mut generator(seed));
    let six = |from| std::array::from_fn(|i| cards[from + i]);
    Ok(Deal {
        scores,
        dealer,
        hands: [hand.unwrap_or_else(|| six(6)), six(0)],
        thrown: [None; 2],
        starter: None,
        plays: Vec::new(),
    })
}

fn look(deal: Deal) -> Result<Position, RequestError> {
    let table = Table::new(&deal)?;
    Ok(Position {
        phase: table.phase(),
        turn: table.turn(),
        scores: table.scores,
        winner: table.winner(),
        left: table.left(),
        count: table.pile().iter().map(|card| pips(card.rank())).sum(),
        pile: table.pile(),
        log: table.log,
        counts: table.counts,
        deal,
    })
}

fn advise(table: &Table, hands: usize) -> Result<Advice, RequestError> {
    let seat = table.turn().ok_or(RequestError::NoChoice)?;
    let view = Cribbage.view(&table.state, seat);
    // At least one hand has to be drawn, and too many would never finish.
    let hands = hands.clamp(1, 100_000);
    let choices = if table.phase() == Phase::Throw {
        let advice = advise_throw(Tables::saved(), &view, hands);
        advice
            .into_iter()
            .map(|a| throw_choice(a, seat == view.dealer))
            .collect()
    } else {
        let advice = advise_card(Tables::saved(), &view, hands);
        advice.into_iter().map(card_choice).collect()
    };
    Ok(Advice { choices })
}

fn chances(chances: Vec<f64>) -> Chances {
    let average = (0..)
        .zip(&chances)
        .map(|(points, chance)| f64::from(points) * chance)
        .sum();
    Chances { average, chances }
}

fn throw_choice(advice: ThrowAdvice, my_crib: bool) -> Choice {
    Choice::Throw {
        throw: advice.thrown,
        win: advice.win,
        hand: Hand {
            chances: chances(advice.hand),
            starters: advice.starters,
        },
        crib: chances(advice.crib),
        my_crib,
        pegs: advice.pegs,
    }
}

fn card_choice(advice: CardAdvice) -> Choice {
    let rank = |rank| Card::new(rank, 0).to_string().remove(0);
    let replies = advice.replies.into_iter().map(|reply| Reply {
        rank: rank(reply.rank),
        chance: reply.chance,
        points: reply.points,
    });
    Choice::Play {
        play: advice.card,
        win: advice.win,
        points: advice.points,
        pegs: advice.pegs,
        replies: replies.collect(),
    }
}
