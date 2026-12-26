# Game framework: design and roadmap

Status: approved 2026-12-24. Items marked **(call)** were proposed by Claude and accepted with the design.

## Why

Find out which strategies work in board, card and dice games by simulating them.
The driving example: in Dice (the game usually called Farkle), does rolling more aggressively help?

An earlier Java project, `cdalong/dice`, answers this for one game. Its ideas are worth keeping:
players, dice, randomizers and data collection. Its structure is not. Rules, strategy and statistics
share one class, dice are unseeded, and roll state is static, so nothing can be reused, repeated or
safely run in parallel.

## Goals

- One framework that runs different kinds of board, card and dice games.
- Players with interchangeable, adjustable strategies that can be compared fairly.
- Data collection that works for every game without the game knowing about it.
- A generic way to value positions, so bots can eventually work out strategies themselves.
- Dice first. Its headline result, confirmed by the owner, is a strategy a person can remember, plus how much it
  gives up against perfect play.

## Non-goals

- Defining games in config files or a custom language.
- Real-time games, online play, or human-versus-bot play.
- Simultaneous moves. **(call)** They can be modelled as sequential hidden choices if ever needed.
- Python bindings in the first version. **(call)** Python reads result files.

## Anti-goals

- Dice assumptions leaking into the core: a fixed two players, "score", "roll", "bust".
- Reporting that one strategy beats another when the difference is within noise.
- Building components before a game needs them.

## Approaches considered

| Approach | Trade-off |
|---|---|
| **A. Small core plus a parts library (chosen)** | Fast and flexible, and the compiler catches mistakes. New games require Rust. |
| B. Games as data | New games need no Rust, but this means inventing a language that unusual rules break. |
| C. Dice first, generalize later | Quickest first result, but likely to bake in Dice assumptions as `cdalong/dice` did. |

Owner's decisions: approach A, Rust for the engine, Python for analysis, a UI later.

## Layers

A Cargo workspace with one crate per layer, so the compiler enforces the direction of dependencies.

| Crate | Holds | May depend on |
|---|---|---|
| `core` | Game contract, strategy contract, game runner, seeded randomness, event hook | nothing here |
| `components` | Dice and boards now; decks when a game needs them | `core` |
| `games` | Rules only, one module per game | `core`, `components` |
| `strategies` | Generic bots, plus per-game bots | `core`, `games` |
| `experiments` | Matchups, sweeps, parallel runs, statistics, recording | all above |
| `cli` | Runs experiments from the command line | all above |

`analysis/` holds Python that reads result files. The UI comes later.

## Core contract

This shows the shape, not final signatures.

```rust
enum Turn { Choose(Seat), Chance, Over }

trait Game {
    type State: Clone;
    type Action: Clone + Eq;
    type Outcome: Clone;          // e.g. the faces rolled
    type View;                    // what one seat may see

    fn seats(&self) -> usize;
    fn start(&self) -> Self::State;
    fn turn(&self, s: &Self::State) -> Turn;
    fn actions(&self, s: &Self::State) -> Vec<Self::Action>;
    fn apply(&self, s: &mut Self::State, a: &Self::Action);
    fn sample(&self, s: &Self::State, rng: &mut Rng) -> Self::Outcome;
    fn outcomes(&self, s: &Self::State) -> Option<Vec<(Self::Outcome, f64)>>;
    fn resolve(&self, s: &mut Self::State, o: &Self::Outcome);
    fn view(&self, s: &Self::State, seat: Seat) -> Self::View;
    fn result(&self, s: &Self::State) -> Option<Vec<f64>>;   // one value per seat
    fn fields(&self, s: &Self::State) -> Vec<(&'static str, f64)>;  // for the decisions table
}

trait Strategy<G: Game> {
    fn choose(&mut self, view: &G::View, legal: &[G::Action], rng: &mut Rng) -> G::Action;
}
```

Rules that hold for every game:

- **Games never generate randomness.** `sample` draws from a generator the runner passes in.
  `outcomes` lists every possibility with its probability, for exact solving. It returns `None` when
  there are too many to list, such as a shuffled deck.
- **Strategies receive a view, never the state.** In Dice the view contains everything.
- **Results are per seat and sum to 1.** A win is 1, a loss 0, and ties share. A game played for stakes
  scales its payoffs to fit, so that winning more still counts for more.
- **Illegal choices are errors.** The runner stops that run and reports the seed; it never substitutes a move.
- **Games have a limit on the number of choices**, set per experiment. **(call)** A game that hits it is
  unfinished and counts as half a win for each side in a two-player game (an equal share in general). The
  unfinished share is always shown beside the win rate, and a result with more than 1% unfinished is flagged.
- **Search needs a state to play forward from.** Games that hide nothing also implement a small separate
  trait that rebuilds the state from a view. It is added in step 6 and leaves `Game` unchanged.

## Randomness and replay

- Each game's seed derives from the run seed and the game's index, so results do not depend on thread count.
- Chance events and each strategy use separate random streams, so changing a bot's internals does not
  change the dice generator.
- Use a random generator whose output is documented as stable across versions, and pin it.
- A replay stores the game settings, the seed, and the ordered actions and outcomes. It is enough to
  rebuild every position. This is the future UI's input.

## Recording

The runner emits events (game start, chance outcome, choice, game end) to an optional recorder.

- **Summary**, always: one row per seat of each game, with the entrant, its result and the game's length. This
  way shared wins and any number of seats fit.
- **Rates**, always: one row per entrant of each match, with its opponents, seed, win rate and interval.
- **Decisions**, optional: one row per choice with seat, action, and fields the game chooses to expose.
- **Replays**, optional: saved for a sample of games, or for specified seeds.

**(call)** Tables are written as Parquet, with a JSON file describing the run: settings, seed and code version.

## Comparing strategies

- Every matchup is played with seats rotated equally.
- **(call)** Sweeps play every setting against one fixed baseline, the default Threshold bot. The best few
  settings then play each other, since the best choice can depend on the opponent. Once Optimal exists,
  sweeps also run against it.
- Win rates are always reported with a 95% confidence interval and the number of games.
- Sweeps vary strategy settings over a grid. The best setting found is re-tested on fresh seeds, because
  the winner of a large sweep is partly lucky.

## Position values

The value of a position for a seat is its **expected final result** under stated play. Because results
always sum to 1, this means the same thing in every game. In-game points are not used as value.

```rust
trait Evaluator<G: Game> { fn value(&self, view: &G::View) -> Vec<f64>; }  // one per seat
```

Bots improve in stages, each compared with the one before:

1. **Tuned:** sweep the settings of handwritten strategies.
2. **Search:** Monte Carlo tree search, needing only the rules. Hidden-information games will need
   an extension, designed when the first such game is added.
3. **Self-taught:** learn an `Evaluator` through self-play. Needs its own design later.

## Dice

The game usually called Farkle. The owner calls it Dice. In code it is `dice_game`, because `dice` is the shared
dice-rolling component; on the command line it is `dice`.

Two to eight players, six dice. Every row is a setting; these are the defaults.

| Rule | Default | Source |
|---|---|---|
| Singles | 1 = 100, 5 = 50 | `cdalong/dice` |
| Three of a kind | face x 100; three 1s = 1,000 | `cdalong/dice` |
| Four / five / six of a kind | 2x / 4x / 6x the three-of-a-kind score | `cdalong/dice` |
| Straight 1-6 | 1,500 | `cdalong/dice` |
| Three pairs | no bonus | `cdalong/dice` |
| Getting on the board | 1,000 in one turn | `cdalong/dice` |
| After getting on the board | may keep rolling in the same turn | **(call)**; `cdalong/dice` forced a stop |
| All six dice scored | may bank, or roll all six and keep the points | `cdalong/dice` |
| Winning | exactly 10,000 | `cdalong/dice` |
| End of the game | as soon as someone wins, even if others have had fewer turns | **(call)** |
| Going over 10,000 | the turn ends at once and scores nothing | `cdalong/dice`; ending at once is a **(call)** |
| Strict finish | off | rule described by the owner on 2026-12-25 |
| Stealing | off | rules confirmed by the owner on 2026-12-25; unused in `cdalong/dice` |

A turn: roll; if nothing scores, the turn ends with no points. Otherwise the player keeps any non-empty
set of dice in which every die scores, then banks or rolls the rest. Banking is illegal until the
player is on the board or this turn reaches the entry score. Points add up only within the turn.

With a strict finish, a roll loses the turn if all its scoring dice together would take the player past 10,000.
Otherwise they choose freely which to keep, as usual. It applies at any score, and in practice matters only near the end.

With stealing on, a player who banks keeps the points, and the next player may take over the turn: they roll
the dice left over, with the banked points counted in their own turn. If nothing scores they lose those
points and the banker still has them. Otherwise they start fresh with six dice.

- Only the very next player gets the offer. If they turn it down or may not steal, nobody else can. **(call)**
- Only a player who is already on the board may steal.
- If every die had scored, all six are offered.
- Nothing is offered when the points would already take the player to 10,000 or past it.
- A turn that began with a steal can itself be stolen.

Only the exact-10,000 finish is built first. "First past 10,000, then one last turn each" is a later setting.

### Dice strategies

- **Random:** a baseline and a rules test.
- **Threshold:** a stopping score for each number of dice left, plus which dice to keep: all scoring
  dice, or as few as possible. "Aggression" is one number that scales the stopping scores, so it can be
  swept from cautious to reckless.
  - **(call)** Near the finish it always banks when that wins, and never keeps dice that take it past
    10,000 if a smaller legal choice exists. Without this, results would mostly measure poor endgames.
  - Step 2 sweeps aggression over one default set of stopping scores, chosen by the builder and recorded
    with the results. Step 3 searches all the stopping scores and both keep rules for the best simple rule.
  - With stealing on, it steals when the points on offer reach a set score for the number of dice.
- **Optimal:** reads the solver's table.

### Solver

Computes each player's best win probability from every position (own score, opponent score, turn
points, dice to roll). Scores move in steps of 50, and being on the board is implied by a non-zero
score, giving at most tens of millions of positions.

Banking always raises a score, so score pairs can be solved from high to low. The one loop is both
players repeatedly scoring nothing, which is solved by iterating within that pair. Stealing doesn't add
another loop, because an offer only follows a bank.
The solver is specific to Dice and lives in `strategies`. It uses the same rules code and `outcomes` as simulation, so the two cannot drift apart.

A strategy's **cost** is 50% minus its seat-balanced win rate against Optimal.

## Second game

**(call)** Connect Four. It has a board and no dice, so it exposes Dice assumptions in the core. It is
also small, and it is known that the first player wins with perfect play, which gives search a known target.
Can't Stop is a good later game, since it combines dice with a board.

Built on 2026-12-26 as step 4, with these results:

- **It needed no change to `core` or `experiments`.** A game without chance never reports `Turn::Chance`, and its
  outcome type is empty.
- The rules are standard: seven columns, six rows, four in a row. All three are settings. A full board is a draw,
  worth half to each player.
- The rules reach exactly the published number of positions after each of the first nine moves
  ([A212693](https://oeis.org/A212693)).
- The board component holds a set of squares as bits, up to 10 by 10, and finds straight lines in it.
- The bots are Random and Lookahead, which tries every line of play a set number of moves ahead. Lookahead is
  written for this game. It gives the general tree search of step 6 an opponent to be measured against.
- On the command line, each game now has its own options, so house rules for Dice are refused for Connect Four.

## Third game: Camel Up

Chosen by the owner, who moved it ahead of Kuhn poker on 2026-12-26. Two to eight players bet on a race between five
camels that ride on each other's backs. The rules are the
[first edition](https://www.ultraboardgames.com/camel-up/game-rules.php), on a track of 16 spaces.

Built on 2026-12-26 as step 5, with these results:

- **It needed no change to `core` or `experiments`**, although it is the first game with hidden information. A view shows
  who placed each race card, but the camel only to the player who placed it.
- The track, with its stacks and desert tiles, lives in the game itself. No other game would share it yet.
- A leg has at most 29,160 ways to play out, so the bots work out its odds exactly. The odds for the whole race are
  estimated by running it 500 times.
- The bots are Roller, which only rolls, and Bettor. Bettor takes the bet that should pay most if that is enough
  coins, and can also bet on the race and place its desert tile.

The rules leave some cases open. These readings are **(call)**:

| Case | Reading |
|---|---|
| Camels that start on the same space | They stack in the order their dice come out |
| Several gains and losses in one scoring | They are added up first. Nobody goes below 0 coins |
| How many coins a player has | Every bot can see it, because everything that pays coins happens in the open |
| Desert tile | Moving it means moving to a different space, so it can't be turned over in place |
| Equal coins at the end | The win is shared |
| Who goes first | Seat 1. Seats rotate between games |

## Kuhn poker, set aside

Chosen by the owner on 2026-12-24 as the third game, and skipped on 2026-12-26 in favour of Camel Up. This is kept in case
it is wanted later. Two players each put in one chip and are dealt one card from
a jack, queen and king. The first player checks or bets one more chip. Facing a bet, a player calls or
folds. After a check, the second player may check or bet. If nobody folds, the higher card wins the pot.

- It has hidden information, so it tests that a view hides the other player's card.
- It adds a deck to `components`, the first use of dealing without replacement.
- Its best play is known: the first player loses 1/18 of a chip per game on average. That gives a target to check against.
- It is played for stakes. With a plain win or loss as the result, folding would never be right and
  bluffing would mean nothing. The four-chip range from losing 2 to winning 2 is scaled to 0 to 1, so the known
  value for the first player becomes 35/72, about 0.486.
- It does not test a deck too large to list, because it has only six possible deals. A later game with a full deck would.

## Testing

- Scoring: a table of hand-checked rolls, plus every six-dice roll checked for consistency.
- Every game: random play always reaches a legal end or the turn limit; probabilities in `outcomes` sum to 1;
  `sample` matches `outcomes` statistically.
- Same seed gives identical results on one thread and many.
- Replaying a recording reproduces the final position.
- Solver, all with fixed seeds:
  - A scaled-down Dice (low target, fewer dice) matches a separate, simple solver.
  - Positions near 10,000 match hand calculations.
  - No single different choice improves on the table's value at any position.
  - The predicted win rate **for the first player** matches simulation. A seat-balanced rate would be 50% for
    any strategy playing itself, so it would prove nothing.
  - No tested strategy beats Optimal by more than noise.

## Roadmap

| Step | Builds | Done when |
|---|---|---|
| 1. Playable Dice | Core, dice, Dice rules, Random and Threshold, seeded runner | One command plays a repeatable game and prints it |
| 2. First answer | Matchups, sweeps, parallel runs, recording, Python notebook | A chart shows win rate against aggression, with confidence intervals |
| 3. Perfect play | Solver, Optimal, strategy cost | Every solver test passes, and the best simple rule has a known cost |
| 4. Prove it's generic | Connect Four and a board component | It runs through the same runner and experiments; any core changes are written down |
| 5. Camel Up | A race with betting, for two to eight players | It runs through the same runner and experiments, no view reveals another player's race card, and the leg odds match the rules played out |
| 6. Bots that search | Tree search | It beats Random at Dice and Connect Four, and its Dice cost is measured |
| 7. See it | Browser UI for replays and charts | Needs its own design |
| 8. Self-taught bots | Learned evaluators | Needs its own design |
| 9. Hosted app | Much later: an online app, with a database at that point | Needs its own design. Until then results stay in files |

Built out of order: Dice for up to eight players, requested by the owner on 2026-12-25 to see how much seat order
matters as players are added. `gf seats` measures it with simple rules, because perfect play is solved for two players only.

Steps 1 to 3 are the first implementation plan. Steps 4 to 6 get a plan each.

## Left to the builder

Exact signatures, library choices, command-line syntax, file and column names, and solver memory layout.
Rust is not installed on the owner's machine yet, so setup is part of step 1.
