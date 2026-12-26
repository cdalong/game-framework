//! Camel Up on the command line: its options, the bots that play it, and how a game is printed.

use std::error::Error;
use std::fmt::Write;
use std::sync::Arc;

use clap::Args;
use gf_core::{Event, Game, GameSeed, Observer, play};
use gf_experiments::{Entrant, Factory};
use gf_games::camel_up::{
    CAMELS, Camel, CamelUp, CamelUpAction, CamelUpSettings, CamelUpState, LEG_TILES, Player,
    RACE_PAYOUTS, Side,
};
use gf_strategies::RandomBot;
use gf_strategies::camel_up::{Bettor, Roller, card_pays, start_odds};
use thiserror::Error;

use crate::experiment::{MatchArgs, TopArgs, describe};
use crate::spec::Grid;
use crate::{MAX_CHOICES, PlayArgs};

/// Where a swept value goes in the name of a strategy.
const GAP: &str = "{}";

/// The size of the track.
#[derive(Args)]
#[command(next_help_heading = "Track")]
pub struct TrackArgs {
    /// Spaces before the finish line.
    #[arg(long, default_value_t = CamelUpSettings::default().spaces)]
    spaces: u8,
}

#[derive(Args)]
pub struct ValuesArgs {
    /// The strategy to try, with {} where each value goes, such as leg:1:race{}
    #[arg(long, default_value = "leg:{}")]
    strategy: String,
    /// The values to try, as from:to:step, such as 0:3:0.5
    #[arg(long)]
    values: Grid,
    /// Seats at the table. The baseline fills all but one.
    #[arg(long, default_value_t = CamelUpSettings::default().players)]
    players: usize,
    /// The strategy that every setting plays against.
    #[arg(long, default_value = "roll")]
    baseline: String,
    #[command(flatten)]
    sweep: TopArgs,
    #[command(flatten)]
    rules: TrackArgs,
}

#[derive(Args)]
pub struct StartArgs {
    /// Races to run, each from a new start.
    #[arg(long, default_value_t = 1_000_000, value_parser = clap::value_parser!(u64).range(1..))]
    races: u64,
    /// The same seed always gives the same results.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[command(flatten)]
    rules: TrackArgs,
}

#[derive(Debug, Error)]
#[error(
    "{text:?} is not a Camel Up strategy. Valid forms:
  random
  roll                    always rolls for the sure coin
  leg:<coins>             bets on the leg when a tile should pay at least this much, 0 or above;
                          rolling pays 1
These can follow, in this order:
  :race<percent>          also bets on the race once a camel has this chance of winning or of
                          coming last, 0 to 100
  :front<space>           bets on the leader to win once it reaches this space, 1 or above;
                          the chance above is then only for coming last
  :desert                 also places the desert tile"
)]
struct SpecError {
    text: String,
}

/// Plays one game and returns the text to print.
pub fn play_camel_up(args: &PlayArgs<TrackArgs>) -> Result<String, Box<dyn Error>> {
    let players = entrants(&args.players)?;
    let game = args.rules.game(players.len())?;
    let mut bots: Vec<_> = players.iter().map(|player| (player.make)()).collect();
    let seed = GameSeed {
        run: args.seed,
        game: 0,
    };
    let mut transcript = Transcript {
        names: players.into_iter().map(|player| player.name).collect(),
        state: game.start(),
        text: String::new(),
    };
    play(&game, &mut bots, seed, MAX_CHOICES, &mut transcript)?;
    Ok(transcript.text)
}

/// Plays one match and returns the text to print.
pub fn match_camel_up(args: &MatchArgs<TrackArgs>) -> Result<String, Box<dyn Error>> {
    let players = entrants(&args.players)?;
    let game = args.rules.game(players.len())?;
    let (result, mut text) = args.run("camel-up", game.settings(), &game, &players)?;
    writeln!(text, "{}", describe("Going first", &result.seat_rates[0]))?;
    writeln!(text, "{}", equal_share(players.len()))?;
    Ok(text)
}

/// Sweeps one number in a strategy and returns the text to print.
pub fn sweep_camel_up(args: &ValuesArgs) -> Result<String, Box<dyn Error>> {
    let game = args.rules.game(args.players)?;
    let baseline = entrant(&args.baseline)?;
    if !args.strategy.contains(GAP) {
        return Err(format!("--strategy needs {GAP} where each value goes").into());
    }
    let values = args.values.values().into_iter();
    let settings: Vec<_> = values
        .map(|value| entrant(&args.strategy.replace(GAP, &value.to_string())))
        .collect::<Result<_, _>>()?;
    let text = args
        .sweep
        .run("camel-up", game.settings(), &game, &settings, &baseline)?;
    Ok(format!("{}\n{text}", equal_share(args.players)))
}

/// Sets the odds of each starting place against what race cards pay, and returns the text to print.
pub fn start_camel_up(args: &StartArgs) -> Result<String, Box<dyn Error>> {
    // How many are betting makes no difference to the camels.
    let game = args.rules.game(CamelUpSettings::default().players)?;
    let odds = start_odds(&game, args.races, args.seed);
    let mut text = format!(
        "{} races. Coins a race card should pay if placed before anyone rolls.\nRolling pays 1.\n",
        args.races
    );
    for (title, chances) in [("To win", odds.winner), ("To come last", odds.loser)] {
        write!(text, "\n{title:<14}{:>7}", "chance")?;
        for card in ["1st card", "2nd card", "3rd card", "4th card", "later"] {
            write!(text, "{card:>10}")?;
        }
        writeln!(text)?;
        for (place, chance) in ["1st", "2nd", "3rd", "4th", "5th"].iter().zip(chances) {
            write!(text, "  {place:<12}{:>6.1}%", chance * 100.0)?;
            for payout in RACE_PAYOUTS.into_iter().chain([1]) {
                write!(text, "{:>10.2}", card_pays(chance, payout))?;
            }
            writeln!(text)?;
        }
    }
    Ok(text)
}

/// What to measure win rates against when there are more than two players.
fn equal_share(players: usize) -> String {
    let share = 100.0 / players as f64;
    format!("{players} players, {share:.1}% each if everyone were equal")
}

impl TrackArgs {
    fn game(&self, players: usize) -> Result<CamelUp, Box<dyn Error>> {
        Ok(CamelUp::new(CamelUpSettings {
            players,
            spaces: self.spaces,
        })?)
    }
}

/// Finds the strategies in a comma-separated list, one for each seat.
fn entrants(list: &str) -> Result<Vec<Entrant<CamelUp>>, SpecError> {
    list.split(',').map(|name| entrant(name.trim())).collect()
}

fn entrant(name: &str) -> Result<Entrant<CamelUp>, SpecError> {
    let make: Factory<CamelUp> = match name {
        "random" => Arc::new(|| Box::new(RandomBot)),
        "roll" => Arc::new(|| Box::new(Roller)),
        _ => {
            let bot = bettor(name).ok_or_else(|| SpecError { text: name.into() })?;
            Arc::new(move || Box::new(bot))
        }
    };
    Ok(Entrant {
        name: name.into(),
        make,
    })
}

fn bettor(name: &str) -> Option<Bettor> {
    let mut parts = name.strip_prefix("leg:")?.split(':').peekable();
    let worth: f64 = parts.next()?.parse().ok()?;
    if !worth.is_finite() || worth < 0.0 {
        return None;
    }
    let race = match parts.next_if(|part| part.starts_with("race")) {
        Some(part) => {
            let percent: f64 = part["race".len()..].parse().ok()?;
            if !(0.0..=100.0).contains(&percent) {
                return None;
            }
            Some(percent / 100.0)
        }
        None => None,
    };
    let leader = match parts.next_if(|part| part.starts_with("front")) {
        Some(part) => {
            let space: u8 = part["front".len()..].parse().ok()?;
            Some((space > 0).then_some(space)?)
        }
        None => None,
    };
    let desert = parts.next_if_eq(&"desert").is_some();
    parts.next().is_none().then_some(Bettor {
        worth,
        race,
        leader,
        desert,
    })
}

/// Follows a game and builds up its text.
struct Transcript {
    names: Vec<String>,
    /// Kept in step with the game, because chance events don't say what they lead to.
    state: CamelUpState,
    text: String,
}

impl Transcript {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn roll(&mut self, game: &CamelUp, outcome: &<CamelUp as Game>::Outcome) {
        let setting_up = self.state.track.position(outcome.camel) == 0;
        let last = self.state.dice.count() == 1;
        game.resolve(&mut self.state, outcome);
        if setting_up {
            if last {
                self.line(&format!("Start | {}", stacks(&self.state)));
            }
            return;
        }
        // The line was begun when the player chose to roll.
        let stacks = stacks(&self.state);
        self.line(&format!(
            "rolls {} {} | {stacks}",
            outcome.camel, outcome.steps
        ));
        if last {
            self.line(&format!("\nLeg over | {}\n", coins(&self.state.players)));
        }
    }
}

impl Observer<CamelUp> for Transcript {
    fn on_event(&mut self, game: &CamelUp, event: &Event<'_, CamelUp>) {
        match event {
            Event::Start { seed } => {
                self.line(&format!("Camel Up, seed {}", seed.run));
                for (index, name) in self.names.clone().iter().enumerate() {
                    self.line(&format!("P{}: {name}", index + 1));
                }
                self.line("");
            }
            Event::Chance { outcome } => self.roll(game, outcome),
            Event::Choice {
                seat,
                before,
                action,
            } => {
                let coins = before.players[*seat].coins;
                self.text.push_str(&format!("P{} {coins:>3} | ", seat + 1));
                if **action != CamelUpAction::Roll {
                    self.line(&bet(before, action));
                }
                game.apply(&mut self.state, action);
            }
            Event::End { report, state } => {
                self.line("");
                self.line(&format!("Final coins: {}", coins(&state.players)));
                let Some(result) = &report.result else {
                    self.line(&format!(
                        "Unfinished: stopped after {} choices",
                        report.choices
                    ));
                    return;
                };
                let players = result.iter().zip(&self.names).enumerate();
                let winners: Vec<_> = players
                    .filter(|(_, (share, _))| **share > 0.0)
                    .map(|(seat, (_, name))| format!("P{} ({name})", seat + 1))
                    .collect();
                let title = match winners.len() {
                    1 => "Winner",
                    _ => "Shared win",
                };
                self.line(&format!("{title}: {}", winners.join(" and ")));
            }
        }
    }
}

/// What a player does instead of rolling.
fn bet(before: &CamelUpState, action: &CamelUpAction) -> String {
    match action {
        CamelUpAction::Roll => "rolls".into(),
        CamelUpAction::TakeTile(camel) => {
            let value = LEG_TILES[usize::from(before.taken[usize::from(camel.0)])];
            format!("takes the {camel} {value}")
        }
        CamelUpAction::PlaceDesert(tile) => {
            let side = match tile.side {
                Side::Oasis => "an oasis",
                Side::Mirage => "a mirage",
            };
            format!("puts {side} on {}", tile.space)
        }
        CamelUpAction::BetWinner(camel) => format!("bets on {camel} to win the race"),
        CamelUpAction::BetLoser(camel) => format!("bets on {camel} to lose the race"),
    }
}

/// The spaces with camels on them, each stack from the bottom up, such as `3 blue white, 5 green`.
fn stacks(state: &CamelUpState) -> String {
    let mut ranking: [Camel; CAMELS] = state.track.ranking();
    ranking.reverse();
    let mut spaces: Vec<String> = Vec::new();
    let mut last = 0;
    for camel in ranking {
        let space = state.track.position(camel);
        match spaces.last_mut() {
            Some(stack) if space == last => stack.push_str(&format!(" {camel}")),
            _ => spaces.push(format!("{space} {camel}")),
        }
        last = space;
    }
    spaces.join(", ")
}

fn coins(players: &[Player]) -> String {
    let players = players.iter().enumerate();
    let coins: Vec<_> = players
        .map(|(seat, player)| format!("P{} {}", seat + 1, player.coins))
        .collect();
    coins.join(", ")
}
