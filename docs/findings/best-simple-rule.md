# How close does a simple rule get to perfect play in Dice?

Not close. The best simple rule wins only 34.7% of games against a perfect player, and the default rule is
already almost as good as that.

A simple rule here is six scores to stop at, one for each number of dice left, plus a way of choosing which
dice to keep. A rule's cost is how far its win rate against perfect play falls below 50%, averaged over who goes first.

| Rule | Stop at, with 1 to 6 dice left | Cost | Win rate |
|---|---|---|---|
| Best found | 300, 250, 450, 1,050, 3,050, 5,850 | 15.26% | 34.74% |
| Default | 300, 250, 400, 1,000, 2,000, 10,000 | 15.29% | 34.71% |

Both keep every scoring die. In words, the best rule is: keep everything that scores, bank as soon as you have
250 to 300 points with one or two dice left, wait for 450 with three, and otherwise keep rolling.

- **Exact, not sampled.** Costs are worked out from every possible roll. In 200,000 simulated games the
  default won 34.5% (34.3% to 34.7%), and 34.7% (34.6% to 34.8%) in a second run of 600,000.
- **Setting aside as few dice as possible is worse.** The best rules found that way cost 16.8% or more.
- **Going first is worth a little.** Between two perfect players, the first wins 52.9%.

## Where simple rules lose

They lose a little all the way through the game rather than in one place. Perfect play often sets aside a single 1 and
rolls the rest, even when another die scores, and it changes its mind depending on both scores. A rule that
picks which dice to keep with more care might do better, and hasn't been tried.

## With stealing

With `--stealing`, a player on the board may carry on from the points and dice their opponent just banked.

Simple rules get a little closer to perfect play here. The best one found almost never leaves four or more dice behind:

| Rule | Stop at, with 1 to 6 dice left | Steal from, with 1 to 6 dice | Cost | Win rate |
|---|---|---|---|---|
| Best found | 200, 250, 450, 5,150, 8,100, 8,950 | 1,100, 650, 450, 400, 250, 50 | 13.51% | 36.49% |
| Default | 300, 250, 400, 1,000, 2,000, 10,000 | 1,000, 750, 550, 400, 250, 50 | 14.29% | 35.71% |

- **Don't bank with four or more dice left.** The scores of 5,150 and up mean almost never. The next player
  scores with four dice about 84% of the time, so leaving them is a gift.
- **It holds up in simulation.** The best rule won 36.4% (36.2% to 36.6%) of 200,000 games, and the default 35.7% (35.5% to 36.0%).
- **Going first is worth slightly more.** Between two perfect players, the first wins 53.3%.

### When perfect play steals

It takes up about a quarter of the offers it gets. These are the points that make it worth stealing
when both players have 3,000:

| Dice left | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| Steal from | 2,050 | 750 | 550 | 400 | 250 | 50 |

- **The scores matter most for one die.** Stealing with one die is worth it from 1,150 points when trailing
  3,000 to 5,000, but only from 3,350 when leading 5,000 to 3,000. With two to five dice the answer hardly moves until
  someone is close to winning.
- **Players hold out for more.** Between two perfect players, both on the board and below 7,000, the average
  turn banked rises from about 660 points to about 765. They also bank with three or more dice left less often.
- **Never stealing is expensive.** The default rule costs 22.7% instead of 14.3% if it always turns the offer down.

## With a strict finish

With `--strict-finish`, a roll loses the turn if all its scoring dice together would go past 10,000.

| Rule | Stop at, with 1 to 6 dice left | Cost | Win rate |
|---|---|---|---|
| Best found | 300, 300, 500, 1,000, 2,700, 5,100 | 16.97% | 33.03% |
| Default | 300, 250, 400, 1,000, 2,000, 10,000 | 17.19% | 32.81% |

Simple rules lose a little more here, and they don't aim for a good score to finish from. [9,800 is the
best one](stopping-short.md). Between two perfect players, the first wins 52.3%. In 200,000 simulated games
each, the best rule won 32.9% (32.7% to 33.1%) and the default 32.8% (32.5% to 33.0%).

### Together with stealing

| Rule | Stop at, with 1 to 6 dice left | Steal from, with 1 to 6 dice | Cost | Win rate |
|---|---|---|---|---|
| Best found | 300, 300, 500, 4,050, 7,100, 7,550 | 1,150, 650, 450, 400, 250, 50 | 15.79% | 34.21% |
| Default | 300, 250, 400, 1,000, 2,000, 10,000 | 1,000, 750, 550, 400, 250, 50 | 16.43% | 33.57% |

The advice is the same as for stealing alone: almost never bank with four or more dice left. Between two perfect
players, the first wins 52.7%. In 200,000 simulated games each, the best rule won 34.1% (33.9% to 34.3%) and the
default 33.6% (33.4% to 33.8%).

## What this doesn't show

- The search changes one score at a time, so a better mix of scores could exist. Without stealing, three
  different starts agreed to within 0.001%. With stealing there was only one start, because each cost takes seconds.
- Only the shape of rule described here was searched.
- The average banked turns and the share stolen come from 4,000 simulated games each.

## Repeat it

```sh
cargo run --release -- best-rule dice --games 200000 --seed 1 --out results/best-rule
cargo run --release -- best-rule dice --stealing --games 200000 --seed 1 --out results/best-rule-stealing
cargo run --release -- best-rule dice --strict-finish --games 200000 --seed 1 --out results/best-rule-strict
cargo run --release -- best-rule dice --strict-finish --stealing --games 200000 --seed 1 --out results/best-rule-strict-stealing
```

On four cores each takes a few minutes, except 40 to 60 with `--stealing`. They always give the same numbers.
