use gf_components::cards::{Card, pack};
use gf_core::{Game, GameSeed, Strategy, play};
use gf_games::cribbage::{
    Cribbage, CribbageAction, CribbageOutcome, CribbageState, CribbageView, show,
};
use gf_strategies::cribbage::{Adviser, Expert, Tables, advise_card, advise_throw};
use rayon::prelude::*;

const SAMPLES: usize = 400;

fn cards<const N: usize>(names: &str) -> [Card; N] {
    let cards: Vec<Card> = names.split(' ').map(|n| n.parse().unwrap()).collect();
    cards.try_into().unwrap()
}

/// Seat 0 deals.
fn dealt(scores: [u8; 2], hands: [&str; 2]) -> CribbageState {
    let mut state = CribbageState::before_deal(scores, 0);
    Cribbage.resolve(&mut state, &CribbageOutcome::Deal(hands.map(cards)));
    state
}

/// Both throw their last two cards, then these are played.
fn played(scores: [u8; 2], hands: [&str; 2], starter: &str, plays: &str) -> CribbageState {
    let mut state = dealt(scores, hands);
    for seat in [1, 0] {
        let last = [state.hands[seat][4], state.hands[seat][5]];
        Cribbage.apply(&mut state, &CribbageAction::throw(last));
    }
    Cribbage.resolve(
        &mut state,
        &CribbageOutcome::Starter(starter.parse().unwrap()),
    );
    for card in plays.split_whitespace() {
        Cribbage.apply(&mut state, &CribbageAction::Play(card.parse().unwrap()));
    }
    state
}

fn view(state: &CribbageState, seat: usize) -> CribbageView {
    Cribbage.view(state, seat)
}

fn average(chances: &[f64]) -> f64 {
    chances
        .iter()
        .enumerate()
        .map(|(points, chance)| points as f64 * chance)
        .sum()
}

const HANDS: [&str; 2] = ["5H 6S 7C QD 2H KS", "AH 3S 8C 9D QH QS"];

#[test]
fn throws_are_broken_down_exactly_where_they_can_be() {
    let state = dealt([30, 40], HANDS);
    let advice = advise_throw(Tables::saved(), &view(&state, 0), SAMPLES);
    assert_eq!(advice.len(), 15);
    assert!(advice.is_sorted_by(|a, b| a.win >= b.win));
    for option in &advice {
        let kept: Vec<Card> = state.hands[0]
            .iter()
            .copied()
            .filter(|c| !option.thrown.contains(c))
            .collect();
        let kept: [Card; 4] = kept.try_into().unwrap();
        let starters: Vec<Card> = pack().filter(|c| !state.hands[0].contains(c)).collect();
        let total: u32 = starters
            .iter()
            .map(|s| u32::from(show(&kept, *s, false).total()))
            .sum();
        assert!((average(&option.hand) - f64::from(total) / 46.0).abs() < 1e-9);
        for chances in [&option.hand, &option.crib] {
            assert!((chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
        for starter in starters {
            let least = option.starters[usize::from(starter.rank())];
            let points = show(&kept, starter, false).total();
            assert!((least..=least + 2).contains(&points), "{kept:?} {starter}");
        }
        assert!((0.0..=1.0).contains(&option.win));
        assert!(option.pegs.iter().all(|points| (0.3..8.0).contains(points)));
    }
    // Five, six and seven stay together.
    let CribbageAction::Throw(best) = CribbageAction::throw(advice[0].thrown) else {
        unreachable!()
    };
    assert!(
        best.iter().all(|card| ![4, 5, 6].contains(&card.rank())),
        "{best:?}"
    );
}

#[test]
fn the_dealer_gives_themselves_a_better_crib() {
    // A pair of fives for the crib is worth far more to the dealer.
    let hands = ["5H 5S 9C JD KH 2S", "5H 5S 9C JD KH 2S"];
    let mean = |seat: usize| {
        let mut state = dealt([0, 0], hands);
        if seat == 0 {
            Cribbage.apply(&mut state, &CribbageAction::throw(cards("KH 2S")));
        }
        let advice = advise_throw(Tables::saved(), &view(&state, seat), SAMPLES);
        let fives = advice
            .iter()
            .position(|a| a.thrown == cards("5H 5S"))
            .unwrap();
        (fives, average(&advice[fives].crib))
    };
    let (dealer, crib) = mean(0);
    let (other, _) = mean(1);
    assert!(dealer < other, "ranked {dealer} and {other}");
    assert!((7.5..10.0).contains(&crib), "{crib}");
}

#[test]
fn a_card_that_wins_the_game_is_certain() {
    // The non-dealer needs two. A nine on seven and eight makes a run of three.
    let hands = ["7H 6S JC QD 2H KS", "8H 3S 8C 9D QH QC"];
    let state = played([118, 119], hands, "4H", "8H 7H");
    let advice = advise_card(Tables::saved(), &view(&state, 1), SAMPLES);
    let find = |name| {
        advice
            .iter()
            .find(|a| a.card == cards::<1>(name)[0])
            .unwrap()
    };
    assert_eq!((find("9D").points, find("9D").win), (3, 1.0));
    assert_eq!(advice[0].win, 1.0);
    assert_eq!(find("3S").points, 0);
    assert!(find("3S").win < 1.0);
}

#[test]
fn the_last_card_is_worked_out_exactly() {
    // Everything is known except what the other player threw.
    let hands = ["2H 4S 6C 8D KH KS", "AH 3S 7C 9D QH QS"];
    let state = played([10, 20], hands, "5H", "AH 2H 7C 4S 9D 8D 3S");
    let advice = advise_card(Tables::saved(), &view(&state, 0), SAMPLES);
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0].points, 1, "the last card");
    assert_eq!(advice[0].pegs, [1.0, 0.0]);
    assert!(advice[0].replies.is_empty());
}

#[test]
fn replies_are_what_the_other_player_may_do_next() {
    let hands = ["7H 6S JC QD 2H KS", "5H 4S 2C 9D QH QC"];
    let state = played([0, 0], hands, "8H", "");
    let advice = advise_card(Tables::saved(), &view(&state, 1), 2_000);
    assert_eq!(advice.len(), 4);
    let find = |name| {
        advice
            .iter()
            .find(|a| a.card == cards::<1>(name)[0])
            .unwrap()
    };
    for option in &advice {
        let total: f64 = option.replies.iter().map(|reply| reply.chance).sum();
        assert!(
            (total - 1.0).abs() < 1e-9,
            "they can always follow the first card"
        );
    }
    let scores = |name| -> f64 {
        find(name)
            .replies
            .iter()
            .filter(|r| r.points > 0)
            .map(|r| r.chance)
            .sum()
    };
    assert!(scores("5H") > 0.5, "most hands have a ten for a five");
    assert!(scores("4S") < 0.35, "only a four scores on a four");
}

/// The other player couldn't go at 28, so they can't hold an ace, two or three.
#[test]
fn a_go_rules_out_low_cards() {
    let hands = ["9H 8S 9C QD 2H KS", "TH KS AC AD 6H 6C"];
    let state = played([0, 0], hands, "4H", "TH 8S KS");
    // At 28 the dealer has a queen and two nines left, so the non-dealer goes on.
    let advice = advise_card(Tables::saved(), &view(&state, 1), 2_000);
    for option in advice {
        assert!(
            option.replies.iter().all(|reply| reply.rank > 2),
            "{option:?}"
        );
    }
}

#[test]
fn the_adviser_plays_whole_games_the_same_way_each_time() {
    let game = |game| {
        let mut players: Vec<Box<dyn Strategy<Cribbage>>> =
            vec![Box::new(Adviser::new(40)), Box::new(Expert::new())];
        play(
            &Cribbage,
            &mut players,
            GameSeed { run: 4, game },
            2_000,
            &mut (),
        )
        .unwrap()
    };
    let reports: Vec<_> = (0..8).into_par_iter().map(game).collect();
    assert!(reports.iter().all(|report| report.result.is_some()));
    assert_eq!(game(3), reports[3]);
}
