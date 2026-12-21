//! The golden traces (conformance/, copied from crapless; see its PROVENANCE): fixed action
//! lists and what the Python engine did with each. The core must reproduce them exactly, text
//! for text, through the same functions a caller uses.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crapless::events::table_opened;
use crapless::json::{Value, parse, write};
use crapless::model::Rejection;
use crapless::settings::true_odds;
use crapless::{apply_json, new_game_json, wire};

fn conformance(folder: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance")
        .join(folder)
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(conformance("scenarios"))
        .expect("conformance/scenarios exists")
        .map(|entry| {
            let path = entry.expect("a directory entry").path();
            path.file_stem()
                .expect("a file name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn read(folder: &str, name: &str) -> (String, Value) {
    let text =
        fs::read_to_string(conformance(folder).join(format!("{name}.json"))).expect("a file");
    let value = parse(&text).expect("the file is valid JSON");
    (text, value)
}

fn fields(value: &Value) -> &std::collections::BTreeMap<String, Value> {
    match value {
        Value::Obj(f) => f,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn list(value: &Value) -> &Vec<Value> {
    match value {
        Value::Arr(items) => items,
        other => panic!("expected a list, got {other:?}"),
    }
}

fn text(value: &Value) -> &str {
    match value {
        Value::Str(s) => s,
        other => panic!("expected text, got {other:?}"),
    }
}

/// The trace's `state` is the table without its settings.
fn without_settings(state: &Value) -> String {
    let mut f = fields(state).clone();
    f.remove("settings");
    write(&Value::Obj(f))
}

/// What the run saw, to check coverage afterwards.
#[derive(Default)]
struct Seen {
    codes: BTreeSet<String>,
    events: BTreeSet<String>,
    outcomes: BTreeSet<String>,
    won_kinds: BTreeSet<String>,
    refusals: Vec<(String, usize, String, String)>,
}

fn run(name: &str, seen: &mut Seen) {
    let (_, scenario) = read("scenarios", name);
    let (_, trace) = read("traces", name);
    let scenario = fields(&scenario);
    let trace = fields(&trace);
    let settings = write(&scenario["settings"]);

    let opened =
        table_opened(&wire::settings_from_value(&scenario["settings"]).expect("valid settings"));
    assert_eq!(
        write(&opened.to_value()),
        write(&trace["opened"]),
        "{name}: table_opened"
    );

    let mut state = new_game_json(&settings);
    let actions = list(&scenario["actions"]);
    let steps = list(&trace["steps"]);
    assert_eq!(actions.len(), steps.len(), "{name}: one step per action");

    for (index, (action, step)) in actions.iter().zip(steps).enumerate() {
        let step = fields(step);
        assert_eq!(
            write(action),
            write(&step["action"]),
            "{name} step {index}: action"
        );
        let out = parse(&apply_json(&state, &write(action))).expect("the core answers in JSON");
        let out = fields(&out);
        let at = format!("{name} step {index}");

        if out["ok"] == Value::Bool(true) {
            assert_eq!(text(&step["result"]), "accepted", "{at}: result");
            assert_eq!(step["code"], Value::Null, "{at}: code");
            assert_eq!(
                write(&out["events"]),
                write(&step["events"]),
                "{at}: events"
            );
            assert_eq!(
                without_settings(&out["state"]),
                write(&step["state"]),
                "{at}: state"
            );
            for event in list(&out["events"]) {
                let event = fields(event);
                seen.events.insert(text(&event["type"]).to_owned());
                if text(&event["type"]) == "crapless.bet_settled" {
                    let data = fields(&event["data"]);
                    let outcome = text(&data["outcome"]).to_owned();
                    if outcome == "win" {
                        let bet = fields(&data["bet"]);
                        seen.won_kinds.insert(text(&bet["kind"]).to_owned());
                    }
                    seen.outcomes.insert(outcome);
                }
            }
            state = write(&out["state"]);
        } else {
            assert_eq!(text(&step["result"]), "rejected", "{at}: result");
            assert_eq!(text(&out["code"]), text(&step["code"]), "{at}: code");
            assert_eq!(
                write(&step["events"]),
                "[]",
                "{at}: a refusal has no events"
            );
            let before = parse(&state).expect("our own state");
            assert_eq!(
                without_settings(&before),
                write(&step["state"]),
                "{at}: state is unchanged"
            );
            seen.codes.insert(text(&out["code"]).to_owned());
            seen.refusals.push((
                name.to_owned(),
                index,
                text(&out["code"]).to_owned(),
                text(&out["reason"]).to_owned(),
            ));
        }
    }
}

#[test]
fn every_trace_is_what_the_core_does() {
    let mut seen = Seen::default();
    let names = names();
    assert_eq!(names.len(), 13, "the set is 13 scenarios");
    for name in &names {
        run(name, &mut seen);
    }

    // The set must keep covering every refusal, event, ending and winning bet kind.
    let codes: BTreeSet<String> = Rejection::ALL.iter().map(|c| c.code().to_owned()).collect();
    assert_eq!(seen.codes, codes, "every refusal code appears");
    let events: BTreeSet<String> = [
        "seat_joined",
        "seat_left",
        "bankroll_refilled",
        "pedantic_set",
        "bet_set",
        "working_set",
        "dice_rolled",
        "bet_settled",
        "point_changed",
        "shooter_changed",
    ]
    .iter()
    .map(|e| format!("crapless.{e}"))
    .collect();
    assert_eq!(
        seen.events, events,
        "every event type (but table_opened) appears"
    );
    let outcomes: BTreeSet<String> = ["win", "lose", "returned", "moved"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(seen.outcomes, outcomes, "every settlement outcome appears");
    let kinds: BTreeSet<String> = ["pass", "pass_odds", "come", "come_odds", "place"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(seen.won_kinds, kinds, "every bet kind wins somewhere");
    assert!(true_odds(6).is_some());

    // The sentences are the oracle's, word for word (ADR 0004). Golden traces compare only
    // `code`, so these come from running the Python engine on the `refusals` scenario at
    // crapless d7c5847.
    let expected = [
        (2, "bad_amount", "A bet is a whole number of chips."),
        (3, "below_minimum", "The minimum bet is 5."),
        (4, "above_maximum", "The maximum bet is 500."),
        (5, "not_enough_chips", "You do not have that many chips."),
        (6, "uneven_amount", "This bet goes in multiples of 6."),
        (7, "not_now", "Come bets wait until there is a point."),
        (8, "not_now", "Pass odds wait until there is a point."),
        (9, "no_flat_bet", "Odds need a Come bet on that number."),
        (12, "not_now", "Pass bets are made on the come-out."),
        (
            13,
            "locked",
            "That bet cannot be changed once it has a point.",
        ),
        (14, "stale_roll", "The dice have already been rolled."),
        (15, "not_shooter", "Only the shooter rolls."),
        (16, "not_seated", "You are not at this table."),
        (17, "bad_dice", "Each die shows 1 to 6."),
    ];
    let got: Vec<(usize, &str, &str)> = seen
        .refusals
        .iter()
        .filter(|(scenario, ..)| scenario == "refusals")
        .map(|(_, i, code, reason)| (*i, code.as_str(), reason.as_str()))
        .collect();
    assert_eq!(got, expected);
}

/// Each file is the canonical form of what it holds (scenario and trace alike), so a trace can
/// be compared as text and nothing in the set was written by hand.
#[test]
fn the_files_are_in_the_canonical_form() {
    for name in names() {
        for (folder, key) in [("scenarios", "actions"), ("traces", "steps")] {
            let (file, value) = read(folder, &name);
            let all = fields(&value);
            let head: String = all
                .iter()
                .filter(|(k, _)| k.as_str() != key)
                .map(|(k, v)| format!("{}:{},", write(&Value::str(k)), write(v)))
                .collect();
            let body: Vec<String> = list(&all[key]).iter().map(write).collect();
            let rendered = format!("{{{head}\"{key}\":[\n{}\n]}}\n", body.join(",\n"));
            assert_eq!(file, rendered, "{folder}/{name}");
        }
    }
}
