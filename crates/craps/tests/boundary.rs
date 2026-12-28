//! What the dice lists do not reach: the dice themselves, `decide`'s refusals, the strict
//! reading of a strategy, random text, and long seeded runs of the five strategies.

use core_common::json::{Value, parse, write};
use proptest::prelude::*;

const STRATEGIES: [&str; 5] = [
    "arnold",
    "five-count",
    "iron-cross",
    "the-111",
    "three-point-molly",
];

fn strategy(name: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../strategies/");
    std::fs::read_to_string(format!("{root}{name}.json")).unwrap()
}

fn get(value: &Value, key: &str) -> Value {
    match value {
        Value::Obj(fields) => fields
            .get(key)
            .cloned()
            .unwrap_or_else(|| panic!("no {key}")),
        _ => panic!("not an object: {value:?}"),
    }
}

fn items(value: &Value) -> Vec<Value> {
    match value {
        Value::Arr(items) => items.clone(),
        _ => panic!("not a list"),
    }
}

fn number(value: &Value) -> i64 {
    match value {
        Value::Int(n) => *n,
        _ => panic!("not a number: {value:?}"),
    }
}

fn answer(text: &str) -> Value {
    parse(text).unwrap()
}

fn code(text: &str) -> String {
    match get(&answer(text), "code") {
        Value::Str(code) => code,
        other => panic!("{other:?}"),
    }
}

fn seated(settings: &str) -> String {
    let made = answer(&craps::new_table_json(settings));
    let state = write(&get(&made, "state"));
    let joined = answer(&craps::apply_json(
        &state,
        r#"{"type":"join","player":"p"}"#,
    ));
    write(&get(&joined, "state"))
}

fn act(state: &str, action: &str) -> String {
    let done = answer(&craps::apply_json(state, action));
    write(&get(&done, "state"))
}

fn roll(state: &str, die1: i64, die2: i64) -> String {
    let n = number(&get(&answer(state), "roll_number"));
    act(
        state,
        &format!(r#"{{"type":"roll","player":"p","die1":{die1},"die2":{die2},"roll_number":{n}}}"#),
    )
}

/// The throws a seed gives are part of what a saved run means: a change here is a new
/// `RULES_VERSION`.
#[test]
fn a_seed_gives_these_dice() {
    let throws: Vec<String> = (0..8).map(|n| craps::throw_json("craps", n)).collect();
    let faces: Vec<(i64, i64)> = throws
        .iter()
        .map(|t| {
            let t = answer(t);
            (number(&get(&t, "die1")), number(&get(&t, "die2")))
        })
        .collect();
    assert_eq!(faces, PINNED);
    assert_eq!(
        craps::throw_json("craps", 3),
        throws[3],
        "read in any order"
    );
    assert_ne!(
        (0..8)
            .map(|n| craps::throw_json("crap", n))
            .collect::<Vec<_>>(),
        throws
    );
    assert_eq!(code(&craps::throw_json("", 0)), "malformed");
}

const PINNED: [(i64, i64); 8] = [
    (3, 2),
    (3, 2),
    (6, 4),
    (5, 4),
    (3, 1),
    (4, 1),
    (4, 6),
    (5, 6),
];

#[test]
fn a_maximum_the_rounding_passes_is_bet_at_the_most_under_it() {
    // A minimum of 55 scales The 111 by 11: 30 chips is 330, 48 is 528, over 500.
    let state = seated(r#"{"min_bet":55,"starting_bankroll":10000}"#);
    let state = roll(&state, 2, 2);
    let decided = answer(&craps::decide_json(
        &strategy("the-111"),
        &state,
        "p",
        r#"{"hits":1}"#,
    ));
    let capped: Vec<(i64, i64)> = items(&get(&decided, "capped"))
        .iter()
        .map(|c| (number(&get(c, "asked")), number(&get(c, "amount"))))
        .collect();
    assert_eq!(capped, [(528, 498), (528, 498)]);
    assert_eq!(get(&decided, "stop"), Value::Null);
}

#[test]
fn a_bet_the_rules_refuse_stops_with_no_actions() {
    // Wants the line while there is a point, which no shipped strategy does.
    let wrong = r#"{"format":1,"id":"x","version":1,"name":"x","sources":[],"choices":[],
        "counters":{},"observe":[],"rules":[{"when":{"point":"on"},"want":[
        {"spot":"field","amount":{"units":1}},{"spot":"pass","amount":{"units":1}}],"why":"w"}]}"#;
    let state = roll(&seated("{}"), 3, 3);
    let decided = answer(&craps::decide_json(wrong, &state, "p", "{}"));
    assert_eq!(items(&get(&decided, "actions")), []);
    assert_eq!(get(&get(&decided, "stop"), "code"), Value::str("not_now"));
    assert_eq!(get(&decided, "short"), Value::Null);
}

#[test]
fn a_strategy_is_read_strictly() {
    let good = strategy("five-count");
    assert_eq!(
        get(&answer(&craps::start_json(&good)), "ok"),
        Value::Bool(true)
    );
    for (from, to) in [
        (r#""format": 1"#, r#""format": 2"#),
        (r#""covered""#, r#""colour""#),
        (r#""spot": "come""#, r#""spot": "buy""#),
        (r#""amount": "full""#, r#""amount": "half""#),
        (r#""counters": { "count": 0 }"#, r#""counters": {}"#),
        (r#""units": 1"#, r#""chips": 1"#),
        (r#""on": "each", "#, ""),
    ] {
        assert!(good.contains(from), "{from}");
        let bad = good.replacen(from, to, 1);
        assert_eq!(
            code(&craps::start_json(&bad)),
            "malformed",
            "{from} -> {to}"
        );
    }
}

/// Play `rolls` throws of a seed. Returns whether it stayed funded.
fn play(name: &str, seed: &str, rolls: u32, settings: &str) -> Result<bool, String> {
    let strategy = strategy(name);
    let mut state = seated(settings);
    let mut memory = write(&get(&answer(&craps::start_json(&strategy)), "memory"));
    for n in 0..rolls {
        let decided = answer(&craps::decide_json(&strategy, &state, "p", &memory));
        if get(&decided, "stop") != Value::Null {
            return Err(write(&decided));
        }
        if get(&decided, "short") != Value::Null {
            return Ok(false);
        }
        for step in items(&get(&decided, "actions")) {
            let done = answer(&craps::apply_json(&state, &write(&get(&step, "action"))));
            if get(&done, "ok") != Value::Bool(true) {
                return Err(write(&done));
            }
            state = write(&get(&done, "state"));
        }
        let dice = answer(&craps::throw_json(seed, n));
        let action = format!(
            r#"{{"type":"roll","player":"p","die1":{},"die2":{},"roll_number":{n}}}"#,
            number(&get(&dice, "die1")),
            number(&get(&dice, "die2")),
        );
        let done = answer(&craps::apply_json(&state, &action));
        state = write(&get(&done, "state"));
        let seen = craps::observe_json(&strategy, &memory, &write(&get(&done, "roll")));
        memory = write(&get(&answer(&seen), "memory"));
    }
    Ok(true)
}

/// The run `docs/strategies.md` asks for: every bet the five ask for is allowed, and how often
/// 200 rolls from 1000 at a minimum of 5 runs short. Run with
/// `cargo test --release -p craps --test boundary -- --ignored --nocapture`.
#[test]
#[ignore = "thousands of sessions; run by hand for docs/craps.md"]
fn how_often_the_five_run_short() {
    const SESSIONS: u32 = 3000;
    for name in STRATEGIES {
        let short = (0..SESSIONS)
            .filter(|s| !play(name, &format!("session {s}"), 200, "{}").unwrap())
            .count();
        println!("{name}: {short} of {SESSIONS} sessions ran short");
    }
}

#[test]
fn the_five_only_ever_ask_for_allowed_bets() {
    for name in STRATEGIES {
        for settings in [
            "{}",
            r#"{"min_bet":7,"starting_bankroll":100000}"#,
            r#"{"min_bet":100,"starting_bankroll":100000}"#,
            r#"{"min_bet":498,"starting_bankroll":100000}"#,
        ] {
            for seed in ["a", "b", "c"] {
                play(name, seed, 120, settings)
                    .unwrap_or_else(|e| panic!("{name} {settings}: {e}"));
            }
        }
    }
}

proptest! {
    /// Text that is not what a function wants is refused, never a panic.
    #[test]
    fn random_text_never_panics(a in "\\PC{0,200}", b in "[\\[\\]{}\":,0-9a-z_ ]{0,200}") {
        let good = strategy("the-111");
        let state = seated("{}");
        for text in [&a, &b] {
            for out in [
                craps::new_table_json(text),
                craps::apply_json(text, text),
                craps::apply_json(&state, text),
                craps::spot_options_json(&state, "p", text),
                craps::start_json(text),
                craps::observe_json(&good, text, text),
                craps::observe_json(&good, r#"{"hits":0}"#, text),
                craps::decide_json(&good, &state, text, text),
                craps::throw_json(text, 0),
            ] {
                prop_assert!(parse(&out).is_ok(), "{out}");
            }
        }
    }
}

/// bindings/craps-wasm/tests/bets.test.mjs holds the package to the same numbers.
#[test]
fn buy_and_lay_through_the_boundary() {
    let loss = |settings: &str, kind: &str, amount: u32| {
        let bet = format!("{{\"kind\":\"{kind}\",\"number\":4}}");
        number(&get(
            &answer(&craps::expected_loss_json(settings, &bet, amount)),
            "expected_loss_micro",
        ))
    };
    assert_eq!(loss("{}", "buy", 20), 1_000_000);
    assert_eq!(loss("{}", "lay", 40), 1_000_000);
    let on_win = r#"{"commission":"on_win"}"#;
    assert_eq!(loss(on_win, "buy", 20), 333_333);
    assert_eq!(loss(on_win, "lay", 40), 666_667);
    // Rounded down: 39 pays the commission of 20.
    assert_eq!(loss("{}", "buy", 39), 1_000_000);
    assert_eq!(
        code(&craps::expected_loss_json(
            "{}",
            r#"{"kind":"lay","number":4}"#,
            3
        )),
        "malformed"
    );

    let state = seated("{}");
    let placed = craps::apply_json(
        &state,
        r#"{"type":"set_bet","player":"p","bet":{"kind":"buy","number":4},"amount":40,"roll_number":0}"#,
    );
    assert_eq!(number(&get(&answer(&placed), "commission")), 2);
}

/// Hardways and one-roll bets by their boundary names, and dice that decide them.
#[test]
fn hardways_and_one_roll_bets_through_the_boundary() {
    let mut state = seated("{}");
    for (kind, number) in [("hardway", "8"), ("eleven", "null"), ("any_craps", "null")] {
        state = act(
            &state,
            &format!(
                "{{\"type\":\"set_bet\",\"player\":\"p\",\"bet\":{{\"kind\":\"{kind}\",\"number\":{number}}},\"amount\":10,\"roll_number\":0}}"
            ),
        );
    }
    let thrown = craps::apply_json(
        &state,
        r#"{"type":"roll","player":"p","die1":4,"die2":4,"roll_number":0}"#,
    );
    let paid: Vec<i64> = items(&get(&answer(&thrown), "settlements"))
        .iter()
        .map(|s| number(&get(s, "paid")))
        .collect();
    assert_eq!(paid, [90, 0, 0]);
}
