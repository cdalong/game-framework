#!/bin/sh
# Builds the Dice trainer into one folder: the page, the coach and the saved perfect play.
# Usage: trainer/build.sh [folder], which is results/trainer unless given.
set -eu
cd "$(dirname "$0")/.."
out=${1:-results/trainer}

rustup target add wasm32-unknown-unknown
cargo build --release --locked -p gf-trainer --lib --target wasm32-unknown-unknown
mkdir -p "$out"
cp trainer/page/* target/wasm32-unknown-unknown/release/gf_trainer.wasm "$out"
cargo run --release --locked -p gf-trainer --bin save-perfect-play -- "$out/data"
