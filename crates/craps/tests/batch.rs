//! Many runs: each must be what playing it call by call through the text boundary gives, and
//! chunks, summaries and comparisons must add up (docs/craps-boundary.md).

use core_common::json::{Value, parse, write};
use craps::edge::house_edge;
use craps::{Bet, BetKind, FieldPays, Settings};
use proptest::prelude::*;

const STRATEGIES: [&str; 5] = [
    "arnold",
    "five-count",
    "iron-cross",
    "the-111",
    "three-point-molly",
];
/// The default table, and one poor and narrow enough to run short and to cut bets.
const SETTINGS: [&str; 2] = [
    "{}",
    r#"{"starting_bankroll":150,"max_bet":12,"field_pays":"pennsylvania"}"#,
];

fn strategy(name: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../strategies/");
    std::fs::read_to_string(format!("{root}{name}.json")).unwrap()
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

fn number(value: &Value) -> i64 {
    match value {
        Value::Int(n) => *n,
        _ => panic!("not a number: {value:?}"),
    }
}

fn text(value: &Value) -> &str {
    match value {
        Value::Str(s) => s,
        _ => panic!("not text: {value:?}"),
    }
}

fn ok(answer: &str) -> Value {
    let value = parse(answer).unwrap();
    assert_eq!(get(&value, "ok"), &Value::Bool(true), "{answer}");
    value
}

fn request(settings: &str, rolls: i64, seeds: &[String], curves: i64) -> String {
    let seeds: Vec<String> = seeds.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        r#"{{"settings":{settings},"rolls":{rolls},"seeds":[{}],"curves":{curves}}}"#,
        seeds.join(",")
    )
}

fn runs(name: &str, request: &str) -> Vec<Value> {
    items(get(
        &ok(&craps::batch_json(&strategy(name), request)),
        "runs",
    ))
    .to_vec()
}

fn seeds(count: u32) -> Vec<String> {
    (0..count).map(|n| format!("seed-{n}")).collect()
}

/// The house edges of craps spec §4, as fractions, written here and not asked of the core.
fn spec_edge(kind: &str, number: Option<i64>, settings: &str) -> f64 {
    match (kind, number) {
        ("pass" | "come", _) => 7.0 / 495.0,
        ("dont_pass" | "dont_come", _) => 27.0 / 1925.0,
        ("place", Some(4 | 10)) => 1.0 / 15.0,
        ("place", Some(5 | 9)) => 1.0 / 25.0,
        ("place", Some(6 | 8)) => 1.0 / 66.0,
        ("field", _) if settings.contains("pennsylvania") => 1.0 / 18.0,
        ("field", _) => 1.0 / 36.0,
        _ => 0.0,
    }
}

/// One run, played as the page plays it: one boundary call at a time.
fn by_hand(
    name: &str,
    settings: &str,
    seed: &str,
    rolls: u32,
) -> (Vec<i64>, i64, f64, &'static str) {
    let strategy = strategy(name);
    let mut state = write(get(&ok(&craps::new_table_json(settings)), "state"));
    let apply = |state: &mut String, action: &str| {
        let answer = ok(&craps::apply_json(state, action));
        *state = write(get(&answer, "state"));
        answer
    };
    apply(&mut state, r#"{"type":"join","player":"p"}"#);
    let mut memory = write(get(&ok(&craps::start_json(&strategy)), "memory"));
    let held = |state: &str| {
        let value = parse(state).unwrap();
        let bets: i64 = items(get(&value, "bets"))
            .iter()
            .map(|b| number(get(b, "amount")))
            .sum();
        bets + number(get(&items(get(&value, "seats"))[0], "bankroll"))
    };
    let mut curve = vec![held(&state)];
    let (mut total_bet, mut loss) = (0, 0.0);
    for n in 0..rolls {
        let decision = ok(&craps::decide_json(&strategy, &state, "p", &memory));
        if get(&decision, "short") != &Value::Null {
            return (curve, total_bet, loss, "short");
        }
        assert_eq!(get(&decision, "stop"), &Value::Null);
        for step in items(get(&decision, "actions")) {
            apply(&mut state, &write(get(step, "action")));
        }
        let dice = ok(&craps::throw_json(seed, n));
        let action = format!(
            r#"{{"type":"roll","player":"p","die1":{},"die2":{},"roll_number":{n}}}"#,
            number(get(&dice, "die1")),
            number(get(&dice, "die2")),
        );
        let answer = apply(&mut state, &action);
        for s in items(get(&answer, "settlements")) {
            if matches!(text(get(s, "outcome")), "win" | "lose") {
                let bet = get(s, "bet");
                let on = match get(bet, "number") {
                    Value::Int(n) => Some(*n),
                    _ => None,
                };
                let amount = number(get(s, "amount"));
                total_bet += amount;
                loss += amount as f64 * spec_edge(text(get(bet, "kind")), on, settings);
            }
        }
        let roll = write(get(&answer, "roll"));
        memory = write(get(
            &ok(&craps::observe_json(&strategy, &memory, &roll)),
            "memory",
        ));
        curve.push(held(&state));
    }
    (curve, total_bet, loss, "rolls")
}

#[test]
fn a_batch_gives_what_playing_each_run_by_hand_gives() {
    let seeds = seeds(6);
    let (mut short, mut capped) = (0, 0);
    for name in STRATEGIES {
        for settings in SETTINGS {
            let got = runs(name, &request(settings, 200, &seeds, 6));
            for (seed, run) in seeds.iter().zip(&got) {
                let at = format!("{name} {settings} {seed}");
                let (curve, total_bet, loss, ended) = by_hand(name, settings, seed, 200);
                let played: Vec<i64> = items(get(run, "curve")).iter().map(number).collect();
                assert_eq!(played, curve, "{at}");
                assert_eq!(text(get(run, "seed")), seed, "{at}");
                assert_eq!(text(get(run, "ended")), ended, "{at}");
                assert_eq!(number(get(run, "rolls")) as usize, curve.len() - 1, "{at}");
                assert_eq!(number(get(run, "start")), curve[0], "{at}");
                assert_eq!(number(get(run, "end")), *curve.last().unwrap(), "{at}");
                assert_eq!(
                    number(get(run, "high")),
                    *curve.iter().max().unwrap(),
                    "{at}"
                );
                assert_eq!(
                    number(get(run, "low")),
                    *curve.iter().min().unwrap(),
                    "{at}"
                );
                assert_eq!(number(get(run, "total_bet")), total_bet, "{at}");
                let micro = number(get(run, "expected_loss_micro")) as f64;
                assert!((micro - loss * 1e6).abs() < 1.0, "{at}: {micro} {loss}");
                short += usize::from(ended == "short");
                capped += usize::from(get(run, "capped") == &Value::Bool(true));
            }
        }
    }
    // Both ways a run can differ from a plain one were met.
    assert!(short > 0 && capped > 0, "{short} {capped}");
}

#[test]
fn chunks_join_into_the_whole() {
    let all = seeds(9);
    let whole = runs("five-count", &request("{}", 80, &all, 0));
    let joined: Vec<Value> = all
        .chunks(4)
        .flat_map(|chunk| runs("five-count", &request("{}", 80, chunk, 0)))
        .collect();
    assert_eq!(whole, joined);
}

#[test]
fn only_the_first_runs_keep_a_curve() {
    let got = runs("iron-cross", &request("{}", 10, &seeds(4), 2));
    let kept: Vec<bool> = got
        .iter()
        .map(|r| get(r, "curve") != &Value::Null)
        .collect();
    assert_eq!(kept, [true, true, false, false]);
}

fn run(seed: &str, ended: &str, end: i64) -> String {
    format!(
        r#"{{"seed":"{seed}","ended":"{ended}","rolls":1,"start":100,"end":{end},"high":100,
        "low":100,"total_bet":{end},"expected_loss_micro":0,"capped":false,"stop":null,
        "curve":null}}"#
    )
}

fn list(runs: &[(&str, &str, i64)]) -> String {
    let runs: Vec<String> = runs.iter().map(|&(s, how, end)| run(s, how, end)).collect();
    format!("[{}]", runs.join(","))
}

#[test]
fn a_summary_takes_nearest_ranks() {
    // Ten runs ending 10, 20 ... 100 and one more at 500, out of order.
    let ends = [50, 10, 500, 90, 20, 30, 100, 40, 80, 60, 70];
    let runs: Vec<(&str, &str, i64)> = ends
        .iter()
        .map(|&end| ("s", if end < 40 { "short" } else { "rolls" }, end))
        .collect();
    let summary = ok(&craps::batch_summary_json(&list(&runs)));
    assert_eq!(
        write(get(&summary, "summary")),
        concat!(
            r#"{"ahead":1,"capped":0,"end":{"max":500,"median":60,"min":10,"p10":20,"p25":30,"#,
            r#""p75":90,"p90":100,"total":1050},"expected_loss_micro":{"max":0,"median":0,"#,
            r#""min":0,"p10":0,"p25":0,"p75":0,"p90":0,"total":0},"runs":11,"short":3,"#,
            r#""stopped":0,"total_bet":{"max":500,"median":60,"min":10,"p10":20,"p25":30,"#,
            r#""p75":90,"p90":100,"total":1050}}"#
        )
    );
}

#[test]
fn a_comparison_pairs_runs_seed_by_seed() {
    let a = list(&[("x", "rolls", 120), ("y", "rolls", 90), ("z", "rolls", 100)]);
    let b = list(&[("x", "rolls", 100), ("y", "short", 95), ("z", "rolls", 100)]);
    let got = ok(&craps::compare_json(&a, &b));
    let count = |key| number(get(&got, key));
    assert_eq!(
        (count("a_ahead"), count("b_ahead"), count("level")),
        (1, 1, 1)
    );
    let difference = get(&got, "difference");
    assert_eq!(number(get(difference, "min")), -5);
    assert_eq!(number(get(difference, "max")), 20);
    assert_eq!(number(get(difference, "total")), 15);
    assert_eq!(number(get(get(&got, "b"), "short")), 1);

    // Other seeds are other dice.
    let other = list(&[("x", "rolls", 1), ("q", "rolls", 1), ("z", "rolls", 1)]);
    assert!(craps::compare_json(&a, &other).contains("malformed"));
    assert!(craps::compare_json(&a, &list(&[("x", "rolls", 1)])).contains("malformed"));
}

#[test]
fn the_same_strategy_on_the_same_dice_does_not_differ() {
    let request = request("{}", 100, &seeds(5), 0);
    let played = write(get(
        &ok(&craps::batch_json(&strategy("arnold"), &request)),
        "runs",
    ));
    let got = ok(&craps::compare_json(&played, &played));
    assert_eq!(number(get(&got, "level")), 5);
}

/// The same literals are in `bindings/craps-wasm/tests/batch.test.mjs`: WebAssembly gives the
/// native answers, expected loss included.
#[test]
fn a_pinned_batch() {
    let request = request("{}", 200, &seeds(3), 0);
    let got: Vec<[i64; 3]> = runs("three-point-molly", &request)
        .iter()
        .map(|r| ["end", "total_bet", "expected_loss_micro"].map(|key| number(get(r, key))))
        .collect();
    assert_eq!(got, PINNED);
}

const PINNED: [[i64; 3]; 3] = [
    [830, 2850, 11_454_545],
    [1055, 2400, 9_262_626],
    [1480, 2325, 8_979_798],
];

#[test]
fn the_edges_are_the_spec_fractions() {
    let settings = Settings::default();
    let mut bets = vec![
        Bet::PASS,
        Bet::DONT_PASS,
        Bet::COME,
        Bet::DONT_COME,
        Bet::FIELD,
    ];
    for n in craps::POINT_NUMBERS {
        bets.extend([BetKind::Place, BetKind::Come, BetKind::DontCome].map(|k| Bet::on(k, n)));
        bets.extend([BetKind::ComeOdds, BetKind::DontComeOdds].map(|k| Bet::on(k, n)));
    }
    for bet in bets {
        let kind = craps::wire::bet_to_value(bet);
        let want = spec_edge(text(get(&kind, "kind")), bet.number, "{}");
        let got = house_edge(&settings, bet).unwrap();
        assert!((got - want).abs() < 1e-12, "{bet:?}: {got} {want}");
    }
    let pennsylvania = Settings {
        field_pays: FieldPays::Pennsylvania,
        ..Settings::default()
    };
    assert!((house_edge(&pennsylvania, Bet::FIELD).unwrap() - 1.0 / 18.0).abs() < 1e-12);
}

#[test]
fn a_bad_request_is_refused() {
    let strategy = strategy("arnold");
    let seeds = seeds(1);
    for bad in [
        request("{}", 0, &seeds, 0),
        request("{}", 10_001, &seeds, 0),
        request("{}", 10, &seeds, -1),
        request("{}", 10, &[String::new()], 0),
        r#"{"settings":{},"rolls":10,"seeds":[]}"#.to_owned(),
    ] {
        assert!(
            craps::batch_json(&strategy, &bad).contains("malformed"),
            "{bad}"
        );
    }
    assert!(craps::batch_summary_json("[]").contains("malformed"));
}

proptest! {
    #[test]
    fn any_text_gets_an_answer(a in ".{0,200}", b in ".{0,200}") {
        for answer in [
            craps::batch_json(&a, &b),
            craps::batch_summary_json(&a),
            craps::compare_json(&a, &b),
        ] {
            prop_assert!(parse(&answer).is_ok(), "{}", answer);
        }
    }
}
