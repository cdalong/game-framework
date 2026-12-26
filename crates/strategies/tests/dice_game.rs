use gf_components::dice::DiceCounts;
use gf_core::{GameSeed, Strategy, play};
use gf_games::dice_game::{DiceGame, DiceGameSettings, DiceGameView, Keep, Then, keeps};
use gf_strategies::RandomBot;
use gf_strategies::dice_game::{DiceGamePolicy, KeepRule, PolicyBot, Threshold};

/// What the rule does with a roll, as (points kept, dice kept, then).
fn decide(rule: &Threshold, me: u32, turn_points: u32, faces: &[u8]) -> (u32, u8, Then) {
    let settings = DiceGameSettings::default();
    let keeps = keeps(&settings, &DiceCounts::from_faces(faces));
    let (index, then) = rule.decide(&settings, me, 2_000, turn_points, &keeps);
    (keeps[index].points, keeps[index].dice.total(), then)
}

#[test]
fn stops_at_threshold() {
    let rule = Threshold::default_rule();
    // Keeping the 1 leaves two dice, where the rule stops at 250.
    assert_eq!(decide(&rule, 2_000, 150, &[1, 2, 3]), (100, 1, Then::Bank));
    assert_eq!(decide(&rule, 2_000, 100, &[1, 2, 3]), (100, 1, Then::Roll));
}

#[test]
fn aggression_scales() {
    let cautious = Threshold::default_rule().with_aggression(0.0);
    assert_eq!(
        decide(&cautious, 2_000, 0, &[5, 2, 3, 3, 4, 4]),
        (50, 1, Then::Bank)
    );
    let reckless = Threshold::default_rule().with_aggression(2.0);
    assert_eq!(reckless.stop_at, [600, 500, 800, 2_000, 4_000, 20_000]);
}

#[test]
fn aggression_rounds_to_the_nearest_50() {
    let rule = Threshold::default_rule().with_aggression(0.9);
    assert_eq!(rule.stop_at, [250, 250, 350, 900, 1_800, 9_000]);
}

#[test]
fn banks_the_win() {
    let rule = Threshold::default_rule();
    assert_eq!(
        decide(&rule, 9_900, 0, &[1, 5, 2, 3, 4, 4]),
        (100, 1, Then::Bank)
    );
}

#[test]
fn avoids_overshoot() {
    let rule = Threshold::default_rule();
    assert_eq!(
        decide(&rule, 9_850, 0, &[1, 1, 2, 3, 4, 4]),
        (100, 1, Then::Roll)
    );
}

#[test]
fn takes_the_loss_when_everything_overshoots() {
    let rule = Threshold::default_rule();
    assert_eq!(
        decide(&rule, 9_950, 0, &[1, 2, 3, 3, 4, 4]),
        (100, 1, Then::Bank)
    );
}

#[test]
fn rolls_until_on_board() {
    let rule = Threshold::default_rule().with_aggression(0.0);
    assert_eq!(decide(&rule, 0, 800, &[1, 2, 3]), (100, 1, Then::Roll));
    assert_eq!(decide(&rule, 0, 900, &[1, 2, 3]), (100, 1, Then::Bank));
}

#[test]
fn fewest_keeps_one_die() {
    let all = Threshold::default_rule();
    let fewest = Threshold {
        keep: KeepRule::Fewest,
        ..all
    };
    let roll = [1, 5, 2, 3, 4, 4];
    assert_eq!(decide(&all, 2_000, 0, &roll), (150, 2, Then::Roll));
    assert_eq!(decide(&fewest, 2_000, 0, &roll), (100, 1, Then::Roll));
}

#[test]
fn bots_only_make_legal_moves() {
    let game = DiceGame::new(DiceGameSettings::default()).unwrap();
    let threshold = |keep| -> Box<dyn Strategy<DiceGame>> {
        Box::new(PolicyBot {
            policy: Threshold {
                keep,
                ..Threshold::default_rule()
            },
            settings: *game.settings(),
        })
    };
    for name in ["random", "all", "fewest"] {
        let make = || match name {
            "random" => Box::new(RandomBot),
            "all" => threshold(KeepRule::All),
            _ => threshold(KeepRule::Fewest),
        };
        let mut finished = 0;
        for index in 0..1_000 {
            let seed = GameSeed {
                run: 3,
                game: index,
            };
            let report = play(&game, &mut [make(), make()], seed, 100_000, &mut ())
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            finished += u32::from(report.result.is_some());
        }
        assert_eq!(finished, 1_000, "{name}");
    }
}

/// Banks only when the opponent it is shown has 3,000.
struct WatchesFor3000;

impl DiceGamePolicy for WatchesFor3000 {
    fn decide(
        &self,
        _: &DiceGameSettings,
        _me: u32,
        opponent: u32,
        _turn_points: u32,
        _: &[Keep],
    ) -> (usize, Then) {
        let then = if opponent == 3_000 {
            Then::Bank
        } else {
            Then::Roll
        };
        (0, then)
    }
}

#[test]
fn a_policy_at_a_bigger_table_watches_the_leader() {
    let settings = DiceGameSettings::default();
    let mut bot = PolicyBot {
        policy: WatchesFor3000,
        settings,
    };
    let view = DiceGameView {
        me: 5_000,
        opponents: vec![1_000, 3_000, 2_000],
        turn_points: 0,
        roll: DiceCounts::from_faces(&[1, 2, 3]),
        offer: None,
    };
    let mut rng = GameSeed { run: 1, game: 0 }.strategy_rng(0);
    let action = bot.choose(&view, &[], &mut rng);
    assert_eq!(action.score().unwrap().1, Then::Bank);
}
