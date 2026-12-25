#[allow(dead_code)]
mod common;

use std::fs::{self, File};
use std::path::Path;

use arrow::array::{AsArray, RecordBatch};
use arrow::compute::concat_batches;
use arrow::datatypes::{Float64Type, UInt32Type, UInt64Type};
use common::{SharedWin, dice_game, never_banks, random, threshold};
use gf_components::dice::DiceCounts;
use gf_core::{Game, replay};
use gf_experiments::{
    Manifest, MatchConfig, MatchResult, RecordError, RecordOptions, Replay, RunFolder,
};
use gf_games::dice_game::{DiceGame, DiceGameAction, DiceGameSettings};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const CONFIG: MatchConfig = MatchConfig {
    games: 30,
    run_seed: 4,
    max_choices: 2_000,
};
const SUMMARY_ONLY: RecordOptions = RecordOptions {
    decisions: false,
    replays: 0,
};
const EVERYTHING: RecordOptions = RecordOptions {
    decisions: true,
    replays: 2,
};

fn manifest() -> Manifest {
    Manifest {
        game: "dice".into(),
        settings: serde_json::to_value(DiceGameSettings::default()).unwrap(),
        run_seed: 4,
        games: 30,
        max_choices: 2_000,
        code_version: "test".into(),
        command: vec!["gf".into(), "match".into()],
    }
}

/// Records one match of threshold:1 against random.
fn record(path: &Path, options: &RecordOptions) -> MatchResult {
    let mut folder = RunFolder::create(path, &manifest()).unwrap();
    let entrants = [threshold(1.0), random()];
    let result = folder
        .write_match("match", &dice_game(), &entrants, &CONFIG, options)
        .unwrap();
    folder.finish().unwrap();
    result
}

fn read(path: &Path) -> RecordBatch {
    let reader = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    let schema = reader.schema().clone();
    let batches: Vec<_> = reader.build().unwrap().map(Result::unwrap).collect();
    concat_batches(&schema, &batches).unwrap()
}

fn numbers(table: &RecordBatch, column: &str) -> Vec<Option<f64>> {
    let column = table.column_by_name(column).expect(column);
    column.as_primitive::<Float64Type>().iter().collect()
}

fn small_counts(table: &RecordBatch, column: &str) -> Vec<u32> {
    let column = table.column_by_name(column).expect(column);
    column.as_primitive::<UInt32Type>().values().to_vec()
}

fn counts(table: &RecordBatch, column: &str) -> Vec<u64> {
    let column = table.column_by_name(column).expect(column);
    column.as_primitive::<UInt64Type>().values().to_vec()
}

fn words(table: &RecordBatch, column: &str) -> Vec<String> {
    let column = table.column_by_name(column).expect(column);
    let column = column.as_string::<i32>();
    column.iter().map(|w| w.unwrap().to_owned()).collect()
}

#[test]
fn summary_has_a_row_for_each_seat_of_each_game() {
    let folder = tempfile::tempdir().unwrap();
    let played = record(folder.path(), &SUMMARY_ONLY);
    let table = read(&folder.path().join("summary.parquet"));
    assert_eq!(table.num_rows(), 60);

    let names = ["threshold:1", "random"];
    let mut row = 0;
    for game in &played.rows {
        for (seat, entrant) in game.seats.iter().enumerate() {
            assert_eq!(small_counts(&table, "match")[row], 0);
            assert_eq!(counts(&table, "game")[row], game.report.seed.game);
            assert_eq!(small_counts(&table, "seat")[row], seat as u32);
            assert_eq!(words(&table, "entrant")[row], names[*entrant]);
            assert_eq!(small_counts(&table, "choices")[row], game.report.choices);
            let result = game.report.result.as_ref().map(|r| r[seat]);
            assert_eq!(numbers(&table, "result")[row], result);
            row += 1;
        }
    }
}

#[test]
fn rates_match_the_result_in_memory() {
    let folder = tempfile::tempdir().unwrap();
    let played = record(folder.path(), &SUMMARY_ONLY);
    let table = read(&folder.path().join("rates.parquet"));

    assert_eq!(words(&table, "stage"), ["match", "match"]);
    assert_eq!(small_counts(&table, "match"), [0, 0]);
    assert_eq!(counts(&table, "run_seed"), [4, 4]);
    assert_eq!(words(&table, "entrant"), ["threshold:1", "random"]);
    assert_eq!(words(&table, "opponents"), ["random", "threshold:1"]);
    assert_eq!(counts(&table, "games"), [30, 30]);
    let column = |pick: fn(&gf_experiments::WinRate) -> f64| -> Vec<_> {
        played.rates.iter().map(|rate| Some(pick(rate))).collect()
    };
    assert_eq!(numbers(&table, "mean"), column(|r| r.mean));
    assert_eq!(numbers(&table, "low"), column(|r| r.low));
    assert_eq!(numbers(&table, "high"), column(|r| r.high));
    assert_eq!(numbers(&table, "unfinished"), column(|r| r.unfinished));
}

#[test]
fn an_unfinished_game_has_no_result() {
    let folder = tempfile::tempdir().unwrap();
    let mut run = RunFolder::create(folder.path(), &manifest()).unwrap();
    let config = MatchConfig {
        games: 2,
        max_choices: 50,
        ..CONFIG
    };
    run.write_match(
        "match",
        &dice_game(),
        &[never_banks(), never_banks()],
        &config,
        &SUMMARY_ONLY,
    )
    .unwrap();
    run.finish().unwrap();
    let table = read(&folder.path().join("summary.parquet"));
    assert_eq!(numbers(&table, "result"), [None; 4]);
}

#[test]
fn more_than_two_seats_and_shared_wins_are_recorded() {
    let folder = tempfile::tempdir().unwrap();
    let mut run = RunFolder::create(folder.path(), &manifest()).unwrap();
    let config = MatchConfig { games: 3, ..CONFIG };
    let entrants = [random(), random(), random()];
    for _ in 0..2 {
        run.write_match("match", &SharedWin, &entrants, &config, &SUMMARY_ONLY)
            .unwrap();
    }
    run.finish().unwrap();

    let summary = read(&folder.path().join("summary.parquet"));
    assert_eq!(summary.num_rows(), 18);
    let shared = [Some(0.5), Some(0.5), Some(0.0)];
    assert_eq!(numbers(&summary, "result")[..3], shared);
    let rates = read(&folder.path().join("rates.parquet"));
    assert_eq!(small_counts(&rates, "match"), [0, 0, 0, 1, 1, 1]);
    assert_eq!(words(&rates, "opponents")[0], "random + random");
}

#[test]
fn decisions_have_a_row_for_each_choice() {
    let folder = tempfile::tempdir().unwrap();
    let played = record(folder.path(), &EVERYTHING);
    let table = read(&folder.path().join("decisions.parquet"));
    let choices: u32 = played.rows.iter().map(|row| row.report.choices).sum();
    assert_eq!(table.num_rows(), choices as usize);

    // The first choice of a game comes before anyone has scored.
    assert_eq!(numbers(&table, "score")[0], Some(0.0));
    assert_eq!(numbers(&table, "opponent_score")[0], Some(0.0));
    assert!(
        numbers(&table, "dice")
            .iter()
            .all(|d| (1.0..=6.0).contains(&d.unwrap()))
    );
    assert!(
        numbers(&table, "score")
            .iter()
            .any(|s| s.unwrap() > 5_000.0)
    );
    for action in words(&table, "action") {
        serde_json::from_str::<DiceGameAction>(&action).unwrap();
    }
    let games = counts(&table, "game");
    assert!(games.is_sorted() && games.last() == Some(&29));
}

#[test]
fn a_saved_replay_reaches_the_recorded_result() {
    let folder = tempfile::tempdir().unwrap();
    let played = record(folder.path(), &EVERYTHING);
    for (index, recorded) in played.rows.iter().enumerate().take(2) {
        let path = folder.path().join(format!("replays/0-{index}.json"));
        let saved: Replay<DiceGameAction, DiceCounts> =
            serde_json::from_reader(File::open(path).unwrap()).unwrap();
        let game = DiceGame::new(serde_json::from_value(saved.settings).unwrap()).unwrap();
        let state = replay(&game, &saved.steps).unwrap();
        assert_eq!(saved.seed, recorded.report.seed);
        assert_eq!(game.result(&state), recorded.report.result);
        assert!(recorded.report.result.is_some());
    }
    let swapped: Replay<DiceGameAction, DiceCounts> =
        serde_json::from_reader(File::open(folder.path().join("replays/0-1.json")).unwrap())
            .unwrap();
    assert_eq!(swapped.players, ["random", "threshold:1"]);
    assert_eq!(
        fs::read_dir(folder.path().join("replays")).unwrap().count(),
        2
    );
}

#[test]
fn optional_files_are_left_out() {
    let folder = tempfile::tempdir().unwrap();
    record(folder.path(), &SUMMARY_ONLY);
    let mut files: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["rates.parquet", "run.json", "summary.parquet"]);
}

#[test]
fn run_json_describes_the_run() {
    let folder = tempfile::tempdir().unwrap();
    record(&folder.path().join("new/nested"), &SUMMARY_ONLY);
    let file = File::open(folder.path().join("new/nested/run.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_reader(file).unwrap();
    assert_eq!(saved, serde_json::to_value(manifest()).unwrap());
    assert_eq!(saved["settings"]["target"], 10_000);
}

#[test]
fn existing_results_are_kept() {
    let folder = tempfile::tempdir().unwrap();
    let old = folder.path().join("run.json");
    fs::write(&old, "old results").unwrap();
    let error = RunFolder::create(folder.path(), &manifest()).err().unwrap();
    assert!(matches!(error, RecordError::NotEmpty { .. }), "{error}");
    assert_eq!(fs::read_to_string(&old).unwrap(), "old results");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}
