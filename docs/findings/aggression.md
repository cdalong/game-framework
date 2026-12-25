# Does rolling more aggressively help in Dice?

No. Taking more risk than the default rule loses games, and so does taking much less.

![Win rate against aggression](aggression.png)

Aggression scales the scores at which the bot stops. At 1 it uses the default rule: with 1 to 6 dice
left, it stops at 300, 250, 400, 1,000, 2,000 and 10,000 points. At 2 it waits for twice as much.

| Aggression | Win rate against the default rule | 95% interval |
|---|---|---|
| 0 (banks at the first chance) | 22.5% | 22.3% to 22.8% |
| 0.5 | 46.4% | 46.1% to 46.7% |
| 0.75 | 49.6% | 49.3% to 49.9% |
| 1 (the default rule itself) | 49.8% | 49.4% to 50.1% |
| 1.25 | 48.3% | 48.0% to 48.6% |
| 1.5 | 43.2% | 42.9% to 43.5% |
| 2 | 38.6% | 38.3% to 38.9% |
| 3 | 26.8% | 26.5% to 27.0% |

Each rate comes from 100,000 games, and every game finished. The rows for 0.75, 1 and 1.25 are from a
second run on fresh seeds, because the best of many settings is partly lucky.

- **0.75 and 1 are too close to call.** Played against each other, 1 won 50.1% (49.8% to 50.4%).
- **1.25 is slightly worse.** It lost to both, winning 48.7% each time.

## Against perfect play

The pattern is the same against a perfect player, but every setting loses. The default rule does best again,
winning 34.8% (34.5% to 35.1%) on fresh seeds.

| Aggression | Win rate against perfect play | 95% interval |
|---|---|---|
| 0 | 13.2% | 13.0% to 13.4% |
| 0.5 | 31.2% | 30.9% to 31.5% |
| 1 | 34.4% | 34.1% to 34.7% |
| 1.5 | 30.3% | 30.1% to 30.6% |
| 2 | 26.9% | 26.6% to 27.1% |
| 3 | 18.3% | 18.1% to 18.6% |

## What this doesn't show

Only one number was varied, so all six stopping scores moved together from one starting rule.
[Adjusting each score separately](best-simple-rule.md) barely helps.

## Repeat it

```sh
cargo run --release -- sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 100000 --seed 1 --out results/aggression
cargo run --release -- sweep dice --aggression 0:3:0.25 --baseline optimal --games 100000 --seed 1 --out results/aggression-optimal
```

This takes a few minutes on four cores and always gives the same numbers. To draw the chart, open `analysis/aggression.ipynb`.
