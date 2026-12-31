//! Makes the saved tables for cribbage by self-play. Takes several minutes.
//!
//! `cargo run --release -p gf-strategies --bin cribbage-tables -- crates/strategies/src/cribbage/tables.bin`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("give the file to write")?;
    let tables = gf_strategies::cribbage::train(|round| eprintln!("Round {} done", round + 1));
    std::fs::write(path, tables.to_bytes())?;
    Ok(())
}
