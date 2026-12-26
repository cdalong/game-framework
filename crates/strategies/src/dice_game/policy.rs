use gf_core::{GameRng, Strategy};
use gf_games::dice_game::{
    DiceGame, DiceGameAction, DiceGameSettings, DiceGameView, Keep, Offer, Then, keeps,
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

    /// Whether to carry on from the points and dice the opponent just banked.
    fn steals(&self, _: &DiceGameSettings, _me: u32, _opponent: u32, _: Offer) -> bool {
        false
    }

    /// Whether the choice can depend on the opponent's score. Saying no when it can't makes
    /// exact win rates much quicker to work out.
    fn watches_opponent(&self) -> bool {
        true
    }
}

/// Plays a policy as a [`Strategy`]. With more than two players, the policy is shown the highest
/// score among its opponents. `settings` must match the game being played.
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
        let opponent = view.opponents.iter().copied().max().unwrap_or_default();
        if let Some(offer) = view.offer {
            let steals = self.policy.steals(&self.settings, view.me, opponent, offer);
            return if steals {
                DiceGameAction::Steal
            } else {
                DiceGameAction::Fresh
            };
        }
        let keeps = keeps(&self.settings, &view.roll);
        let (index, then) =
            self.policy
                .decide(&self.settings, view.me, opponent, view.turn_points, &keeps);
        DiceGameAction::Score {
            keep: keeps[index],
            then,
        }
    }
}
