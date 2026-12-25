# Game framework

An engine for simulating board, card and dice games, to find out which strategies work.

One game is playable so far: **Dice**, the game usually called Farkle. The
[design](docs/superpowers/specs/2026-12-24-game-framework-design.md) covers the rules in play and what comes next.

## Setup

Install [Rust](https://rustup.rs). The right version is picked up from `rust-toolchain.toml`.

## Play a game

```sh
cargo run --release -- play dice --players threshold:1.0,random --seed 42
```

This prints one line per roll and ends with the winner. The same seed always gives the same game.

| Strategy | How it plays |
|---|---|
| `random` | Picks any legal move |
| `threshold:<aggression>` | Banks once the turn is worth enough for the dice left. `1.0` is the default, higher takes more risk, and `0` banks at the first chance |
| `threshold:<aggression>:fewest` | The same, but sets aside as few dice as possible before rolling again |
| `rule:<six scores>:<all\|fewest>` | Your own scores to stop at, with 1 to 6 dice left. `rule:300,250,400,1000,2000,10000:all` is the default rule |

## Layout

Each crate may use only the ones above it.

| Crate | Holds |
|---|---|
| `crates/core` | What a game and a strategy must provide, seeded randomness, and the runner that plays one game |
| `crates/components` | Parts that games share, such as dice |
| `crates/games` | The rules of each game, and nothing else |
| `crates/strategies` | Bots |
| `crates/cli` | The `gf` command |

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GitHub runs the same checks on every pull request and on `main` (`.github/workflows/ci.yml`).
