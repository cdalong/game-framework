use std::cell::RefCell;
use std::sync::Arc;

use gf_core::{GameRng, Strategy};
use gf_games::camel_up::{
    Camel, CamelUp, CamelUpAction, CamelUpView, Camels, DesertTile, LEG_TILES, LegTile,
    RACE_PAYOUTS, Side, Track,
};

use super::{LegOdds, RaceOdds, card_pays, leg_odds, race_odds};

/// How many times the rest of the race is run to estimate who wins it.
const RACES: u32 = 500;

/// Always rolls for the sure coin. A betting strategy has to beat this to be worth anything.
#[derive(Clone, Copy, Debug)]
pub struct Roller;

/// Bets when a bet is expected to pay enough, and otherwise rolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bettor {
    /// The fewest coins a bet must be expected to pay. Rolling always pays 1.
    pub worth: f64,
    /// Bet on the whole race once a camel has at least this chance of winning it, or losing it.
    pub race: Option<f64>,
    /// Bet on whichever camel leads to win the race once it is on this space or further, before
    /// anything else. This is easy to judge by eye. `race` is then only for camels to come last.
    pub leader: Option<u8>,
    /// Also place the desert tile, where camels are likeliest to land on it.
    pub desert: bool,
}

impl Strategy<CamelUp> for Roller {
    fn choose(&mut self, _: &CamelUpView, _: &[CamelUpAction], _: &mut GameRng) -> CamelUpAction {
        CamelUpAction::Roll
    }
}

impl Strategy<CamelUp> for Bettor {
    fn choose(
        &mut self,
        view: &CamelUpView,
        legal: &[CamelUpAction],
        rng: &mut GameRng,
    ) -> CamelUpAction {
        if let Some(space) = self.leader {
            let bet = CamelUpAction::BetWinner(view.track.ranking()[0]);
            if view.track.front() >= space && legal.contains(&bet) {
                return bet;
            }
        }
        let odds = current_odds(&view.track, view.dice, view.spaces);
        let race = self.race.map(|chance| {
            let odds = race_odds(&view.track, view.dice, view.spaces, RACES, rng);
            (chance, odds)
        });

        let mut most = self.worth;
        let mut best = None;
        for action in legal {
            let expected = match action {
                CamelUpAction::Roll => None,
                CamelUpAction::TakeTile(camel) => Some(next_tile_pays(view, &odds, *camel)),
                CamelUpAction::PlaceDesert(tile) => {
                    let gain = desert_pays(view, &odds, tile);
                    (self.desert && gain > 0.0).then_some(gain)
                }
                CamelUpAction::BetWinner(_) if self.leader.is_some() => None,
                CamelUpAction::BetWinner(_) | CamelUpAction::BetLoser(_) => race
                    .as_ref()
                    .and_then(|(chance, odds)| race_pays(view, odds, action, *chance)),
            };
            // The first of equally good bets wins, but a bet worth just enough still counts.
            let better = |coins| coins > most || (best.is_none() && coins == most);
            if let Some(coins) = expected.filter(|coins| better(*coins)) {
                most = coins;
                best = Some(*action);
            }
        }
        match best {
            Some(CamelUpAction::PlaceDesert(tile)) => {
                CamelUpAction::PlaceDesert(best_side(view, tile))
            }
            Some(action) => action,
            None => CamelUpAction::Roll,
        }
    }
}

/// What a leg tile is expected to pay.
fn tile_pays(odds: &LegOdds, tile: LegTile) -> f64 {
    let first = odds.first[usize::from(tile.camel.0)];
    let second = odds.second[usize::from(tile.camel.0)];
    first * f64::from(tile.value) + second - (1.0 - first - second)
}

fn next_tile_pays(view: &CamelUpView, odds: &LegOdds, camel: Camel) -> f64 {
    let value = LEG_TILES[usize::from(view.taken[usize::from(camel.0)])];
    tile_pays(odds, LegTile { camel, value })
}

/// What a race card is expected to pay if every card already on its pile is right, or `None` if
/// its camel has less than `chance`.
fn race_pays(
    view: &CamelUpView,
    odds: &RaceOdds,
    action: &CamelUpAction,
    chance: f64,
) -> Option<f64> {
    let (p, pile) = match action {
        CamelUpAction::BetWinner(camel) => {
            (odds.winner[usize::from(camel.0)], view.winner_bets.len())
        }
        CamelUpAction::BetLoser(camel) => (odds.loser[usize::from(camel.0)], view.loser_bets.len()),
        _ => return None,
    };
    let payout = RACE_PAYOUTS.get(pile).copied().unwrap_or(1);
    (p >= chance).then_some(card_pays(p, payout))
}

/// The coins that a desert tile is expected to collect this leg, beyond what it collects where
/// it already is.
fn desert_pays(view: &CamelUpView, odds: &LegOdds, tile: &DesertTile) -> f64 {
    let landings = |tile: &DesertTile| odds.landings[usize::from(tile.space)];
    let current = view.players[view.seat].desert;
    landings(tile) - current.as_ref().map_or(0.0, landings)
}

/// The same place, with the side up that does most for the leg tiles the player has taken.
fn best_side(view: &CamelUpView, tile: DesertTile) -> DesertTile {
    let me = &view.players[view.seat];
    let pays = |side| {
        let mut track = view.track;
        if let Some(old) = me.desert {
            track.set_tile(old.space, None);
        }
        track.set_tile(tile.space, Some(side));
        let odds = leg_odds(&track, view.dice, view.spaces);
        let tiles = me.leg_tiles.iter();
        tiles.map(|tile| tile_pays(&odds, *tile)).sum::<f64>()
    };
    let side = if pays(Side::Mirage) > pays(Side::Oasis) {
        Side::Mirage
    } else {
        Side::Oasis
    };
    DesertTile { side, ..tile }
}

/// The exact odds for this leg. The last ones worked out are kept for the thread, because bets
/// don't change them and every bot at the table asks for the same ones.
fn current_odds(track: &Track, dice: Camels, spaces: u8) -> Arc<LegOdds> {
    type Key = (Track, Camels, u8);
    thread_local! {
        static LAST: RefCell<Option<(Key, Arc<LegOdds>)>> = const { RefCell::new(None) };
    }
    let key = (*track, dice, spaces);
    LAST.with_borrow_mut(|last| match last {
        Some((known, odds)) if *known == key => Arc::clone(odds),
        _ => {
            let odds = Arc::new(leg_odds(track, dice, spaces));
            *last = Some((key, Arc::clone(&odds)));
            odds
        }
    })
}
