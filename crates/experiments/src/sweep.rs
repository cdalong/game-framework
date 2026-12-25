use std::iter;

use gf_core::Game;

use crate::{Entrant, MatchConfig, RecordError, RecordOptions, RunFolder, WinRate};

/// How the settings in a sweep did. Settings are referred to by their index.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepResult {
    /// Every setting against the baseline.
    pub first: Vec<WinRate>,
    /// The best few against the baseline again, on fresh seeds, best first. The winner of a large
    /// sweep is partly lucky, so these are the rates to quote.
    pub retest: Vec<(usize, WinRate)>,
    /// The best few against each other. The rate belongs to the first of the pair.
    pub round_robin: Vec<(usize, usize, WinRate)>,
}

/// Plays every setting against a fixed baseline, then looks harder at the best `top` of them.
/// In a game with more than two seats, the opponent fills all the other seats.
pub fn sweep<G: Game>(
    game: &G,
    settings: &[Entrant<G>],
    baseline: &Entrant<G>,
    config: &MatchConfig,
    top: usize,
    folder: &mut RunFolder,
) -> Result<SweepResult, RecordError> {
    let mut rate = |stage: &str, extra_seed, entrant: &Entrant<G>, opponent: &Entrant<G>| {
        let opponents = iter::repeat_n(opponent, game.seats() - 1);
        let entrants: Vec<_> = iter::once(entrant).chain(opponents).cloned().collect();
        let config = MatchConfig {
            run_seed: config.run_seed.wrapping_add(extra_seed),
            ..*config
        };
        folder
            .write_match(stage, game, &entrants, &config, &RecordOptions::default())
            .map(|result| result.rates[0])
    };

    let mut first = Vec::new();
    for setting in settings {
        first.push(rate("first", 0, setting, baseline)?);
    }

    let mut best: Vec<usize> = (0..settings.len()).collect();
    best.sort_by(|a, b| first[*b].mean.total_cmp(&first[*a].mean));
    best.truncate(top);

    let mut retest = Vec::new();
    for index in &best {
        retest.push((*index, rate("retest", 1, &settings[*index], baseline)?));
    }

    let mut round_robin = Vec::new();
    for (place, a) in best.iter().enumerate() {
        for b in &best[place + 1..] {
            let rate = rate("round robin", 2, &settings[*a], &settings[*b])?;
            round_robin.push((*a, *b, rate));
        }
    }

    Ok(SweepResult {
        first,
        retest,
        round_robin,
    })
}
