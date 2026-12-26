use gf_core::{Game, GameRng, GameSeed, Turn};
use gf_games::camel_up::{CAMELS, Camel, CamelUp, Camels, STEPS, Track};
use rand::RngExt;
use rayon::prelude::*;

/// What the rest of a leg can bring, if nobody moves a desert tile. Camels are in number order.
#[derive(Clone, Debug, PartialEq)]
pub struct LegOdds {
    /// The chance that each camel leads when the leg ends.
    pub first: [f64; CAMELS],
    /// The chance that each camel is second when the leg ends.
    pub second: [f64; CAMELS],
    /// How many times camels are expected to land on each space, counted from 0.
    pub landings: [f64; Track::MAX_SPACE as usize + 1],
}

/// Estimates of how the whole race ends. Camels are in number order.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceOdds {
    pub winner: [f64; CAMELS],
    pub loser: [f64; CAMELS],
}

/// Works out the exact odds for the rest of a leg by trying every order and face of the dice left.
/// With all five dice that is 29,160 ways to roll them. `spaces` is the length of the track.
pub fn leg_odds(track: &Track, dice: Camels, spaces: u8) -> LegOdds {
    let mut odds = LegOdds {
        first: [0.0; CAMELS],
        second: [0.0; CAMELS],
        landings: [0.0; Track::MAX_SPACE as usize + 1],
    };
    add_rolls(track, dice, spaces, 1.0, &mut odds);
    odds
}

/// Adds everything that can follow from a position that comes up with probability `p`.
fn add_rolls(track: &Track, dice: Camels, spaces: u8, p: f64, odds: &mut LegOdds) {
    if dice.count() == 0 || track.front() > spaces {
        let [first, second, ..] = track.ranking();
        odds.first[index(first)] += p;
        odds.second[index(second)] += p;
        return;
    }
    let p = p / f64::from(dice.count()) / STEPS.len() as f64;
    for camel in dice.iter() {
        let mut left = dice;
        left.remove(camel);
        for steps in STEPS {
            let landing = track.position(camel) + steps;
            if let Some(expected) = odds.landings.get_mut(usize::from(landing)) {
                *expected += p;
            }
            let mut next = *track;
            next.advance(camel, steps);
            add_rolls(&next, left, spaces, p, odds);
        }
    }
}

/// Estimates how the race ends by running it `samples` times from here. Desert tiles are lifted
/// after this leg, and nobody places another.
pub fn race_odds(
    track: &Track,
    dice: Camels,
    spaces: u8,
    samples: u32,
    rng: &mut GameRng,
) -> RaceOdds {
    let mut odds = RaceOdds {
        winner: [0.0; CAMELS],
        loser: [0.0; CAMELS],
    };
    let share = 1.0 / f64::from(samples);
    for _ in 0..samples {
        let ranking = run_race(*track, dice, spaces, rng);
        odds.winner[index(ranking[0])] += share;
        odds.loser[index(ranking[CAMELS - 1])] += share;
    }
    odds
}

/// Rolls until a camel crosses the line, and returns every camel from first to last.
fn run_race(mut track: Track, mut dice: Camels, spaces: u8, rng: &mut GameRng) -> [Camel; CAMELS] {
    while track.front() <= spaces {
        if dice.count() == 0 {
            dice = Camels::all();
            track.clear_tiles();
        }
        let nth = rng.random_range(0..usize::from(dice.count()));
        let camel = dice.iter().nth(nth).expect("a die is left");
        dice.remove(camel);
        track.advance(camel, STEPS[rng.random_range(0..STEPS.len())]);
    }
    track.ranking()
}

/// How the camel in each starting place gets on, from the one in front to the one at the back.
#[derive(Clone, Debug, PartialEq)]
pub struct StartOdds {
    /// The chance that it wins the race.
    pub winner: [f64; CAMELS],
    /// The chance that it comes last.
    pub loser: [f64; CAMELS],
}

/// Estimates the odds for each starting place by running this many races, each from a new start.
/// Nobody places a desert tile. The same seed always gives the same answer.
pub fn start_odds(game: &CamelUp, races: u64, seed: u64) -> StartOdds {
    let ends: Vec<[usize; 2]> = (0..races)
        .into_par_iter()
        .map(|index| {
            let seed = GameSeed {
                run: seed,
                game: index,
            };
            let mut rng = seed.chance_rng();
            let mut state = game.start();
            while game.turn(&state) == Turn::Chance {
                let outcome = game.sample(&state, &mut rng);
                game.resolve(&mut state, &outcome);
            }
            let start = state.track.ranking();
            let end = run_race(state.track, state.dice, game.settings().spaces, &mut rng);
            [end[0], end[CAMELS - 1]].map(|camel| {
                let place = start.iter().position(|c| *c == camel);
                place.expect("every camel starts")
            })
        })
        .collect();
    let share = |which: usize| {
        let mut counts = [0u64; CAMELS];
        ends.iter().for_each(|end| counts[end[which]] += 1);
        counts.map(|count| count as f64 / races as f64)
    };
    StartOdds {
        winner: share(0),
        loser: share(1),
    }
}

/// What a race card is expected to pay if it is right with chance `p`, and pays `payout` then.
pub fn card_pays(p: f64, payout: u8) -> f64 {
    p * f64::from(payout) - (1.0 - p)
}

fn index(camel: Camel) -> usize {
    usize::from(camel.0)
}
