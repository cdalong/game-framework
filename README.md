# Game framework

An engine for simulating board, card and dice games, to find out which strategies work.

Three games are playable so far: **Dice**, the game usually called Farkle, **Connect Four** and **Camel Up**. The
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
| `rule:<six scores>:<all\|fewest>:<six scores>` | The same, plus the points worth stealing with 1 to 6 dice |
| `optimal` | Perfect play between two players. It is worked out first, which takes about 10 seconds on four cores |

Two to eight can play: name one strategy per seat, in the order they take their turns.

House rules are options on every command: `--dice`, `--entry`, `--target`, `--straight`, `--stealing` and
`--strict-finish`. With
`--stealing`, a player on the board may carry on from the points and dice the player before them just
banked. That player keeps their points either way. With `--strict-finish`, a roll loses the turn if all its scoring
dice together would go past the target, even if keeping only some of them would have been safe.

### Connect Four

```sh
cargo run --release -- play connect-four --players lookahead:4:centre,random --seed 42
```

This prints every move and the final board, with X for the first player and O for the second.

| Strategy | How it plays |
|---|---|
| `random` | Picks any open column |
| `lookahead:<moves>` | Tries every line of play this many moves ahead, from 0 to 12, counting both players' moves. `1` takes a win, `2` also blocks one. Picks at random between columns that look equally good. From about 8 upwards it is slow |
| `lookahead:<moves>:centre` | The same, but picks the most central of the columns that look equally good |

`--columns`, `--rows` and `--connect` change the board and how many in a row win.

### Camel Up

```sh
cargo run --release -- play camel-up --players leg:1:race50:desert,leg:1,roll --seed 42
```

This prints every choice, where the camels are after each roll, and the coins after each leg. Stacks are listed from the
bottom up. Two to eight can play, and `--spaces` changes the length of the track.

| Strategy | How it plays |
|---|---|
| `random` | Picks any legal choice |
| `roll` | Always rolls for the sure coin |
| `leg:<coins>` | Works out the exact odds for the leg, and takes the leg tile that should pay most if that is at least this many coins. Otherwise it rolls, which pays 1 |

Add any of these to `leg:<coins>`, in this order, such as `leg:1:race40:front11:desert`:

| Option | What it adds |
|---|---|
| `:race<percent>` | Bets on the overall winner or loser once a camel has at least this chance |
| `:front<space>` | Bets on whichever camel leads to win the race, once it is on this space or further. This is easy to judge by eye. `:race` is then only for the loser |
| `:desert` | Places the desert tile where camels are likeliest to land |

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

`match` and `sweep` play Connect Four too. There, `sweep` tries looking further and further ahead, and a
draw counts as half a win:

```sh
cargo run --release -- match connect-four --players lookahead:2:centre,lookahead:6 --out results/middle
cargo run --release -- sweep connect-four --lookahead 0:6:1 --baseline lookahead:2 --out results/ahead
```

For Camel Up, `sweep` tries values for one number in a strategy, written as `{}`. The baseline fills the other seats:

```sh
cargo run --release -- sweep camel-up --strategy 'leg:1:race{}' --values 20:90:10 --baseline leg:1 --out results/race
```

`start` shows how often the camel in each starting place wins or comes last, and what a race card on it should pay:

```sh
cargo run --release -- start camel-up --races 4000000
```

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

- [In Camel Up, back the leader early if the others keep betting on it, and late if they bet once](docs/findings/camel-up-betting.md).
- [In Connect Four, playing the middle beats thinking six moves ahead](docs/findings/connect-four-middle.md).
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
| `crates/components` | Parts that games share, such as dice and boards |
| `crates/games` | The rules of each game, and nothing else |
| `crates/strategies` | Bots, the exact solver for Dice, the search for its best simple rule, and the odds for Camel Up |
| `crates/experiments` | Many games at once, win rates, sweeps and recording |
| `crates/cli` | The `gf` command |

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd analysis && uv run pytest)
```

GitHub runs the same checks on every pull request and on `main` (`.github/workflows/ci.yml`).
