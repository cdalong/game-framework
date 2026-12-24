use std::process::{Command, Output};

fn gf(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gf"))
        .args(args)
        .output()
        .expect("gf runs")
}

fn play(players: &str, seed: &str) -> Output {
    gf(&["play", "dice", "--players", players, "--seed", seed])
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn same_seed_prints_the_same_game() {
    let first = play("threshold:1.0,random", "42");
    let second = play("threshold:1.0,random", "42");
    assert!(first.status.success(), "{}", text(&first.stderr));
    assert_eq!(first.stdout, second.stdout);

    let printed = text(&first.stdout);
    assert!(printed.lines().last().unwrap().starts_with("Winner: "));
    assert_ne!(first.stdout, play("threshold:1.0,random", "43").stdout);
}

#[test]
fn every_turn_is_shown() {
    let printed = text(&play("threshold:1.0,threshold:1.0", "42").stdout);
    for expected in ["| kept ", "| bank -> ", "| roll ", "| nothing scores"] {
        assert!(printed.contains(expected), "no {expected:?} in:\n{printed}");
    }
}

#[test]
fn a_rule_can_hold_commas() {
    let rule = "rule:300,250,400,1000,2000,10000:all";
    let spelled_out = play(&format!("{rule},random"), "42");
    assert!(
        spelled_out.status.success(),
        "{}",
        text(&spelled_out.stderr)
    );

    // The same settings as threshold:1.0, so the game is the same apart from the name.
    let named = text(&play("threshold:1.0,random", "42").stdout);
    assert_eq!(
        text(&spelled_out.stdout).replace(rule, "threshold:1.0"),
        named
    );
}

#[test]
fn bad_strategies_list_the_valid_forms() {
    for bad in ["treshold:1.0", "threshold:-1", "threshold:nan"] {
        let output = play(&format!("{bad},random"), "42");
        assert!(!output.status.success(), "{bad} was accepted");
        let message = text(&output.stderr);
        for expected in [
            bad,
            "random",
            "threshold:<aggression>",
            "threshold:<aggression>:fewest",
            "rule:<six comma-separated scores>:<all|fewest>",
        ] {
            assert!(message.contains(expected), "no {expected:?} in: {message}");
        }
    }
}

#[test]
fn wrong_number_of_players_is_an_error() {
    let output = play("random", "42");
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("needs 2 players, but got 1"));
}

#[test]
fn a_game_that_never_ends_is_stopped() {
    let output = play("threshold:1000,threshold:1000", "42");
    assert!(output.status.success());
    let printed = text(&output.stdout);
    let last = printed.lines().last().unwrap();
    assert_eq!(last, "Unfinished: stopped after 2000 choices");
}
