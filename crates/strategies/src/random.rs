use gf_core::{Game, GameRng, Strategy};
use rand::RngExt;

/// Picks any legal action with equal chance. A baseline, and a test of a game's rules.
#[derive(Clone, Copy, Debug)]
pub struct RandomBot;

impl<G: Game> Strategy<G> for RandomBot {
    fn choose(&mut self, _: &G::View, legal: &[G::Action], rng: &mut GameRng) -> G::Action {
        legal[rng.random_range(0..legal.len())].clone()
    }
}

#[cfg(test)]
mod tests {
    use gf_components::dice::DiceCounts;
    use gf_core::GameSeed;
    use gf_games::dice_game::{
        DiceGame, DiceGameAction, DiceGameSettings, DiceGameView, Then, keeps,
    };

    use super::*;

    #[test]
    fn picks_every_legal_action_about_equally() {
        let roll = DiceCounts::from_faces(&[1, 5, 2]);
        let legal: Vec<DiceGameAction> = keeps(&DiceGameSettings::default(), &roll)
            .into_iter()
            .map(|keep| DiceGameAction::Score {
                keep,
                then: Then::Roll,
            })
            .collect();
        assert_eq!(legal.len(), 3);
        let view = DiceGameView {
            me: 0,
            opponents: vec![0],
            turn_points: 0,
            roll,
            offer: None,
        };
        let mut rng = GameSeed { run: 1, game: 0 }.strategy_rng(0);
        let mut picked = [0; 3];
        for _ in 0..3_000 {
            let action = Strategy::<DiceGame>::choose(&mut RandomBot, &view, &legal, &mut rng);
            picked[legal.iter().position(|a| *a == action).unwrap()] += 1;
        }
        assert!(
            picked.iter().all(|n| (900..1_100).contains(n)),
            "{picked:?}"
        );
    }
}
