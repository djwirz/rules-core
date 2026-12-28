//! The craps repo's hand-worked dice lists (`strategies/`), played through the text boundary:
//! `decide`, the actions, the throw, then `observe`. `bindings/craps-wasm` runs the same lists
//! against the built package.

use std::collections::BTreeMap;

use core_common::json::{Value, parse, write};

const CASES: [&str; 7] = [
    "arnold",
    "five-count",
    "iron-cross",
    "the-111",
    "the-111-capped",
    "the-111-short",
    "three-point-molly",
];

fn file(path: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../strategies/");
    std::fs::read_to_string(format!("{root}{path}")).unwrap()
}

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    match value {
        Value::Obj(fields) => fields.get(key).unwrap_or_else(|| panic!("no {key}")),
        _ => panic!("not an object: {value:?}"),
    }
}

fn items(value: &Value) -> &[Value] {
    match value {
        Value::Arr(items) => items,
        _ => panic!("not a list"),
    }
}

fn fields(value: &Value) -> &BTreeMap<String, Value> {
    match value {
        Value::Obj(fields) => fields,
        _ => panic!("not an object"),
    }
}

fn text(value: &Value) -> &str {
    match value {
        Value::Str(s) => s,
        _ => panic!("not text"),
    }
}

fn number(value: &Value) -> i64 {
    match value {
        Value::Int(n) => *n,
        _ => panic!("not a number: {value:?}"),
    }
}

/// An accepted answer.
fn ok(text: &str) -> Value {
    let value = parse(text).unwrap();
    assert_eq!(get(&value, "ok"), &Value::Bool(true), "{text}");
    value
}

/// The case files' name for a spot: `pass`, `pass_6`, `come_odds_8`, `field`. Line bets take
/// the point as their number there.
fn key(bet: &Value, point: Option<i64>) -> String {
    let kind = text(get(bet, "kind"));
    let number = match get(bet, "number") {
        Value::Int(n) => Some(*n),
        _ if kind.starts_with("pass") || kind.starts_with("dont_pass") => point,
        _ => None,
    };
    number.map_or(kind.to_owned(), |n| format!("{kind}_{n}"))
}

fn point_of(state: &Value) -> Option<i64> {
    match get(state, "point") {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

fn bets(state: &Value) -> Value {
    let point = point_of(state);
    Value::Obj(
        items(get(state, "bets"))
            .iter()
            .map(|b| (key(get(b, "bet"), point), get(b, "amount").clone()))
            .collect(),
    )
}

fn bankroll(state: &Value) -> i64 {
    number(get(&items(get(state, "seats"))[0], "bankroll"))
}

struct Run {
    strategy: String,
    state: Value,
    memory: Value,
}

impl Run {
    fn apply(&mut self, action: &str) -> Value {
        let answer = ok(&craps::apply_json(&write(&self.state), action));
        self.state = get(&answer, "state").clone();
        answer
    }

    /// Decide and put the bets up, checking `capped` and `short` against the case's row.
    fn decide(&mut self, at: &str, want: &Value) {
        let mut answer = self.ask();
        if let Some(short) = fields(want).get("short") {
            assert_eq!(items(get(&answer, "actions")), [], "{at}: all or nothing");
            let got = get(&answer, "short");
            let point = point_of(&self.state);
            let got = Value::obj([
                ("bet", Value::Str(key(get(got, "bet"), point))),
                ("needed", get(got, "needed").clone()),
                ("bankroll", get(got, "bankroll").clone()),
            ]);
            assert_eq!(&got, short, "{at}: short");
            let before = bankroll(&self.state);
            self.apply(r#"{"type":"refill","player":"p"}"#);
            assert_eq!(
                bankroll(&self.state) - before,
                number(get(want, "added")),
                "{at}: added"
            );
            answer = self.ask();
        }
        assert_eq!(get(&answer, "short"), &Value::Null, "{at}");
        assert_eq!(get(&answer, "stop"), &Value::Null, "{at}");
        let point = point_of(&self.state);
        let capped = items(get(&answer, "capped"))
            .iter()
            .map(|c| (key(get(c, "bet"), point), get(c, "asked").clone()));
        let none = Value::Obj(BTreeMap::new());
        assert_eq!(
            &Value::Obj(capped.collect()),
            fields(want).get("capped").unwrap_or(&none),
            "{at}: capped"
        );
        for step in items(get(&answer, "actions")) {
            self.apply(&write(get(step, "action")));
        }
    }

    fn ask(&self) -> Value {
        ok(&craps::decide_json(
            &self.strategy,
            &write(&self.state),
            "p",
            &write(&self.memory),
        ))
    }
}

fn play(name: &str) {
    let case = parse(&file(&format!("tests/{name}.json"))).unwrap();
    let strategy = file(&format!("{}.json", text(get(&case, "strategy"))));
    let settings = get(&case, "settings");
    assert_eq!(text(get(settings, "odds")), "3-4-5x");
    assert_eq!(text(get(settings, "field")), "las_vegas");
    let table = ok(&craps::new_table_json(&format!(
        r#"{{"min_bet":{},"max_bet":{},"starting_bankroll":{}}}"#,
        number(get(settings, "minimum")),
        number(get(settings, "maximum")),
        number(get(settings, "bankroll")),
    )));
    let memory = ok(&craps::start_json(&strategy));
    let mut run = Run {
        strategy,
        state: get(&table, "state").clone(),
        memory: get(&memory, "memory").clone(),
    };
    run.apply(r#"{"type":"join","player":"p"}"#);

    for (i, want) in items(get(&case, "rolls")).iter().enumerate() {
        let at = format!("{name}, roll {}", i + 1);
        run.decide(&at, want);
        assert_eq!(&bets(&run.state), get(want, "bets"), "{at}: bets");
        assert_eq!(
            bankroll(&run.state),
            number(get(want, "bankroll_at_throw")),
            "{at}: bankroll at the throw"
        );

        let dice = items(get(want, "dice"));
        let (die1, die2) = (number(&dice[0]), number(&dice[1]));
        let before = point_of(&run.state);
        let roll_number = number(get(&run.state, "roll_number"));
        let answer = run.apply(&format!(
            r#"{{"type":"roll","player":"p","die1":{die1},"die2":{die2},"roll_number":{roll_number}}}"#
        ));

        let results = items(get(&answer, "settlements")).iter().map(|s| {
            let bet = get(s, "bet");
            let result = match text(get(s, "outcome")) {
                "win" => Value::obj([("win", get(s, "paid").clone())]),
                "lose" => Value::obj([("lose", get(s, "amount").clone())]),
                "moved" => {
                    let to = format!("{}_{}", text(get(bet, "kind")), die1 + die2);
                    Value::obj([("move", Value::Str(to))])
                }
                // A line bet that goes to the point has not been settled, so it is not listed.
                other => Value::str(other),
            };
            (key(bet, before), result)
        });
        let mut results: BTreeMap<String, Value> = results.collect();
        // The cases list a Pass bet taking a point as a move; the core only sets the point.
        let after = point_of(&run.state);
        if let (None, Some(point)) = (before, after)
            && fields(get(want, "bets")).contains_key("pass")
        {
            let to = Value::Str(format!("pass_{point}"));
            results.insert("pass".to_owned(), Value::obj([("move", to)]));
        }
        assert_eq!(&Value::Obj(results), get(want, "results"), "{at}: results");
        assert_eq!(&bets(&run.state), get(want, "left"), "{at}: left");
        assert_eq!(
            bankroll(&run.state),
            number(get(want, "bankroll")),
            "{at}: bankroll"
        );
        assert_eq!(&Value::opt_int(after), get(want, "point"), "{at}: point");

        let seen = ok(&craps::observe_json(
            &run.strategy,
            &write(&run.memory),
            &write(get(&answer, "roll")),
        ));
        run.memory = get(&seen, "memory").clone();
        if let Some(counters) = fields(want).get("counters") {
            assert_eq!(&run.memory, counters, "{at}: counters");
        }
    }

    let next = get(&case, "next");
    run.decide(&format!("{name}, after the last roll"), next);
    assert_eq!(&bets(&run.state), get(next, "bets"), "{name}: next bets");
    assert_eq!(
        bankroll(&run.state),
        number(get(next, "bankroll_at_throw")),
        "{name}: next bankroll"
    );
}

#[test]
fn every_case_plays_out_as_written() {
    for name in CASES {
        play(name);
    }
}
