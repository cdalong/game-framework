# Dice trainer implementation plan

**Goal:** a phone page that plays Dice against perfect play and shows the best move for every roll.

**Architecture:** the solver saves its answers once. The `gf-trainer` crate rebuilds a turn from them and is compiled
to WebAssembly. The page sends it a position as JSON and draws the reply.

**Spec:** `docs/superpowers/specs/2026-12-31-dice-trainer-design.md`

## Constraints

- Rules live only in `gf-games`. The page never decides what is legal or what a move is worth.
- Rules in play: `stealing` and `strict_finish` on, the rest default.
- Every test is seen to fail before the code it tests is written.
- No published file over 32 MB, and no more than 256 files.

## Review focus

- 1, 5 and 5 are worth the same as three 2s with the same dice left, so the engine lists one of them. Tapping either must work.
- Reloading mid-turn must carry on from the same roll, never offer a new one.
- A failed download must offer a retry, not a frozen page.
- Positions that can't happen (scores of 50 to 950, or 10,000) must be refused with a reason.
- Double taps must not act twice.

## Tasks

- [x] **1. Save and rebuild** (`gf-strategies`, `saved.rs`). `Solution::starts() -> Vec<f32>`,
  `Solution::steals(score) -> Vec<u16>`, `Saved::new`, `Saved::add_steals`, `Saved::turn(me, opponent) -> Option<TurnTable>`,
  `TurnTable::value(turn_points, keep, then) -> f64`. Test: rebuilt turns match the solution to within 0.00002 for every
  roll at a spread of scores, for all four mixes of the two house rules.
- [x] **2. Coach** (`gf-trainer`). `Coach::handle(&str) -> String` takes `look`, `roll` and `act` requests. Tests: choices are the
  game's legal actions, values match the solver, equal picks are accepted, impossible positions are refused, and two
  perfect players finish whole games.
- [x] **3. Build** (`trainer/build.sh`): the page, the compiled coach and the data in one folder.
- [x] **4. Page** (`trainer/index.html`, `app.js`, `coach.js`, `words.js`, `record.js`). Node tests for the record and the words, and browser tests that play
  whole games, reload mid-turn, lose the network and practise a position.
- [x] **5. CI and README**, then publish.
