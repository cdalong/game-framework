//! The `gf` command.

mod experiment;
mod spec;
mod transcript;

use std::error::Error;
use std::io::{self, ErrorKind, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use gf_core::{GameSeed, play};
use gf_games::dice_game::{DiceGame, DiceGameSettings};

use experiment::{MatchArgs, SweepArgs, match_dice, sweep_dice};
use spec::{parse_strategy, split_players};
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
        /// One strategy per seat, separated by commas, such as threshold:1.0,random
        #[arg(long)]
        players: String,
        /// The same seed always gives the same game.
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
    /// Play many games between strategies and record who wins.
    Match {
        game: GameName,
        #[command(flatten)]
        args: MatchArgs,
    },
    /// Try a range of settings against a baseline to find the best.
    Sweep {
        game: GameName,
        #[command(flatten)]
        args: SweepArgs,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum GameName {
    /// The game usually called Farkle.
    Dice,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Play {
            game: GameName::Dice,
            players,
            seed,
        } => play_dice(&players, seed),
        Command::Match {
            game: GameName::Dice,
            args,
        } => match_dice(&args),
        Command::Sweep {
            game: GameName::Dice,
            args,
        } => sweep_dice(&args),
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
fn play_dice(players: &str, seed: u64) -> Result<String, Box<dyn Error>> {
    let game = DiceGame::new(DiceGameSettings::default())?;
    let names = split_players(players);
    let mut bots = Vec::new();
    for name in &names {
        bots.push(parse_strategy(name)?.build(game.settings()));
    }
    let seed = GameSeed { run: seed, game: 0 };
    let mut transcript = Transcript::new(&game, names);
    play(&game, &mut bots, seed, MAX_CHOICES, &mut transcript)?;
    Ok(transcript.into_text())
}

fn print(text: &str) -> Result<(), Box<dyn Error>> {
    match io::stdout().write_all(text.as_bytes()) {
        // The reader stopped early, as `head` does. That isn't a failure.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}
