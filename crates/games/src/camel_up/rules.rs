use gf_core::{Game, GameRng, Seat, Turn};
use rand::RngExt;
use serde::{Deserialize, Serialize};

use super::{CAMELS, Camel, CamelUpSettings, Camels, SettingsError, Side, Track};

/// What the leg tiles of each camel are worth, in the order they are taken.
pub const LEG_TILES: [u8; 3] = [5, 3, 2];

/// What correct race cards pay, in the order they were placed. Any after these pay 1.
pub const RACE_PAYOUTS: [u8; 4] = [8, 5, 3, 2];

/// The rules of Camel Up.
#[derive(Clone, Debug)]
pub struct CamelUp {
    settings: CamelUpSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CamelUpAction {
    /// Take a pyramid tile, worth a coin when the leg ends, and roll one of the dice left.
    Roll,
    /// Take the top leg tile of a camel.
    TakeTile(Camel),
    /// Put the player's desert tile on a space, moving it if it is already out.
    PlaceDesert(DesertTile),
    /// Put a race card face down on the pile for the overall winner.
    BetWinner(Camel),
    /// Put a race card face down on the pile for the overall loser.
    BetLoser(Camel),
}

/// Which die came out, and what it shows. During setup it says where a camel starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollOutcome {
    pub camel: Camel,
    pub steps: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DesertTile {
    pub space: u8,
    pub side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LegTile {
    pub camel: Camel,
    pub value: u8,
}

/// Everything about a player that the others can see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Player {
    pub coins: u32,
    pub leg_tiles: Vec<LegTile>,
    pub pyramid_tiles: u8,
    pub desert: Option<DesertTile>,
}

/// A race card on the winner or loser pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaceBet {
    pub seat: Seat,
    /// `None` in the view of anyone but the player who placed it.
    pub camel: Option<Camel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The camels are being placed.
    Setup,
    Choosing(Seat),
    /// This seat has taken a pyramid tile, and its die is about to come out.
    Rolling(Seat),
    Over,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CamelUpState {
    pub track: Track,
    /// The camels that have yet to move this leg, or to be placed during setup.
    pub dice: Camels,
    /// How many leg tiles of each camel have been taken.
    pub taken: [u8; CAMELS],
    pub players: Vec<Player>,
    /// The piles of race cards, first placed first.
    pub winner_bets: Vec<RaceBet>,
    pub loser_bets: Vec<RaceBet>,
    phase: Phase,
}

/// What one player can see: all of it except the race cards of the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CamelUpView {
    pub seat: Seat,
    /// Spaces before the finish line.
    pub spaces: u8,
    pub track: Track,
    /// The camels that have yet to move this leg.
    pub dice: Camels,
    /// How many leg tiles of each camel have been taken.
    pub taken: [u8; CAMELS],
    pub players: Vec<Player>,
    /// The race cards this player still holds.
    pub hand: Camels,
    /// The piles of race cards, first placed first.
    pub winner_bets: Vec<RaceBet>,
    pub loser_bets: Vec<RaceBet>,
}

/// What everyone starts with.
const STARTING_COINS: u32 = 3;

/// The faces of each camel's die, which are all equally likely.
pub const STEPS: [u8; 3] = [1, 2, 3];

impl CamelUp {
    pub fn new(settings: CamelUpSettings) -> Result<Self, SettingsError> {
        settings.check()?;
        Ok(Self { settings })
    }

    pub fn settings(&self) -> &CamelUpSettings {
        &self.settings
    }

    /// Where a seat may put its desert tile.
    fn desert_spaces(&self, s: &CamelUpState, seat: Seat) -> impl Iterator<Item = u8> {
        let camels = Camel::all().map(|camel| s.track.position(camel));
        let own = s.players[seat].desert.map(|tile| tile.space);
        let others = s.players.iter().enumerate();
        let others = others.filter(move |(other, _)| *other != seat);
        let tiles = others.filter_map(|(_, player)| player.desert);
        let near_tiles = tiles.flat_map(|tile| tile.space - 1..=tile.space + 1);
        let taken: Vec<u8> = camels.chain(own).chain(near_tiles).collect();
        (2..=self.settings.spaces).filter(move |space| !taken.contains(space))
    }

    fn end_race(&self, s: &mut CamelUpState) {
        let ranking = s.track.ranking();
        let mut gains = vec![0; s.players.len()];
        for (bets, right) in [
            (&s.winner_bets, ranking[0]),
            (&s.loser_bets, ranking[CAMELS - 1]),
        ] {
            let mut payouts = RACE_PAYOUTS.into_iter();
            for bet in bets {
                gains[bet.seat] += if bet.camel == Some(right) {
                    i32::from(payouts.next().unwrap_or(1))
                } else {
                    -1
                };
            }
        }
        for (player, gain) in s.players.iter_mut().zip(gains) {
            player.pay(gain);
        }
        s.phase = Phase::Over;
    }
}

impl CamelUpState {
    /// The race cards a seat still holds: one for each camel it hasn't bet on.
    fn hand(&self, seat: Seat) -> Camels {
        let mut hand = Camels::all();
        let bets = self.winner_bets.iter().chain(&self.loser_bets);
        for bet in bets.filter(|bet| bet.seat == seat) {
            hand.remove(bet.camel.expect("only views hide the camel"));
        }
        hand
    }

    /// Pays out the leg and puts its tiles and dice back.
    fn end_leg(&mut self) {
        let ranking = self.track.ranking();
        for player in &mut self.players {
            let tiles = player.leg_tiles.drain(..).map(|tile| {
                if tile.camel == ranking[0] {
                    i32::from(tile.value)
                } else if tile.camel == ranking[1] {
                    1
                } else {
                    -1
                }
            });
            let gain = tiles.sum::<i32>() + i32::from(player.pyramid_tiles);
            player.pay(gain);
            player.pyramid_tiles = 0;
            player.desert = None;
        }
        self.track.clear_tiles();
        self.dice = Camels::all();
        self.taken = [0; CAMELS];
    }
}

impl Player {
    /// Adds a gain or takes away a loss. Nobody goes below nothing.
    fn pay(&mut self, gain: i32) {
        self.coins = self.coins.saturating_add_signed(gain);
    }
}

impl Game for CamelUp {
    type State = CamelUpState;
    type Action = CamelUpAction;
    type Outcome = RollOutcome;
    type View = CamelUpView;

    fn seats(&self) -> usize {
        self.settings.players
    }

    fn start(&self) -> CamelUpState {
        let player = Player {
            coins: STARTING_COINS,
            ..Player::default()
        };
        CamelUpState {
            track: Track::default(),
            dice: Camels::all(),
            taken: [0; CAMELS],
            players: vec![player; self.settings.players],
            winner_bets: Vec::new(),
            loser_bets: Vec::new(),
            phase: Phase::Setup,
        }
    }

    fn turn(&self, s: &CamelUpState) -> Turn {
        match s.phase {
            Phase::Setup | Phase::Rolling(_) => Turn::Chance,
            Phase::Choosing(seat) => Turn::Choose(seat),
            Phase::Over => Turn::Over,
        }
    }

    fn actions(&self, s: &CamelUpState) -> Vec<CamelUpAction> {
        let Phase::Choosing(seat) = s.phase else {
            return Vec::new();
        };
        let mut actions = vec![CamelUpAction::Roll];
        let left = |camel: &Camel| usize::from(s.taken[usize::from(camel.0)]) < LEG_TILES.len();
        actions.extend(Camel::all().filter(left).map(CamelUpAction::TakeTile));
        for space in self.desert_spaces(s, seat) {
            for side in [Side::Oasis, Side::Mirage] {
                actions.push(CamelUpAction::PlaceDesert(DesertTile { space, side }));
            }
        }
        let hand = s.hand(seat);
        actions.extend(hand.iter().map(CamelUpAction::BetWinner));
        actions.extend(hand.iter().map(CamelUpAction::BetLoser));
        actions
    }

    fn apply(&self, s: &mut CamelUpState, a: &CamelUpAction) {
        let Phase::Choosing(seat) = s.phase else {
            panic!("nobody has a choice to make");
        };
        let player = &mut s.players[seat];
        match *a {
            CamelUpAction::Roll => {
                player.pyramid_tiles += 1;
                s.phase = Phase::Rolling(seat);
                return;
            }
            CamelUpAction::TakeTile(camel) => {
                let taken = &mut s.taken[usize::from(camel.0)];
                let value = LEG_TILES[usize::from(*taken)];
                *taken += 1;
                player.leg_tiles.push(LegTile { camel, value });
            }
            CamelUpAction::PlaceDesert(tile) => {
                if let Some(old) = player.desert.replace(tile) {
                    s.track.set_tile(old.space, None);
                }
                s.track.set_tile(tile.space, Some(tile.side));
            }
            CamelUpAction::BetWinner(camel) => s.winner_bets.push(RaceBet {
                seat,
                camel: Some(camel),
            }),
            CamelUpAction::BetLoser(camel) => s.loser_bets.push(RaceBet {
                seat,
                camel: Some(camel),
            }),
        }
        s.phase = Phase::Choosing((seat + 1) % self.settings.players);
    }

    fn sample(&self, s: &CamelUpState, rng: &mut GameRng) -> RollOutcome {
        let index = rng.random_range(0..usize::from(s.dice.count()));
        let camel = s.dice.iter().nth(index).expect("a die is left");
        let steps = STEPS[rng.random_range(0..STEPS.len())];
        RollOutcome { camel, steps }
    }

    fn outcomes(&self, s: &CamelUpState) -> Option<Vec<(RollOutcome, f64)>> {
        let p = 1.0 / f64::from(s.dice.count()) / STEPS.len() as f64;
        let rolls = s.dice.iter().flat_map(|camel| {
            let outcome = move |steps| RollOutcome { camel, steps };
            STEPS.map(outcome)
        });
        Some(rolls.map(|outcome| (outcome, p)).collect())
    }

    fn resolve(&self, s: &mut CamelUpState, o: &RollOutcome) {
        s.dice.remove(o.camel);
        let leg_over = s.dice.count() == 0;
        let seat = match s.phase {
            Phase::Rolling(seat) => seat,
            // The rules let camels that start together stack in any order.
            _ => {
                s.track.place(o.camel, o.steps);
                if leg_over {
                    s.dice = Camels::all();
                    s.phase = Phase::Choosing(0);
                }
                return;
            }
        };

        if let Some(space) = s.track.advance(o.camel, o.steps) {
            let owner = |player: &&mut Player| player.desert.is_some_and(|t| t.space == space);
            let owner = s.players.iter_mut().find(owner);
            owner.expect("every desert tile has an owner").coins += 1;
        }
        let race_over = s.track.front() > self.settings.spaces;
        if leg_over || race_over {
            s.end_leg();
        }
        if race_over {
            self.end_race(s);
        } else {
            s.phase = Phase::Choosing((seat + 1) % self.settings.players);
        }
    }

    fn view(&self, s: &CamelUpState, seat: Seat) -> CamelUpView {
        let hide = |bets: &[RaceBet]| {
            let bets = bets.iter().map(|bet| RaceBet {
                seat: bet.seat,
                camel: bet.camel.filter(|_| bet.seat == seat),
            });
            bets.collect()
        };
        CamelUpView {
            seat,
            spaces: self.settings.spaces,
            track: s.track,
            dice: s.dice,
            taken: s.taken,
            players: s.players.clone(),
            hand: s.hand(seat),
            winner_bets: hide(&s.winner_bets),
            loser_bets: hide(&s.loser_bets),
        }
    }

    fn result(&self, s: &CamelUpState) -> Option<Vec<f64>> {
        if s.phase != Phase::Over {
            return None;
        }
        let most = s.players.iter().map(|player| player.coins).max();
        let won = |player: &Player| Some(player.coins) == most;
        let winners = s.players.iter().filter(|player| won(player)).count();
        let share = |player| {
            if won(player) {
                1.0 / winners as f64
            } else {
                0.0
            }
        };
        Some(s.players.iter().map(share).collect())
    }

    fn fields(&self, s: &CamelUpState) -> Vec<(&'static str, f64)> {
        let me = match s.phase {
            Phase::Choosing(seat) | Phase::Rolling(seat) => seat,
            Phase::Setup | Phase::Over => 0,
        };
        let coins = |player: &Player| f64::from(player.coins);
        let others = s.players.iter().enumerate().filter(|(seat, _)| *seat != me);
        let best = others.map(|(_, player)| coins(player)).fold(0.0, f64::max);
        vec![
            ("coins", coins(&s.players[me])),
            ("best_opponent_coins", best),
            ("dice_left", f64::from(s.dice.count())),
            ("front_space", f64::from(s.track.front())),
        ]
    }
}
