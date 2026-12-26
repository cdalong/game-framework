# What helps more in Connect Four: thinking further ahead, or playing the middle?

Playing the middle. A player who only takes wins, blocks wins and otherwise plays as near the middle as possible
beats one who sees six moves ahead but has no favourite columns.

The rule to remember, in order:

1. If you can win now, do.
2. If they would win next turn, block it.
3. Otherwise play the open column nearest the middle.

`lookahead:2:centre` is this rule. Here is how often it wins, with a draw counted as half a win:

| Against | Wins | Games |
|---|---|---|
| Random moves | 98.9% | 20,000 |
| Taking wins and blocking, but no favourite columns | 89.9% | 20,000 |
| Seeing 4 moves ahead, no favourite columns | 76.1% | 20,000 |
| Seeing 6 moves ahead, no favourite columns | 71.8% | 20,000 |
| Seeing 8 moves ahead, no favourite columns | 68.5% | 4,000 |

Moves count both players', so six moves ahead is three each.

## Thinking ahead still helps

These players have no favourite columns. Each played 20,000 games against the one that sees two moves ahead:

| Sees ahead | Wins |
|---|---|
| 0 moves (random) | 5.7% |
| 1 move (takes a win) | 10.5% |
| 2 moves (blocks too) | 50.1% |
| 3 moves | 65.6% |
| 4 moves | 77.6% |
| 5 moves | 81.1% |
| 6 moves | 85.2% |

Blocking is by far the biggest step. Among players who prefer the middle, seeing four moves ahead wins 68.5%
against two, and six wins 69.6% against two. About half of those games are drawn.

## Going first

With perfect play the first player always wins, by starting in the middle column
([Wikipedia](https://en.wikipedia.org/wiki/Connect_Four)). These players are far from perfect, and the advantage mostly goes unused:

| Both players | First wins | Drawn |
|---|---|---|
| Random | 55.8% | 0.3% |
| The rule above | 66.7% | 53.7% |
| The rule, seeing 4 moves ahead | 49.4% | 82.0% |
| The rule, seeing 6 moves ahead | 48.1% | 79.2% |

"First wins" counts a draw as half a win. Each row is 10,000 games.

## What this doesn't show

- How the rule does against perfect play. No perfect Connect Four player is built yet.
- How it does against people, who don't choose at random between columns that look equal.
- Which central column is best when two are equally near the middle. The rule picks either.

The 95% intervals are at most 1.0 point either way, or 1.4 for the 4,000-game row. Players who both prefer the middle repeat
some games (687 different ones in the first 1,000 between six and two moves ahead), so treat those rows as a little less certain.

## Repeat it

```sh
cargo run --release -- sweep connect-four --lookahead 0:6:1 --baseline lookahead:2 --top 0 --games 20000 --out results/ahead
cargo run --release -- match connect-four --players lookahead:2:centre,lookahead:6 --games 20000 --out results/middle
cargo run --release -- match connect-four --players lookahead:2:centre,lookahead:2:centre --games 10000 --out results/first
```

Change the players for the other rows. Each takes under half a minute on four cores and always gives the same numbers.
