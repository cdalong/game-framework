use std::collections::BTreeMap;

use gf_components::cards::{Card, deal, pack};
use gf_core::{GameRng, GameSeed, Seat, Strategy};
use gf_games::cribbage::{Cribbage, CribbageAction, CribbageView, Pegging, TARGET};
use rand::RngExt;

use super::counting::FourRanks;
use super::expert::{Sight, card_values, expert_throw, throws, unseen};
use super::tables::{Board, Tables};
use super::train::{play_out, split};

const JACK: u8 = 10;
/// Most points in a hand, which is also the most in a crib.
const MOST: usize = 29;
/// How many points worse a card has to look before the other player is about a third as likely to
/// play it. They aren't taken to be a perfect copy of the expert, because advice that relies on
/// that would only suit one opponent.
const LEEWAY: f64 = 0.4;
/// Cards less likely than this are ignored.
const UNLIKELY: f64 = 0.05;

/// One way to throw, and what is behind its chance of winning.
#[derive(Clone, Debug)]
pub struct ThrowAdvice {
    pub thrown: [Card; 2],
    /// The chance of winning the game.
    pub win: f64,
    /// The chance of each number of points in the hand, over every starter.
    pub hand: Vec<f64>,
    /// The hand's points with a starter of each rank, before any extra for its suit.
    pub starters: [u8; 13],
    /// The chance of each number of points in the crib, whoever it belongs to.
    pub crib: Vec<f64>,
    /// Average points in the card play, for the player and for the other.
    pub pegs: [f64; 2],
}

/// One card to play, and what is behind its chance of winning.
#[derive(Clone, Debug)]
pub struct CardAdvice {
    pub card: Card,
    /// Points for the card itself. One for a go is left out when it isn't certain.
    pub points: u8,
    /// The chance of winning the game.
    pub win: f64,
    /// Average points from here to the end of the card play, for the player and for the other.
    pub pegs: [f64; 2],
    /// What the other player may do next, most likely first. Empty if they never play next. Their
    /// chances fall short of 1 by the chance that the player goes on first.
    pub replies: Vec<Reply>,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub rank: u8,
    pub chance: f64,
    pub points: u8,
}

/// Four cards ready to be counted with many starters.
#[derive(Clone, Copy)]
struct Four {
    ranks: FourRanks,
    /// The suit they all share.
    flush: Option<u8>,
    /// One bit for each suit that has a jack.
    jacks: u8,
    crib: bool,
}

impl Four {
    fn new(cards: [Card; 4], crib: bool) -> Self {
        let suit = cards[0].suit();
        let jacks = cards.iter().filter(|card| card.rank() == JACK);
        Self {
            ranks: FourRanks::new(cards.map(Card::rank)),
            flush: cards.iter().all(|card| card.suit() == suit).then_some(suit),
            jacks: jacks.fold(0, |bits, card| bits | 1 << card.suit()),
            crib,
        }
    }

    fn points(&self, starter: Card) -> u8 {
        let flush = match self.flush {
            Some(suit) if suit == starter.suit() => 5,
            Some(_) if !self.crib => 4,
            _ => 0,
        };
        self.ranks.points(starter.rank()) + flush + (self.jacks >> starter.suit() & 1)
    }
}

/// The chance that the dealer wins, once the card play is over and the hands are to be counted.
/// Scores and hands are the non-dealer's, then the dealer's.
fn dealer_wins(board: &Board, scores: [u8; 2], hands: [u8; 2], crib: u8) -> f64 {
    let other = scores[0] + hands[0];
    let dealer = scores[1] + hands[1] + crib;
    if other >= TARGET {
        0.0
    } else if dealer >= TARGET {
        1.0
    } else {
        // The other player deals next.
        1.0 - board.dealer_wins(other, dealer)
    }
}

/// The same position always gets the same advice.
fn generator() -> GameRng {
    GameSeed { run: 0, game: 0 }.chance_rng()
}

/// Every throw, best first. `samples` is how many hands to draw for the other player, and each
/// is met with every starter.
pub fn advise_throw(tables: &Tables, view: &CribbageView, samples: usize) -> Vec<ThrowAdvice> {
    struct Tried {
        thrown: [Card; 2],
        ranks: [u8; 4],
        four: Four,
        dealer_wins: f64,
        crib: [u32; MOST + 1],
        pegs: [u32; 2],
    }

    let six: [Card; 6] = view
        .hand
        .as_slice()
        .try_into()
        .expect("six cards to choose from");
    let me = usize::from(view.me == view.dealer);
    let scores = [view.scores[1 - view.dealer], view.scores[view.dealer]];
    let mut options: Vec<Tried> = throws(&six)
        .map(|(thrown, kept)| Tried {
            thrown,
            ranks: kept.map(Card::rank),
            four: Four::new(kept, false),
            dealer_wins: 0.0,
            crib: [0; MOST + 1],
            pegs: [0; 2],
        })
        .collect();

    let mut rng = generator();
    for _ in 0..samples {
        let theirs: [Card; 6] = deal(&six, &mut rng);
        let their_throw = expert_throw(tables, &theirs, me == 0);
        let kept = split(&theirs, their_throw);
        let their_four = Four::new(kept, false);
        let starters = pack().filter(|card| !six.contains(card) && !theirs.contains(card));
        let starters: Vec<(Card, u8)> = starters
            .map(|card| (card, their_four.points(card)))
            .collect();
        // Only the players' picture of what is left depends on the starter, so one will do.
        let cut = starters[rng.random_range(0..starters.len())].0.rank();

        for option in &mut options {
            let mut ranks = [option.ranks; 2];
            ranks[1 - me] = kept.map(Card::rank);
            let seen = ranks.map(|four| unseen(four.into_iter().chain([cut])));
            let mut path = [(0, 0); 8];
            let mut length = 0;
            play_out(tables, Pegging::new(ranks, 0), seen, |player, points| {
                path[length] = (player, points);
                length += 1;
                option.pegs[usize::from(player != me)] += u32::from(points);
            });
            // The score after the card play, or who won during it.
            let after = |heels: u8| {
                let mut scores = [scores[0], scores[1] + heels];
                if scores[1] >= TARGET {
                    return Err(1);
                }
                for (player, points) in &path[..length] {
                    scores[*player] += points;
                    if scores[*player] >= TARGET {
                        return Err(*player);
                    }
                }
                Ok(scores)
            };
            let (plain, jack) = (after(0), after(2));
            let [a, b] = option.thrown;
            let crib = Four::new([a, b, their_throw[0], their_throw[1]], true);
            let mut won = 0.0;
            for (starter, theirs) in &starters {
                let crib = crib.points(*starter);
                option.crib[usize::from(crib)] += 1;
                won += match if starter.rank() == JACK { jack } else { plain } {
                    Err(winner) => winner as f64,
                    Ok(scores) => {
                        let mut hands = [option.four.points(*starter); 2];
                        hands[1 - me] = *theirs;
                        dealer_wins(tables.board(), scores, hands, crib)
                    }
                };
            }
            option.dealer_wins += won / starters.len() as f64;
        }
    }

    let starters: Vec<Card> = pack().filter(|card| !six.contains(card)).collect();
    let advice = options.into_iter().map(|option| {
        let mut hand = vec![0.0; MOST + 1];
        for starter in &starters {
            hand[usize::from(option.four.points(*starter))] += 1.0 / starters.len() as f64;
        }
        let dealer = option.dealer_wins / samples as f64;
        let cribs = f64::from(option.crib.iter().sum::<u32>());
        let flush = if option.four.flush.is_some() { 4 } else { 0 };
        ThrowAdvice {
            thrown: option.thrown,
            win: if me == 1 { dealer } else { 1.0 - dealer },
            hand,
            starters: std::array::from_fn(|rank| option.four.ranks.points(rank as u8) + flush),
            crib: option.crib.iter().map(|n| f64::from(*n) / cribs).collect(),
            pegs: option.pegs.map(|points| f64::from(points) / samples as f64),
        }
    });
    let mut advice: Vec<ThrowAdvice> = advice.collect();
    advice.sort_by(|a, b| b.win.total_cmp(&a.win));
    advice
}

/// How likely the other player is to play each rank.
fn likely_cards(tables: &Tables, sight: &Sight) -> impl Iterator<Item = (u8, f64)> + use<> {
    let values = card_values(tables, sight);
    let best = values
        .iter()
        .flatten()
        .map(|(_, value)| *value)
        .fold(f64::MIN, f64::max);
    let odds = values.map(|v| v.map(|(rank, value)| (rank, ((value - best) / LEEWAY).exp())));
    let sum = |least: f64| -> f64 {
        odds.iter()
            .flatten()
            .map(|(_, odds)| *odds)
            .filter(|odds| *odds >= least)
            .sum()
    };
    let least = UNLIKELY * sum(0.0);
    let total = sum(least);
    let kept = odds
        .into_iter()
        .flatten()
        .filter(move |(_, odds)| *odds >= least);
    kept.map(move |(rank, odds)| (rank, odds / total))
}

/// A hand the other player may hold, by rank.
struct Holding {
    weight: f64,
    kept: [u8; 4],
    /// What the hand and the crib may come to, and how likely that is.
    counts: Vec<(u8, u8, f64)>,
}

/// Searches the card play against an expert who may have any of `holdings`.
struct Search<'a> {
    tables: &'a Tables,
    holdings: Vec<Holding>,
    me: Seat,
    dealer: bool,
    starter: u8,
    /// Points in the player's own hand.
    hand: u8,
}

/// The card play as it would stand if the other player had one of the holdings.
#[derive(Clone, Copy)]
struct Case {
    game: Pegging,
    holding: usize,
    /// How likely these plays are if they hold it.
    share: f64,
}

/// Sums over the cases, by weight: chances of winning, then points for the player and the other.
type Worth = [f64; 3];

/// What everyone can see, which is the same in every case of a group.
#[derive(Clone, Copy)]
struct Seen {
    /// The player's score, then the other's.
    scores: [u8; 2],
    /// How many of each rank the player has played.
    played: [u8; 13],
}

impl Search<'_> {
    fn weight(&self, cases: &[Case]) -> f64 {
        cases.iter().map(|case| self.case_weight(case)).sum()
    }

    fn case_weight(&self, case: &Case) -> f64 {
        self.holdings[case.holding].weight * case.share
    }

    /// What the other player may play in this case.
    fn reply(&self, case: &Case, seen: &Seen) -> impl Iterator<Item = (Case, u8)> + use<> {
        let holding = &self.holdings[case.holding];
        let mut left = unseen(holding.kept.into_iter().chain([self.starter]));
        for (left, played) in left.iter_mut().zip(seen.played) {
            *left = left.saturating_sub(played);
        }
        let game = &case.game;
        let sight = Sight {
            pile: game.pile(),
            hand: game.hand(1 - self.me),
            others: game.hand(self.me).len(),
            unseen: left,
            dealer: !self.dealer,
        };
        let case = *case;
        likely_cards(self.tables, &sight).map(move |(rank, chance)| {
            let share = case.share * chance;
            (Case { share, ..case }, rank)
        })
    }

    /// The worth of the best play from here on. Every case has the same turn.
    fn worth(&self, cases: &[Case], seen: &Seen) -> Worth {
        match cases[0].game.turn() {
            None => [self.counted(cases, seen.scores), 0.0, 0.0],
            Some(seat) if seat == self.me => {
                let ranks = cases[0].game.playable();
                let distinct = ranks
                    .iter()
                    .enumerate()
                    .filter(|(i, r)| !ranks[..*i].contains(r));
                distinct
                    .map(|(_, rank)| self.play(cases, *rank, seen))
                    .max_by(|a, b| a[0].total_cmp(&b[0]))
                    .expect("there is always a card to play")
            }
            Some(_) => {
                let replies = cases.iter().flat_map(|case| self.reply(case, seen));
                self.follow(replies.collect(), 1, seen)
            }
        }
    }

    fn play(&self, cases: &[Case], rank: u8, seen: &Seen) -> Worth {
        let mut seen = *seen;
        seen.played[usize::from(rank)] += 1;
        self.follow(cases.iter().map(|case| (*case, rank)).collect(), 0, &seen)
    }

    /// Plays each case's card, then goes on with each group of cases that looks the same.
    fn follow(&self, cards: Vec<(Case, u8)>, player: usize, seen: &Seen) -> Worth {
        let mut groups: BTreeMap<(u8, u8, Option<Seat>), Vec<Case>> = BTreeMap::new();
        for (mut case, rank) in cards {
            let points = case.game.play(rank);
            let key = (rank, points, case.game.turn());
            groups.entry(key).or_default().push(case);
        }
        let mut total = [0.0; 3];
        for ((_, points, _), cases) in groups {
            let mut seen = *seen;
            seen.scores[player] += points;
            let weight = self.weight(&cases);
            total[1 + player] += weight * f64::from(points);
            if seen.scores[player] >= TARGET {
                total[0] += if player == 0 { weight } else { 0.0 };
                continue;
            }
            for (sum, part) in total.iter_mut().zip(self.worth(&cases, &seen)) {
                *sum += part;
            }
        }
        total
    }

    /// The chance of winning once the hands and the crib are counted.
    fn counted(&self, cases: &[Case], scores: [u8; 2]) -> f64 {
        let [mine, theirs] = scores;
        let mut won = 0.0;
        for case in cases {
            for (hand, crib, weight) in &self.holdings[case.holding].counts {
                let board = self.tables.board();
                won += case.share
                    * weight
                    * if self.dealer {
                        dealer_wins(board, [theirs, mine], [*hand, self.hand], *crib)
                    } else {
                        1.0 - dealer_wins(board, [mine, theirs], [self.hand, *hand], *crib)
                    };
            }
        }
        won
    }

    /// What the other player may do right after a card.
    fn replies(&self, cases: &[Case], rank: u8, seen: &Seen) -> Vec<Reply> {
        let mut seen = *seen;
        seen.played[usize::from(rank)] += 1;
        let mut found: BTreeMap<(u8, u8), f64> = BTreeMap::new();
        for case in cases {
            let mut case = *case;
            case.game.play(rank);
            if case.game.turn() == Some(1 - self.me) {
                for (mut case, reply) in self.reply(&case, &seen) {
                    let points = case.game.play(reply);
                    *found.entry((reply, points)).or_default() += self.case_weight(&case);
                }
            }
        }
        let total = self.weight(cases);
        let replies = found.into_iter().map(|((rank, points), weight)| Reply {
            rank,
            chance: weight / total,
            points,
        });
        let mut replies: Vec<Reply> = replies.collect();
        replies.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        replies
    }
}

/// Replays the plays with the other player holding `theirs`. Gives the position they lead to, and
/// how well the other player's cards fit an expert. `None` if these plays couldn't have happened.
fn replay(tables: &Tables, view: &CribbageView, theirs: [u8; 4]) -> Option<(Pegging, f64)> {
    let mine: [u8; 4] = std::array::from_fn(|i| view.hand[i].rank());
    let starter = view.starter?.rank();
    let mut hands = [theirs; 2];
    hands[view.me] = mine;
    let mut game = Pegging::new(hands, 1 - view.dealer);
    let mut left = unseen(theirs.into_iter().chain([starter]));
    let mut fit = 1.0;
    for (seat, card) in &view.plays {
        let rank = card.rank();
        if game.turn() != Some(*seat) || !game.hand(*seat).contains(&rank) || !game.fits(rank) {
            return None;
        }
        if *seat == view.me {
            left[usize::from(rank)] = left[usize::from(rank)].saturating_sub(1);
        } else {
            let sight = Sight {
                pile: game.pile(),
                hand: game.hand(*seat),
                others: game.hand(view.me).len(),
                unseen: left,
                dealer: view.me != view.dealer,
            };
            let mut likely = likely_cards(tables, &sight);
            fit *= likely
                .find(|(r, _)| *r == rank)
                .map_or(UNLIKELY, |(_, chance)| chance);
        }
        game.play(rank);
    }
    // They were passed over if it is the player's turn to go on.
    (game.turn() == Some(view.me)).then_some((game, fit))
}

/// Every card that can be played, best first. `samples` is how many hands to draw for the other
/// player.
pub fn advise_card(tables: &Tables, view: &CribbageView, samples: usize) -> Vec<CardAdvice> {
    let four: [Card; 4] = view
        .hand
        .as_slice()
        .try_into()
        .expect("four cards are kept");
    let my_throw = view.thrown.expect("the throw comes first");
    let starter = view.starter.expect("the starter comes first");
    let dealer = view.me == view.dealer;
    let shown = view.plays.iter().filter(|(seat, _)| *seat != view.me);
    let shown: Vec<Card> = shown.map(|(_, card)| *card).collect();
    let seen = [&four[..], &my_throw, &[starter], &shown].concat();

    // Hands that hold the same ranks play the same way, so they are searched as one.
    let mut found: BTreeMap<[u8; 4], (Case, Holding)> = BTreeMap::new();
    let mut rng = generator();
    let mut drawn = 0;
    // An expert would seldom keep some cards. If none of the draws fit, any four cards may be held.
    for any_throw in [false, true] {
        for _ in 0..4 * samples {
            if drawn == samples {
                break;
            }
            let mut six: [Card; 6] = deal(&seen, &mut rng);
            six[..shown.len()].copy_from_slice(&shown);
            let thrown = if any_throw {
                [six[4], six[5]]
            } else {
                expert_throw(tables, &six, !dealer)
            };
            if thrown.iter().any(|card| shown.contains(card)) {
                continue;
            }
            let kept = split(&six, thrown);
            let mut ranks = kept.map(Card::rank);
            ranks.sort_unstable();
            let Some((game, fit)) = replay(tables, view, ranks) else {
                continue;
            };
            drawn += 1;
            let hand = Four::new(kept, false).points(starter);
            let [a, b] = my_throw;
            let crib = Four::new([a, b, thrown[0], thrown[1]], true).points(starter);
            let (_, held) = found.entry(ranks).or_insert_with(|| {
                let holding = Holding {
                    weight: 0.0,
                    kept: ranks,
                    counts: Vec::new(),
                };
                (
                    Case {
                        game,
                        holding: 0,
                        share: 1.0,
                    },
                    holding,
                )
            });
            held.weight += fit;
            match held
                .counts
                .iter_mut()
                .find(|(h, c, _)| (*h, *c) == (hand, crib))
            {
                Some((_, _, weight)) => *weight += fit,
                None => held.counts.push((hand, crib, fit)),
            }
        }
        if drawn > 0 {
            break;
        }
    }
    let (mut cases, holdings): (Vec<Case>, Vec<Holding>) = found.into_values().unzip();
    for (index, case) in cases.iter_mut().enumerate() {
        case.holding = index;
    }

    let search = Search {
        tables,
        holdings,
        me: view.me,
        dealer,
        starter: starter.rank(),
        hand: Four::new(four, false).points(starter),
    };
    let mut played = [0; 13];
    for (_, card) in view.plays.iter().filter(|(seat, _)| *seat == view.me) {
        played[usize::from(card.rank())] += 1;
    }
    let now = Seen {
        scores: [view.scores[view.me], view.scores[1 - view.me]],
        played,
    };
    let game = cases[0].game;
    let total = search.weight(&cases);
    let mine = |card: &&Card| !view.plays.contains(&(view.me, **card)) && game.fits(card.rank());
    let advice = four.iter().filter(mine).map(|card| {
        let rank = card.rank();
        let [win, mine, theirs] = search.play(&cases, rank, &now).map(|sum| sum / total);
        let points = cases.iter().map(|case| { case.game }.play(rank)).min();
        CardAdvice {
            card: *card,
            points: points.unwrap_or(0),
            win,
            pegs: [mine, theirs],
            replies: search.replies(&cases, rank, &now),
        }
    });
    let mut advice: Vec<CardAdvice> = advice.collect();
    advice.sort_by(|a, b| b.win.total_cmp(&a.win));
    advice
}

/// Plays whatever gives the best chance of winning the game.
pub struct Adviser {
    tables: &'static Tables,
    samples: usize,
}

impl Adviser {
    /// `samples` is how many hands to draw for the other player at each choice.
    pub fn new(samples: usize) -> Self {
        Self {
            tables: Tables::saved(),
            samples,
        }
    }
}

impl Strategy<Cribbage> for Adviser {
    fn choose(
        &mut self,
        view: &CribbageView,
        legal: &[CribbageAction],
        _: &mut GameRng,
    ) -> CribbageAction {
        if legal.len() == 1 {
            return legal[0];
        }
        if view.thrown.is_none() {
            return CribbageAction::throw(advise_throw(self.tables, view, self.samples)[0].thrown);
        }
        CribbageAction::Play(advise_card(self.tables, view, self.samples)[0].card)
    }
}
