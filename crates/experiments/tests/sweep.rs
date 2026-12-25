#[allow(dead_code)]
mod common;

use std::fs::File;
use std::path::Path;

use arrow::array::AsArray;
use arrow::datatypes::UInt64Type;
use common::{SharedWin, dice_game, never_banks, random, threshold};
use gf_core::Game;
use gf_experiments::{Entrant, Manifest, MatchConfig, RunFolder, SweepResult, sweep};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const CONFIG: MatchConfig = MatchConfig {
    games: 200,
    run_seed: 6,
    max_choices: 500,
};

fn run<G: Game>(
    path: &Path,
    game: &G,
    settings: &[Entrant<G>],
    baseline: &Entrant<G>,
    top: usize,
) -> SweepResult {
    let manifest = Manifest {
        game: "test".into(),
        settings: serde_json::Value::Null,
        run_seed: CONFIG.run_seed,
        games: CONFIG.games,
        max_choices: CONFIG.max_choices,
        code_version: "test".into(),
        command: vec![],
    };
    let mut folder = RunFolder::create(path, &manifest).unwrap();
    let result = sweep(game, settings, baseline, &CONFIG, top, &mut folder).unwrap();
    folder.finish().unwrap();
    result
}

/// The matches in `rates.parquet`, as (stage, seed, entrant, opponents), one per match.
fn matches(path: &Path) -> Vec<(String, u64, String, String)> {
    let file = File::open(path.join("rates.parquet")).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
    let mut found = Vec::new();
    for batch in reader.build().unwrap() {
        let batch = batch.unwrap();
        let word = |column: &str, row| {
            let column = batch.column_by_name(column).unwrap();
            column.as_string::<i32>().value(row).to_owned()
        };
        let seeds = batch.column_by_name("run_seed").unwrap();
        let first_rows = (0..batch.num_rows()).step_by(2);
        found.extend(first_rows.map(|row| {
            (
                word("stage", row),
                seeds.as_primitive::<UInt64Type>().value(row),
                word("entrant", row),
                word("opponents", row),
            )
        }));
    }
    found
}

#[test]
fn the_best_settings_are_tested_again_on_fresh_seeds() {
    let folder = tempfile::tempdir().unwrap();
    // Two sound settings among two hopeless ones, which mustn't get through.
    let settings = [random(), threshold(1.0), never_banks(), threshold(0.75)];
    let result = run(folder.path(), &dice_game(), &settings, &threshold(1.0), 2);

    assert_eq!(result.first.len(), 4);
    let mut retested: Vec<_> = result.retest.iter().map(|(index, _)| *index).collect();
    assert!(result.first[retested[0]].mean >= result.first[retested[1]].mean);
    retested.sort();
    assert_eq!(retested, [1, 3]);

    let stages: Vec<_> = matches(folder.path())
        .into_iter()
        .map(|(stage, seed, ..)| (stage, seed))
        .collect();
    let expected = [
        ("first", 6),
        ("first", 6),
        ("first", 6),
        ("first", 6),
        ("retest", 7),
        ("retest", 7),
        ("round robin", 8),
    ];
    assert_eq!(stages, expected.map(|(stage, seed)| (stage.into(), seed)));
}

#[test]
fn the_best_settings_play_each_other() {
    let folder = tempfile::tempdir().unwrap();
    let settings = [threshold(0.5), threshold(1.0), random()];
    let result = run(folder.path(), &dice_game(), &settings, &random(), 3);
    let pairs: Vec<_> = result
        .round_robin
        .iter()
        .map(|(a, b, _)| (*a, *b))
        .collect();
    assert_eq!(pairs.len(), 3);
    for (a, b, rate) in &result.round_robin {
        if *b == 2 {
            assert!(rate.mean > 0.9, "{a} against random: {rate:?}");
        }
    }
    let last = matches(folder.path()).pop().unwrap();
    let names = ["threshold:0.5", "threshold:1", "random"];
    let (a, b) = pairs[2];
    assert_eq!((last.2.as_str(), last.3.as_str()), (names[a], names[b]));
}

#[test]
fn asking_for_more_than_there_are_takes_them_all() {
    let folder = tempfile::tempdir().unwrap();
    let settings = [threshold(1.0)];
    let result = run(folder.path(), &dice_game(), &settings, &random(), 5);
    assert_eq!(result.retest.len(), 1);
    assert!(result.round_robin.is_empty());
}

#[test]
fn the_baseline_fills_every_other_seat() {
    let folder = tempfile::tempdir().unwrap();
    let mut setting = random();
    setting.name = "setting".into();
    run(folder.path(), &SharedWin, &[setting], &random(), 1);
    let (_, _, entrant, opponents) = matches(folder.path()).remove(0);
    assert_eq!(
        (entrant.as_str(), opponents.as_str()),
        ("setting", "random + random")
    );
}
