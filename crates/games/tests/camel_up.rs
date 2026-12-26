use std::collections::HashMap;

use gf_core::{Game, GameRng, GameSeed, Strategy, Turn, play};
use gf_games::camel_up::{
    Camel, CamelUp, CamelUpAction, CamelUpSettings, CamelUpState, CamelUpView, DesertTile, LegTile,
    RollOutcome, SettingsError, Side,
};
use rand::RngExt;

const A: Camel = Camel(0);
const B: Camel = Camel(1);
const C: Camel = Camel(2);
const D: Camel = Camel(3);
const E: Camel = Camel(4);

use CamelUpAction::{BetLoser, BetWinner, PlaceDesert, Roll, TakeTile};

fn table(players: usize, spaces: u8) -> CamelUp {
    CamelUp::new(CamelUpSettings { players, spaces }).unwrap()
}

/// A started game: E on D on space 3, C on 2, and B on A on 1.
fn started(game: &CamelUp) -> CamelUpState {
    let mut state = game.start();
    for (camel, steps) in [(A, 1), (B, 1), (C, 2), (D, 3), (E, 3)] {
        assert_eq!(game.turn(&state), Turn::Chance);
        game.resolve(&mut state, &RollOutcome { camel, steps });
    }
    state
}

fn act(game: &CamelUp, state: &mut CamelUpState, action: CamelUpAction) {
    assert!(game.actions(state).contains(&action), "{action:?}");
    game.apply(state, &action);
}

/// Takes a pyramid tile and has this die come out.
fn roll(game: &CamelUp, state: &mut CamelUpState, camel: Camel, steps: u8) {
    act(game, state, Roll);
    assert_eq!(game.turn(state), Turn::Chance);
    game.resolve(state, &RollOutcome { camel, steps });
}

fn desert(space: u8, side: Side) -> CamelUpAction {
    PlaceDesert(DesertTile { space, side })
}

fn coins(state: &CamelUpState) -> Vec<u32> {
    state.players.iter().map(|player| player.coins).collect()
}

/// Rolls the rest of the leg, with every die that is left showing 1.
fn finish_leg(game: &CamelUp, state: &mut CamelUpState) {
    for camel in state.dice.iter().collect::<Vec<_>>() {
        roll(game, state, camel, 1);
    }
}

#[test]
fn the_usual_table_is_four_players_and_sixteen_spaces() {
    let settings = CamelUpSettings::default();
    assert_eq!((settings.players, settings.spaces), (4, 16));
}

#[test]
fn impossible_tables_are_refused() {
    for players in [0, 1, 9] {
        let settings = CamelUpSettings {
            players,
            spaces: 16,
        };
        let error = CamelUp::new(settings).unwrap_err();
        assert_eq!(error, SettingsError::Players { players });
    }
    for spaces in [3, 32] {
        let settings = CamelUpSettings { players: 2, spaces };
        let error = CamelUp::new(settings).unwrap_err();
        assert_eq!(error, SettingsError::Spaces { spaces });
    }
}

#[test]
fn each_camel_starts_on_the_space_its_die_shows() {
    let game = table(2, 16);
    let state = started(&game);
    assert_eq!(state.track.ranking(), [E, D, C, B, A]);
    assert_eq!(
        [A, B, C, D, E].map(|c| state.track.position(c)),
        [1, 1, 2, 3, 3]
    );
    assert_eq!(coins(&state), [3, 3]);
    assert_eq!(state.dice.count(), 5);
    assert_eq!(game.turn(&state), Turn::Choose(0));
}

#[test]
fn everyone_takes_turns() {
    let game = table(3, 16);
    let mut state = started(&game);
    for (seat, action) in [(0, TakeTile(A)), (1, BetWinner(A)), (2, BetLoser(A))] {
        assert_eq!(game.turn(&state), Turn::Choose(seat));
        act(&game, &mut state, action);
    }
    assert_eq!(game.turn(&state), Turn::Choose(0));
    roll(&game, &mut state, A, 1);
    assert_eq!(game.turn(&state), Turn::Choose(1));
}

#[test]
fn a_die_comes_out_once_a_leg_and_moves_its_camel() {
    let game = table(2, 16);
    let mut state = started(&game);
    roll(&game, &mut state, C, 3);
    assert_eq!(state.track.position(C), 5);
    assert_eq!(game.turn(&state), Turn::Choose(1));
    act(&game, &mut state, Roll);
    let outcomes = game.outcomes(&state).unwrap();
    assert_eq!(outcomes.len(), 12);
    for (outcome, p) in outcomes {
        assert_ne!(outcome.camel, C);
        assert!((1..=3).contains(&outcome.steps));
        assert!((p - 1.0 / 12.0).abs() < 1e-12);
    }
}

#[test]
fn leg_tiles_are_worth_five_three_two_and_then_run_out() {
    let game = table(4, 16);
    let mut state = started(&game);
    for _ in 0..3 {
        act(&game, &mut state, TakeTile(E));
    }
    let tiles: Vec<_> = state.players.iter().map(|p| p.leg_tiles.clone()).collect();
    let tile = |value| vec![LegTile { camel: E, value }];
    assert_eq!(tiles, [tile(5), tile(3), tile(2), vec![]]);
    assert!(!game.actions(&state).contains(&TakeTile(E)));
    assert!(game.actions(&state).contains(&TakeTile(D)));
}

#[test]
fn a_leg_pays_for_first_and_second_and_charges_for_the_rest() {
    let game = table(5, 16);
    let mut state = started(&game);
    act(&game, &mut state, TakeTile(E)); // finishes first
    act(&game, &mut state, TakeTile(D)); // second
    act(&game, &mut state, TakeTile(C)); // third
    act(&game, &mut state, TakeTile(E));
    act(&game, &mut state, TakeTile(A)); // fourth
    // One roll each. E and D stay in front, and everyone keeps their pyramid tile's coin.
    for camel in [D, E, C, B, A] {
        roll(&game, &mut state, camel, 1);
    }
    assert_eq!(state.track.ranking(), [E, D, C, A, B]);
    assert_eq!(coins(&state), [3 + 5 + 1, 3 + 1 + 1, 3, 3 + 3 + 1, 3]);
}

#[test]
fn a_new_leg_puts_everything_back() {
    let game = table(2, 16);
    let mut state = started(&game);
    act(&game, &mut state, TakeTile(E));
    act(&game, &mut state, desert(9, Side::Oasis));
    act(&game, &mut state, BetWinner(E));
    finish_leg(&game, &mut state);
    assert_eq!(state.dice.count(), 5);
    assert_eq!(state.taken, [0; 5]);
    assert_eq!(state.track.tile(9), None);
    for player in &state.players {
        assert!(player.leg_tiles.is_empty());
        assert_eq!((player.pyramid_tiles, player.desert), (0, None));
    }
    // Race cards stay. The turn passes on as usual: 3 actions and 5 rolls by two players.
    assert_eq!(state.winner_bets.len(), 1);
    assert_eq!(game.turn(&state), Turn::Choose(0));
}

#[test]
fn nobody_goes_below_nothing() {
    let game = table(2, 16);
    let mut state = started(&game);
    // P1 takes the tiles of the three camels at the back, twice over. P2 only rolls.
    for (camel, die) in [(A, E), (B, D), (C, C), (A, B)] {
        act(&game, &mut state, TakeTile(camel));
        roll(&game, &mut state, die, 1);
    }
    act(&game, &mut state, TakeTile(B));
    roll(&game, &mut state, A, 1);
    assert_eq!(coins(&state), [0, 8]);
}

#[test]
fn desert_tiles_stay_clear_of_camels_each_other_and_the_start() {
    let game = table(3, 16);
    let mut state = started(&game);
    let spaces = |state: &CamelUpState| -> Vec<u8> {
        let actions = game.actions(state).into_iter();
        actions
            .filter_map(|action| match action {
                PlaceDesert(DesertTile {
                    space,
                    side: Side::Oasis,
                }) => Some(space),
                _ => None,
            })
            .collect()
    };
    assert_eq!(spaces(&state), (4..=16).collect::<Vec<_>>());
    act(&game, &mut state, desert(8, Side::Oasis));
    assert_eq!(spaces(&state), [4, 5, 6, 10, 11, 12, 13, 14, 15, 16]);
    act(&game, &mut state, desert(4, Side::Mirage));
    act(&game, &mut state, Roll);
    game.resolve(&mut state, &RollOutcome { camel: E, steps: 3 }); // to 6
    // P1's own tile doesn't get in the way of moving it, except back to the same space.
    assert_eq!(spaces(&state), [7, 9, 10, 11, 12, 13, 14, 15, 16]);
    act(&game, &mut state, desert(9, Side::Mirage));
    assert_eq!(state.track.tile(8), None);
    assert_eq!(state.track.tile(9), Some(Side::Mirage));
}

#[test]
fn space_one_never_takes_a_desert_tile() {
    let game = table(2, 16);
    let mut state = game.start();
    for camel in [A, B, C, D, E] {
        game.resolve(&mut state, &RollOutcome { camel, steps: 3 });
    }
    assert!(!game.actions(&state).contains(&desert(1, Side::Oasis)));
    assert!(game.actions(&state).contains(&desert(2, Side::Oasis)));
}

#[test]
fn landing_on_a_desert_tile_pays_its_owner_at_once() {
    let game = table(2, 16);
    let mut state = started(&game);
    act(&game, &mut state, desert(5, Side::Mirage));
    roll(&game, &mut state, D, 2); // D carries E onto 5, and back to 4
    assert_eq!(state.track.position(E), 4);
    assert_eq!(coins(&state), [4, 3]);
}

#[test]
fn each_race_card_is_placed_once() {
    let game = table(2, 16);
    let mut state = started(&game);
    act(&game, &mut state, BetWinner(E));
    let legal = game.actions(&state);
    assert!(legal.contains(&BetWinner(E)), "P2 has a card of their own");
    act(&game, &mut state, BetLoser(E));
    let legal = game.actions(&state);
    assert!(!legal.contains(&BetWinner(E)) && !legal.contains(&BetLoser(E)));
    assert!(legal.contains(&BetWinner(D)) && legal.contains(&BetLoser(D)));
}

#[test]
fn nobody_can_see_which_camel_another_player_bet_on() {
    let game = table(3, 16);
    let bet = |action| {
        let mut state = started(&game);
        act(&game, &mut state, action);
        state
    };
    for (one, other) in [(BetWinner(A), BetWinner(B)), (BetLoser(C), BetLoser(D))] {
        let (one, other) = (bet(one), bet(other));
        assert_ne!(game.view(&one, 0), game.view(&other, 0));
        for seat in [1, 2] {
            let view = game.view(&one, seat);
            assert_eq!(view, game.view(&other, seat));
            let piles = view.winner_bets.iter().chain(&view.loser_bets);
            assert_eq!(
                piles.map(|b| (b.seat, b.camel)).collect::<Vec<_>>(),
                [(0, None)]
            );
            assert_eq!(view.hand.count(), 5);
        }
    }
    let view = game.view(&bet(BetWinner(A)), 0);
    assert_eq!(view.winner_bets[0].camel, Some(A));
    assert!(!view.hand.contains(A));
}

#[test]
fn crossing_the_line_ends_the_race_and_pays_every_bet() {
    let game = table(8, 4);
    let mut state = started(&game);
    // E wins and A comes last. Five are right about the winner, and P3 is wrong.
    for action in [
        BetWinner(E),
        BetWinner(E),
        BetWinner(D),
        BetWinner(E),
        BetWinner(E),
        BetWinner(E),
        BetLoser(A),
        BetLoser(E),
    ] {
        act(&game, &mut state, action);
    }
    act(&game, &mut state, TakeTile(D)); // P1's second place pays 1
    act(&game, &mut state, TakeTile(B)); // P2 is wrong, and loses 1
    roll(&game, &mut state, E, 2); // P3 takes the pyramid tile, and E crosses to 5
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(state.track.ranking(), [E, D, C, B, A]);
    assert_eq!(
        coins(&state),
        [
            3 + 8 + 1, // first right, and second place in the leg
            3 + 5 - 1,
            3 - 1 + 1, // wrong about the winner, and rolled
            3 + 3,
            3 + 2,
            3 + 1,
            3 + 8, // right about the loser
            3 - 1,
        ]
    );
    let mut result = vec![0.0; 8];
    result[0] = 1.0;
    assert_eq!(game.result(&state), Some(result));
    assert!(game.actions(&state).is_empty());
}

#[test]
fn the_last_space_is_not_the_finish_but_an_oasis_there_is() {
    let game = table(2, 5);
    let mut state = started(&game);
    roll(&game, &mut state, E, 2);
    assert_eq!(state.track.position(E), 5);
    assert_eq!(game.turn(&state), Turn::Choose(1));

    let mut state = started(&game);
    act(&game, &mut state, desert(5, Side::Oasis));
    roll(&game, &mut state, E, 2);
    assert_eq!(game.turn(&state), Turn::Over);
    assert_eq!(coins(&state), [4, 4]);
    assert_eq!(game.result(&state), Some(vec![0.5, 0.5]));
}

/// The last die of a leg can also end the race, and must not pay the leg twice.
#[test]
fn a_leg_that_ends_with_the_race_is_scored_once() {
    let game = table(2, 4);
    let mut state = started(&game);
    for camel in [A, B, C, D] {
        roll(&game, &mut state, camel, 1);
    }
    assert_eq!(state.track.front(), 4);
    assert_ne!(game.turn(&state), Turn::Over);
    roll(&game, &mut state, E, 3);
    assert_eq!(game.turn(&state), Turn::Over);
    // Five pyramid tiles were taken: three by P1 and two by P2.
    assert_eq!(coins(&state), [6, 5]);
}

struct Anyone;

impl Strategy<CamelUp> for Anyone {
    fn choose(
        &mut self,
        _: &CamelUpView,
        legal: &[CamelUpAction],
        rng: &mut GameRng,
    ) -> CamelUpAction {
        legal[rng.random_range(0..legal.len())]
    }
}

#[test]
fn random_games_finish_with_results_that_sum_to_one() {
    for players in 2..=8 {
        let game = table(players, 16);
        for index in 0..100 {
            let mut bots: Vec<Box<dyn Strategy<CamelUp>>> =
                (0..players).map(|_| Box::new(Anyone) as _).collect();
            let seed = GameSeed {
                run: 3,
                game: index,
            };
            let report = play(&game, &mut bots, seed, 2_000, &mut ()).unwrap();
            let total: f64 = report.result.expect("it finished").iter().sum();
            assert!((total - 1.0).abs() < 1e-9);
        }
    }
}

#[test]
fn sampled_rolls_match_the_listed_chances() {
    const ROLLS: u32 = 60_000;
    let game = table(2, 16);
    let mut state = started(&game);
    roll(&game, &mut state, B, 1);
    act(&game, &mut state, Roll);
    let mut rng = GameSeed { run: 4, game: 0 }.chance_rng();
    let mut seen: HashMap<RollOutcome, u32> = HashMap::new();
    for _ in 0..ROLLS {
        *seen.entry(game.sample(&state, &mut rng)).or_default() += 1;
    }
    let outcomes = game.outcomes(&state).unwrap();
    assert_eq!(seen.len(), outcomes.len());
    for (outcome, p) in outcomes {
        let frequency = f64::from(seen[&outcome]) / f64::from(ROLLS);
        assert!((frequency - p).abs() < 0.006, "{outcome:?}: {frequency}");
    }
}

#[test]
fn fields_describe_the_player_to_move() {
    let game = table(2, 16);
    let names: Vec<_> = game.fields(&game.start()).iter().map(|f| f.0).collect();
    assert_eq!(
        names,
        ["coins", "best_opponent_coins", "dice_left", "front_space"]
    );
    let mut state = started(&game);
    act(&game, &mut state, desert(5, Side::Oasis));
    roll(&game, &mut state, E, 2); // pays P1, who is next, and goes to 6
    let values: Vec<_> = game.fields(&state).iter().map(|f| f.1).collect();
    assert_eq!(values, [4.0, 3.0, 4.0, 6.0]);
}
