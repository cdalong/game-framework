use gf_components::cards::{Card, deal, pack};
use gf_core::{GameRng, GameSeed};
use gf_games::cribbage::{Pegging, TARGET, show};
use rayon::prelude::*;

use super::counting::{FourRanks, all_fours};
use super::expert::{Sight, expert_card, expert_throw, unseen};
use super::tables::Tables;

const TARGET_SCORE: usize = TARGET as usize;

/// Random hands of the other player for each four ranks kept.
const HANDS_PER_FOUR: usize = 6_000;
/// Deals played to learn what is thrown, and how scores move.
const DEALS: usize = 400_000;
const ROUNDS: u64 = 4;

/// Makes the tables by playing the expert against itself. Each round plays by the tables of the
/// round before. The result doesn't depend on how many threads run it.
pub fn train(mut progress: impl FnMut(u64)) -> Tables {
    let mut tables = Tables::blank();
    for round in 0..ROUNDS {
        let deals = play_deals(&tables, round);
        let next = Tables {
            pegs: learn_pegs(&tables, round),
            ..learn_throws(&tables, &deals)
        };
        tables = next;
        progress(round);
    }
    tables.board.dealer = learn_board(&play_deals(&tables, ROUNDS));
    tables
}

/// One deal between two experts. The first index is 1 for the dealer, as in the tables.
struct Deal {
    thrown: [[Card; 2]; 2],
    kept: [[Card; 4]; 2],
    /// Who scored, and how much, in order.
    scores: Vec<(usize, u8)>,
}

fn random(round: u64, stream: u64) -> GameRng {
    GameSeed {
        run: 1_000 + round,
        game: stream,
    }
    .chance_rng()
}

pub(super) fn split(six: &[Card; 6], thrown: [Card; 2]) -> [Card; 4] {
    let mut kept = six.iter().copied().filter(|card| !thrown.contains(card));
    std::array::from_fn(|_| kept.next().expect("four are kept"))
}

/// Plays out the cards between two experts, telling `score` who scores what. Seat 1 is the dealer.
pub(super) fn play_out(
    tables: &Tables,
    mut game: Pegging,
    mut unseen: [[u8; 13]; 2],
    mut score: impl FnMut(usize, u8),
) {
    while let Some(me) = game.turn() {
        let card = expert_card(
            tables,
            &Sight {
                pile: game.pile(),
                hand: game.hand(me),
                others: game.hand(1 - me).len(),
                unseen: unseen[me],
                dealer: me == 1,
            },
        );
        unseen[1 - me][usize::from(card)] -= 1;
        let points = game.play(card);
        if points > 0 {
            score(me, points);
        }
    }
}

fn play_deals(tables: &Tables, round: u64) -> Vec<Deal> {
    let deal = |index| {
        let cards: [Card; 13] = deal(&[], &mut random(round, index as u64));
        let starter = cards[12];
        let six: [[Card; 6]; 2] =
            std::array::from_fn(|p| std::array::from_fn(|i| cards[6 * p + i]));
        let thrown = [0, 1].map(|p| expert_throw(tables, &six[p], p == 1));
        let kept = [0, 1].map(|p| split(&six[p], thrown[p]));
        let ranks = kept.map(|four| four.map(Card::rank));
        let mut scores = Vec::new();
        if starter.rank() == 10 {
            scores.push((1, 2));
        }
        let seen = ranks.map(|four| unseen(four.into_iter().chain([starter.rank()])));
        play_out(tables, Pegging::new(ranks, 0), seen, |p, points| {
            scores.push((p, points))
        });
        let crib = [thrown[0][0], thrown[0][1], thrown[1][0], thrown[1][1]];
        scores.push((0, show(&kept[0], starter, false).total()));
        let dealer = show(&kept[1], starter, false).total() + show(&crib, starter, true).total();
        scores.push((1, dealer));
        Deal {
            thrown,
            kept,
            scores,
        }
    };
    (0..DEALS).into_par_iter().map(deal).collect()
}

/// Learns which ranks are kept, and what the crib is worth for each pair thrown.
fn learn_throws(tables: &Tables, deals: &[Deal]) -> Tables {
    let mut next = tables.clone();
    for player in 0..2 {
        let mut counts = [[0_u32; 13]; 2];
        for deal in deals {
            for card in deal.kept[player] {
                counts[0][usize::from(card.rank())] += 1;
            }
            for card in deal.thrown[player] {
                counts[1][usize::from(card.rank())] += 1;
            }
        }
        for rank in 0..13 {
            let [kept, thrown] = counts.map(|count| count[rank]);
            next.kept[player][rank] = kept as f32 / (kept + thrown) as f32;
        }

        // Each pair of ranks meets what the other player threw in many deals.
        let others: Vec<[Card; 2]> = deals
            .iter()
            .take(20_000)
            .map(|d| d.thrown[1 - player])
            .collect();
        let ranks: Vec<(u8, u8)> = (0..13).flat_map(|b| (0..=b).map(move |a| (a, b))).collect();
        let averages: Vec<f32> = ranks
            .par_iter()
            .map(|(a, b)| {
                let pair = [Card::new(*a, 0), Card::new(*b, 1)];
                let (mut points, mut count) = (0_u64, 0_u64);
                for other in others
                    .iter()
                    .filter(|other| other.iter().all(|c| !pair.contains(c)))
                {
                    let crib = [pair[0], pair[1], other[0], other[1]];
                    for starter in pack().filter(|card| !crib.contains(card)) {
                        points += u64::from(show(&crib, starter, true).total());
                        count += 1;
                    }
                }
                (points as f64 / count as f64) as f32
            })
            .collect();
        for ((a, b), average) in ranks.into_iter().zip(averages) {
            *next.crib_mut(player == 1, a, b) = average;
        }
    }
    next
}

/// Learns what each four ranks make in the card play, for the player who kept them and the other.
fn learn_pegs(tables: &Tables, round: u64) -> [Vec<[f32; 2]>; 2] {
    [0, 1].map(|player| {
        let fours: Vec<[u8; 4]> = all_fours().collect();
        let learn = |(index, four): (usize, &[u8; 4])| {
            debug_assert_eq!(FourRanks::new(*four).index(), index);
            let mut rng = random(round, (DEALS + 2 * index + player) as u64);
            let mut suits = 0..4_u8;
            let held = four.map(|rank| Card::new(rank, suits.next().expect("four suits")));
            let mut totals = [0_u32; 2];
            for _ in 0..HANDS_PER_FOUR {
                let cards: [Card; 7] = deal(&held, &mut rng);
                let six = std::array::from_fn(|i| cards[i]);
                let other = split(&six, expert_throw(tables, &six, player == 0));
                let mut ranks = [*four; 2];
                ranks[1 - player] = other.map(Card::rank);
                let seen = ranks.map(|four| unseen(four.into_iter().chain([cards[6].rank()])));
                play_out(tables, Pegging::new(ranks, 0), seen, |p, points| {
                    totals[usize::from(p != player)] += u32::from(points);
                });
            }
            totals.map(|total| total as f32 / HANDS_PER_FOUR as f32)
        };
        fours.par_iter().enumerate().map(learn).collect()
    })
}

/// Works out the dealer's chance from every pair of scores, the highest first, by replaying the
/// same deals from each.
fn learn_board(deals: &[Deal]) -> Vec<f32> {
    // Deals that go the same way are counted once.
    let mut paths: Vec<&[(usize, u8)]> = deals.iter().map(|deal| deal.scores.as_slice()).collect();
    paths.sort_unstable();
    let groups: Vec<_> = paths
        .chunk_by(|a, b| a == b)
        .map(|g| (g[0], g.len() as f64))
        .collect();
    let mut board = vec![0.0_f32; TARGET_SCORE * TARGET_SCORE];
    for total in (0..2 * TARGET_SCORE - 1).rev() {
        let low = total.saturating_sub(TARGET_SCORE - 1);
        let line: Vec<(usize, f32)> = (low..=total.min(TARGET_SCORE - 1))
            .into_par_iter()
            .map(|dealer| {
                let start = [total - dealer, dealer];
                let wins = |path: &[(usize, u8)]| {
                    let mut scores = start;
                    for (player, points) in path {
                        scores[*player] += usize::from(*points);
                        if scores[*player] >= TARGET_SCORE {
                            return f64::from(u8::from(*player == 1));
                        }
                    }
                    // The other player deals next.
                    1.0 - f64::from(board[scores[0] * TARGET_SCORE + scores[1]])
                };
                let won: f64 = groups.iter().map(|(path, times)| wins(path) * times).sum();
                (dealer, (won / deals.len() as f64) as f32)
            })
            .collect();
        for (dealer, chance) in line {
            board[dealer * TARGET_SCORE + total - dealer] = chance;
        }
    }
    board
}
