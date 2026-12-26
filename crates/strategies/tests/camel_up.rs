use gf_core::{Game, GameRng, GameSeed, Strategy, Turn, play};
use gf_games::camel_up::{
    Camel, CamelUp, CamelUpAction, CamelUpSettings, CamelUpState, Camels, DesertTile, RollOutcome,
    Side, Track,
};
use gf_strategies::camel_up::{Bettor, Roller, card_pays, leg_odds, race_odds, start_odds};

use CamelUpAction::{BetLoser, BetWinner, PlaceDesert, Roll, TakeTile};

const A: Camel = Camel(0);
const B: Camel = Camel(1);
const C: Camel = Camel(2);
const D: Camel = Camel(3);
const E: Camel = Camel(4);

const LEG: Bettor = Bettor {
    worth: 1.0,
    race: None,
    leader: None,
    desert: false,
};

fn table(players: usize, spaces: u8) -> CamelUp {
    CamelUp::new(CamelUpSettings { players, spaces }).unwrap()
}

fn rng() -> GameRng {
    GameSeed { run: 8, game: 0 }.strategy_rng(0)
}

/// A game where the camels start on these spaces, from A to E, with later ones on top.
fn started(game: &CamelUp, spaces: [u8; 5]) -> CamelUpState {
    let mut state = game.start();
    for (camel, steps) in Camel::all().zip(spaces) {
        game.resolve(&mut state, &RollOutcome { camel, steps });
    }
    state
}

fn roll(game: &CamelUp, state: &mut CamelUpState, camel: Camel, steps: u8) {
    game.apply(state, &Roll);
    game.resolve(state, &RollOutcome { camel, steps });
}

fn choice(game: &CamelUp, state: &CamelUpState, bot: &mut dyn Strategy<CamelUp>) -> CamelUpAction {
    let Turn::Choose(seat) = game.turn(state) else {
        panic!("nobody has a choice to make");
    };
    let legal = game.actions(state);
    let action = bot.choose(&game.view(state, seat), &legal, &mut rng());
    assert!(legal.contains(&action), "{action:?}");
    action
}

/// Every camel but A has rolled, and two players have two pyramid tiles each.
fn only_a_left() -> (CamelUp, CamelUpState) {
    let game = table(2, 16);
    let mut state = started(&game, [1, 2, 2, 2, 3]);
    for (camel, steps) in [(E, 3), (D, 1), (C, 1), (B, 1)] {
        roll(&game, &mut state, camel, steps);
    }
    (game, state)
}

fn close(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12)
}

/// A on 1; D, C, B on 3 with B on top; E on 6. A joins them with a 2 and passes them with a 3.
#[test]
fn one_die_left_by_hand() {
    let (game, state) = only_a_left();
    assert_eq!(state.track.ranking(), [E, B, C, D, A]);
    let odds = leg_odds(&state.track, state.dice, game.settings().spaces);
    let third = 1.0 / 3.0;
    assert!(close(&odds.first, &[0.0, 0.0, 0.0, 0.0, 1.0]), "{odds:?}");
    assert!(
        close(&odds.second, &[2.0 * third, third, 0.0, 0.0, 0.0]),
        "{odds:?}"
    );
    assert!(
        close(&odds.landings[..6], &[0.0, 0.0, third, third, third, 0.0]),
        "{odds:?}"
    );
}

#[test]
fn a_leg_that_is_over_is_certain() {
    let (_, state) = only_a_left();
    let odds = leg_odds(&state.track, Camels::default(), 16);
    assert_eq!(odds.first, [0.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(odds.second, [0.0, 1.0, 0.0, 0.0, 0.0]);
}

/// How often each camel comes first, second and last when everybody only rolls, played by the
/// real rules until `done`.
fn simulate(
    game: &CamelUp,
    from: &CamelUpState,
    games: u32,
    done: impl Fn(&CamelUpState) -> bool,
) -> [[f64; 5]; 3] {
    let mut rng = GameSeed { run: 77, game: 0 }.chance_rng();
    let mut counts = [[0.0; 5]; 3];
    for _ in 0..games {
        let mut state = from.clone();
        while !done(&state) && game.turn(&state) != Turn::Over {
            game.apply(&mut state, &Roll);
            let outcome = game.sample(&state, &mut rng);
            game.resolve(&mut state, &outcome);
        }
        let ranking = state.track.ranking();
        for (count, place) in counts.iter_mut().zip([0, 1, 4]) {
            count[usize::from(ranking[place].0)] += 1.0 / f64::from(games);
        }
    }
    counts
}

fn assert_near(odds: &[f64; 5], seen: &[f64; 5], margin: f64) {
    let total: f64 = odds.iter().sum();
    assert!((total - 1.0).abs() < 1e-9, "{odds:?}");
    let near = odds.iter().zip(seen).all(|(a, b)| (a - b).abs() < margin);
    assert!(near, "{odds:?} but saw {seen:?}");
}

/// On the longer track nothing can finish. On the shorter one the race often ends mid-leg.
#[test]
fn leg_odds_match_the_real_rules() {
    for spaces in [16, 5] {
        let game = table(2, spaces);
        let mut state = started(&game, [1, 3, 2, 2, 1]);
        for (space, side) in [(5, Side::Mirage), (7, Side::Oasis)] {
            if space <= spaces {
                game.apply(&mut state, &PlaceDesert(DesertTile { space, side }));
            }
        }
        let odds = leg_odds(&state.track, state.dice, spaces);
        // Taking no leg tiles, a full set of dice means that a new leg has begun.
        let seen = simulate(&game, &state, 100_000, |s| {
            s.dice.count() == 5 && s.track != state.track
        });
        assert_near(&odds.first, &seen[0], 0.006);
        assert_near(&odds.second, &seen[1], 0.006);
    }
}

#[test]
fn race_odds_match_the_real_rules() {
    let game = table(2, 16);
    let mut state = started(&game, [1, 3, 2, 2, 1]);
    game.apply(
        &mut state,
        &PlaceDesert(DesertTile {
            space: 5,
            side: Side::Mirage,
        }),
    );
    roll(&game, &mut state, B, 1);
    let odds = race_odds(&state.track, state.dice, 16, 40_000, &mut rng());
    let seen = simulate(&game, &state, 40_000, |_| false);
    assert_near(&odds.winner, &seen[0], 0.012);
    assert_near(&odds.loser, &seen[2], 0.012);
}

#[test]
fn start_odds_follow_each_starting_place_to_the_end() {
    const RACES: u32 = 40_000;
    let game = table(2, 16);
    let odds = start_odds(&game, u64::from(RACES), 1);
    assert_eq!(odds, start_odds(&game, u64::from(RACES), 1));

    // The same thing, played by the real rules.
    let mut rng = GameSeed { run: 78, game: 0 }.chance_rng();
    let (mut winner, mut loser) = ([0.0; 5], [0.0; 5]);
    for _ in 0..RACES {
        let mut state = game.start();
        let mut places = None;
        while game.turn(&state) != Turn::Over {
            if let Turn::Choose(_) = game.turn(&state) {
                places.get_or_insert(state.track.ranking());
                game.apply(&mut state, &Roll);
            }
            let outcome = game.sample(&state, &mut rng);
            game.resolve(&mut state, &outcome);
        }
        let end = state.track.ranking();
        let place = |camel| places.unwrap().iter().position(|c| *c == camel).unwrap();
        winner[place(end[0])] += 1.0 / f64::from(RACES);
        loser[place(end[4])] += 1.0 / f64::from(RACES);
    }
    assert_near(&odds.winner, &winner, 0.012);
    assert_near(&odds.loser, &loser, 0.012);
}

#[test]
fn a_card_costs_a_coin_when_it_is_wrong() {
    assert_eq!(card_pays(1.0, 8), 8.0);
    assert_eq!(card_pays(0.0, 8), -1.0);
    assert_eq!(card_pays(0.5, 5), 2.0);
}

#[test]
fn a_roller_always_rolls() {
    let (game, state) = only_a_left();
    assert_eq!(choice(&game, &state, &mut Roller), Roll);
}

#[test]
fn a_bettor_takes_the_tile_that_pays_most() {
    let (game, mut state) = only_a_left();
    // E is sure to lead, so its tiles pay 5, 3 and 2.
    for _ in 0..3 {
        assert_eq!(choice(&game, &state, &mut LEG.clone()), TakeTile(E));
        game.apply(&mut state, &TakeTile(E));
    }
    // B or A comes second at best, which pays less than rolling.
    assert_eq!(choice(&game, &state, &mut LEG.clone()), Roll);
}

#[test]
fn worth_sets_how_much_a_bet_must_pay() {
    let (game, mut state) = only_a_left();
    game.apply(&mut state, &TakeTile(E));
    let bot = |worth| choice(&game, &state, &mut Bettor { worth, ..LEG });
    assert_eq!(bot(3.0), TakeTile(E));
    assert_eq!(bot(3.1), Roll);
}

#[test]
fn a_race_bet_needs_its_card_and_enough_of_a_chance() {
    // E is far ahead near the end of the track, and has yet to move this leg.
    let game = table(2, 8);
    let mut state = started(&game, [1, 1, 2, 2, 3]);
    state.track.place(E, 6);
    for camel in [A, B, C, D] {
        state.dice.remove(camel);
    }
    let bot = |race| Bettor {
        race: Some(race),
        ..LEG
    };
    let odds = race_odds(&state.track, state.dice, 8, 20_000, &mut rng());
    let chance = odds.winner[4];
    assert!((0.6..0.95).contains(&chance), "{odds:?}");
    // With no leg tiles left for E, the choice is between the race and rolling.
    state.taken[4] = 3;
    assert_eq!(choice(&game, &state, &mut bot(chance - 0.1)), BetWinner(E));
    let cautious = choice(&game, &state, &mut bot(0.99));
    assert!(
        !matches!(cautious, BetWinner(_) | BetLoser(_)),
        "{cautious:?}"
    );
    assert!(!matches!(
        choice(&game, &state, &mut LEG.clone()),
        BetWinner(_)
    ));

    // Once both players have used that card, neither bets it again.
    for _ in 0..2 {
        game.apply(&mut state, &BetWinner(E));
    }
    assert_ne!(choice(&game, &state, &mut bot(chance - 0.1)), BetWinner(E));
}

#[test]
fn a_bettor_can_back_the_leader_once_it_gets_far_enough() {
    let game = table(2, 16);
    let mut state = started(&game, [1, 1, 2, 2, 3]);
    state.track.place(E, 10);
    let bot = |leader, race| Bettor {
        leader: Some(leader),
        race,
        ..LEG
    };
    assert_eq!(choice(&game, &state, &mut bot(10, None)), BetWinner(E));
    let short = choice(&game, &state, &mut bot(11, None));
    assert!(!matches!(short, BetWinner(_)), "{short:?}");
    // This rule replaces the chance of winning, however likely the leader is to win.
    let short = choice(&game, &state, &mut bot(11, Some(0.0)));
    assert!(!matches!(short, BetWinner(_)), "{short:?}");

    // With E's card used, it goes back to its other bets until another camel leads.
    game.apply(&mut state, &BetWinner(E));
    game.apply(&mut state, &Roll);
    game.resolve(&mut state, &RollOutcome { camel: A, steps: 1 });
    let used = choice(&game, &state, &mut bot(10, None));
    assert!(!matches!(used, BetWinner(_)), "{used:?}");
    state.track.place(D, 12);
    assert_eq!(choice(&game, &state, &mut bot(10, None)), BetWinner(D));
}

#[test]
fn a_race_bet_can_be_on_the_loser() {
    let game = table(2, 12);
    let mut state = started(&game, [1, 3, 3, 3, 3]);
    roll(&game, &mut state, B, 3);
    state.taken = [3; 5];
    let bot = Bettor {
        race: Some(0.8),
        ..LEG
    };
    assert_eq!(choice(&game, &state, &mut bot.clone()), BetLoser(A));
}

#[test]
fn a_desert_tile_goes_where_camels_land_most() {
    let game = table(2, 16);
    let mut state = started(&game, [3, 3, 3, 3, 3]);
    state.taken = [3; 5];
    let bot = Bettor {
        desert: true,
        worth: 0.0,
        ..LEG
    };
    let odds = leg_odds(&state.track, state.dice, 16);
    let most = (4..=16)
        .max_by(|a, b| odds.landings[usize::from(*a)].total_cmp(&odds.landings[usize::from(*b)]));
    let action = choice(&game, &state, &mut bot.clone());
    let PlaceDesert(tile) = action else {
        panic!("{action:?}");
    };
    assert_eq!(Some(tile.space), most);
    // With the tile already in the best place, moving it would gain nothing.
    game.apply(&mut state, &action);
    game.apply(&mut state, &BetWinner(A));
    let cautious = Bettor { worth: 0.5, ..bot };
    assert_eq!(choice(&game, &state, &mut cautious.clone()), Roll);
    // Without the option, it only rolls.
    let plain = Bettor { worth: 0.5, ..LEG };
    assert_eq!(choice(&game, &state, &mut plain.clone()), Roll);
}

#[test]
fn a_desert_tile_is_turned_to_help_bets_already_made() {
    // Only A is left to move, from 5. B on 6 and E on 7 leave 8 as the one place to catch it.
    let game = table(2, 16);
    let mut state = started(&game, [1, 1, 1, 1, 1]);
    let mut track = Track::default();
    for (camel, space) in [(C, 1), (D, 1), (A, 5), (B, 6), (E, 7)] {
        track.place(camel, space);
    }
    state.track = track;
    for camel in [B, C, D, E] {
        state.dice.remove(camel);
    }
    let bot = Bettor {
        desert: true,
        worth: 0.0,
        ..LEG
    };
    for (camel, side) in [(A, Side::Oasis), (E, Side::Mirage)] {
        let mut state = state.clone();
        game.apply(&mut state, &TakeTile(camel));
        game.apply(&mut state, &BetWinner(A));
        state.taken = [3; 5];
        let action = choice(&game, &state, &mut bot.clone());
        assert_eq!(action, PlaceDesert(DesertTile { space: 8, side }));
    }
}

#[test]
fn every_bot_plays_legal_games_to_the_end() {
    let full = Bettor {
        worth: 1.0,
        race: Some(0.5),
        leader: None,
        desert: true,
    };
    let game = table(5, 16);
    for index in 0..40 {
        let mut bots: Vec<Box<dyn Strategy<CamelUp>>> = vec![
            Box::new(Roller),
            Box::new(LEG),
            Box::new(full),
            Box::new(Bettor { worth: 0.0, ..full }),
            Box::new(Bettor {
                leader: Some(11),
                ..full
            }),
        ];
        let seed = GameSeed {
            run: 5,
            game: index,
        };
        let report = play(&game, &mut bots, seed, 2_000, &mut ()).unwrap();
        assert!(report.result.is_some());
    }
}
