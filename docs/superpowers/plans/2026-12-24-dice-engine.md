# Dice Engine Implementation Plan (roadmap steps 1-3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A reusable Rust game engine that simulates Dice (the game usually called Farkle), measures whether aggression helps, and finds the best simple rule and its cost against perfect play.

**Architecture:** One Cargo crate per layer (`core` <- `components` <- `games` <- `strategies` <- `experiments` <- `cli`). Games describe rules and never create randomness; the runner supplies it from seeded streams. The solver reuses the Dice scoring code, stores only start-of-turn values, and rebuilds the rest of a turn on demand.

**Tech Stack:** Rust 1.101 (edition 2024), rand 0.10.5, rand_chacha 0.10.1, rayon 1.12, serde 1, serde_json 1, arrow and parquet 60.2, clap 4.6, thiserror 2; Python 3 with polars, matplotlib and Jupyter, managed by uv.

**Spec:** `docs/superpowers/specs/2026-12-24-game-framework-design.md`

## Global Constraints

- A crate may depend only on those to its left in the Architecture line. Package names are `gf-core`, `gf-components`, and so on, in `crates/<layer>/`.
- `core` must not contain the words score, roll, bust or dice, or assume two players.
- Games never create randomness. Strategies receive a `View`, never a `State`.
- Results are one value per seat and sum to 1.
- Illegal choices are errors that report the seed; never substitute a move.
- Unfinished games count as an equal share each. Always show the unfinished share; flag results above 1%.
- Every win rate is reported with a 95% confidence interval and the number of games.
- Pin `rand` and `rand_chacha` with `=`; recorded seeds depend on their exact output.
- Dice defaults: 2 players, 6 dice, entry 1,000, target exactly 10,000, straight 1,500, no three-pairs bonus.
- Before every commit: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Review Focus

1. A bot so reckless it rarely finishes: the run ends, and its result is flagged (Task 7).
2. Settings the solver cannot represent, such as a target of 10,025 or an entry above the target: a clear error, not a wrong answer (Task 4).
3. Running an experiment into a folder that already has results: refuse, never overwrite (Task 8).
4. A mistyped strategy such as `treshold:1.0` or `threshold:-1`: an error listing valid forms (Task 6).
5. A game count that doesn't divide evenly between seats: round up and report the actual count (Task 7).

## File Map

| File | Responsibility |
|---|---|
| `crates/core/src/{game,strategy,seed,runner,replay}.rs` | Contracts, random streams, playing one game, rebuilding a game |
| `crates/components/src/dice.rs` | Dice counts, sampling, listing rolls with probabilities |
| `crates/games/src/dice_game/{settings,scoring,rules}.rs` | Dice |
| `crates/strategies/src/random.rs` | Random bot for any game |
| `crates/strategies/src/dice_game/{threshold,optimal,solver,exact,search}.rs` | Dice bots, solver, exact policy evaluation, rule search |
| `crates/experiments/src/{matchup,stats,sweep,record}.rs` | Many games, intervals, sweeps, files |
| `crates/cli/src/{main,spec}.rs` | Commands; parsing strategy names |
| `analysis/` | `charts.py`, `aggression.ipynb`, `pyproject.toml` |

---

## Step 1: Playable Dice

### Task 1: Core contract and runner

**Files:** Create `Cargo.toml`, `rust-toolchain.toml` (channel `1.101.0`), `.gitignore` (`target/`, `results/`, `.venv/`, `.ipynb_checkpoints/`), `crates/core/*`. Test: `crates/core/tests/runner.rs`.

**Interfaces - Produces:**

```rust
pub type Seat = usize;
pub type GameRng = rand_chacha::ChaCha8Rng;
pub enum Turn { Choose(Seat), Chance, Over }

pub trait Game: Sync {
    type State: Clone + Send;
    type Action: Clone + Eq + Debug + Serialize + DeserializeOwned + Send;
    type Outcome: Clone + Debug + Serialize + DeserializeOwned + Send;
    type View;
    fn seats(&self) -> usize;
    fn start(&self) -> Self::State;
    fn turn(&self, s: &Self::State) -> Turn;
    fn actions(&self, s: &Self::State) -> Vec<Self::Action>;
    fn apply(&self, s: &mut Self::State, a: &Self::Action);
    fn sample(&self, s: &Self::State, rng: &mut GameRng) -> Self::Outcome;
    fn outcomes(&self, s: &Self::State) -> Option<Vec<(Self::Outcome, f64)>>;
    fn resolve(&self, s: &mut Self::State, o: &Self::Outcome);
    fn view(&self, s: &Self::State, seat: Seat) -> Self::View;
    fn result(&self, s: &Self::State) -> Option<Vec<f64>>;
    fn fields(&self, s: &Self::State) -> Vec<(&'static str, f64)>;
}
pub trait Strategy<G: Game>: Send {
    fn choose(&mut self, view: &G::View, legal: &[G::Action], rng: &mut GameRng) -> G::Action;
}

pub struct GameSeed { pub run: u64, pub game: u64 }            // Copy, Serialize
impl GameSeed { pub fn chance_rng(&self) -> GameRng; pub fn strategy_rng(&self, seat: Seat) -> GameRng; }

pub struct GameReport { pub seed: GameSeed, pub result: Option<Vec<f64>>, pub choices: u32 }  // None = unfinished
pub enum Event<'a, G: Game> {
    Start { seed: GameSeed },
    Chance { outcome: &'a G::Outcome },
    Choice { seat: Seat, before: &'a G::State, action: &'a G::Action },
    End { report: &'a GameReport, state: &'a G::State },
}
pub trait Observer<G: Game> { fn on_event(&mut self, game: &G, event: &Event<'_, G>); }   // implemented for ()
pub enum RunError { IllegalAction { seed: GameSeed, seat: Seat, action: String }, SeatCount { expected: usize, got: usize } }
pub fn play<G: Game>(game: &G, players: &mut [Box<dyn Strategy<G>>], seed: GameSeed,
                     max_choices: u32, observer: &mut dyn Observer<G>) -> Result<GameReport, RunError>;

pub enum Step<A, O> { Choice(A), Chance(O) }                    // Serialize, Deserialize
pub fn replay<G: Game>(game: &G, steps: &[Step<G::Action, G::Outcome>]) -> Result<G::State, ReplayError>;
```

Random streams: seed ChaCha8 with `run`, then `set_stream(game * 64 + k)`, where `k` is 0 for chance and `seat + 1` for a strategy.

- [ ] **Step 1: Install Rust.** Ask the owner before downloading. Use `brew install rustup`, then `rustup-init`. The shell aliases `cargo` to `sfw cargo` (Socket Firewall); keep using it. `rustc --version` prints 1.101.0 inside the repo.
- [ ] **Step 2: Write failing tests** using a tiny three-player test game defined in the test file: each turn a chance event draws 1-3, the player chooses `Take` or `Pass`, and the first to 5 wins.
  - `same_seed_same_game`: two plays with seed `{run: 7, game: 3}` give equal reports and event lists.
  - `different_games_differ`: games 0-19 do not all have the same event list.
  - `strategy_randomness_does_not_change_chance`: a strategy that draws 0 numbers and one that draws 100 per choice, both always taking, see identical chance outcomes.
  - `illegal_action_is_an_error`: returns `IllegalAction` with the right seed and seat.
  - `limit_gives_unfinished`: always `Pass` with `max_choices` 50 gives `result == None`, `choices == 50`.
  - `wrong_player_count`: two players in a three-player game gives `SeatCount { expected: 3, got: 2 }`.
  - `replay_reaches_same_state`: replaying recorded steps gives the final state; a step of the wrong kind gives `ReplayError`.
- [ ] **Step 3:** `cargo test -p gf-core` fails to compile. Implement, then expect 7 passed.
- [ ] **Step 4: Commit** `feat: core game contract and seeded runner`

### Task 2: Dice-rolling component

**Files:** Create `crates/components/src/dice.rs`, with tests in the same file.

**Interfaces - Produces:**

```rust
pub struct DiceCounts(pub [u8; 6]);      // Copy, Eq, Hash, Serialize; index 0 = ones
impl DiceCounts { pub fn from_faces(faces: &[u8]) -> Self; pub fn total(&self) -> u8; }
pub fn roll(n: u8, rng: &mut GameRng) -> DiceCounts;
pub fn all_rolls(n: u8) -> Vec<(DiceCounts, f64)>;   // distinct counts, multinomial probability
```

- [ ] **Step 1: Failing tests**
  - `all_rolls` returns 6, 21, 56, 126, 252 and 462 entries for 1-6 dice, each summing to 1 within 1e-12.
  - Six of one face has probability 1/46,656; a straight has 720/46,656.
  - `roll_matches_all_rolls`: over 600,000 seeded rolls of two dice, every frequency is within 0.003 of its probability.
  - `golden_roll`: the first five rolls of six dice for `GameSeed { run: 1, game: 0 }` equal values recorded on first run. This catches changes in the random libraries.
- [ ] **Step 2:** Confirm failure, implement, confirm `cargo test -p gf-components` passes.
- [ ] **Step 3: Commit** `feat: dice component`

### Task 3: Dice scoring

**Files:** Create `crates/games/src/dice_game/{mod,settings,scoring}.rs`.

**Interfaces - Produces:**

```rust
pub struct DiceGameSettings { pub dice: u8, pub entry: u32, pub target: u32, pub straight: u32 }  // Default per Global Constraints
pub struct Keep { pub dice: DiceCounts, pub points: u32, pub next_dice: u8 }  // next_dice is the full set when all are kept
pub fn keeps(settings: &DiceGameSettings, roll: &DiceCounts) -> Vec<Keep>;      // empty = nothing scores
```

`keeps` lists every non-empty subset in which every die scores, one per distinct (points, number kept), sorted by points then number kept. A straight needs six dice.

- [ ] **Step 1: Failing tests.** `keeps` as (points, dice kept):

| Roll | Expected |
|---|---|
| 1 1 1 1 1 1 | (100,1) (200,2) (1000,3) (2000,4) (4000,5) (6000,6) |
| 2 2 2 2 3 4 | (200,3) (400,4) |
| 1 2 3 4 5 6 | (50,1) (100,1) (150,2) (1500,6) |
| 1 1 1 5 5 2 | (50,1) (100,1) (100,2) (150,2) (200,2) (200,3) (250,3) (300,4) (1000,3) (1050,4) (1100,5) |
| 2 2 3 3 4 4 | none |

  - `bust_odds`: the probability that `keeps` is empty for 1-6 dice is exactly 2/3, 4/9, 5/18, 17/108, 25/324 and 5/162 (within 1e-12).
  - `keeping_everything_returns_all_dice`: keeping 1 1 1 from three dice has `next_dice == 6`.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: dice game scoring`

### Task 4: Dice rules

**Files:** Create `crates/games/src/dice_game/rules.rs`. Test: `crates/games/tests/dice_game.rs`.

**Interfaces - Produces:**

```rust
pub struct DiceGame { /* settings */ }
impl DiceGame { pub fn new(settings: DiceGameSettings) -> Result<Self, SettingsError>; pub fn settings(&self) -> &DiceGameSettings; }
pub enum Then { Bank, Roll }
pub struct DiceGameAction { pub keep: Keep, pub then: Then }
pub struct DiceGameState { pub scores: [u32; 2], pub current: Seat, pub turn_points: u32, pub dice: u8, pub roll: Option<DiceCounts> }
pub struct DiceGameView { pub me: u32, pub opponent: u32, pub turn_points: u32, pub roll: DiceCounts }
// impl Game for DiceGame: Action = DiceGameAction, Outcome = DiceCounts, View = DiceGameView
```

Rules the types don't show:
- A keep that goes past the target is offered once, as `Bank`. Applying it ends the turn with no points.
- Otherwise `Roll` is always offered, and `Bank` is offered when the player's score is above 0 or the turn total reaches `entry`.
- A roll with no keeps passes the turn inside `resolve`, without a choice.
- `fields` returns `score`, `opponent_score`, `turn_points`, `dice`.
- `SettingsError` when: `dice` is outside 1-6; `entry`, `target` or `straight` is not a multiple of 50; `target` is 0; or `entry > target`.

- [ ] **Step 1: Failing tests**
  - `cannot_bank_below_entry`: score 0, turn total 950 after the keep, no `Bank`; at 1,000, `Bank` is offered.
  - `can_bank_small_once_on_board`: score 1,000 and a keep of 50 offers `Bank`.
  - `overshoot_scores_nothing`: score 9,950 and a keep of 100 offers only `Bank`; the score stays 9,950 and the turn passes.
  - `exact_target_wins`: score 9,950, keep 50, bank gives `result == [1.0, 0.0]`.
  - `hot_dice_keeps_points`: keep all six for 1,500 and roll gives `turn_points == 1500`, `dice == 6`.
  - `bust_loses_turn_points`: resolving a scoreless roll resets the turn and passes it.
  - `bad_settings_rejected`: target 10,025, entry 11,000 and 7 dice each return an error naming the setting.
  - `random_play_is_sane`: for 2,000 games of random legal play with target 2,000 and limit 5,000, scores never pass the target, finished results sum to 1, and `outcomes` sums to 1 at every chance point.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: dice game rules`

### Task 5: Random and Threshold strategies

**Files:** Create `crates/strategies/src/random.rs`, `crates/strategies/src/dice_game/{mod,threshold}.rs`.

**Interfaces - Produces:**

```rust
pub struct RandomBot;                                  // Strategy<G> for every G
pub enum KeepRule { All, Fewest }
pub struct Threshold { pub stop_at: [u32; 6], pub keep: KeepRule }   // index = dice left to roll, minus 1
impl Threshold { pub fn default_rule() -> Self; pub fn with_aggression(&self, a: f64) -> Self; }
pub trait DiceGamePolicy: Sync {     // shared by the simulator and the exact evaluator
    fn decide(&self, s: &DiceGameSettings, me: u32, opponent: u32, turn_points: u32, keeps: &[Keep]) -> (usize, Then);
}
pub struct PolicyBot<P> { pub policy: P, pub settings: DiceGameSettings }   // Strategy<DiceGame> for any DiceGamePolicy
```

Default: `stop_at = [300, 250, 400, 1000, 2000, 10000]`, `KeepRule::All`. Aggression multiplies every stopping score, rounded to the nearest 50; 1.0 is the default.

`Threshold::decide`, in order:
1. If a keep reaches the target exactly, bank it.
2. Ignore keeps that go past the target. If none remain, take the first keep with `Bank`.
3. Take the keep with the most points (ties: fewest dice kept). If banking it is legal and the turn total is at least `stop_at` for its `next_dice`, bank it.
4. Otherwise roll, keeping by rule: `All` keeps the most dice, `Fewest` the fewest; ties go to more points.

- [ ] **Step 1: Failing tests** (score 2,000 each unless stated)
  - `stops_at_threshold`: 2 dice left with 250 banks; with 200 rolls.
  - `aggression_scales`: factor 0.0 banks at the first legal chance; 2.0 gives `[600, 500, 800, 2000, 4000, 20000]`.
  - `banks_the_win`: score 9,900 with a roll containing 1 and 5 keeps the 1 and banks.
  - `avoids_overshoot`: score 9,850 with roll 1 1 2 3 4 4 keeps one 1 (100), not both (200).
  - `rolls_until_on_board`: score 0 with 900 points rolls whatever the thresholds.
  - `fewest_keeps_one_die`: roll 1 5 2 3 4 4 with nothing to bank keeps only the 1.
  - `bots_only_make_legal_moves`: 1,000 full games for each bot with no `RunError`.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: random and threshold strategies`

### Task 6: `play` command

**Files:** Create `crates/cli/src/{main,spec}.rs`, `README.md`. Test: `crates/cli/tests/play.rs`.

**Interfaces - Produces:** binary `gf`; `pub fn parse_strategy(text: &str) -> Result<StrategySpec, SpecError>`. Forms: `random`, `threshold:<aggression>`, `threshold:<aggression>:fewest`, `rule:<six comma-separated scores>:<all|fewest>`, and from Task 12 `optimal`.

- [ ] **Step 1: Failing tests**
  - `gf play dice --players threshold:1.0,random --seed 42` run twice prints identical output ending with a line that starts `Winner:`.
  - `treshold:1.0`, `threshold:-1` and `threshold:nan` exit non-zero and list the valid forms.
- [ ] **Step 2:** Implement. Each choice prints as `P1  2000 | rolled 1 1 5 2 3 4 | kept 1 1 (200) | bank -> 2200`. The README covers setup, this command and the crate layout.
- [ ] **Step 3:** Run it by hand and read one full game against the rules.
- [ ] **Step 4: Commit** `feat: play one dice game from the command line`

---

## Step 2: First answer

### Task 7: Matchups and statistics

**Files:** Create `crates/experiments/src/{matchup,stats}.rs`.

**Interfaces - Produces:**

```rust
pub type Factory<G> = Arc<dyn Fn() -> Box<dyn Strategy<G>> + Send + Sync>;
pub struct Entrant<G: Game> { pub name: String, pub make: Factory<G> }
pub struct MatchConfig { pub games: u64, pub run_seed: u64, pub max_choices: u32 }   // max_choices default 2_000
pub struct GameRow { pub seed: GameSeed, pub seats: Vec<usize>, pub report: GameReport }  // seats[i] = entrant in seat i
pub struct WinRate { pub mean: f64, pub low: f64, pub high: f64, pub games: u64, pub unfinished: f64 }
impl WinRate { pub fn flagged(&self) -> bool }          // unfinished > 0.01
pub struct MatchResult { pub rows: Vec<GameRow>, pub rates: Vec<WinRate> }            // rates by entrant
pub fn run_match<G: Game>(game: &G, entrants: &[Entrant<G>], config: &MatchConfig) -> Result<MatchResult, RunError>;
pub fn wilson(mean: f64, games: u64) -> (f64, f64);
```

Seats rotate by `game % seats`. Run games in parallel with rayon, collecting rows in game order. Unfinished games add `1 / seats` to every entrant's mean.

- [ ] **Step 1: Failing tests**
  - `wilson(0.5, 10_000)` is (0.4902, 0.5098) to 4 places; `wilson(0.0, 100)` is (0.0000, 0.0370).
  - `thread_count_does_not_matter`: 1 thread and 8 threads give identical rows.
  - `identical_bots_are_even`: 40,000 games of `threshold:1.0` against itself has an interval containing 0.5 (fixed seed).
  - `odd_games_round_up`: 1,001 requested games gives 1,002 rows.
  - `never_finishing_is_flagged`: a test bot that always rolls, against itself with limit 200, gives a mean of 0.5 and `flagged()`.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: parallel matchups with confidence intervals`

### Task 8: Recording

**Files:** Create `crates/experiments/src/record.rs`.

**Interfaces - Produces:**

```rust
pub struct RecordOptions { pub decisions: bool, pub replays: u32 }   // replays = first N games of each match
pub struct RunFolder { /* path */ }
impl RunFolder {
    pub fn create(path: &Path, manifest: &Manifest) -> Result<Self, RecordError>;   // error if it exists and is not empty
    pub fn write_match<G: Game>(&mut self, stage: &str, game: &G, entrants: &[Entrant<G>], config: &MatchConfig, options: &RecordOptions) -> Result<MatchResult, RecordError>;
    pub fn finish(self) -> Result<(), RecordError>;
}
```

Files: `run.json` (settings, seed, code version from `git describe --always --dirty`, command line); `summary.parquet` (match, game, seat, entrant, result, choices), one row per seat with an empty result if unfinished; `rates.parquet` (stage, match, run_seed, entrant, opponents, mean, low, high, games, unfinished); `decisions.parquet` (match, game, seat, action, then one column per `fields` entry); `replays/<match>-<game>.json` (settings, seed, steps).

- [ ] **Step 1: Failing tests**
  - Reading back `summary.parquet` and `rates.parquet` matches the in-memory `MatchResult`.
  - `decisions.parquet` has as many rows as the sum of `choices`.
  - A saved replay, loaded and passed to `replay`, ends in a state with the recorded result.
  - `existing_results_are_kept`: creating over a non-empty folder errors and leaves its files unchanged.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: record runs to parquet and json`

### Task 9: `match` and `sweep` commands

**Files:** Create `crates/experiments/src/sweep.rs`; modify `crates/cli/src/main.rs`.

**Interfaces - Produces:** `pub fn sweep<G: Game>(game, settings: &[Entrant<G>], baseline: &Entrant<G>, config, top: usize, folder: &mut RunFolder) -> Result<SweepResult, RecordError>`, with `SweepResult { first: Vec<WinRate>, retest: Vec<(usize, WinRate)>, round_robin: Vec<(usize, usize, WinRate)> }`.

The top settings are re-tested against the baseline with run seed + 1, then play each other with run seed + 2.

- [ ] **Step 1: Failing tests**
  - `retest_uses_fresh_seeds`: re-test rows share no `GameSeed` with the first pass.
  - `gf sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 2000 --out <tmp>` writes 13 first-pass rows and prints each rate with its interval and unfinished share.
  - `gf match dice --players threshold:1.0,random --games 2000 --out <tmp>` reports the threshold bot above 0.9.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Commit** `feat: match and sweep commands`

### Task 10: The aggression chart

**Files:** Create `analysis/{pyproject.toml,charts.py,aggression.ipynb,test_charts.py}`; modify `README.md`.

**Interfaces - Produces:** `aggression_chart(run_folder: Path) -> matplotlib.figure.Figure`, plotting win rate against aggression with interval bars, a 50% line, the baseline named in the title, and hollow markers for flagged points.

- [ ] **Step 1: Failing test:** on a three-row fixture, the figure has three points at the right values and one hollow marker.
- [ ] **Step 2:** Implement. The notebook only loads a folder and calls `charts.py`.
- [ ] **Step 3: Get the answer.** Run `gf sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 100000 --seed 1 --out results/aggression`, build the chart, and write what it shows to `docs/findings/aggression.md`, with the command and intervals.
- [ ] **Step 4: Commit** `feat: aggression chart and first finding`

---

## Step 3: Perfect play

Built with two changes. The owner added the stealing rule on 2026-12-25, so the solver, the exact costs and
the search also handle it (`strategies/src/dice_game/stealing.rs`). And the pairs are solved with a secant
search rather than plain iteration, which needs far fewer passes.

### Task 11: Solver

**Files:** Create `crates/strategies/src/dice_game/solver.rs`. Test: `crates/strategies/tests/solver.rs`.

**Interfaces - Produces:**

```rust
pub struct Solution { /* settings; start-of-turn win probability for (me, opponent) */ }
pub fn solve(settings: &DiceGameSettings) -> Result<Solution, SettingsError>;
impl Solution {
    pub fn first_player_win(&self) -> f64;
    pub fn start_value(&self, me: u32, opponent: u32) -> f64;
    pub fn turn(&self, me: u32, opponent: u32) -> TurnTable;
}
impl TurnTable {
    pub fn before_roll(&self, turn_points: u32, dice: u8) -> f64;
    pub fn best(&self, turn_points: u32, keeps: &[Keep]) -> (usize, Then);
}
```

Algorithm:
- For each dice count, group `all_rolls` by their set of (points, next_dice) from `keeps`, adding probabilities. This gives 3, 6, 14, 31, 61 and 115 groups for 1-6 dice, counting the empty group.
- `S(a, b)` is the win probability for the player about to roll with score `a` against `b`. Banking `t` is worth 1 if `a + t` is the target, otherwise `1 - S(b, a + t)`. Scoring nothing or overshooting is worth `z = 1 - S(b, a)`.
- Within a turn, every keep adds points, so compute `before_roll` from the highest turn total down. `S(a, b)` is `before_roll(0, dice)`.
- Solve pairs in order of decreasing `a + b`; pairs with equal sums are independent apart from `(a, b)` with `(b, a)`, so run each sum in parallel. Iterate the two together from 0.5 until both change by less than 1e-13.
- Store only `S`. `turn` rebuilds one pair's table when asked.

- [ ] **Step 1: Failing tests**
  - `group_counts`: 3, 6, 14, 31, 61, 115.
  - `one_five_needed`: at 9,950 each, only a single 5 wins, so with `p = 31031/46656` the player to roll wins `1 / (2 - p)` (about 0.7491), within 1e-9.
  - `matches_simple_solver`: write a separate solver in the test file that repeatedly updates every reachable `DiceGameState` using only the `Game` trait. For `{dice: 2, entry: 100, target: 500}` and `{dice: 3, entry: 200, target: 600}`, every start-of-turn value agrees within 1e-9.
  - `no_better_choice`: for 2,000 seeded random default-rules positions, evaluating every legal action through the `Game` trait finds none better than `best` by more than 1e-9.
  - `bad_settings_rejected`: target 10,025 returns the Task 4 error.
- [ ] **Step 2:** Confirm failure, implement, confirm `cargo test --release -p gf-strategies` passes. Record the full solve time in the README.
- [ ] **Step 3: Commit** `feat: exact dice game solver`

### Task 12: Optimal bot and exact cost

**Files:** Create `crates/strategies/src/dice_game/{optimal,exact}.rs`; modify `crates/cli/src/spec.rs` to accept `optimal`.

**Interfaces - Produces:**

```rust
pub struct Optimal(pub Arc<Solution>);         // DiceGamePolicy; caches the last pair's TurnTable per thread
pub fn exact_win_rate(s: &DiceGameSettings, a: &dyn DiceGamePolicy, b: &dyn DiceGamePolicy) -> f64;  // a's seat-balanced rate
pub fn cost(solution: &Arc<Solution>, policy: &dyn DiceGamePolicy) -> f64;                        // 0.5 - rate against Optimal
```

`exact_win_rate` uses the solver's ordering with each side's fixed choice instead of the best one, iterating from 0. It needs at least one policy that always eventually finishes; Optimal does.

- [ ] **Step 1: Failing tests** (fixed seeds)
  - `optimal_against_itself`: `exact_win_rate` is 0.5 within 1e-9.
  - `first_player_rate_matches_simulation`: over 200,000 games of Optimal against itself, the seat-0 win rate is within 4 standard errors of `first_player_win()`.
  - `exact_matches_simulation`: `threshold:1.0` against Optimal agrees within 4 standard errors over 200,000 games.
  - `nothing_beats_optimal`: the cost of aggression 0 to 3 in steps of 0.25, under both keep rules, is at least -1e-9.
- [ ] **Step 2:** Confirm failure, implement, confirm pass in release mode.
- [ ] **Step 3: Commit** `feat: optimal bot and exact strategy cost`

### Task 13: Best simple rule

**Files:** Create `crates/strategies/src/dice_game/search.rs`; modify `crates/cli/src/main.rs`, `analysis/charts.py`, `README.md`.

**Interfaces - Produces:** `pub fn best_rule(solution: &Arc<Solution>, starts: &[Threshold]) -> (Threshold, f64)`; command `gf best-rule dice --out <folder>`.

Costs are exact, so there is no noise to allow for. From each start and for each keep rule, change one stopping score at a time, trying every multiple of 50 within 300 of the current value and keeping the best, until a full pass changes nothing. Starts: the default at aggression 0.5, 1.0 and 1.5. If the starts disagree, report all of them.

- [ ] **Step 1: Failing tests** on `{dice: 3, entry: 200, target: 1000}`
  - `never_worse_than_start`: the result costs no more than any start.
  - `is_a_local_best`: no single 50-point change to a stopping score lowers the cost.
- [ ] **Step 2:** Confirm failure, implement, confirm pass.
- [ ] **Step 3: Get the answer.** Run with default rules. Confirm the winning rule with a 200,000-game simulation against Optimal, add aggression against Optimal to the chart, and write `docs/findings/best-simple-rule.md`: the rule in plain words, its cost, and the default rule's cost for comparison.
- [ ] **Step 4: Commit** `feat: best simple dice game rule and its cost`

---

Not in this plan: Connect Four, Kuhn poker, tree search, the UI and self-taught bots. The spec's `Evaluator` trait is added with tree search, which is its first user.
