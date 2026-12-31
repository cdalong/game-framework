use std::collections::HashSet;

use gf_components::cards::Card;
use gf_core::{Event, Game, GameSeed, Observer, Strategy, Turn, play};
use gf_games::cribbage::{Cribbage, CribbageAction, CribbageOutcome, CribbageState, TARGET};
use rand::RngExt;

fn cards<const N: usize>(names: &str) -> [Card; N] {
    let cards: Vec<Card> = names.split(' ').map(|n| n.parse().unwrap()).collect();
    cards.try_into().unwrap()
}

fn throw(names: &str) -> CribbageAction {
    CribbageAction::throw(cards(names))
}

/// Seat 0 deals. Seat 1 leads.
fn dealt(scores: [u8; 2], hands: [&str; 2]) -> CribbageState {
    let mut state = CribbageState::before_deal(scores, 0);
    Cribbage.resolve(&mut state, &CribbageOutcome::Deal(hands.map(cards)));
    state
}

fn cut(state: &mut CribbageState, starter: &str) {
    Cribbage.resolve(state, &CribbageOutcome::Starter(starter.parse().unwrap()));
}

fn play_all(state: &mut CribbageState, names: &str) {
    for card in names.split(' ') {
        Cribbage.apply(state, &CribbageAction::Play(card.parse().unwrap()));
    }
}

const HANDS: [&str; 2] = ["2H 4S 6C 8D KH KS", "AH 3S 7C 9D QH QS"];

/// Both players throw their last two cards.
fn thrown(scores: [u8; 2], starter: &str) -> CribbageState {
    let mut state = dealt(scores, HANDS);
    Cribbage.apply(&mut state, &throw("QH QS"));
    Cribbage.apply(&mut state, &throw("KH KS"));
    cut(&mut state, starter);
    state
}

#[test]
fn the_non_dealer_throws_first_and_leads() {
    let mut state = dealt([0, 0], HANDS);
    assert_eq!(Cribbage.turn(&state), Turn::Choose(1));
    assert_eq!(Cribbage.actions(&state).len(), 15);
    Cribbage.apply(&mut state, &throw("QH QS"));
    assert_eq!(Cribbage.turn(&state), Turn::Choose(0));
    Cribbage.apply(&mut state, &throw("KH KS"));
    assert_eq!(Cribbage.turn(&state), Turn::Chance);
    assert_eq!(Cribbage.outcomes(&state).unwrap().len(), 40);
    cut(&mut state, "5H");
    assert_eq!(Cribbage.turn(&state), Turn::Choose(1));
    let leads: Vec<_> = cards::<4>("AH 3S 7C 9D").map(CribbageAction::Play).into();
    assert_eq!(Cribbage.actions(&state), leads);
}

#[test]
fn a_throw_can_be_named_in_either_order() {
    assert_eq!(throw("QS QH"), throw("QH QS"));
    let state = dealt([0, 0], HANDS);
    assert!(Cribbage.actions(&state).contains(&throw("QS QH")));
}

#[test]
fn hands_are_counted_after_the_last_card() {
    let mut state = thrown([10, 20], "5H");
    // 1 3 10 14 23 31 for two, then 3 9 for the last card.
    play_all(&mut state, "AH 2H 7C 4S 9D 8D 3S");
    assert_eq!(state.scores, [12, 20]);
    assert_eq!(state.dealer, 0);
    play_all(&mut state, "6C");
    // Non-dealer: A 3 7 9 5 has 9+5+1, 7+5+3. Dealer: 2 4 6 8 5 has 8+5+2, 6+5+4, 4 5 6.
    // Crib: Q Q K K 5 has four fifteens and two pairs.
    assert_eq!(state.scores, [12 + 1 + 7 + 12, 20 + 4]);
    assert_eq!(state.dealer, 1, "the deal passes");
    assert_eq!(Cribbage.turn(&state), Turn::Chance);
    assert!(state.hands.iter().all(Vec::is_empty));
}

#[test]
fn a_jack_starter_gives_the_dealer_two() {
    assert_eq!(thrown([10, 20], "JH").scores, [12, 20]);
    let won = thrown([119, 120], "JH");
    assert_eq!(Cribbage.result(&won), Some(vec![1.0, 0.0]));
}

#[test]
fn the_non_dealer_counts_first() {
    let mut state = thrown([118, 117], "5H");
    play_all(&mut state, "AH 2H 7C 4S 9D");
    assert_eq!(Cribbage.result(&state), None);
    let mut state = thrown([100, 117], "5H");
    play_all(&mut state, "AH 2H 7C 4S 9D 8D 3S 6C");
    assert_eq!(state.scores, [103, TARGET], "the dealer never counts");
    assert_eq!(Cribbage.result(&state), Some(vec![0.0, 1.0]));
}

#[test]
fn the_game_stops_during_the_card_play() {
    let mut state = thrown([119, 50], "5H");
    play_all(&mut state, "AH 2H 7C 4S 9D 8D");
    assert_eq!(Cribbage.turn(&state), Turn::Over);
    assert_eq!(state.scores, [TARGET, 50]);
}

#[test]
fn a_player_sees_only_their_own_cards() {
    let mut state = dealt([0, 0], HANDS);
    Cribbage.apply(&mut state, &throw("QH QS"));
    let view = Cribbage.view(&state, 0);
    assert_eq!(view.hand, cards::<6>(HANDS[0]));
    assert_eq!(view.thrown, None);
    let shown = format!("{view:?}");
    let other = Cribbage.view(&state, 1);
    assert_eq!(other.hand, cards::<4>("AH 3S 7C 9D"));
    assert_eq!(other.thrown, Some(cards("QH QS")));
    // Swapping what the player can't see changes nothing in their view.
    let mut swapped = dealt([0, 0], [HANDS[0], "5H 5S JC TD TH TS"]);
    Cribbage.apply(&mut swapped, &throw("TH TS"));
    assert_eq!(format!("{:?}", Cribbage.view(&swapped, 0)), shown);
}

struct Random;

impl Strategy<Cribbage> for Random {
    fn choose(
        &mut self,
        view: &gf_games::cribbage::CribbageView,
        legal: &[CribbageAction],
        rng: &mut gf_core::GameRng,
    ) -> CribbageAction {
        assert!(!legal.is_empty());
        assert!(view.hand.len() == 4 || view.hand.len() == 6);
        legal[rng.random_range(0..legal.len())]
    }
}

#[derive(Default)]
struct Watch {
    deals: u32,
}

impl Observer<Cribbage> for Watch {
    fn on_event(&mut self, _: &Cribbage, event: &Event<'_, Cribbage>) {
        match event {
            Event::Chance {
                outcome: CribbageOutcome::Deal(hands),
            } => {
                self.deals += 1;
                let all: HashSet<_> = hands.iter().flatten().collect();
                assert_eq!(all.len(), 12);
            }
            Event::Choice { before, .. } => {
                if let Some(starter) = before.starter {
                    let hands = before.hands.iter().flatten().copied();
                    let crib = before.thrown.iter().flatten().flatten().copied();
                    let all: HashSet<Card> = hands.chain(crib).chain([starter]).collect();
                    assert_eq!(all.len(), 13);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn random_games_end_with_one_player_on_the_target() {
    for game in 0..300 {
        let mut players: Vec<Box<dyn Strategy<Cribbage>>> =
            vec![Box::new(Random), Box::new(Random)];
        let mut watch = Watch::default();
        let seed = GameSeed { run: 1, game };
        let report = play(&Cribbage, &mut players, seed, 2_000, &mut watch).unwrap();
        let result = report.result.expect("the game ends");
        assert_eq!(result.iter().sum::<f64>(), 1.0);
        assert!((5..40).contains(&watch.deals), "{} deals", watch.deals);
    }
}
