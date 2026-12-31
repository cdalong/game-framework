# Cribbage and its trainer, design

Two-player cribbage in the engine, then a page like the Dice trainer: it shows the best move straight away, with a
switch to hide it, and explains the numbers behind every choice.

## Rules in play

Six cards each, two thrown to the crib, first to 121. Two points to the dealer when the starter is a jack. A go or
the last card is one point, 31 is two. Hands are counted for the players, non-dealer first, then the dealer's
hand, then the crib. The game stops the moment someone reaches 121. No muggins: nobody loses points by miscounting.

## Approaches to the best move

Cribbage hides cards, so it can't be solved exactly the way Dice was.

1. **Win chance against a strong model player (chosen).** The other player's cards are drawn at random, keeping only
   what fits the cards seen, and they throw and play like the `expert` bot. Against that model, every line of card play is
   searched. The result is an estimate of the best move, and the page says so.
2. **Average points only.** Faster, but wrong near the end of a game, when who counts first matters most.
3. **An equilibrium by self-play training.** Closest to perfect, but far too large to work out for a page.

## Parts

| Part | Holds |
|---|---|
| `crates/components/src/cards.rs` | Playing cards |
| `crates/games/src/cribbage` | The rules |
| `crates/strategies/src/cribbage` | The `expert` bot, its saved tables, and the advice |
| `crates/cribbage-trainer` | The coach, compiled for the browser |
| `trainer/cribbage` | The page, which holds no rules of its own |

The saved tables hold average crib points for every pair thrown, average card play points for every four cards kept, how
often each rank is kept, and the chance of winning from every pair of scores. `cribbage-tables` makes them by self-play.
