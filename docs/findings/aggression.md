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

## What this doesn't show

Only one number was varied, so all six stopping scores moved together from one starting rule. A different
mix could still beat the default. The best simple rule, and how far it falls short of perfect play, is the next step.

## Repeat it

```sh
cargo run --release -- sweep dice --aggression 0:3:0.25 --baseline threshold:1.0 --games 100000 --seed 1 --out results/aggression
```

This takes under a minute on four cores and always gives the same numbers. To draw the chart, open `analysis/aggression.ipynb`.
