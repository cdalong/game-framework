//! Camel Up through the same commands as the other games.

use std::fs::File;
use std::path::Path;
use std::process::{Command, Output};

fn gf(args: &str, out: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gf"));
    command.args(args.split(' '));
    if let Some(out) = out {
        command.arg("--out").arg(out);
    }
    command.output().expect("gf runs")
}

fn succeed(args: &str, out: Option<&Path>) -> String {
    let output = gf(args, out);
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{errors}");
    String::from_utf8(output.stdout).unwrap()
}

/// The percentage on the first line that starts with `name`.
fn printed_rate(text: &str, name: &str) -> f64 {
    let mut lines = text.lines().map(str::trim_start);
    let line = lines.find(|l| l.starts_with(name));
    let line = line.unwrap_or_else(|| panic!("no {name} in:\n{text}"));
    let percent = line[name.len()..].split_whitespace().next().unwrap();
    percent.trim_end_matches('%').parse().unwrap()
}

#[test]
fn a_game_is_printed_from_the_start_to_the_winner() {
    let args = "play camel-up --players leg:1:race50:desert,roll,leg:1 --seed 42";
    let printed = succeed(args, None);
    assert_eq!(printed, succeed(args, None));

    let lines: Vec<&str> = printed.lines().collect();
    let start = [
        "Camel Up, seed 42",
        "P1: leg:1:race50:desert",
        "P2: roll",
        "P3: leg:1",
        "",
    ];
    assert_eq!(lines[..5], start);
    assert!(lines[5].starts_with("Start | "), "{printed}");
    // Every camel is somewhere on the track.
    for camel in ["blue", "green", "orange", "yellow", "white"] {
        assert!(lines[5].contains(camel), "{printed}");
    }
    for expected in ["takes the ", "rolls ", "Leg over | P1 ", "Final coins: P1 "] {
        assert!(printed.contains(expected), "no {expected:?} in {printed}");
    }

    // The winner is whoever has the most coins on the line before.
    let [.., coins, winner] = lines[..] else {
        panic!("{printed}");
    };
    let coins = coins.strip_prefix("Final coins: ").unwrap().split(", ");
    let coins = coins.map(|player| player.split_once(' ').unwrap());
    let coins: Vec<(&str, u32)> = coins.map(|(p, c)| (p, c.parse().unwrap())).collect();
    let most = coins.iter().map(|(_, coins)| *coins).max().unwrap();
    for (player, coins) in coins {
        assert_eq!(winner.contains(player), coins == most, "{printed}");
    }
}

#[test]
fn a_strategy_can_back_the_leader_by_eye() {
    let args = "play camel-up --players leg:1:race40:front9:desert,roll --seed 5";
    let printed = succeed(args, None);
    assert!(printed.contains(" to win the race"), "{printed}");
}

#[test]
fn a_shared_win_names_everyone_who_shares_it() {
    // With two players who only roll, some race soon ends with equal coins.
    let shared = (1..20).find_map(|seed| {
        let args = format!("play camel-up --players roll,roll --seed {seed}");
        let printed = succeed(&args, None);
        printed.contains("Shared win: ").then_some(printed)
    });
    let printed = shared.expect("some game was shared");
    assert!(
        printed.ends_with("\nShared win: P1 (roll) and P2 (roll)\n"),
        "{printed}"
    );
}

#[test]
fn a_match_reports_a_rate_for_every_player() {
    let out = tempfile::tempdir().unwrap();
    let args = "match camel-up --players leg:1,roll,roll,roll --games 400 --decisions --replays 2";
    let printed = succeed(args, Some(out.path()));
    assert!(printed_rate(&printed, "leg:1 ") > 35.0, "{printed}");
    let first = printed_rate(&printed, "Going first ");
    assert!((10.0..45.0).contains(&first), "{printed}");
    assert!(
        printed.contains("25.0% each if everyone were equal"),
        "{printed}"
    );

    let run: serde_json::Value =
        serde_json::from_reader(File::open(out.path().join("run.json")).unwrap()).unwrap();
    assert_eq!(run["game"], "camel-up");
    let settings = serde_json::json!({ "players": 4, "spaces": 16 });
    assert_eq!(run["settings"], settings);
    for table in ["summary.parquet", "rates.parquet", "decisions.parquet"] {
        assert!(out.path().join(table).exists(), "{table}");
    }
}

#[test]
fn a_sweep_fills_in_each_value() {
    let out = tempfile::tempdir().unwrap();
    let args = "sweep camel-up --strategy leg:{} --values 1:5:2 --players 3 --games 300 --top 1";
    let printed = succeed(args, Some(out.path()));
    assert!(printed.contains("Every setting against roll"), "{printed}");
    for name in ["leg:1 ", "leg:3 ", "leg:5 "] {
        printed_rate(&printed, name);
    }
    assert!(printed.contains("33.3% each"), "{printed}");
    assert!(printed.contains("The best again"), "{printed}");
}

#[test]
fn starting_places_are_set_against_what_race_cards_pay() {
    let args = "start camel-up --races 200000 --seed 3";
    let printed = succeed(args, None);
    assert_eq!(printed, succeed(args, None));

    let (winner, loser) = printed.split_once("To come last").unwrap();
    assert!(winner.contains("To win"), "{printed}");
    for (table, better, worse) in [(winner, "1st", "5th"), (loser, "5th", "1st")] {
        for place in ["1st", "2nd", "3rd", "4th", "5th"] {
            let row = table
                .lines()
                .find(|line| line.trim_start().starts_with(place));
            let numbers = row.unwrap().split_whitespace().skip(1);
            let numbers = numbers.map(|n| n.trim_end_matches('%').parse::<f64>().unwrap());
            let numbers: Vec<_> = numbers.collect();
            let [chance, payouts @ ..] = &numbers[..] else {
                panic!("{printed}");
            };
            // The cards pay 8, 5, 3, 2 and 1 when right, and cost 1 when wrong.
            assert_eq!(payouts.len(), 5);
            for (pays, coins) in payouts.iter().zip([8.0, 5.0, 3.0, 2.0, 1.0]) {
                let expected = chance / 100.0 * (coins + 1.0) - 1.0;
                assert!((pays - expected).abs() < 0.011, "{printed}");
            }
        }
        assert!(printed_rate(table, better) > printed_rate(table, worse) + 2.0);
    }
}

#[test]
fn mistakes_are_explained() {
    let parent = tempfile::tempdir().unwrap();
    let out = parent.path().join("new");
    for (args, expected) in [
        ("match camel-up --players roll,nope", "leg:<coins>"),
        ("match camel-up --players roll,leg", "Valid forms"),
        ("match camel-up --players roll,leg:-1", "Valid forms"),
        ("match camel-up --players roll,leg:nan", "Valid forms"),
        ("match camel-up --players roll,leg:1:race101", "Valid forms"),
        (
            "match camel-up --players roll,leg:1:desert:desert",
            "Valid forms",
        ),
        ("match camel-up --players roll,leg:1:front0", "Valid forms"),
        (
            "match camel-up --players roll,leg:1:front11:race50",
            "Valid forms",
        ),
        ("match camel-up --players roll", "2 to 8 players, not 1"),
        ("match camel-up --players roll,roll --spaces 3", "not 3"),
        (
            "match camel-up --players roll,roll --columns 7",
            "--columns",
        ),
        ("match dice --players roll,roll", "threshold:<aggression>"),
        ("sweep camel-up --strategy leg:1 --values 0:1:1", "{}"),
        (
            "sweep camel-up --strategy leg:{} --values 0:1:1 --baseline nope",
            "Valid forms",
        ),
        ("sweep camel-up --values 0:1:1 --players 9", "not 9"),
        ("best-rule camel-up", "camel-up"),
    ] {
        let output = gf(args, Some(&out));
        assert!(!output.status.success(), "{args} was accepted");
        let message = String::from_utf8(output.stderr).unwrap();
        assert!(message.contains(expected), "{args}: {message}");
        assert!(!out.exists(), "{args}");
    }
}
