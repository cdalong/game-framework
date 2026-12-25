use std::fs::File;
use std::path::Path;
use std::process::{Command, Output};

/// A game small enough to solve in a moment.
const SMALL: &str = "--dice 3 --entry 200 --target 1000";

fn gf(args: &str, out: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gf"));
    command.args(args.split_whitespace());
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

/// The first percentage on the first line that starts with `name`.
fn percent(text: &str, name: &str) -> f64 {
    let line = text.lines().find(|l| l.trim_start().starts_with(name));
    let line = line.unwrap_or_else(|| panic!("no {name} in:\n{text}"));
    let word = line.split_whitespace().find(|w| w.ends_with('%')).unwrap();
    word.trim_end_matches('%').parse().unwrap()
}

#[test]
fn optimal_can_be_named_like_any_strategy() {
    let out = tempfile::tempdir().unwrap();
    let args = format!("match dice --players optimal,random --games 2000 {SMALL}");
    let printed = succeed(&args, Some(out.path()));
    assert!(percent(&printed, "optimal") > 80.0, "{printed}");
}

#[test]
fn house_rules_reach_the_game_and_the_record() {
    let out = tempfile::tempdir().unwrap();
    let args = format!("match dice --players random,random --games 2 --straight 0 {SMALL}");
    succeed(&args, Some(out.path()));
    let run: serde_json::Value =
        serde_json::from_reader(File::open(out.path().join("run.json")).unwrap()).unwrap();
    let settings = &run["settings"];
    assert_eq!(settings["dice"], 3);
    assert_eq!(settings["entry"], 200);
    assert_eq!(settings["target"], 1_000);
    assert_eq!(settings["straight"], 0);

    let printed = succeed(
        "play dice --players random,random --entry 50 --target 100",
        None,
    );
    assert!(printed.contains("bank -> 100\n"), "{printed}");
}

#[test]
fn impossible_house_rules_are_an_error() {
    let output = gf("play dice --players random,random --target 10025", None);
    assert!(!output.status.success());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.contains("target must be a multiple of 50"),
        "{message}"
    );
}

#[test]
fn best_rule_reports_costs_and_confirms_them() {
    let out = tempfile::tempdir().unwrap();
    let args = format!("best-rule dice --games 20000 {SMALL}");
    let printed = succeed(&args, Some(out.path()));

    // Three starts with two keep rules each, and then the winner.
    assert_eq!(printed.matches("costs").count(), 8, "{printed}");
    let best = percent(&printed, "Best rule");
    let default = percent(&printed, "Default rule");
    assert!(0.0 < best && best < default, "{printed}");

    // The simulation agrees with the exact cost, give or take noise.
    let line = printed
        .lines()
        .find(|l| l.starts_with("Best rule"))
        .unwrap();
    let rule = line.split_whitespace().nth(2).unwrap();
    assert!(rule.starts_with("rule:"), "{line}");
    let after = printed.split("Simulated").nth(1).expect("a simulation");
    assert!(
        (50.0 - percent(after, rule) - best).abs() < 1.5,
        "{printed}"
    );

    let saved: serde_json::Value =
        serde_json::from_reader(File::open(out.path().join("rules.json")).unwrap()).unwrap();
    assert_eq!(saved.as_array().unwrap().len(), 6);
    assert!(saved[0]["cost"].as_f64().unwrap() > 0.0);
    assert!(saved[0]["rule"].as_str().unwrap().starts_with("rule:"));
    assert!(out.path().join("rates.parquet").exists());
}

#[test]
fn best_rule_works_with_stealing() {
    let out = tempfile::tempdir().unwrap();
    let args = format!("best-rule dice --games 20000 --stealing {SMALL}");
    let printed = succeed(&args, Some(out.path()));
    // One start, because each cost takes far longer to work out, and then the winner.
    assert_eq!(printed.matches("costs").count(), 3, "{printed}");
    let best = percent(&printed, "Best rule");
    assert!(best < percent(&printed, "Default rule"), "{printed}");
    let after = printed.split("Simulated").nth(1).expect("a simulation");
    let simulated = percent(after, "rule:");
    assert!((50.0 - simulated - best).abs() < 1.5, "{printed}");
}

#[test]
fn first_player_advantage_is_reported() {
    let out = tempfile::tempdir().unwrap();
    let printed = succeed(
        &format!("best-rule dice --games 2 {SMALL}"),
        Some(out.path()),
    );
    let first = percent(&printed, "Going first");
    assert!((50.0..60.0).contains(&first), "{printed}");
}
