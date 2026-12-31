use std::process::{Command, Output};

fn gf(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gf"))
        .args(args)
        .output()
        .expect("gf runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn a_game_is_shown_card_by_card() {
    let args = [
        "play",
        "cribbage",
        "--players",
        "expert,random",
        "--seed",
        "3",
    ];
    let output = gf(&args);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let printed = text(&output.stdout);
    for expected in [
        "Cribbage, seed 3",
        "P1 deals",
        "throws",
        "starter",
        "plays",
        "counts",
        "crib",
    ] {
        assert!(printed.contains(expected), "no {expected:?} in:\n{printed}");
    }
    assert!(printed.lines().last().unwrap().starts_with("Winner: P"));
    assert_eq!(text(&gf(&args).stdout), printed);
}

/// Every point shown has to add up to the final score.
#[test]
fn the_points_shown_add_up() {
    for seed in ["1", "2", "3", "4", "5"] {
        let printed = text(
            &gf(&[
                "play",
                "cribbage",
                "--players",
                "expert,expert",
                "--seed",
                seed,
            ])
            .stdout,
        );
        let mut totals = [0; 2];
        for line in printed.lines() {
            // Such as "P1  45 | plays 5H, count 15 | 2 points".
            let Some(points) = line
                .split(" | ")
                .last()
                .and_then(|l| l.strip_suffix(" points").or(l.strip_suffix(" point")))
            else {
                continue;
            };
            let seat = if line.starts_with("P1") { 0 } else { 1 };
            totals[seat] += points.parse::<u32>().unwrap();
        }
        let last = printed
            .lines()
            .find(|l| l.starts_with("Final score: "))
            .unwrap();
        assert_eq!(
            last,
            format!(
                "Final score: P1 {}, P2 {}",
                totals[0].min(121),
                totals[1].min(121)
            )
        );
    }
}

#[test]
fn strategies_can_be_matched() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("run");
    let output = gf(&[
        "match",
        "cribbage",
        "--players",
        "expert,random",
        "--games",
        "40",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let printed = text(&output.stdout);
    assert!(
        printed.contains("expert") && printed.contains("40 games"),
        "{printed}"
    );
    let manifest = std::fs::read_to_string(out.join("run.json")).unwrap();
    assert!(manifest.contains("\"cribbage\""), "{manifest}");
}

#[test]
fn mistakes_are_explained() {
    for (players, expected) in [
        ("optimal,random", "advice:<hands>"),
        ("advice:0,random", "advice:<hands>"),
        ("expert", "2 players"),
    ] {
        let output = gf(&["play", "cribbage", "--players", players]);
        assert!(!output.status.success(), "{players}");
        assert!(
            text(&output.stderr).contains(expected),
            "{}",
            text(&output.stderr)
        );
    }
    let output = gf(&[
        "play",
        "cribbage",
        "--players",
        "expert,expert",
        "--stealing",
    ]);
    assert!(text(&output.stderr).contains("only for dice"));
    assert!(
        !gf(&["seats", "cribbage", "--out", "unused"])
            .status
            .success()
    );
}
