//! The commands that play many games.

use std::env;
use std::error::Error;
use std::fmt::Write;
use std::path::PathBuf;

use clap::Args;
use gf_core::Game;
use gf_experiments::{
    Entrant, Manifest, MatchConfig, MatchResult, RecordOptions, RunFolder, WinRate, sweep,
};
use gf_games::dice_game::PLAYERS;
use gf_strategies::dice_game::{KeepRule, Threshold, cost, improve_rule};
use serde::Serialize;

use crate::MAX_CHOICES;
use crate::spec::{Grid, rule_name, split_players};
use crate::table::{RuleArgs, Table};

/// The largest table, as typed on the command line.
const MOST_PLAYERS: u8 = *PLAYERS.end() as u8;

/// Options shared by every command that plays many games.
#[derive(Args)]
pub struct BulkArgs {
    /// Games in each match, rounded up so that everyone plays every seat equally often.
    #[arg(long, default_value_t = 10_000, value_parser = clap::value_parser!(u64).range(1..))]
    games: u64,
    /// The same seed always gives the same results.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// A new or empty folder for the results.
    #[arg(long)]
    out: PathBuf,
}

/// `R` holds the options for the game's own rules.
#[derive(Args)]
pub struct MatchArgs<R: Args> {
    /// One strategy per seat, separated by commas, such as random,random
    #[arg(long)]
    pub players: String,
    /// Also save every choice made.
    #[arg(long)]
    decisions: bool,
    /// Also save this many games step by step.
    #[arg(long, default_value_t = 0)]
    replays: u32,
    #[command(flatten)]
    bulk: BulkArgs,
    #[command(flatten)]
    pub rules: R,
}

/// Options shared by every sweep.
#[derive(Args)]
pub struct TopArgs {
    /// How many of the best settings to test again, and to play against each other.
    #[arg(long, default_value_t = 3)]
    top: usize,
    #[command(flatten)]
    bulk: BulkArgs,
}

#[derive(Args)]
pub struct SweepArgs {
    /// The aggression settings to try, as from:to:step, such as 0:3:0.25
    #[arg(long)]
    aggression: Grid,
    /// The strategy that every setting plays against.
    #[arg(long, default_value = "threshold:1.0")]
    baseline: String,
    #[command(flatten)]
    sweep: TopArgs,
    #[command(flatten)]
    rules: RuleArgs,
}

#[derive(Args)]
pub struct SeatsArgs {
    /// The strategy that everyone plays.
    #[arg(long, default_value = "threshold:1.0")]
    strategy: String,
    /// The largest table to try. Every size from two players up to this is played.
    #[arg(long, default_value_t = MOST_PLAYERS, value_parser = clap::value_parser!(u8).range(2..=i64::from(MOST_PLAYERS)))]
    max_players: u8,
    #[command(flatten)]
    bulk: BulkArgs,
    #[command(flatten)]
    rules: RuleArgs,
}

#[derive(Args)]
pub struct BestRuleArgs {
    #[command(flatten)]
    bulk: BulkArgs,
    #[command(flatten)]
    rules: RuleArgs,
}

/// Plays one match of Dice and returns the text to print.
pub fn match_dice(args: &MatchArgs<RuleArgs>) -> Result<String, Box<dyn Error>> {
    let names = split_players(&args.players);
    let table = Table::new(&args.rules, names.len())?;
    let entrants: Vec<_> = names
        .iter()
        .map(|name| table.entrant(name))
        .collect::<Result<_, _>>()?;
    let (_, text) = args.run("dice", table.game.settings(), &table.game, &entrants)?;
    Ok(text)
}

/// Sweeps aggression in Dice and returns the text to print.
pub fn sweep_dice(args: &SweepArgs) -> Result<String, Box<dyn Error>> {
    let table = Table::new(&args.rules, 2)?;
    let game = &table.game;
    let baseline = table.entrant(&args.baseline)?;
    let settings: Vec<_> = args
        .aggression
        .values()
        .iter()
        .map(|a| table.entrant(&format!("threshold:{a}")))
        .collect::<Result<_, _>>()?;
    args.sweep
        .run("dice", game.settings(), game, &settings, &baseline)
}

impl<R: Args> MatchArgs<R> {
    /// Plays and records the match. Returns its result with the text to print.
    pub fn run<G: Game>(
        &self,
        name: &str,
        rules: &impl Serialize,
        game: &G,
        entrants: &[Entrant<G>],
    ) -> Result<(MatchResult, String), Box<dyn Error>> {
        let mut folder = self.bulk.start(name, rules)?;
        let options = RecordOptions {
            decisions: self.decisions,
            replays: self.replays,
        };
        let result = folder.write_match("match", game, entrants, &self.bulk.config(), &options)?;
        folder.finish()?;

        let mut text = String::new();
        for (entrant, rate) in entrants.iter().zip(&result.rates) {
            writeln!(text, "{}", describe(&entrant.name, rate))?;
        }
        Ok((result, text))
    }
}

impl TopArgs {
    /// Plays and records the sweep, and returns the text to print.
    pub fn run<G: Game>(
        &self,
        name: &str,
        rules: &impl Serialize,
        game: &G,
        settings: &[Entrant<G>],
        baseline: &Entrant<G>,
    ) -> Result<String, Box<dyn Error>> {
        let mut folder = self.bulk.start(name, rules)?;
        let config = self.bulk.config();
        let result = sweep(game, settings, baseline, &config, self.top, &mut folder)?;
        folder.finish()?;

        let mut text = String::new();
        writeln!(text, "Every setting against {}", baseline.name)?;
        for (setting, rate) in settings.iter().zip(&result.first) {
            writeln!(text, "{}", describe(&setting.name, rate))?;
        }
        if !result.retest.is_empty() {
            writeln!(text, "\nThe best again, on fresh seeds")?;
        }
        for (index, rate) in &result.retest {
            writeln!(text, "{}", describe(&settings[*index].name, rate))?;
        }
        if !result.round_robin.is_empty() {
            writeln!(text, "\nThe best against each other")?;
        }
        for (a, b, rate) in &result.round_robin {
            let pair = format!("{} vs {}", settings[*a].name, settings[*b].name);
            writeln!(text, "{}", describe(&pair, rate))?;
        }
        Ok(text)
    }
}

/// Gives everyone the same strategy, so that only the order of play sets them apart, and returns
/// the text to print.
pub fn seats_dice(args: &SeatsArgs) -> Result<String, Box<dyn Error>> {
    let sizes = *PLAYERS.start()..=usize::from(args.max_players);
    let mut tables = Vec::new();
    // The largest first, so that a strategy that only suits two is refused before any long work.
    for players in sizes.rev() {
        let table = Table::new(&args.rules, players)?;
        let entrants = vec![table.entrant(&args.strategy)?; players];
        tables.push((table, entrants));
    }
    tables.reverse();

    let mut folder = args.bulk.start("dice", tables[0].0.game.settings())?;
    let config = args.bulk.config();
    let options = RecordOptions::default();
    let mut text = format!("Everyone plays {}\n", args.strategy);
    let mut saved = Vec::new();
    for (table, entrants) in &tables {
        let result = folder.write_match("seats", &table.game, entrants, &config, &options)?;
        let players = entrants.len();
        let share = 100.0 / players as f64;
        writeln!(
            text,
            "\n{players} players, {share:.1}% each if seats made no difference"
        )?;
        for (seat, rate) in (1..).zip(&result.seat_rates) {
            writeln!(text, "{}", describe(&format!("P{seat}"), rate))?;
            saved.push(serde_json::json!({
                "players": players,
                "seat": seat,
                "mean": rate.mean,
                "low": rate.low,
                "high": rate.high,
                "games": rate.games,
                "unfinished": rate.unfinished,
            }));
        }
    }
    folder.save("seats.json", &saved)?;
    folder.finish()?;
    Ok(text)
}

/// The aggression and the way of keeping dice that each search starts from.
const STARTS: [(f64, KeepRule); 6] = [
    (0.5, KeepRule::All),
    (0.5, KeepRule::Fewest),
    (1.0, KeepRule::All),
    (1.0, KeepRule::Fewest),
    (1.5, KeepRule::All),
    (1.5, KeepRule::Fewest),
];
/// With stealing on, one search alone takes many minutes.
const STARTS_WITH_STEALING: [(f64, KeepRule); 1] = [(1.0, KeepRule::All)];

/// Searches for the best simple rule, checks it by simulation, and returns the text to print.
pub fn best_rule_dice(args: &BestRuleArgs) -> Result<String, Box<dyn Error>> {
    let table = Table::new(&args.rules, 2)?;
    let mut folder = args.bulk.start("dice", table.game.settings())?;
    let solution = table.solution();
    let mut text = String::new();
    let first = solution.first_player_win() * 100.0;
    writeln!(
        text,
        "Going first wins {first:.2}% when both play perfectly\n"
    )?;

    let mut found = Vec::new();
    let starts: &[_] = if table.game.settings().stealing {
        &STARTS_WITH_STEALING
    } else {
        &STARTS
    };
    for &(aggression, keep) in starts {
        let start = Threshold {
            keep,
            ..Threshold::default_rule().with_aggression(aggression)
        };
        let (rule, cost) = improve_rule(solution, &start);
        let name = rule_name(&rule);
        let keeping = match keep {
            KeepRule::All => "all",
            KeepRule::Fewest => "fewest",
        };
        writeln!(
            text,
            "From aggression {aggression}, keeping {keeping}: {name} costs {:.3}%",
            cost * 100.0
        )?;
        found.push((aggression, name, cost));
    }
    let saved = found.iter().map(|(aggression, rule, cost)| {
        serde_json::json!({ "start_aggression": aggression, "rule": rule, "cost": cost })
    });
    folder.save("rules.json", &saved.collect::<Vec<_>>())?;

    let (_, best, best_cost) = found
        .iter()
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .expect("there is always a start");
    let default = "threshold:1.0";
    let default_cost = cost(solution, &Threshold::default_rule());
    writeln!(text, "\nBest rule {best} costs {:.3}%", best_cost * 100.0)?;
    writeln!(
        text,
        "Default rule {default} costs {:.3}%",
        default_cost * 100.0
    )?;

    writeln!(text, "\nSimulated against perfect play, as a check")?;
    let options = RecordOptions::default();
    for name in [best.as_str(), default] {
        let entrants = [table.entrant(name)?, table.entrant("optimal")?];
        let config = args.bulk.config();
        let result = folder.write_match("check", &table.game, &entrants, &config, &options)?;
        writeln!(text, "{}", describe(name, &result.rates[0]))?;
    }
    folder.finish()?;
    Ok(text)
}

pub fn describe(name: &str, rate: &WinRate) -> String {
    let warning = if rate.flagged() { ", not reliable" } else { "" };
    format!(
        "  {name:<32} {:5.1}%  ({:.1}% to {:.1}%)  {} games, {:.1}% unfinished{warning}",
        rate.mean * 100.0,
        rate.low * 100.0,
        rate.high * 100.0,
        rate.games,
        rate.unfinished * 100.0,
    )
}

impl BulkArgs {
    fn config(&self) -> MatchConfig {
        MatchConfig {
            games: self.games,
            run_seed: self.seed,
            max_choices: MAX_CHOICES,
        }
    }

    fn start(&self, game: &str, rules: &impl Serialize) -> Result<RunFolder, Box<dyn Error>> {
        let manifest = Manifest {
            game: game.into(),
            settings: serde_json::to_value(rules)?,
            run_seed: self.seed,
            games: self.games,
            max_choices: MAX_CHOICES,
            code_version: env!("GF_CODE_VERSION").into(),
            command: env::args().collect(),
        };
        Ok(RunFolder::create(&self.out, &manifest)?)
    }
}
