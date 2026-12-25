# How much does rolling first matter in Dice, as players are added?

A little with two players, and more with every player added. At a table of eight, the first to roll wins about
a third more often than the last.

![Win rate by seat, against an equal share](seat-order.png)

Everyone plays the default rule, so only the order of play sets them apart. The game ends as soon as someone
reaches 10,000. With the usual rules:

| Players | Equal share | First wins | Last wins | First wins this much more often than last |
|---|---|---|---|---|
| 2 | 50.0% | 52.7% | 47.3% | 11% |
| 3 | 33.3% | 36.2% | 30.6% | 18% |
| 4 | 25.0% | 27.6% | 22.5% | 23% |
| 5 | 20.0% | 22.5% | 17.7% | 27% |
| 6 | 16.7% | 18.9% | 14.6% | 30% |
| 7 | 14.3% | 16.4% | 12.4% | 32% |
| 8 | 12.5% | 14.5% | 10.8% | 35% |

- **Every seat is worse than the one before.** With eight players, each place later in the order costs about
  4% of an equal share, and there are seven places between first and last.
- **In plain wins the gap shrinks.** It is 5.3 points with two players and 3.7 with eight, because everyone wins less often.

## With a strict finish and stealing

Rolling first matters slightly less with both `--strict-finish` and `--stealing`. Only the next player may steal.

| Players | Equal share | First wins | Last wins | First wins this much more often than last |
|---|---|---|---|---|
| 2 | 50.0% | 52.1% | 47.9% | 9% |
| 3 | 33.3% | 35.7% | 31.1% | 15% |
| 4 | 25.0% | 27.3% | 22.9% | 19% |
| 5 | 20.0% | 22.2% | 18.1% | 22% |
| 6 | 16.7% | 18.6% | 14.9% | 25% |
| 7 | 14.3% | 16.1% | 12.6% | 28% |
| 8 | 12.5% | 14.2% | 11.0% | 30% |

The best simple rule found for these house rules gives the same picture: with eight players, the first
wins 14.1% and the last 11.0%.

## What this doesn't show

- Perfect play is only worked out for two players, where the first wins 52.9% with the usual rules.
- If everyone got a last turn after someone reached 10,000, rolling first would probably matter less. That rule isn't built.
- Nobody here changes their play when an opponent is close to winning.

Each rate comes from a million games, every game finished, and the 95% intervals are at most 0.1 points either way.

## Repeat it

```sh
cargo run --release -- seats dice --games 1000000 --seed 1 --out results/seats
cargo run --release -- seats dice --strict-finish --stealing --games 1000000 --seed 1 --out results/seats-house
cargo run --release -- seats dice --strict-finish --stealing --strategy rule:300,300,500,4050,7100,7550:all:1150,650,450,400,250,50 --games 1000000 --seed 1 --out results/seats-house-best
```

Each takes about four minutes on four cores and always gives the same numbers. To draw the chart, open `analysis/seats.ipynb`.
