use gf_components::cards::{Card, deal};
use gf_core::{GameSeed, Strategy, play};
use gf_games::cribbage::{Cribbage, CribbageAction, show};
use gf_strategies::RandomBot;
use gf_strategies::cribbage::{Expert, FourRanks, Sight, Tables, expert_card, expert_throw};
use rayon::prelude::*;

fn cards(names: &str) -> Vec<Card> {
    names.split(' ').map(|n| n.parse().unwrap()).collect()
}

fn ranks(names: &str) -> Vec<u8> {
    cards(names).iter().map(|card| card.rank()).collect()
}

#[test]
fn quick_counting_matches_the_rules() {
    let mut rng = GameSeed { run: 2, game: 0 }.chance_rng();
    for _ in 0..20_000 {
        let [a, b, c, d, starter]: [Card; 5] = deal(&[], &mut rng);
        let four = [a, b, c, d];
        let quick = FourRanks::new(four.map(Card::rank)).points(starter.rank());
        let score = show(&four, starter, false);
        assert_eq!(
            quick,
            score.fifteens + score.pairs + score.runs,
            "{four:?} {starter}"
        );
    }
}

/// Checks the saved tables against what is known about cribbage.
#[test]
fn saved_tables_are_plausible() {
    let tables = Tables::saved();
    // Most points in a crib come from fives, and the dealer keeps a better crib than they are given.
    let fives = tables.crib(true, 4, 4);
    assert!((8.0..9.6).contains(&fives), "{fives}");
    let given = tables.crib(false, 0, 12);
    assert!((3.0..5.0).contains(&given), "{given}");
    // Dealing first wins about 56% of games between good players.
    let first = tables.board().dealer_wins(0, 0);
    assert!((0.54..0.58).contains(&first), "{first}");
    assert!(tables.board().dealer_wins(120, 60) > 0.98);
    assert!(tables.board().dealer_wins(60, 120) < 0.05);
    for score in 0..120 {
        let board = tables.board();
        assert!(board.dealer_wins(score + 1, 60) >= board.dealer_wins(score, 60) - 0.002);
    }
}

#[test]
fn the_expert_keeps_good_hands_together() {
    let tables = Tables::saved();
    for (six, dealer, throw) in [
        ("5H 5S 5C JD 2C 9H", false, "2C 9H"),
        ("4H 5S 6C 6D KC QH", false, "QH KC"),
        ("7H 7S 8C 9D 2C KH", false, "2C KH"),
    ] {
        let six: [Card; 6] = cards(six).try_into().unwrap();
        let thrown = CribbageAction::throw(expert_throw(tables, &six, dealer));
        let expected = CribbageAction::throw(cards(throw).try_into().unwrap());
        assert_eq!(thrown, expected, "{six:?}");
    }
}

fn chosen(hand: &str, pile: &str) -> u8 {
    let (hand, pile) = (
        ranks(hand),
        if pile.is_empty() { vec![] } else { ranks(pile) },
    );
    let mut unseen = [4; 13];
    for rank in hand.iter().chain(&pile) {
        unseen[usize::from(*rank)] -= 1;
    }
    let sight = Sight {
        pile: &pile,
        hand: &hand,
        others: 4 - pile.len(),
        unseen,
        dealer: !pile.is_empty(),
    };
    expert_card(Tables::saved(), &sight)
}

#[test]
fn the_expert_takes_points_and_avoids_giving_them() {
    assert_eq!(chosen("7H 2S KC QD", "8D"), 6, "fifteen");
    assert_eq!(chosen("8H 2S KC QD", "8D"), 7, "a pair");
    assert_eq!(chosen("AH 8S 9C 9D", "TD QH KS"), 0, "31");
    assert_ne!(
        chosen("5H TS JC KD", ""),
        4,
        "a five is easily made fifteen"
    );
}

#[test]
fn the_expert_beats_random_play() {
    let wins: f64 = (0..200)
        .into_par_iter()
        .map(|game| {
            let mut players: Vec<Box<dyn Strategy<Cribbage>>> =
                vec![Box::new(Expert::new()), Box::new(RandomBot)];
            let seed = GameSeed { run: 1, game };
            play(&Cribbage, &mut players, seed, 2_000, &mut ())
                .unwrap()
                .result
                .unwrap()[0]
        })
        .sum();
    assert!(wins > 190.0, "{wins} of 200");
}
