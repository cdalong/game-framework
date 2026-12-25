use std::fs::File;
use std::process::Command;

/// One die and one way to win: a 5, which comes up one time in six.
const FIRST_FIVE_WINS: &str = "--dice 1 --entry 50 --target 50";

fn seats(args: &str) -> (String, serde_json::Value) {
    let out = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_gf"))
        .args(["seats", "dice"])
        .args(args.split_whitespace())
        .arg("--out")
        .arg(out.path())
        .output()
        .expect("gf runs");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{errors}");
    assert!(out.path().join("rates.parquet").exists());
    let saved = File::open(out.path().join("seats.json")).unwrap();
    (
        String::from_utf8(output.stdout).unwrap(),
        serde_json::from_reader(saved).unwrap(),
    )
}

#[test]
fn every_table_size_and_seat_has_the_right_win_rate() {
    let (_, saved) = seats(&format!("--games 40000 {FIRST_FIVE_WINS}"));
    let mut rows = saved.as_array().unwrap().iter();
    for players in 2..=8 {
        for seat in 1..=players {
            let row = rows.next().unwrap();
            assert_eq!(row["players"], players);
            assert_eq!(row["seat"], seat);
            // Everyone before this seat has to miss, any number of times round the table.
            let miss: f64 = 5.0 / 6.0;
            let expected = miss.powi(seat - 1) / 6.0 / (1.0 - miss.powi(players));
            let mean = row["mean"].as_f64().unwrap();
            assert!((mean - expected).abs() < 0.012, "{row}, not {expected}");
            let (low, high) = (row["low"].as_f64(), row["high"].as_f64());
            assert!(low.unwrap() < mean && mean < high.unwrap(), "{row}");
        }
    }
    assert_eq!(rows.next(), None);
}

#[test]
fn the_rates_are_printed_by_table() {
    let args = format!("--games 100 --max-players 3 --strategy random {FIRST_FIVE_WINS}");
    let (printed, saved) = seats(&args);
    assert_eq!(saved.as_array().unwrap().len(), 5);
    assert!(printed.contains("Everyone plays random"), "{printed}");
    assert!(
        printed.contains("2 players, 50.0% each if seats"),
        "{printed}"
    );
    assert!(
        printed.contains("3 players, 33.3% each if seats"),
        "{printed}"
    );
    for (name, tables) in [("  P1 ", 2), ("  P2 ", 2), ("  P3 ", 1)] {
        assert_eq!(printed.matches(name).count(), tables, "{printed}");
    }
}
