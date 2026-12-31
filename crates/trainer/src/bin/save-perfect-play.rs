//! Solves the game that the trainer teaches, and saves what the page needs to look up, as base64 text.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use base64::prelude::{BASE64_STANDARD, Engine};
use gf_strategies::dice_game::solve;
use gf_trainer::table_rules;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: save-perfect-play <folder>")?;
    fs::create_dir_all(&folder)?;
    let rules = table_rules();
    let solution = solve(&rules)?;
    let starts: Vec<u8> = solution
        .starts()
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    fs::write(folder.join("starts.txt"), BASE64_STANDARD.encode(starts))?;
    // Nobody is ever on a score below the entry, so nobody steals from one.
    for score in (rules.entry..rules.target).step_by(50) {
        let steals: Vec<u8> = solution
            .steals(score)
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let steals = BASE64_STANDARD.encode(steals);
        fs::write(folder.join(format!("steals-{score}.txt")), steals)?;
    }
    Ok(())
}
