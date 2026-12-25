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
fn what_players_do_with_leftover_dice_is_shown() {
    let args = |players| ["play", "dice", "--stealing", "--players", players];
    let printed = text(&gf(&args("threshold:1.0,threshold:1.0")).stdout);
    let steal = printed.lines().find(|l| l.contains("| steals "));
    let steal = steal.unwrap_or_else(|| panic!("nobody steals in:\n{printed}"));
    // Such as "P1   500 | steals 3 dice and 400 points".
    let points: u32 = steal
        .split_whitespace()
        .nth_back(1)
        .unwrap()
        .parse()
        .unwrap();
    assert!(points >= 50, "{steal}");
    let next = printed.lines().skip_while(|l| *l != steal).nth(1).unwrap();
    assert_eq!(steal[..8], next[..8], "the same player rolls next");
    assert!(printed.contains("| starts fresh, leaving "), "{printed}");

    let without = text(&play("threshold:1.0,threshold:1.0", "42").stdout);
    assert!(!without.contains("leaving") && !without.contains("steals"));
}

#[test]
fn a_roll_that_scores_too_much_is_explained() {
    // The target is so low that rolls often go past it.
    let args = |extra| {
        let mut args = vec!["play", "dice", "--players", "random,random"];
        args.extend(["--entry", "50", "--target", "200"]);
        args.extend(extra);
        text(&gf(&args).stdout)
    };
    let strict = args(vec!["--strict-finish"]);
    assert!(strict.contains("| scores too much, loses "), "{strict}");
    assert!(!args(vec![]).contains("scores too much"));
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
    assert!(named.contains("Winner: "), "{named}");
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
    for count in [1, 9] {
        let output = play(&vec!["random"; count].join(","), "42");
        assert!(!output.status.success());
        let expected = format!("players must be between 2 and 8, not {count}");
        assert!(text(&output.stderr).contains(&expected));
    }
}

#[test]
fn eight_can_play() {
    let output = play(&["threshold:1.0"; 8].join(","), "42");
    assert!(output.status.success(), "{}", text(&output.stderr));
    let printed = text(&output.stdout);
    let lines: Vec<&str> = printed.lines().collect();
    let [.., score, winner] = lines[..] else {
        panic!("unexpected ending:\n{printed}");
    };
    let scores = score.strip_prefix("Final score: ").expect(score);
    assert_eq!(scores.split(", ").count(), 8, "{score}");
    let won = scores.split(", ").find(|s| s.ends_with(" 10000")).unwrap();
    let seat = won.split(' ').next().unwrap();
    assert_eq!(winner, format!("Winner: {seat} (threshold:1.0)"));
}

#[test]
fn a_game_that_never_ends_is_stopped() {
    let output = play("threshold:1000,threshold:1000", "42");
    assert!(output.status.success());
    let printed = text(&output.stdout);
    let last = printed.lines().last().unwrap();
    assert_eq!(last, "Unfinished: stopped after 2000 choices");
}

#[test]
fn the_winner_is_the_player_on_the_target() {
    let mut winners = Vec::new();
    for seed in ["1", "2", "3", "4", "5", "6"] {
        let printed = text(&play("threshold:1.0,threshold:0.5", seed).stdout);
        let lines: Vec<&str> = printed.lines().collect();
        let [.., last_choice, "", score, winner] = lines[..] else {
            panic!("unexpected ending:\n{printed}");
        };
        let (seat, name) = if score.starts_with("Final score: P1 10000, ") {
            ("P1", "threshold:1.0")
        } else {
            assert!(score.ends_with(", P2 10000"), "{score}");
            ("P2", "threshold:0.5")
        };
        assert!(last_choice.starts_with(seat), "{last_choice}");
        assert!(last_choice.ends_with("| bank -> 10000"), "{last_choice}");
        assert_eq!(winner, format!("Winner: {seat} ({name})"));
        winners.push(seat);
    }
    assert!(
        winners.contains(&"P1") && winners.contains(&"P2"),
        "{winners:?}"
    );
}
