//! Connect Four through the same commands as Dice.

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
fn a_game_is_printed_with_every_move_and_the_final_board() {
    let args = "play connect-four --players lookahead:4,random --seed 42";
    let printed = succeed(args, None);
    assert_eq!(printed, succeed(args, None));

    let lines: Vec<&str> = printed.lines().collect();
    let start = ["Connect Four, seed 42", "P1: lookahead:4", "P2: random", ""];
    assert_eq!(lines[..4], start);
    assert_eq!(*lines.last().unwrap(), "Winner: P1 (lookahead:4)");

    // Playing the printed moves again gives the printed board, with P1 as X.
    let moves: Vec<_> = lines[4..].iter().take_while(|l| !l.is_empty()).collect();
    let mut columns = vec![Vec::new(); 7];
    for (index, line) in moves.iter().enumerate() {
        let (player, piece) = [("P1", 'X'), ("P2", 'O')][index % 2];
        let column = line.strip_prefix(&format!("{player} | column "));
        let column: usize = column.expect(line).parse().unwrap();
        columns[column - 1].push(piece);
    }
    let board = &lines[4 + moves.len() + 1..][..7];
    for (index, line) in board[..6].iter().enumerate() {
        let row = 5 - index;
        let piece = |column: &Vec<char>| column.get(row).unwrap_or(&'.').to_string();
        let expected: Vec<_> = columns.iter().map(piece).collect();
        assert_eq!(*line, expected.join(" "), "{printed}");
    }
    assert_eq!(board[6], "1 2 3 4 5 6 7");
}

#[test]
fn a_shared_game_is_a_draw() {
    // Nobody can get three in a row on a board this small and thin when both sides block.
    let args =
        "play connect-four --players lookahead:4,lookahead:4 --columns 3 --rows 1 --connect 3";
    let printed = succeed(args, None);
    assert!(printed.ends_with("\nDraw\n"), "{printed}");
}

#[test]
fn a_match_reports_strategies_seats_and_draws() {
    let out = tempfile::tempdir().unwrap();
    let args = "match connect-four --players lookahead:2,random --games 2000";
    let printed = succeed(args, Some(out.path()));
    assert!(printed_rate(&printed, "lookahead:2 ") > 90.0, "{printed}");
    let first = printed_rate(&printed, "Going first ");
    assert!((50.0..60.0).contains(&first), "{printed}");
    assert!(printed_rate(&printed, "Drawn ") < 5.0, "{printed}");

    let run: serde_json::Value =
        serde_json::from_reader(File::open(out.path().join("run.json")).unwrap()).unwrap();
    assert_eq!(run["game"], "connect-four");
    let settings = serde_json::json!({ "columns": 7, "rows": 6, "connect": 4 });
    assert_eq!(run["settings"], settings);
    for table in ["summary.parquet", "rates.parquet"] {
        assert!(out.path().join(table).exists(), "{table}");
    }
}

#[test]
fn a_draw_counts_as_half_a_win() {
    let out = tempfile::tempdir().unwrap();
    let args =
        "match connect-four --players random,random --games 10 --columns 3 --rows 1 --connect 3";
    let printed = succeed(args, Some(out.path()));
    assert_eq!(printed_rate(&printed, "Drawn "), 100.0);
    assert_eq!(printed_rate(&printed, "random "), 50.0);
}

#[test]
fn a_match_can_save_choices_and_replays() {
    let out = tempfile::tempdir().unwrap();
    let args = "match connect-four --players random,random --games 4 --decisions --replays 3";
    succeed(args, Some(out.path()));
    assert!(out.path().join("decisions.parquet").exists());
    let replays = std::fs::read_dir(out.path().join("replays")).unwrap();
    assert_eq!(replays.count(), 3);
}

#[test]
fn a_sweep_tries_looking_further_ahead() {
    let out = tempfile::tempdir().unwrap();
    let args = "sweep connect-four --lookahead 0:3:1 --baseline random --games 1000 --top 2";
    let printed = succeed(args, Some(out.path()));
    let blind = printed_rate(&printed, "lookahead:0 ");
    assert!((45.0..55.0).contains(&blind), "{printed}");
    assert!(printed_rate(&printed, "lookahead:3 ") > 90.0, "{printed}");
    assert!(printed.contains("The best again"), "{printed}");
}

#[test]
fn preferring_the_centre_is_part_of_the_name() {
    let printed = succeed(
        "play connect-four --players lookahead:2:centre,random",
        None,
    );
    assert!(printed.contains("\nP1 | column 4\n"), "{printed}");
    let args = "sweep connect-four --lookahead 1:1:1 --centre --baseline random --games 2";
    let out = tempfile::tempdir().unwrap();
    let printed = succeed(args, Some(out.path()));
    assert!(printed.contains("lookahead:1:centre "), "{printed}");
}

#[test]
fn mistakes_are_explained() {
    let parent = tempfile::tempdir().unwrap();
    let out = parent.path().join("new");
    for (args, expected) in [
        (
            "match connect-four --players random,nope",
            "lookahead:<moves>:centre",
        ),
        (
            "match connect-four --players random,threshold:1",
            "Valid forms",
        ),
        (
            "match connect-four --players random,lookahead:13",
            "0 to 12",
        ),
        (
            "match connect-four --players random,lookahead:-1",
            "0 to 12",
        ),
        (
            "match connect-four --players random,lookahead:2:left",
            "Valid forms",
        ),
        (
            "match connect-four --players random",
            "needs 2 players, but got 1",
        ),
        (
            "match connect-four --players random,random --rows 11",
            "not 7 by 11",
        ),
        (
            "match connect-four --players random,random --entry 50",
            "--entry",
        ),
        ("sweep connect-four --lookahead 0:2:0.5", "whole numbers"),
        (
            "sweep connect-four --lookahead 0:2:1 --baseline nope",
            "Valid forms",
        ),
        (
            "match dice --players random,lookahead:2",
            "threshold:<aggression>",
        ),
        (
            "match dice --players random,random --columns 7",
            "--columns",
        ),
        ("best-rule connect-four", "connect-four"),
    ] {
        let output = gf(args, Some(&out));
        assert!(!output.status.success(), "{args} was accepted");
        let message = String::from_utf8(output.stderr).unwrap();
        assert!(message.contains(expected), "{args}: {message}");
        assert!(!out.exists(), "{args}");
    }
    let output = gf("play connect-four --players random", None);
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("needs 2 players, but got 1"), "{message}");
}
