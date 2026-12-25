use gf_core::{GameRng, Strategy};
use gf_games::dice_game::{
    DiceGame, DiceGameAction, DiceGameSettings, DiceGameView, Keep, Then, keeps,
};

/// A fixed way of playing Dice, with no randomness of its own.
pub trait DiceGamePolicy: Sync {
    /// Picks one of `keeps` by index, and whether to bank or roll afterwards.
    /// `keeps` is never empty, and `turn_points` doesn't include any of them yet.
    fn decide(
        &self,
        s: &DiceGameSettings,
        me: u32,
        opponent: u32,
        turn_points: u32,
        keeps: &[Keep],
    ) -> (usize, Then);

    /// Whether the choice can depend on the opponent's score. Saying no when it can't makes
    /// exact win rates much quicker to work out.
    fn watches_opponent(&self) -> bool {
        true
    }
}

/// Plays a policy as a [`Strategy`]. `settings` must match the game being played.
#[derive(Clone, Debug)]
pub struct PolicyBot<P> {
    pub policy: P,
    pub settings: DiceGameSettings,
}

impl<P: DiceGamePolicy + Send> Strategy<DiceGame> for PolicyBot<P> {
    fn choose(
        &mut self,
        view: &DiceGameView,
        _: &[DiceGameAction],
        _: &mut GameRng,
    ) -> DiceGameAction {
        let keeps = keeps(&self.settings, &view.roll);
        let (index, then) = self.policy.decide(
            &self.settings,
            view.me,
            view.opponent,
            view.turn_points,
            &keeps,
        );
        DiceGameAction::Score {
            keep: keeps[index],
            then,
        }
    }
}
