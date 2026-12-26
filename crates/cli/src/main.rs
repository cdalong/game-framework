//! The `gf` command.

mod camel_up;
mod connect_four;
mod experiment;
mod spec;
mod table;
mod transcript;

use std::error::Error;
use std::io::{self, ErrorKind, Write};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use gf_core::{GameSeed, play};

use camel_up::{
    StartArgs, TrackArgs, ValuesArgs, match_camel_up, play_camel_up, start_camel_up, sweep_camel_up,
};
use connect_four::{
    BoardArgs, LookaheadArgs, match_connect_four, play_connect_four, sweep_connect_four,
};
use experiment::{
    BestRuleArgs, MatchArgs, SeatsArgs, SweepArgs, best_rule_dice, match_dice, seats_dice,
    sweep_dice,
};
use spec::split_players;
use table::{RuleArgs, Table};
use transcript::Transcript;

/// Ends games between bots too reckless to finish. Most games take fewer than 200 choices.
const MAX_CHOICES: u32 = 2_000;

/// Simulates games and compares strategies.
#[derive(Parser)]
#[command(name = "gf", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Play one game and print every choice.
    #[command(subcommand)]
    Play(AnyGame<PlayArgs<RuleArgs>, PlayArgs<BoardArgs>, PlayArgs<TrackArgs>>),
    /// Play many games between strategies and record who wins.
    #[command(subcommand)]
    Match(AnyGame<MatchArgs<RuleArgs>, MatchArgs<BoardArgs>, MatchArgs<TrackArgs>>),
    /// Try a range of settings against a baseline to find the best.
    #[command(subcommand)]
    Sweep(AnyGame<SweepArgs, LookaheadArgs, ValuesArgs>),
    /// Measure how much the order of play matters, at every size of table.
    #[command(subcommand)]
    Seats(DiceOnly<SeatsArgs>),
    /// Find the simple rule that loses least to perfect play.
    #[command(subcommand)]
    BestRule(DiceOnly<BestRuleArgs>),
    /// Show how each starting place gets on, and what betting on it should pay.
    #[command(subcommand)]
    Start(CamelUpOnly<StartArgs>),
}

/// The game a command is for, with the options that game takes.
#[derive(Subcommand)]
#[command(subcommand_value_name = "GAME", subcommand_help_heading = "Games")]
enum AnyGame<D: Args, C: Args, U: Args> {
    /// The game usually called Farkle.
    Dice(D),
    /// Drop pieces into columns, and get four in a row to win.
    ConnectFour(C),
    /// Bet on a race between camels that ride on each other's backs.
    CamelUp(U),
}

/// For commands that make sense for Dice alone.
#[derive(Subcommand)]
#[command(subcommand_value_name = "GAME", subcommand_help_heading = "Games")]
enum DiceOnly<D: Args> {
    /// The game usually called Farkle.
    Dice(D),
}

/// For commands that make sense for Camel Up alone.
#[derive(Subcommand)]
#[command(subcommand_value_name = "GAME", subcommand_help_heading = "Games")]
enum CamelUpOnly<U: Args> {
    /// Bet on a race between camels that ride on each other's backs.
    CamelUp(U),
}

/// `R` holds the options for the game's own rules.
#[derive(Args)]
struct PlayArgs<R: Args> {
    /// One strategy per seat, separated by commas, such as random,random
    #[arg(long)]
    players: String,
    /// The same seed always gives the same game.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[command(flatten)]
    rules: R,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Play(AnyGame::Dice(args)) => play_dice(&args),
        Command::Play(AnyGame::ConnectFour(args)) => play_connect_four(&args),
        Command::Play(AnyGame::CamelUp(args)) => play_camel_up(&args),
        Command::Match(AnyGame::Dice(args)) => match_dice(&args),
        Command::Match(AnyGame::ConnectFour(args)) => match_connect_four(&args),
        Command::Match(AnyGame::CamelUp(args)) => match_camel_up(&args),
        Command::Sweep(AnyGame::Dice(args)) => sweep_dice(&args),
        Command::Sweep(AnyGame::ConnectFour(args)) => sweep_connect_four(&args),
        Command::Sweep(AnyGame::CamelUp(args)) => sweep_camel_up(&args),
        Command::Seats(DiceOnly::Dice(args)) => seats_dice(&args),
        Command::BestRule(DiceOnly::Dice(args)) => best_rule_dice(&args),
        Command::Start(CamelUpOnly::CamelUp(args)) => start_camel_up(&args),
    };
    match result.and_then(|text| print(&text)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Plays one game of Dice and returns the text to print.
fn play_dice(args: &PlayArgs<RuleArgs>) -> Result<String, Box<dyn Error>> {
    let names = split_players(&args.players);
    let table = Table::new(&args.rules, names.len())?;
    let mut bots = Vec::new();
    for name in &names {
        bots.push((table.entrant(name)?.make)());
    }
    let seed = GameSeed {
        run: args.seed,
        game: 0,
    };
    let mut transcript = Transcript::new(&table.game, names);
    play(&table.game, &mut bots, seed, MAX_CHOICES, &mut transcript)?;
    Ok(transcript.into_text())
}

fn print(text: &str) -> Result<(), Box<dyn Error>> {
    match io::stdout().write_all(text.as_bytes()) {
        // The reader stopped early, as `head` does. That isn't a failure.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}
