//! The `gf` command.

mod cribbage;
mod experiment;
mod spec;
mod table;
mod transcript;

use std::error::Error;
use std::io::{self, ErrorKind, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use gf_core::{GameSeed, play};

use cribbage::{match_cribbage, play_cribbage};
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
    Play {
        game: GameName,
        /// One strategy per seat, separated by commas, such as threshold:1.0,random or expert,random
        #[arg(long)]
        players: String,
        /// The same seed always gives the same game.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[command(flatten)]
        rules: RuleArgs,
    },
    /// Play many games between strategies and record who wins.
    Match {
        game: GameName,
        #[command(flatten)]
        args: MatchArgs,
    },
    /// Try a range of settings against a baseline to find the best.
    Sweep {
        game: DiceOnly,
        #[command(flatten)]
        args: SweepArgs,
    },
    /// Measure how much the order of play matters, at every size of table.
    Seats {
        game: DiceOnly,
        #[command(flatten)]
        args: SeatsArgs,
    },
    /// Find the simple rule that loses least to perfect play.
    BestRule {
        game: DiceOnly,
        #[command(flatten)]
        args: BestRuleArgs,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum GameName {
    /// The game usually called Farkle.
    Dice,
    /// Cribbage for two players.
    Cribbage,
}

/// For commands that only make sense for Dice.
#[derive(Clone, Copy, ValueEnum)]
enum DiceOnly {
    /// The game usually called Farkle.
    Dice,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Play {
            game: GameName::Dice,
            players,
            seed,
            rules,
        } => play_dice(&players, seed, &rules),
        Command::Play {
            game: GameName::Cribbage,
            players,
            seed,
            rules,
        } => play_cribbage(&players, seed, &rules),
        Command::Match {
            game: GameName::Dice,
            args,
        } => match_dice(&args),
        Command::Match {
            game: GameName::Cribbage,
            args,
        } => match_cribbage(&args),
        Command::Sweep {
            game: DiceOnly::Dice,
            args,
        } => sweep_dice(&args),
        Command::Seats {
            game: DiceOnly::Dice,
            args,
        } => seats_dice(&args),
        Command::BestRule {
            game: DiceOnly::Dice,
            args,
        } => best_rule_dice(&args),
    };
    match result.and_then(|text| print(&text)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Plays one game and returns the text to print.
fn play_dice(players: &str, seed: u64, rules: &RuleArgs) -> Result<String, Box<dyn Error>> {
    let names = split_players(players);
    let table = Table::new(rules, names.len())?;
    let mut bots = Vec::new();
    for name in &names {
        bots.push((table.entrant(name)?.make)());
    }
    let seed = GameSeed { run: seed, game: 0 };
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
