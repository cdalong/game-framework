# Dice trainer design

A page, made for a phone, where one person plays Dice against perfect play and sees the best move for every
roll. It is for learning the best move, so every choice shows its chance of winning the game.

## What it does

- **The best move shows straight away**, with its win chance. A switch hides it until the player has chosen.
- **Every choice is explained:** how the turn can end, the chance that this roll loses it, the average bank, and the win
  chance after each. For a bank, what the opponent can do with the dice left. The best move is compared in words
  with the best of the other sort (bank or roll) and with another way to do the same.
- **After each choice**, the page says what it cost compared with the best one, and why.
- **One opponent, who plays perfectly.** Its turn plays out step by step and stays on screen.
- **The owner's table rules:** `stealing` and `strict_finish` on, everything else at its default. Whether to steal is
  coached like any other choice.
- **A record of decisions:** how often the best move was found, the win chance given away, and the costliest mistakes.
  Choices made with the answer hidden are counted apart from those made with it showing.
- **Practice:** set both scores, the turn points and the dice, and play on from there.

Left out: more than two players, other house rules, and history shared between devices.

## Approaches

1. **A page with saved answers (chosen).** Solving takes 25 seconds on one core and 380 MB, too much for a phone. The
   chance of winning from the start of a turn (210 KB) and from every stolen position (36 MB) are saved. Any turn
   can be worked out from those in the page. The second table is split by the score of the player who might
   steal, so a turn needs one piece of about 200 KB.
2. **A trainer in the terminal.** Quicker to build, but not usable on a phone.
3. **A hosted app.** Much more to build and run.

## Parts

| Part | Holds |
|---|---|
| `crates/strategies/src/dice_game/saved.rs` | Saving a solution, and rebuilding one turn from it |
| `crates/trainer` | The coach: takes a position, returns every legal choice with its win chance. Compiled for the browser |
| `trainer/` | The page, which holds no rules of its own |

Stolen positions are rounded to 16 bits, about 0.002 percentage points. A choice within 0.005 points of the
best counts as equally good.
