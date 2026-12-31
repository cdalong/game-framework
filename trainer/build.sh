#!/bin/sh
# Builds the trainers, each into a folder of its own: dice (with its saved perfect play) and cribbage.
# Usage: trainer/build.sh [folder for dice] [folder for cribbage], which are results/trainer and
# results/cribbage-trainer unless given.
set -eu
cd "$(dirname "$0")/.."
dice=${1:-results/trainer}
cribbage=${2:-results/cribbage-trainer}

rustup target add wasm32-unknown-unknown
cargo build --release --locked -p gf-trainer -p gf-cribbage-trainer --lib --target wasm32-unknown-unknown
built=target/wasm32-unknown-unknown/release

mkdir -p "$cribbage"
cp trainer/cribbage/* trainer/page/record.js "$built/gf_cribbage_trainer.wasm" "$cribbage"

mkdir -p "$dice"
cp trainer/page/* "$built/gf_trainer.wasm" "$dice"
cargo run --release --locked -p gf-trainer --bin save-perfect-play -- "$dice/data"
