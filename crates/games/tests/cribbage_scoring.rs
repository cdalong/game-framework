use gf_components::cards::Card;
use gf_games::cribbage::{Pegging, ShowScore, peg, show};

fn cards<const N: usize>(names: &str) -> [Card; N] {
    let cards: Vec<Card> = names.split(' ').map(|n| n.parse().unwrap()).collect();
    cards.try_into().unwrap()
}

fn hand(names: &str, starter: &str) -> ShowScore {
    show(&cards(names), starter.parse().unwrap(), false)
}

#[test]
fn the_best_hand_is_29() {
    let score = hand("5H 5S 5C JD", "5D");
    assert_eq!((score.fifteens, score.pairs, score.nobs), (16, 12, 1));
    assert_eq!(score.total(), 29);
}

#[test]
fn known_hands() {
    for (names, starter, total) in [
        ("4H 5S 5C 6D", "6H", 24),
        ("7H 7S 8C 8D", "9H", 24),
        ("2H 4S 6C 8D", "QH", 0),
        ("AH 2S 3C 4D", "5H", 7),
        ("3H 3S 3C 3D", "9H", 24),
        ("9H TS JC QD", "KH", 5),
        ("QH KS AC 2D", "3H", 7),
    ] {
        assert_eq!(hand(names, starter).total(), total, "{names} + {starter}");
    }
}

#[test]
fn runs_count_once_for_each_pair_in_them() {
    assert_eq!(hand("2H 3S 4C 4D", "KH").runs, 6);
    assert_eq!(hand("2H 3S 3C 4D", "4H").runs, 12);
    assert_eq!(hand("2H 2S 2C 3D", "4H").runs, 9);
    assert_eq!(hand("AH 2S 4C 5D", "KH").runs, 0);
}

#[test]
fn a_crib_needs_all_five_cards_for_a_flush() {
    let four = cards("2H 4H 6H 8H");
    let (heart, club) = ("QH".parse().unwrap(), "QC".parse().unwrap());
    assert_eq!(show(&four, club, false).flush, 4);
    assert_eq!(show(&four, heart, false).flush, 5);
    assert_eq!(show(&four, club, true).flush, 0);
    assert_eq!(show(&four, heart, true).flush, 5);
    assert_eq!(hand("2H 4H 6H 8C", "QH").flush, 0);
}

/// Ranks from their names, so that a test reads like a table of cards.
fn ranks(names: &str) -> Vec<u8> {
    let suited = |name| format!("{name}H").parse::<Card>().unwrap().rank();
    names.split_whitespace().map(suited).collect()
}

#[test]
fn points_for_a_card_played() {
    for (before, card, points) in [
        ("", "5", 0),
        ("7", "8", 2),
        ("T J", "A", 0),
        ("T J", "J", 2),
        ("T J T", "A", 2),
        ("4", "4", 2),
        ("4 4", "4", 6),
        ("4 4 4", "4", 12),
        ("4 A", "4", 0),
        ("5 7", "6", 3),
        ("4 6", "5", 5),
        ("4 5 6", "4", 3),
        ("2 3 4 A", "5", 7),
        ("A 2 3 3", "2", 0),
        ("7 7", "A", 2),
        ("Q K", "J", 3),
        ("9 9 9", "4", 2),
    ] {
        let score = peg(&ranks(before), ranks(card)[0]);
        assert_eq!(score.total(), points, "{before} then {card}: {score:?}");
    }
}

fn pegging(first: &str, second: &str) -> Pegging {
    let four = |names| ranks(names).try_into().unwrap();
    Pegging::new([four(first), four(second)], 0)
}

/// Plays these cards in order and lists who played, and the points for each.
fn plays(mut pegging: Pegging, cards: &str) -> Vec<(usize, u8)> {
    let mut result = Vec::new();
    for rank in ranks(cards) {
        let seat = pegging.turn().unwrap();
        result.push((seat, pegging.play(rank)));
    }
    assert_eq!(pegging.turn(), None);
    result
}

#[test]
fn turns_alternate_and_the_last_card_scores_one() {
    let result = plays(pegging("A 3 7 9", "2 4 6 8"), "A 2 7 4 9 8 3 6");
    // 1 3 10 14 23 31, then 3 9.
    let expected = [
        (0, 0),
        (1, 0),
        (0, 0),
        (1, 0),
        (0, 0),
        (1, 2),
        (0, 0),
        (1, 1),
    ];
    assert_eq!(result, expected);
}

#[test]
fn a_player_who_cannot_go_is_passed_over() {
    let game = pegging("T J 2 A", "Q K 9 8");
    // 10 20 30 and the second player can't go, so the first plays the ace for 31.
    // Then the second player leads and has cards left when the first has none: 10 12 21 29.
    let result = plays(game, "T K J A Q 2 9 8");
    let expected = [
        (0, 0),
        (1, 0),
        (0, 0),
        (0, 2),
        (1, 0),
        (0, 0),
        (1, 0),
        (1, 1),
    ];
    assert_eq!(result, expected);
}

#[test]
fn a_go_scores_one_and_the_other_player_leads() {
    // 10 20 30, then 10 17 26, then 6 14.
    let result = plays(pegging("T J 6 7", "Q K 9 8"), "T K J Q 7 9 6 8");
    let expected = [
        (0, 0),
        (1, 0),
        (0, 1),
        (1, 0),
        (0, 0),
        (1, 1),
        (0, 0),
        (1, 1),
    ];
    assert_eq!(result, expected);
}

#[test]
fn only_cards_that_stay_within_31_can_be_played() {
    let mut game = pegging("T J 2 A", "Q K 9 8");
    for rank in ranks("T K J") {
        game.play(rank);
    }
    assert_eq!(game.count(), 30);
    assert_eq!(game.turn(), Some(0));
    assert_eq!(game.playable(), ranks("A"));
}
