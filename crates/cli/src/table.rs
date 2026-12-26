//! The house rules in play, and the bots that play by them.

use std::cell::OnceCell;
use std::error::Error;
use std::sync::Arc;

use clap::Args;
use gf_core::Game;
use gf_experiments::{Entrant, Factory};
use gf_games::dice_game::{DiceGame, DiceGameSettings};
use gf_strategies::RandomBot;
use gf_strategies::dice_game::{DiceGamePolicy, Optimal, PolicyBot, Solution, solve};

use crate::spec::{StrategySpec, parse_strategy};

/// House rules. Anything left out keeps its usual value.
#[derive(Args)]
#[command(next_help_heading = "House rules")]
pub struct RuleArgs {
    /// Dice rolled at the start of a turn, 1 to 6.
    #[arg(long, default_value_t = DiceGameSettings::default().dice)]
    dice: u8,
    /// Points needed in one turn to get on the board.
    #[arg(long, default_value_t = DiceGameSettings::default().entry)]
    entry: u32,
    /// The score that wins, which must be reached exactly.
    #[arg(long, default_value_t = DiceGameSettings::default().target)]
    target: u32,
    /// Points for a straight, or 0 for none.
    #[arg(long, default_value_t = DiceGameSettings::default().straight)]
    straight: u32,
    /// Let a player on the board carry on from the points and dice the player before them
    /// just banked.
    #[arg(long)]
    stealing: bool,
    /// Lose the turn on any roll whose scoring dice together would go past the target.
    #[arg(long)]
    strict_finish: bool,
}

/// A game with its rules settled, ready for players.
pub struct Table {
    pub game: DiceGame,
    /// Perfect play, worked out the first time it is needed.
    solution: OnceCell<Arc<Solution>>,
}

impl Table {
    pub fn new(rules: &RuleArgs, players: usize) -> Result<Self, Box<dyn Error>> {
        let settings = DiceGameSettings {
            dice: rules.dice,
            entry: rules.entry,
            target: rules.target,
            straight: rules.straight,
            stealing: rules.stealing,
            strict_finish: rules.strict_finish,
        };
        let game = DiceGame::for_players(settings, players)?;
        Ok(Self {
            game,
            solution: OnceCell::new(),
        })
    }

    /// Finds the strategy with this name.
    pub fn entrant(&self, name: &str) -> Result<Entrant<DiceGame>, Box<dyn Error>> {
        let make: Factory<DiceGame> = match parse_strategy(name)? {
            StrategySpec::Random => Arc::new(|| Box::new(RandomBot)),
            StrategySpec::Threshold(rule) => self.bot(rule),
            StrategySpec::Optimal if self.game.seats() != 2 => {
                return Err("optimal is only worked out for two players".into());
            }
            StrategySpec::Optimal => self.bot(Optimal(Arc::clone(self.solution()))),
        };
        Ok(Entrant {
            name: name.into(),
            make,
        })
    }

    pub fn solution(&self) -> &Arc<Solution> {
        self.solution.get_or_init(|| {
            eprintln!("Working out perfect play. This can take a minute.");
            let solution = solve(self.game.settings());
            Arc::new(solution.expect("the game accepted these settings"))
        })
    }

    fn bot(&self, policy: impl DiceGamePolicy + Clone + Send + 'static) -> Factory<DiceGame> {
        let settings = *self.game.settings();
        Arc::new(move || {
            Box::new(PolicyBot {
                policy: policy.clone(),
                settings,
            })
        })
    }
}
