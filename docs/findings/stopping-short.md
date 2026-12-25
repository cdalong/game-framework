# What is the best score to stop on just below 10,000?

9,800, when every scoring die in a roll has to fit under 10,000. If players may leave scoring dice out, it is 9,900.

Winning takes exactly 10,000. With `--strict-finish`, a roll loses the turn if all its scoring dice together
would go past that. Without it, a player may keep only the dice that fit.

| Banked score | Chance to finish next turn, strict | Average turns to finish, strict | Chance to finish next turn, choosing freely |
|---|---|---|---|
| 9,950 | 7.7% | 13.0 | 66.5% |
| 9,900 | 15.3% | 6.5 | 85.9% |
| 9,850 | 15.9% | 6.3 | 76.1% |
| 9,800 | 23.7% | 4.2 | 79.4% |
| 9,750 | 22.6% | 4.4 | 67.4% |
| 9,700 | 22.9% | 4.4 | 63.7% |
| 9,650 | 19.5% | 5.1 | 47.7% |
| 9,600 | 19.0% | 5.3 | 45.1% |
| 9,500 | 14.8% | 5.4 | 32.3% |

- **9,950 is a trap with the strict finish.** It takes exactly one 5 and nothing else that scores.
- **9,800 also wins the most games.** Under perfect play it beats every other score from 5,000 to 9,950 as a
  place to stop, whatever the opponent has from 1,000 to 9,950. Against an opponent on 9,000 it wins 66%, and 9,950 wins 33%.

The chances are exact. Each is the best a player can do if finishing that turn is all that matters. The average
turns allow for banking smaller steps on the way. Stealing is off throughout.
