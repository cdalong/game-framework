use std::sync::{Arc, OnceLock};

use gf_strategies::dice_game::{Saved, Solution, solve};
use gf_trainer::{Coach, table_rules};
use rayon::prelude::*;
use serde_json::{Value, json};

/// Solved once and shared, because it takes a while.
fn solution() -> &'static Arc<Solution> {
    static SOLUTION: OnceLock<Arc<Solution>> = OnceLock::new();
    SOLUTION.get_or_init(|| Arc::new(solve(&table_rules()).unwrap()))
}

/// Knows the steals only for `scores`.
fn coach_for(scores: impl IntoIterator<Item = u32>) -> Coach {
    let mut saved = Saved::new(table_rules(), solution().starts()).unwrap();
    for score in scores {
        saved.add_steals(score, solution().steals(score)).unwrap();
    }
    Coach::new(saved)
}

fn ask(coach: &Coach, request: Value) -> Value {
    serde_json::from_str(&coach.handle(&request.to_string())).unwrap()
}

/// A position with a roll waiting, for the first player.
fn rolled(scores: [u32; 2], turn_points: u32, roll: [u8; 6]) -> Value {
    json!({
        "scores": scores, "current": 0, "turn_points": turn_points,
        "dice": roll.iter().sum::<u8>(), "roll": roll, "offer": null,
    })
}

fn between_rolls(scores: [u32; 2], turn_points: u32, dice: u8) -> Value {
    json!({
        "scores": scores, "current": 0, "turn_points": turn_points, "dice": dice,
        "roll": null, "offer": null,
    })
}

fn look(coach: &Coach, position: Value) -> Value {
    ask(coach, json!({"op": "look", "position": position}))
}

fn error(reply: &Value) -> &str {
    reply["error"]
        .as_str()
        .unwrap_or_else(|| panic!("no error in {reply}"))
}

#[test]
fn choices_come_best_first_with_their_win_chances() {
    let coach = coach_for([5_100]);
    let reply = look(&coach, rolled([4_200, 5_100], 0, [2, 0, 1, 1, 1, 1]));
    assert_eq!(reply["phase"], "choose");
    let choices = reply["choices"].as_array().unwrap();
    assert_eq!(
        choices.len(),
        10,
        "five ways to keep, each banked or rolled"
    );

    let best = &choices[0];
    assert_eq!(best["kind"], "roll");
    assert_eq!(best["dice"], json!([[1, 0, 0, 0, 0, 0]]));
    assert_eq!(best["turn_points"], 100);
    assert_eq!(best["dice_left"], 5);
    assert_eq!(reply["win"], best["win"]);
    let wins: Vec<f64> = choices.iter().map(|c| c["win"].as_f64().unwrap()).collect();
    assert!(wins.is_sorted_by(|a, b| a >= b), "{wins:?}");

    let exact = solution().turn(4_200, 5_100).before_roll(100, 5);
    assert!((wins[0] - exact).abs() < 2e-5);
}

#[test]
fn dice_worth_the_same_are_one_choice() {
    // 1, 5 and 5 score 200 and leave three dice, just like three 2s.
    let coach = coach_for([5_100]);
    let reply = look(&coach, rolled([4_200, 5_100], 0, [1, 3, 0, 0, 2, 0]));
    let choices = reply["choices"].as_array().unwrap();
    let same = choices
        .iter()
        .find(|c| c["turn_points"] == 200 && c["dice_left"] == 3);
    let mut dice = same.unwrap()["dice"].as_array().unwrap().clone();
    dice.sort_by_key(Value::to_string);
    assert_eq!(dice, [json!([0, 3, 0, 0, 0, 0]), json!([1, 0, 0, 0, 2, 0])]);
}

#[test]
fn banking_needs_the_entry_score() {
    let coach = coach_for([5_100]);
    let reply = look(&coach, rolled([0, 5_100], 0, [1, 1, 1, 1, 0, 2]));
    let choices = reply["choices"].as_array().unwrap();
    assert!(choices.iter().all(|c| c["kind"] == "roll"));
}

#[test]
fn offers_are_coached() {
    let coach = coach_for([5_100]);
    let mut position = between_rolls([4_200, 5_100], 0, 6);
    position["offer"] = json!({"points": 900, "dice": 3});
    let reply = look(&coach, position.clone());
    assert_eq!(reply["phase"], "offer");
    assert_eq!(reply["choices"][0]["kind"], "steal");
    assert_eq!(reply["choices"][1]["kind"], "fresh");

    let act = |kind| {
        ask(
            &coach,
            json!({"op": "act", "position": position, "kind": kind}),
        )
    };
    let stolen = &act("steal")["position"];
    assert_eq!(
        (&stolen["turn_points"], &stolen["dice"]),
        (&json!(900), &json!(3))
    );
    let fresh = &act("fresh")["position"];
    assert_eq!(
        (&fresh["turn_points"], &fresh["dice"]),
        (&json!(0), &json!(6))
    );
}

fn explain(coach: &Coach, position: &Value, choice: usize) -> Value {
    ask(
        coach,
        json!({"op": "explain", "position": position, "choice": choice}),
    )
}

#[test]
fn rolling_is_explained_by_how_the_turn_can_end() {
    let coach = coach_for([5_100]);
    let position = rolled([4_200, 5_100], 0, [2, 0, 1, 1, 1, 1]);
    let best = look(&coach, position.clone())["choices"][0].clone();
    let roll = &explain(&coach, &position, 0)["roll"];
    let number = |name: &str| roll[name].as_f64().unwrap();
    assert!((number("lost_now") - 600.0 / 7_776.0).abs() < 1e-9);
    assert!(number("lost") > number("lost_now"));
    let value = number("lost") * number("lost_win") + (1.0 - number("lost")) * number("bank_win");
    assert!((value - best["win"].as_f64().unwrap()).abs() < 1e-6);
    let banks = roll["banks"].as_array().unwrap();
    let sum = |of: &dyn Fn(&Value) -> f64| banks.iter().map(of).sum::<f64>();
    let chance = |bank: &Value| bank["chance"].as_f64().unwrap();
    assert!((sum(&chance) + number("lost") - 1.0).abs() < 1e-9);
    let average = sum(&|b| chance(b) * b["points"].as_f64().unwrap()) / sum(&chance);
    assert!((average - number("average")).abs() < 1e-6);
}

#[test]
fn banking_is_explained_by_what_the_opponent_can_do() {
    let coach = coach_for([5_100]);
    let position = rolled([4_200, 5_100], 400, [1, 0, 0, 1, 1, 0]);
    let reply = look(&coach, position.clone());
    let choices = reply["choices"].as_array().unwrap();
    let index = choices
        .iter()
        .position(|c| c["kind"] == "bank" && c["turn_points"] == 550);
    let bank = &explain(&coach, &position, index.unwrap())["bank"];
    assert_eq!(bank["wins"], false);
    let offer = &bank["offer"];
    assert_eq!(offer["dice"], 1);
    let (steal, fresh) = (
        offer["steal"].as_f64().unwrap(),
        offer["fresh"].as_f64().unwrap(),
    );
    let win = choices[index.unwrap()]["win"].as_f64().unwrap();
    assert!((1.0 - steal.max(fresh) - win).abs() < 1e-9);
    assert!((offer["scores"].as_f64().unwrap() - 2.0 / 6.0).abs() < 1e-9);

    let winning = rolled([9_900, 5_100], 0, [1, 2, 2, 1, 0, 0]);
    let bank = &explain(&coach, &winning, 0)["bank"];
    assert_eq!(
        (&bank["wins"], &bank["offer"]),
        (&json!(true), &Value::Null)
    );
}

#[test]
fn both_answers_to_an_offer_are_explained() {
    let coach = coach_for([5_100]);
    let mut position = between_rolls([4_200, 5_100], 0, 6);
    position["offer"] = json!({"points": 900, "dice": 3});
    let steal = explain(&coach, &position, 0);
    assert!((steal["roll"]["lost_now"].as_f64().unwrap() - 60.0 / 216.0).abs() < 1e-9);
    let fresh = explain(&coach, &position, 1);
    assert!(fresh["roll"]["lost_now"].as_f64().unwrap() < 0.05);
    assert_eq!(
        error(&explain(&coach, &position, 2)),
        "That isn't allowed here"
    );
}

#[test]
fn says_which_table_is_missing() {
    let coach = coach_for([5_100]);
    let reply = look(&coach, between_rolls([4_200, 5_150], 0, 6));
    assert_eq!(reply["needs"], 5_150);
    assert_eq!(reply["phase"], "roll");
    assert_eq!(reply["win"], Value::Null);
}

#[test]
fn acting_moves_the_game_on() {
    let coach = coach_for([5_100]);
    let position = rolled([4_200, 5_100], 300, [1, 1, 0, 0, 1, 0]);
    let act = |kind, dice: Value| {
        ask(
            &coach,
            json!({"op": "act", "position": position, "kind": kind, "dice": dice}),
        )
    };
    let on = act("roll", json!([1, 0, 0, 0, 0, 0]));
    assert_eq!(on["position"], between_rolls([4_200, 5_100], 400, 2));

    let banked = act("bank", json!([1, 0, 0, 0, 1, 0]));
    assert_eq!(banked["position"]["scores"], json!([4_650, 5_100]));
    assert_eq!(banked["position"]["current"], 1);
    assert_eq!(
        banked["position"]["offer"],
        json!({"points": 450, "dice": 1})
    );

    assert_eq!(
        error(&act("bank", json!([0, 1, 0, 0, 0, 0]))),
        "Those dice don't all score"
    );
    assert_eq!(
        error(&act("bank", json!([2, 0, 0, 0, 0, 0]))),
        "Those dice weren't rolled"
    );
}

#[test]
fn a_lost_roll_says_why() {
    let coach = coach_for([]);
    let mut seen = Vec::new();
    for seed in 0..200 {
        // At 9,900 only 100 more fits.
        let position = between_rolls([9_900, 5_100], 0, 6);
        let reply = ask(
            &coach,
            json!({"op": "roll", "position": position, "seed": [seed, 7]}),
        );
        let rolled = reply["rolled"].as_array().unwrap();
        assert_eq!(rolled.iter().map(|n| n.as_u64().unwrap()).sum::<u64>(), 6);
        let result = reply["result"].as_str().unwrap().to_owned();
        let passed = result != "scored";
        assert_eq!(reply["position"]["current"], u8::from(passed));
        assert_eq!(reply["position"]["roll"].is_null(), passed);
        seen.push(result);
    }
    for result in ["scored", "nothing", "past"] {
        assert!(seen.iter().any(|s| s == result), "never {result}");
    }
}

#[test]
fn impossible_positions_are_refused() {
    let coach = coach_for([5_100]);
    let refused = |position| error(&look(&coach, position)).to_owned();
    let scores = "Scores are 0, or from 1,000 to 9,950 in steps of 50";
    assert_eq!(refused(between_rolls([950, 0], 0, 6)), scores);
    assert_eq!(refused(between_rolls([1_025, 0], 0, 6)), scores);
    assert_eq!(refused(between_rolls([10_050, 0], 0, 6)), scores);
    let turn = "Turn points go up in steps of 50 and stay below what you need to win";
    assert_eq!(refused(between_rolls([4_000, 0], 6_000, 3)), turn);
    assert_eq!(refused(between_rolls([4_000, 0], 25, 3)), turn);
    assert_eq!(
        refused(between_rolls([4_000, 0], 100, 0)),
        "Roll 1 to 6 dice"
    );
    assert_eq!(
        refused(between_rolls([4_000, 0], 100, 7)),
        "Roll 1 to 6 dice"
    );
    assert_eq!(
        refused(between_rolls([4_000, 0], 0, 5)),
        "A turn starts with all 6 dice"
    );
    let roll = "That roll can't happen here";
    assert_eq!(refused(rolled([4_000, 0], 0, [0, 2, 2, 1, 0, 1])), roll);
    let mut short = rolled([4_000, 0], 100, [1, 0, 0, 0, 0, 0]);
    short["dice"] = json!(2);
    assert_eq!(refused(short), roll);
    let mut offer = between_rolls([0, 5_100], 0, 6);
    offer["offer"] = json!({"points": 900, "dice": 3});
    assert_eq!(refused(offer), "That offer can't happen here");
    let mut seat = between_rolls([4_000, 0], 0, 6);
    seat["current"] = json!(2);
    assert_eq!(refused(seat), "There are two players");
    assert!(error(&serde_json::from_str(&coach.handle("{")).unwrap()).contains("EOF"));
}

#[test]
fn a_finished_game_has_a_winner_and_no_choices() {
    let reply = look(&coach_for([]), between_rolls([5_100, 10_000], 0, 6));
    assert_eq!(reply["phase"], "over");
    assert_eq!(reply["winner"], 1);
    assert_eq!(reply["choices"], json!([]));
}

/// Plays whole games by always taking the first choice, so a mistake in the coaching, the dice or
/// the moves would show as the wrong win rate.
#[test]
fn perfect_play_wins_as_often_as_the_solver_says() {
    const GAMES: u32 = 600;
    let coach = coach_for((1_000..10_000).step_by(50));
    let first_wins: u32 = (0..GAMES)
        .into_par_iter()
        .map(|game| u32::from(winner(&coach, game) == 0))
        .sum();
    let rate = f64::from(first_wins) / f64::from(GAMES);
    let expected = solution().first_player_win();
    assert!((rate - expected).abs() < 0.07, "{rate} vs {expected}");
}

fn winner(coach: &Coach, game: u32) -> u64 {
    let mut reply = look(coach, between_rolls([0, 0], 0, 6));
    let mut step = 0;
    while reply["phase"] != "over" {
        step += 1;
        let position = &reply["position"];
        let request = if reply["phase"] == "roll" {
            json!({"op": "roll", "position": position, "seed": [game, step]})
        } else {
            let best = &reply["choices"][0];
            json!({"op": "act", "position": position, "kind": best["kind"], "dice": best["dice"].get(0).unwrap_or(&json!([0, 0, 0, 0, 0, 0]))})
        };
        reply = ask(coach, request);
    }
    reply["winner"].as_u64().unwrap()
}
