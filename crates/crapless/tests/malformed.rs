//! The list of input the boundary must refuse (conformance/malformed.json, copied from crapless
//! ADR 0016): each case builds its text from a base and edits, so this core and the Python
//! reference core read the same bytes, and must give the same code.

use std::fs;
use std::path::PathBuf;

use crapless::json::{Value, parse, write};
use crapless::{apply_json, new_game_json};

const JOIN_ANA: &str = r#"{"player":"ana","type":"join"}"#;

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

struct Bases {
    settings: String,
    empty_table: String,
    one_seat: String,
}

fn bases(settings: &Value) -> Bases {
    let settings = write(settings);
    let empty_table = new_game_json(&settings);
    let joined = parse(&apply_json(&empty_table, JOIN_ANA)).expect("our own answer");
    let one_seat = write(&fields(&joined)["state"]);
    Bases {
        settings,
        empty_table,
        one_seat,
    }
}

fn build(spec: &Value, bases: &Bases, name: &str) -> String {
    let spec = fields(spec);
    if let Some(t) = spec.get("text") {
        return text(t).to_owned();
    }
    let mut built = match text(&spec["base"]) {
        "settings" => bases.settings.clone(),
        "empty_table" => bases.empty_table.clone(),
        "one_seat" => bases.one_seat.clone(),
        other => panic!("{name}: no base {other}"),
    };
    for edit in list(&spec["edits"]) {
        let [old, new] = list(edit).as_slice() else {
            panic!("{name}: an edit is a pair")
        };
        assert_eq!(
            built.matches(text(old)).count(),
            1,
            "{name}: {} must occur exactly once",
            text(old)
        );
        built = built.replace(text(old), text(new));
    }
    built
}

#[test]
fn every_case_gets_its_code() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/malformed.json");
    let file = parse(&fs::read_to_string(path).expect("the file")).expect("valid JSON");
    let file = fields(&file);
    let bases = bases(&file["settings"]);
    let cases = list(&file["cases"]);
    assert!(cases.len() >= 60, "the list has its cases");

    let mut codes = std::collections::BTreeSet::new();
    for case in cases {
        let case = fields(case);
        let name = text(&case["name"]);
        let out = match text(&case["call"]) {
            "new_game_json" => new_game_json(&build(&case["settings"], &bases, name)),
            "apply_json" => apply_json(
                &build(&case["state"], &bases, name),
                &build(&case["action"], &bases, name),
            ),
            other => panic!("{name}: no call {other}"),
        };
        let out = parse(&out).expect("the core always answers in JSON");
        let out = fields(&out);
        assert_eq!(out["ok"], Value::Bool(false), "{name}: {out:?}");
        assert_eq!(text(&out["code"]), text(&case["code"]), "{name}: {out:?}");
        assert!(!text(&out["reason"]).is_empty(), "{name}: a reason");
        codes.insert(text(&case["code"]).to_owned());
    }
    let wanted: std::collections::BTreeSet<String> =
        ["malformed", "bad_settings", "bad_amount", "bad_dice"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
    assert_eq!(codes, wanted);
}
