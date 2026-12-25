//! Notes which version of the code is being built, so that recorded runs can name it.

use std::process::Command;

fn main() {
    let version = Command::new("git")
        .args(["describe", "--always", "--dirty"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo::rustc-env=GF_CODE_VERSION={}", version.trim());
    // Any change to the code, or a commit, changes the answer.
    for path in ["../../crates", "../../Cargo.lock", "../../.git/logs/HEAD"] {
        println!("cargo::rerun-if-changed={path}");
    }
}
