use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Output};

use arrow::array::AsArray;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

fn gf(args: &[&str], out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gf"))
        .args(args)
        .arg("--out")
        .arg(out)
        .output()
        .expect("gf runs")
}

fn succeed(args: &[&str], out: &Path) -> String {
    let output = gf(args, out);
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{errors}");
    String::from_utf8(output.stdout).unwrap()
}

fn fail(args: &[&str], out: &Path) -> String {
    let output = gf(args, out);
    assert!(!output.status.success(), "{args:?} was accepted");
    String::from_utf8(output.stderr).unwrap()
}

/// The `stage` and `entrant` of the first row of each match.
fn stages(folder: &Path) -> Vec<(String, String)> {
    let file = File::open(folder.join("rates.parquet")).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
    let mut found = Vec::new();
    for batch in reader.build().unwrap() {
        let batch = batch.unwrap();
        let word = |column: &str, row| {
            let column = batch.column_by_name(column).unwrap();
            column.as_string::<i32>().value(row).to_owned()
        };
        let first_rows = (0..batch.num_rows()).step_by(2);
        found.extend(first_rows.map(|row| (word("stage", row), word("entrant", row))));
    }
    found
}

/// The win rate printed on the first line that starts with `name`.
fn printed_rate(text: &str, name: &str) -> f64 {
    let line = text.lines().find(|l| l.trim_start().starts_with(name));
    let line = line.unwrap_or_else(|| panic!("no {name} in:\n{text}"));
    let percent = line.split_whitespace().nth(1).unwrap();
    percent.trim_end_matches('%').parse::<f64>().unwrap() / 100.0
}

#[test]
fn match_reports_each_win_rate() {
    let out = tempfile::tempdir().unwrap();
    let args = "match dice --players threshold:1.0,random --games 2000";
    let printed = succeed(&args.split(' ').collect::<Vec<_>>(), out.path());

    let threshold = printed_rate(&printed, "threshold:1.0");
    assert!(threshold > 0.9, "{printed}");
    assert!((threshold + printed_rate(&printed, "random") - 1.0).abs() < 0.002);
    let line = printed.lines().find(|l| l.contains("random")).unwrap();
    for expected in ["% to ", "2000 games", "0.0% unfinished"] {
        assert!(line.contains(expected), "no {expected:?} in {line:?}");
    }
    assert_eq!(
        stages(out.path()),
        [("match".into(), "threshold:1.0".into())]
    );
}

#[test]
fn match_can_save_choices_and_replays() {
    let out = tempfile::tempdir().unwrap();
    let args = "match dice --players random,random --games 4 --decisions --replays 3";
    succeed(&args.split(' ').collect::<Vec<_>>(), out.path());
    assert!(out.path().join("decisions.parquet").exists());
    let replays = fs::read_dir(out.path().join("replays")).unwrap();
    assert_eq!(replays.count(), 3);
}

#[test]
fn run_json_can_repeat_the_run() {
    let out = tempfile::tempdir().unwrap();
    let args = "match dice --players random,random --games 4 --seed 9";
    succeed(&args.split(' ').collect::<Vec<_>>(), out.path());
    let run: serde_json::Value =
        serde_json::from_reader(File::open(out.path().join("run.json")).unwrap()).unwrap();
    assert_eq!(run["game"], "dice");
    assert_eq!(run["run_seed"], 9);
    assert_eq!(run["settings"]["entry"], 1_000);
    assert_eq!(run["command"][1], "match");
    assert_ne!(run["code_version"], "");
}

#[test]
fn sweep_tests_every_setting() {
    let out = tempfile::tempdir().unwrap();
    let args = "sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 2000";
    let printed = succeed(&args.split(' ').collect::<Vec<_>>(), out.path());

    let stages = stages(out.path());
    let of = |wanted: &str| -> Vec<&str> {
        let found = stages.iter().filter(|(stage, _)| stage == wanted);
        found.map(|(_, entrant)| entrant.as_str()).collect()
    };
    let first = of("first");
    assert_eq!(first.len(), 13);
    assert_eq!(
        first[..3],
        ["threshold:0", "threshold:0.25", "threshold:0.5"]
    );
    assert_eq!(first[12], "threshold:3");
    assert_eq!(of("retest").len(), 3);
    assert_eq!(of("round robin").len(), 3);
    for name in first {
        let rate = printed_rate(&printed, &format!("{name} "));
        assert!((0.0..=1.0).contains(&rate));
    }
    assert_eq!(printed.matches("% unfinished").count(), 19);
}

#[test]
fn unreliable_rates_are_pointed_out() {
    let out = tempfile::tempdir().unwrap();
    let players = "match dice --players threshold:1000,threshold:1000 --games 4";
    let printed = succeed(&players.split(' ').collect::<Vec<_>>(), out.path());
    assert!(
        printed.contains("100.0% unfinished, not reliable"),
        "{printed}"
    );
}

#[test]
fn existing_results_are_refused() {
    let out = tempfile::tempdir().unwrap();
    fs::write(out.path().join("notes.txt"), "mine").unwrap();
    let args = [
        "match",
        "dice",
        "--players",
        "random,random",
        "--games",
        "2",
    ];
    let message = fail(&args, out.path());
    assert!(message.contains("already has files in it"), "{message}");
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 1);
}

#[test]
fn mistakes_are_caught_before_a_folder_is_made() {
    let parent = tempfile::tempdir().unwrap();
    let out = parent.path().join("new");
    for (args, expected) in [
        (
            "match dice --players random",
            "players must be between 2 and 8, not 1",
        ),
        (
            "match dice --players random,random,optimal",
            "only worked out for two players",
        ),
        (
            "seats dice --strategy optimal",
            "only worked out for two players",
        ),
        ("seats dice --strategy nope", "Valid forms"),
        ("seats dice --max-players 9", "--max-players"),
        ("seats dice --max-players 1", "--max-players"),
        ("match dice --players random,treshold:1", "Valid forms"),
        ("match dice --players random,random --games 0", "--games"),
        (
            "sweep dice --aggression 0:3:1 --baseline nope",
            "Valid forms",
        ),
        ("sweep dice --aggression 0:3", "from:to:step"),
        ("sweep dice --aggression 3:0:1", "from:to:step"),
        ("sweep dice --aggression 0:3:0", "from:to:step"),
        ("sweep dice --aggression 0:nan:1", "from:to:step"),
        ("sweep dice --aggression=-1:3:1", "from:to:step"),
        ("sweep dice --aggression 0:3:0.000001", "from:to:step"),
    ] {
        let message = fail(&args.split(' ').collect::<Vec<_>>(), &out);
        assert!(message.contains(expected), "{args}: {message}");
        assert!(!out.exists(), "{args}");
    }
}

#[test]
fn steps_that_are_not_exact_in_binary_have_clean_names() {
    let out = tempfile::tempdir().unwrap();
    let args = "sweep dice --aggression 0.1:0.7:0.1 --games 2 --top 0";
    succeed(&args.split(' ').collect::<Vec<_>>(), out.path());
    let names: Vec<_> = stages(out.path())
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let expected = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7].map(|a| format!("threshold:{a}"));
    assert_eq!(names, expected);
}
