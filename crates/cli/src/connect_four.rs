//! Connect Four on the command line: its options, the bots that play it, and how a game is printed.

use std::error::Error;
use std::fmt::Write;
use std::sync::Arc;

use clap::Args;
use gf_core::{Event, Game, GameSeed, Observer, RunError, play};
use gf_experiments::{Entrant, Factory};
use gf_games::connect_four::{ConnectFour, ConnectFourSettings, ConnectFourState};
use gf_strategies::RandomBot;
use gf_strategies::connect_four::Lookahead;
use thiserror::Error;

use crate::experiment::{MatchArgs, TopArgs, describe};
use crate::spec::Grid;
use crate::{MAX_CHOICES, PlayArgs};

/// The furthest that bots may look ahead. Each further move takes several times longer.
const MAX_LOOKAHEAD: u8 = 12;

/// The size of the board. Anything left out keeps its usual value.
#[derive(Args)]
#[command(next_help_heading = "Board")]
pub struct BoardArgs {
    #[arg(long, default_value_t = ConnectFourSettings::default().columns)]
    columns: u8,
    #[arg(long, default_value_t = ConnectFourSettings::default().rows)]
    rows: u8,
    /// Pieces in a row that win.
    #[arg(long, default_value_t = ConnectFourSettings::default().connect)]
    connect: u8,
}

#[derive(Args)]
pub struct LookaheadArgs {
    /// How many moves ahead to try looking, as from:to:step, such as 0:6:1
    #[arg(long)]
    lookahead: Grid,
    /// Have every setting prefer central columns.
    #[arg(long)]
    centre: bool,
    /// The strategy that every setting plays against.
    #[arg(long, default_value = "lookahead:2")]
    baseline: String,
    #[command(flatten)]
    sweep: TopArgs,
    #[command(flatten)]
    rules: BoardArgs,
}

#[derive(Debug, Error)]
#[error(
    "{text:?} is not a Connect Four strategy. Valid forms:
  random
  lookahead:<moves>          sees wins and losses up to this many moves away, 0 to {MAX_LOOKAHEAD}
  lookahead:<moves>:centre   the same, choosing the most central of equally good columns"
)]
struct SpecError {
    text: String,
}

/// Plays one game and returns the text to print.
pub fn play_connect_four(args: &PlayArgs<BoardArgs>) -> Result<String, Box<dyn Error>> {
    let game = args.rules.game()?;
    let players = entrants(&game, &args.players)?;
    let mut bots: Vec<_> = players.iter().map(|player| (player.make)()).collect();
    let seed = GameSeed {
        run: args.seed,
        game: 0,
    };
    let mut transcript = Transcript {
        names: players.into_iter().map(|player| player.name).collect(),
        text: String::new(),
    };
    play(&game, &mut bots, seed, MAX_CHOICES, &mut transcript)?;
    Ok(transcript.text)
}

/// Plays one match and returns the text to print.
pub fn match_connect_four(args: &MatchArgs<BoardArgs>) -> Result<String, Box<dyn Error>> {
    let game = args.rules.game()?;
    let players = entrants(&game, &args.players)?;
    let (result, mut text) = args.run("connect-four", game.settings(), &game, &players)?;

    let drawn = |report: &Option<Vec<f64>>| report.as_ref().is_some_and(|r| r[0] == r[1]);
    let draws = result.rows.iter().filter(|row| drawn(&row.report.result));
    let share = 100.0 * draws.count() as f64 / result.rows.len() as f64;
    writeln!(text, "{}", describe("Going first", &result.seat_rates[0]))?;
    writeln!(
        text,
        "  {:<32} {share:5.1}%  (each counted as half a win)",
        "Drawn"
    )?;
    Ok(text)
}

/// Sweeps how far ahead to look and returns the text to print.
pub fn sweep_connect_four(args: &LookaheadArgs) -> Result<String, Box<dyn Error>> {
    let game = args.rules.game()?;
    let baseline = entrant(&game, &args.baseline)?;
    let mut settings = Vec::new();
    for moves in args.lookahead.values() {
        if moves.fract() != 0.0 {
            return Err("the moves to look ahead must be whole numbers".into());
        }
        let centre = if args.centre { ":centre" } else { "" };
        settings.push(entrant(&game, &format!("lookahead:{moves}{centre}"))?);
    }
    args.sweep
        .run("connect-four", game.settings(), &game, &settings, &baseline)
}

impl BoardArgs {
    fn game(&self) -> Result<ConnectFour, Box<dyn Error>> {
        Ok(ConnectFour::new(ConnectFourSettings {
            columns: self.columns,
            rows: self.rows,
            connect: self.connect,
        })?)
    }
}

/// Finds the strategies in a comma-separated list, one for each seat.
fn entrants(game: &ConnectFour, list: &str) -> Result<Vec<Entrant<ConnectFour>>, Box<dyn Error>> {
    let players: Vec<_> = list
        .split(',')
        .map(|name| entrant(game, name.trim()))
        .collect::<Result<_, _>>()?;
    if players.len() != game.seats() {
        return Err(Box::new(RunError::SeatCount {
            expected: game.seats(),
            got: players.len(),
        }));
    }
    Ok(players)
}

fn entrant(game: &ConnectFour, name: &str) -> Result<Entrant<ConnectFour>, SpecError> {
    let parts: Vec<&str> = name.split(':').collect();
    let lookahead = |moves: &str, prefer_centre| -> Option<Factory<ConnectFour>> {
        let moves = moves.parse().ok().filter(|moves| *moves <= MAX_LOOKAHEAD)?;
        let bot = Lookahead {
            game: game.clone(),
            moves,
            prefer_centre,
        };
        Some(Arc::new(move || Box::new(bot.clone())))
    };
    let make: Option<Factory<ConnectFour>> = match parts[..] {
        ["random"] => Some(Arc::new(|| Box::new(RandomBot))),
        ["lookahead", moves] => lookahead(moves, false),
        ["lookahead", moves, "centre"] => lookahead(moves, true),
        _ => None,
    };
    Ok(Entrant {
        name: name.into(),
        make: make.ok_or_else(|| SpecError { text: name.into() })?,
    })
}

/// Follows a game and builds up its text.
struct Transcript {
    names: Vec<String>,
    text: String,
}

impl Transcript {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// Draws the board, with X for the first player and O for the second.
    fn board(&mut self, game: &ConnectFour, state: &ConnectFourState) {
        let columns = game.settings().columns;
        for row in (0..game.settings().rows).rev() {
            let piece = |column| match game.piece(state, column, row) {
                Some(0) => "X",
                Some(_) => "O",
                None => ".",
            };
            self.line(&(0..columns).map(piece).collect::<Vec<_>>().join(" "));
        }
        let numbers: Vec<_> = (1..=columns).map(|column| column.to_string()).collect();
        self.line(&numbers.join(" "));
    }
}

impl Observer<ConnectFour> for Transcript {
    fn on_event(&mut self, game: &ConnectFour, event: &Event<'_, ConnectFour>) {
        match event {
            Event::Start { seed } => {
                self.line(&format!("Connect Four, seed {}", seed.run));
                for (index, name) in self.names.clone().iter().enumerate() {
                    self.line(&format!("P{}: {name}", index + 1));
                }
                self.line("");
            }
            Event::Chance { .. } => {}
            Event::Choice { seat, action, .. } => {
                self.line(&format!("P{} | column {}", seat + 1, action.0 + 1));
            }
            Event::End { state, .. } => {
                self.line("");
                self.board(game, state);
                self.line("");
                self.line(&match state.winner() {
                    Some(seat) => format!("Winner: P{} ({})", seat + 1, self.names[seat]),
                    None => "Draw".into(),
                });
            }
        }
    }
}
