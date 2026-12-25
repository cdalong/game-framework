//! Entrants shared by the tests.

use std::sync::Arc;

use gf_core::{Game, GameRng, Seat, Strategy, Turn};
use gf_experiments::Entrant;
use gf_games::dice_game::{DiceGame, DiceGameAction, DiceGameSettings, DiceGameView, Then};
use gf_strategies::RandomBot;
use gf_strategies::dice_game::{PolicyBot, Threshold};

pub fn dice_game() -> DiceGame {
    DiceGame::new(DiceGameSettings::default()).unwrap()
}

pub fn threshold(aggression: f64) -> Entrant<DiceGame> {
    Entrant {
        name: format!("threshold:{aggression}"),
        make: Arc::new(move || {
            Box::new(PolicyBot {
                policy: Threshold::default_rule().with_aggression(aggression),
                settings: DiceGameSettings::default(),
            })
        }),
    }
}

pub fn random<G: Game>() -> Entrant<G> {
    Entrant {
        name: "random".into(),
        make: Arc::new(|| Box::new(RandomBot)),
    }
}

/// Never banks unless forced to, so it can't win.
pub struct NeverBanks;

impl Strategy<DiceGame> for NeverBanks {
    fn choose(
        &mut self,
        _: &DiceGameView,
        legal: &[DiceGameAction],
        _: &mut GameRng,
    ) -> DiceGameAction {
        let roll = legal
            .iter()
            .find(|a| a.score().is_some_and(|(_, then)| then == Then::Roll));
        roll.unwrap_or(&legal[0]).clone()
    }
}

pub fn never_banks() -> Entrant<DiceGame> {
    Entrant {
        name: "never banks".into(),
        make: Arc::new(|| Box::new(NeverBanks)),
    }
}

/// Three seats, no choices: seats 0 and 1 share the win and seat 2 loses.
pub struct SharedWin;

impl Game for SharedWin {
    type State = bool;
    type Action = ();
    type Outcome = ();
    type View = ();

    fn seats(&self) -> usize {
        3
    }
    fn start(&self) -> bool {
        false
    }
    fn turn(&self, over: &bool) -> Turn {
        if *over { Turn::Over } else { Turn::Chance }
    }
    fn actions(&self, _: &bool) -> Vec<()> {
        vec![()]
    }
    fn apply(&self, _: &mut bool, _: &()) {}
    fn sample(&self, _: &bool, _: &mut GameRng) {}
    fn outcomes(&self, _: &bool) -> Option<Vec<((), f64)>> {
        Some(vec![((), 1.0)])
    }
    fn resolve(&self, over: &mut bool, _: &()) {
        *over = true;
    }
    fn view(&self, _: &bool, _: Seat) {}
    fn result(&self, over: &bool) -> Option<Vec<f64>> {
        over.then(|| vec![0.5, 0.5, 0.0])
    }
    fn fields(&self, _: &bool) -> Vec<(&'static str, f64)> {
        vec![]
    }
}
