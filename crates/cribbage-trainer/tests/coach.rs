use gf_cribbage_trainer::handle;
use serde_json::{Value, json};

fn ask(request: &Value) -> Value {
    serde_json::from_str(&handle(&request.to_string())).unwrap()
}

/// The player is seat 0, and the other player deals.
fn dealt(scores: [u8; 2]) -> Value {
    json!({
        "scores": scores, "dealer": 1,
        "hands": [["5H", "6S", "7C", "QD", "2H", "KS"], ["AH", "3S", "8C", "9D", "QH", "QS"]],
        "thrown": [null, null], "starter": null, "plays": [],
    })
}

fn act(deal: &Value, action: Value) -> Value {
    ask(&json!({ "op": "act", "deal": deal, "action": action }))
}

fn cut(scores: [u8; 2], starter: &str) -> Value {
    let reply = act(&dealt(scores), json!({ "throw": ["2H", "KS"] }));
    let reply = act(&reply["deal"], json!({ "throw": ["QH", "QS"] }));
    let mut deal = reply["deal"].clone();
    deal["starter"] = json!(starter);
    deal
}

fn play_all(mut deal: Value, cards: &str) -> Value {
    let mut reply = json!(null);
    for card in cards.split(' ') {
        reply = act(&deal, json!({ "play": card }));
        assert_eq!(reply["error"], json!(null), "{card}");
        deal = reply["deal"].clone();
    }
    reply
}

#[test]
fn a_deal_goes_from_throwing_to_the_cut() {
    let reply = ask(&json!({ "op": "look", "deal": dealt([10, 20]) }));
    assert_eq!(
        (&reply["phase"], &reply["turn"]),
        (&json!("throw"), &json!(0))
    );
    let reply = act(&dealt([10, 20]), json!({ "throw": ["KS", "2H"] }));
    assert_eq!(
        (&reply["phase"], &reply["turn"]),
        (&json!("throw"), &json!(1))
    );
    let reply = act(&reply["deal"], json!({ "throw": ["QH", "QS"] }));
    assert_eq!(reply["phase"], "cut");
    let reply = ask(&json!({ "op": "cut", "deal": reply["deal"], "seed": [1, 2] }));
    assert_eq!(
        (&reply["phase"], &reply["turn"]),
        (&json!("play"), &json!(0))
    );
    assert_eq!(
        reply["left"],
        json!([["5H", "6S", "7C", "QD"], ["AH", "3S", "8C", "9D"]])
    );
}

#[test]
fn dealing_is_random_and_can_start_from_a_given_hand() {
    let deal = |seed: u32, hand: Value| {
        ask(
            &json!({ "op": "deal", "scores": [5, 6], "dealer": 0, "seed": [seed, 0], "hand": hand }),
        )
    };
    let first = deal(1, json!(null));
    assert_eq!(first["deal"], deal(1, json!(null))["deal"]);
    assert_ne!(first["deal"], deal(2, json!(null))["deal"]);
    assert_eq!(first["scores"], json!([5, 6]));
    let mine = json!(["5H", "5S", "5C", "JD", "4H", "KS"]);
    let given = deal(1, mine.clone());
    assert_eq!(given["deal"]["hands"][0], mine);
    for card in given["deal"]["hands"][1].as_array().unwrap() {
        assert!(!mine.as_array().unwrap().contains(card));
    }
}

#[test]
fn each_card_played_says_what_it_scored() {
    let reply = play_all(cut([10, 20], "4H"), "7C 8C 6S");
    assert_eq!(reply["count"], 21);
    let log = &reply["log"];
    assert_eq!(
        log[1],
        json!({ "seat": 1, "card": "8C", "count": 15, "points": 2, "for": ["fifteen"], "ends": false })
    );
    assert_eq!(log[2]["for"], json!(["a run of 3"]));
    assert_eq!(reply["scores"], json!([13, 22]));
    assert_eq!(reply["pile"], json!(["7C", "8C", "6S"]));
}

#[test]
fn a_go_is_named() {
    // 10 19 27, and the 5 can't follow... 25, 28, 29.
    let reply = play_all(cut([0, 0], "4H"), "QD 9D 5H 3S");
    let log = reply["log"].as_array().unwrap();
    assert_eq!(reply["count"], 27);
    let reply = play_all(reply["deal"].clone(), "AH");
    let last = reply["log"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["points"], &last["for"], &last["ends"]),
        (&json!(1), &json!(["go"]), &json!(true))
    );
    assert_eq!(log.len(), 4);
}

#[test]
fn counting_shows_every_part_of_every_hand() {
    let reply = play_all(cut([10, 20], "4H"), "7C 8C 6S 3S 5H AH QD 9D");
    assert_eq!(reply["phase"], "counted");
    let counts = reply["counts"].as_array().unwrap();
    assert_eq!(counts.len(), 3);
    // Five, six, seven, queen and a four: fifteens are 5+Q and 4+5+6, and a run of four.
    assert_eq!(counts[0]["seat"], 0);
    assert_eq!(counts[0]["parts"], json!([["Fifteens", 4], ["Runs", 4]]));
    assert_eq!(counts[0]["points"], 8);
    assert_eq!(counts[2]["crib"], true);
    assert_eq!(counts[2]["cards"], json!(["2H", "KS", "QH", "QS"]));
    let next = ask(&json!({ "op": "next", "deal": reply["deal"], "seed": [3, 4] }));
    assert_eq!(next["deal"]["dealer"], 0, "the deal passes");
    assert_eq!(next["scores"], reply["scores"]);
    assert_eq!(next["phase"], "throw");
}

#[test]
fn a_win_stops_the_counting() {
    let reply = play_all(cut([113, 119], "4H"), "7C");
    assert_eq!(reply["phase"], "play");
    let reply = play_all(cut([113, 119], "4H"), "7C 8C");
    assert_eq!(
        (&reply["phase"], &reply["winner"]),
        (&json!("over"), &json!(1))
    );
    assert_eq!(reply["scores"], json!([113, 121]));
    let reply = play_all(cut([113, 100], "4H"), "7C 8C 6S 3S 5H AH QD 9D");
    assert_eq!(
        (&reply["phase"], &reply["winner"]),
        (&json!("over"), &json!(0))
    );
    assert_eq!(
        reply["counts"].as_array().unwrap().len(),
        1,
        "the rest aren't counted"
    );
}

#[test]
fn a_jack_starter_can_win_the_game() {
    let reply = ask(&json!({ "op": "look", "deal": cut([50, 119], "JH") }));
    assert_eq!(
        (&reply["phase"], &reply["winner"]),
        (&json!("over"), &json!(1))
    );
    let reply = ask(&json!({ "op": "look", "deal": cut([50, 60], "JH") }));
    assert_eq!(reply["scores"], json!([50, 62]));
}

#[test]
fn a_throw_is_explained_by_its_parts() {
    let reply = ask(&json!({ "op": "advise", "deal": dealt([10, 20]), "hands": 300 }));
    let choices = reply["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 15);
    let best = &choices[0];
    assert!(best["win"].as_f64() >= choices[1]["win"].as_f64());
    assert_eq!(best["throw"].as_array().unwrap().len(), 2);
    let chances = |part: &str| -> f64 {
        best[part]["chances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_f64().unwrap())
            .sum()
    };
    assert!((chances("hand") - 1.0).abs() < 1e-6 && (chances("crib") - 1.0).abs() < 1e-6);
    assert!(best["hand"]["average"].as_f64().unwrap() > 6.0);
    assert_eq!(best["hand"]["starters"].as_array().unwrap().len(), 13);
    assert_eq!(best["my_crib"], false);
    assert_eq!(best["pegs"].as_array().unwrap().len(), 2);
}

#[test]
fn a_card_is_explained_by_the_replies() {
    let deal = cut([10, 20], "4H");
    let reply = ask(&json!({ "op": "advise", "deal": deal, "hands": 300 }));
    let choices = reply["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 4);
    let reply = &choices[0]["replies"][0];
    assert!(reply["rank"].is_string() && reply["chance"].is_f64() && reply["points"].is_u64());
}

/// Advice may use only what the player can see.
#[test]
fn advice_ignores_the_other_hand() {
    let mut deal = cut([10, 20], "4H");
    let before = ask(&json!({ "op": "advise", "deal": deal, "hands": 200 }));
    deal["hands"][1] = json!(["TH", "TS", "TC", "JD", "QH", "QS"]);
    assert_eq!(
        before,
        ask(&json!({ "op": "advise", "deal": deal, "hands": 200 }))
    );
}

#[test]
fn deals_that_cannot_happen_are_refused() {
    let mut twice = dealt([0, 0]);
    twice["hands"][1][0] = json!("5H");
    let mut unheld = cut([0, 0], "4H");
    unheld["plays"] = json!(["TH"]);
    let mut early = dealt([0, 0]);
    early["starter"] = json!("4H");
    let mut seat = dealt([0, 0]);
    seat["dealer"] = json!(2);
    for deal in [
        twice,
        unheld,
        early,
        seat,
        dealt([121, 0]),
        json!({}),
        json!(5),
    ] {
        let reply = ask(&json!({ "op": "look", "deal": deal }));
        assert!(reply["error"].is_string(), "{deal} gave {reply}");
    }
    let hand = json!(["5H", "5H", "5C", "JD", "4H", "KS"]);
    let reply =
        ask(&json!({ "op": "deal", "scores": [0, 0], "dealer": 0, "seed": [1, 1], "hand": hand }));
    assert_eq!(reply["error"], "Pick six different cards");
    let reply = act(&dealt([0, 0]), json!({ "play": "5H" }));
    assert_eq!(reply["error"], "That isn’t allowed here");
    let counted = ask(
        &json!({ "op": "advise", "hands": 1, "deal": play_all(cut([10, 20], "4H"), "7C 8C 6S 3S 5H AH QD 9D")["deal"] }),
    );
    assert_eq!(counted["error"], "Nobody has a choice to make");
}
