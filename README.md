# Game framework

An engine for simulating board, card and dice games, to find out which strategies work.

Two games are playable here: **Dice**, the game usually called Farkle, and **cribbage** for two. The
[design](docs/superpowers/specs/2026-12-24-game-framework-design.md) covers the rules of Dice and what comes next, and
cribbage has [its own](docs/superpowers/specs/2026-12-31-cribbage-design.md).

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
| `rule:<six scores>:<all\|fewest>:<six scores>` | The same, plus the points worth stealing with 1 to 6 dice |
| `optimal` | Perfect play between two players. It is worked out first, which takes about 10 seconds on four cores |

Two to eight can play: name one strategy per seat, in the order they take their turns.

House rules are options on every command: `--dice`, `--entry`, `--target`, `--straight`, `--stealing` and
`--strict-finish`. With
`--stealing`, a player on the board may carry on from the points and dice the player before them just
banked. That player keeps their points either way. With `--strict-finish`, a roll loses the turn if all its scoring
dice together would go past the target, even if keeping only some of them would have been safe.

### Cribbage

```sh
cargo run --release -- play cribbage --players expert,random --seed 3
cargo run --release -- match cribbage --players advice:150,expert --games 1000 --out results/cribbage
```

| Strategy | How it plays |
|---|---|
| `random` | Picks any legal move |
| `expert` | Plays for the most points on average, whatever the score |
| `advice:<hands>` | Plays for the best chance of winning, as the trainer advises. It draws this many hands that the other player may hold, 200 unless given |

The bots use tables made by playing against each other. They only need making again if the rules or the `expert`
change, which takes a few minutes:

```sh
cargo run --release -p gf-strategies --bin cribbage-tables -- crates/strategies/src/cribbage/tables.bin
```

## Learn the best move

The Dice trainer is a page for a phone where you play against perfect play, with `--stealing` and
`--strict-finish` on. Every roll shows the best move and the win chance of every choice, or hides them until you
have chosen. Building it needs [rustup](https://rustup.rs), and running its tests needs [Node](https://nodejs.org) 22.

The cribbage trainer works the same way for a whole game to 121. Every throw and card shows the best move, the reasons
for it, and the odds of each hand, crib and reply. Cribbage hides cards, so its best move is a close estimate, not exact.

```sh
trainer/build.sh
python3 -m http.server --directory results/trainer            # dice
python3 -m http.server --directory results/cribbage-trainer   # cribbage
```

Then open <http://localhost:8000>. The page needs no server of its own: any place that serves files will do.

## Compare strategies

```sh
cargo run --release -- match dice --players threshold:1.0,random --games 10000 --out results/first
cargo run --release -- sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 100000 --out results/aggression
```

`match` plays many games between two to eight strategies. `sweep` tries a range of aggression settings
against a baseline in two-player games, then tests the best few again on fresh seeds. Both print win
rates with 95% confidence intervals.

```sh
cargo run --release -- best-rule dice --games 200000 --out results/best-rule
```

`best-rule` looks for the stopping scores that lose least to perfect play. It works out win rates exactly,
then checks the winner by simulation. This takes a few minutes, or 40 to 60 minutes with `--stealing`.

```sh
cargo run --release -- seats dice --games 1000000 --out results/seats
```

`seats` measures how much the order of play matters. Everyone plays the same strategy, at every table
from two players to eight, and it prints the win rate of each seat.

Results go into a new folder, and existing results are never overwritten:

| File | Holds |
|---|---|
| `run.json` | The settings, seed, command and code version |
| `rates.parquet` | A win rate for each strategy in each match |
| `summary.parquet` | The result of every game, one row per seat |
| `rules.json` | The rules that `best-rule` found, and what each costs |
| `seats.json` | The win rate of every seat at every table, from `seats` |
| `decisions.parquet` | Every choice made, with `match --decisions` |
| `replays/` | Whole games step by step, with `match --replays <number>` |

Findings so far:

- [Rolling first matters more as players are added](docs/findings/seat-order.md).
- [Rolling more aggressively doesn't help](docs/findings/aggression.md).
- [9,800 is the best score to stop on when a roll can score too much](docs/findings/stopping-short.md).
- [Even the best simple rule loses about two games in three to perfect play](docs/findings/best-simple-rule.md).

## Charts

Charts are drawn in Python, which needs [uv](https://docs.astral.sh/uv/). After making the results
listed in a notebook:

```sh
cd analysis
uv run jupyter lab
```

## Layout

Each crate may use only the ones above it. `analysis` holds the Python.

| Crate | Holds |
|---|---|
| `crates/core` | What a game and a strategy must provide, seeded randomness, and the runner that plays one game |
| `crates/components` | Parts that games share, such as dice and cards |
| `crates/games` | The rules of each game, and nothing else |
| `crates/strategies` | Bots, the exact solver for Dice and the search for the best simple rule |
| `crates/experiments` | Many games at once, win rates, sweeps and recording |
| `crates/cli` | The `gf` command |
| `crates/trainer` | The coach behind the Dice trainer, compiled for the browser |
| `crates/cribbage-trainer` | The same for the cribbage trainer |

`trainer` holds the trainers' pages and their tests.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd analysis && uv run pytest)
trainer/build.sh && (cd trainer && npm ci && npx playwright install chromium && npm test)
```

GitHub runs the same checks on every pull request and on `main` (`.github/workflows/ci.yml`).
