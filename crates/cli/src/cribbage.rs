//! Cribbage on the command line.

use std::error::Error;
use std::sync::Arc;

use gf_components::cards::Card;
use gf_core::{Event, Game, GameSeed, Observer, play};
use gf_experiments::{Entrant, Factory};
use gf_games::cribbage::{
    Cribbage, CribbageAction, CribbageOutcome, CribbageState, TARGET, count_order, pips,
};
use gf_strategies::RandomBot;
use gf_strategies::cribbage::{Adviser, Expert};

use crate::MAX_CHOICES;
use crate::experiment::{MatchArgs, run_match};
use crate::spec::split_players;
use crate::table::RuleArgs;

/// Hands that `advice` draws for the other player unless told otherwise.
const HANDS: usize = 200;

fn entrant(name: &str) -> Result<Entrant<Cribbage>, String> {
    let make: Factory<Cribbage> = match name.split_once(':').unwrap_or((name, "")) {
        ("random", "") => Arc::new(|| Box::new(RandomBot)),
        ("expert", "") => Arc::new(|| Box::new(Expert::new())),
        ("advice", hands) => {
            let hands = if name == "advice" {
                Some(HANDS)
            } else {
                hands.parse().ok()
            };
            let hands = hands
                .filter(|hands| *hands > 0)
                .ok_or_else(|| unknown(name))?;
            Arc::new(move || Box::new(Adviser::new(hands)))
        }
        _ => return Err(unknown(name)),
    };
    Ok(Entrant {
        name: name.into(),
        make,
    })
}

fn unknown(name: &str) -> String {
    format!(
        "{name:?} is not a strategy for cribbage. Valid forms:
  random
  expert           plays for the most points on average
  advice           plays for the best chance of winning, as the trainer advises
  advice:<hands>   the same, drawing this many hands for the other player; {HANDS} by default"
    )
}

fn entrants(players: &str, rules: &RuleArgs) -> Result<Vec<Entrant<Cribbage>>, Box<dyn Error>> {
    if !rules.are_usual() {
        return Err("house rules are only for dice".into());
    }
    let names = split_players(players);
    Ok(names
        .iter()
        .map(|name| entrant(name))
        .collect::<Result<_, _>>()?)
}

/// Plays one game and returns the text to print.
pub fn play_cribbage(players: &str, seed: u64, rules: &RuleArgs) -> Result<String, Box<dyn Error>> {
    let entrants = entrants(players, rules)?;
    let mut bots: Vec<_> = entrants.iter().map(|entrant| (entrant.make)()).collect();
    let mut transcript = Transcript {
        names: entrants.into_iter().map(|entrant| entrant.name).collect(),
        state: Cribbage.start(),
        text: String::new(),
    };
    let seed = GameSeed { run: seed, game: 0 };
    play(&Cribbage, &mut bots, seed, MAX_CHOICES, &mut transcript)?;
    Ok(transcript.text)
}

/// Plays one match and returns the text to print.
pub fn match_cribbage(args: &MatchArgs) -> Result<String, Box<dyn Error>> {
    let entrants = entrants(args.players(), args.rules())?;
    run_match(
        args,
        "cribbage",
        &serde_json::json!({}),
        &Cribbage,
        &entrants,
    )
}

/// Writes out a game, one line for each card.
struct Transcript {
    names: Vec<String>,
    /// Kept in step with the game, because chance events don't say who they are for.
    state: CribbageState,
    text: String,
}

fn list(cards: &[Card]) -> String {
    let names: Vec<String> = cards.iter().map(Card::to_string).collect();
    names.join(" ")
}

impl Transcript {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// Something a player did, with their score before it and any points it made.
    fn note(&mut self, seat: usize, scores: &mut [u8; 2], what: &str, points: u8) {
        if scores.iter().any(|score| *score >= TARGET) {
            return;
        }
        let points_made = match points {
            0 => String::new(),
            1 => " | 1 point".into(),
            _ => format!(" | {points} points"),
        };
        self.line(&format!(
            "P{} {:>3} | {what}{points_made}",
            seat + 1,
            scores[seat]
        ));
        scores[seat] += points;
    }

    fn choice(&mut self, seat: usize, action: &CribbageAction) {
        let mut scores = self.state.scores;
        match action {
            CribbageAction::Throw(cards) => {
                let hand = list(&self.state.hands[seat]);
                let what = format!("holds {hand}, throws {}", list(cards));
                self.note(seat, &mut scores, &what, 0);
            }
            CribbageAction::Play(card) => {
                let mut pegging = self.state.pegging.expect("the card play has begun");
                let count = pegging.count() + pips(card.rank());
                let points = pegging.play(card.rank());
                self.note(
                    seat,
                    &mut scores,
                    &format!("plays {card}, count {count}"),
                    points,
                );
                if pegging.turn().is_none() {
                    let counts = self.state.counts().expect("there is a starter");
                    let order = count_order(self.state.dealer);
                    for ((seat, crib), count) in order.into_iter().zip(counts) {
                        let what = if crib {
                            let thrown = self.state.thrown.iter().flatten().flatten();
                            format!(
                                "counts the crib, {}",
                                list(&thrown.copied().collect::<Vec<_>>())
                            )
                        } else {
                            format!("counts {}", list(&self.state.hands[seat]))
                        };
                        self.note(seat, &mut scores, &what, count.total());
                    }
                }
            }
        }
    }
}

impl Observer<Cribbage> for Transcript {
    fn on_event(&mut self, game: &Cribbage, event: &Event<'_, Cribbage>) {
        match event {
            Event::Start { seed } => {
                self.line(&format!("Cribbage, seed {}", seed.run));
                for (index, name) in self.names.clone().iter().enumerate() {
                    self.line(&format!("P{}: {name}", index + 1));
                }
            }
            Event::Chance { outcome } => {
                let dealer = self.state.dealer;
                match outcome {
                    CribbageOutcome::Deal(_) => {
                        self.line(&format!("\nP{} deals", dealer + 1));
                    }
                    CribbageOutcome::Starter(card) => {
                        let mut scores = self.state.scores;
                        let points = if card.rank() == 10 { 2 } else { 0 };
                        self.note(
                            dealer,
                            &mut scores,
                            &format!("turns up the starter {card}"),
                            points,
                        );
                    }
                }
                game.resolve(&mut self.state, outcome);
            }
            Event::Choice { seat, action, .. } => {
                self.choice(*seat, action);
                game.apply(&mut self.state, action);
            }
            Event::End { report, state } => {
                let [first, second] = state.scores;
                self.line(&format!("\nFinal score: P1 {first}, P2 {second}"));
                self.line(&match state.winner() {
                    Some(seat) => format!("Winner: P{} ({})", seat + 1, self.names[seat]),
                    None => format!("Unfinished: stopped after {} choices", report.choices),
                });
            }
        }
    }
}
