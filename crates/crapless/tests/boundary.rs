//! The boundary on odd and bad input: the same text as the oracle where the oracle has an
//! answer, and a refusal, never a panic, where it does not (spec §6, invariant 3).

use crapless::json::{Value, parse, write};
use crapless::{apply_json, new_game_json};

const SETTINGS: &str = r#"{"come_odds_on_come_out": false, "max_bet": 500, "min_bet": 5, "odds_multiple": 3, "pedantic_place_min": 4, "place_pays": {"10": [9, 5], "11": [11, 4], "12": [11, 2], "2": [11, 2], "3": [11, 4], "4": [9, 5], "5": [7, 5], "6": [7, 6], "8": [7, 6], "9": [7, 5]}, "starting_bankroll": 100}"#;

const EMPTY_TABLE: &str = r#"{"bets":[],"point":null,"roll_number":0,"seats":[],"settings":{"come_odds_on_come_out":false,"max_bet":500,"min_bet":5,"odds_multiple":3,"pedantic_place_min":4,"place_pays":{"10":[9,5],"11":[11,4],"12":[11,2],"2":[11,2],"3":[11,4],"4":[9,5],"5":[7,5],"6":[7,6],"8":[7,6],"9":[7,5]},"starting_bankroll":100},"shooter":null,"working":[]}"#;

fn ok(text: &str) -> bool {
    match parse(text).expect("the core always answers in JSON") {
        Value::Obj(f) => f.get("ok") == Some(&Value::Bool(true)),
        _ => false,
    }
}

fn code(text: &str) -> String {
    match parse(text).expect("the core always answers in JSON") {
        Value::Obj(f) => match f.get("code") {
            Some(Value::Str(s)) => s.clone(),
            other => panic!("no code in {text}: {other:?}"),
        },
        other => panic!("not an object: {other:?}"),
    }
}

#[test]
fn a_new_table_is_the_oracles_text() {
    assert_eq!(new_game_json(SETTINGS), EMPTY_TABLE);
}

#[test]
fn a_seat_id_with_non_ascii_astral_delete_quote_and_slash_is_written_as_the_oracle_writes_it() {
    let action = r#"{"type":"join","player":"zo\u00eb\ud83d\ude00\u007f\"\\/"}"#;
    let expected = r#"{"events":[{"data":{"bankroll":100,"seat":"zo\u00eb\ud83d\ude00\u007f\"\\/"},"type":"crapless.seat_joined","v":1},{"data":{"from":null,"to":"zo\u00eb\ud83d\ude00\u007f\"\\/"},"type":"crapless.shooter_changed","v":1}],"ok":true,"state":{"bets":[],"point":null,"roll_number":0,"seats":[{"bankroll":100,"pedantic":false,"player":"zo\u00eb\ud83d\ude00\u007f\"\\/"}],"settings":{"come_odds_on_come_out":false,"max_bet":500,"min_bet":5,"odds_multiple":3,"pedantic_place_min":4,"place_pays":{"10":[9,5],"11":[11,4],"12":[11,2],"2":[11,2],"3":[11,4],"4":[9,5],"5":[7,5],"6":[7,6],"8":[7,6],"9":[7,5]},"starting_bankroll":100},"shooter":"zo\u00eb\ud83d\ude00\u007f\"\\/","working":[]}}"#;
    assert_eq!(apply_json(EMPTY_TABLE, action), expected);
}

#[test]
fn an_empty_seat_id_counts_as_no_shooter_as_in_the_oracle() {
    let first = apply_json(EMPTY_TABLE, r#"{"type":"join","player":""}"#);
    let Value::Obj(f) = parse(&first).unwrap() else {
        panic!("not an object")
    };
    let second = apply_json(&write(&f["state"]), r#"{"type":"join","player":"a"}"#);
    assert!(second.contains(r#"{"from":"","to":"a"}"#), "{second}");
}

#[test]
fn a_float_string_bool_or_null_amount_is_bad_amount_not_a_crash() {
    let with_ana = apply_json(EMPTY_TABLE, r#"{"type":"join","player":"ana"}"#);
    let Value::Obj(f) = parse(&with_ana).unwrap() else {
        panic!("not an object")
    };
    let state = write(&f["state"]);
    for amount in ["5.0", "\"5\"", "true", "null", "-5", "[5]"] {
        let action = format!(
            r#"{{"type":"set_bet","player":"ana","bet":{{"kind":"pass","number":null}},"amount":{amount},"roll_number":0}}"#
        );
        assert_eq!(code(&apply_json(&state, &action)), "bad_amount", "{amount}");
    }
    for die in ["1.0", "\"3\"", "true", "null", "0", "7"] {
        let action =
            format!(r#"{{"type":"roll","player":"ana","die1":{die},"die2":3,"roll_number":0}}"#);
        assert_eq!(code(&apply_json(&state, &action)), "bad_dice", "{die}");
    }
}

#[test]
fn input_that_is_not_the_right_shape_is_malformed() {
    let table = EMPTY_TABLE;
    let join = r#"{"type":"join","player":"ana"}"#;
    let set_bet = |bet: &str| {
        format!(r#"{{"type":"set_bet","player":"a","bet":{bet},"amount":5,"roll_number":0}}"#)
    };
    let pass_dice =
        |roll: &str| format!(r#"{{"type":"pass_dice","player":"a","roll_number":{roll}}}"#);
    let tweak = |from: &str, to: &str| table.replace(from, to);
    let cases: Vec<(String, String)> = vec![
        ("".into(), join.into()),
        ("{".into(), join.into()),
        ("[]".into(), join.into()),
        ("null".into(), join.into()),
        (table.into(), "".into()),
        (table.into(), "[1,2".into()),
        (table.into(), "{}".into()),
        (table.into(), r#"{"type":"fly","player":"ana"}"#.into()),
        (table.into(), r#"{"type":"join"}"#.into()),
        (table.into(), r#"{"type":"join","player":7}"#.into()),
        (
            table.into(),
            r#"{"type":"join","player":"a","extra":1}"#.into(),
        ),
        (
            table.into(),
            r#"{"type":"join","player":"a","player":"b"}"#.into(),
        ),
        (
            table.into(),
            r#"{"type":"set_pedantic","player":"a","on":1}"#.into(),
        ),
        (table.into(), pass_dice("9007199254740992")),
        (table.into(), pass_dice("1e400")),
        (table.into(), pass_dice("99999999999999999999999")),
        (table.into(), set_bet(r#"{"kind":"pass","number":6}"#)),
        (table.into(), set_bet(r#"{"kind":"place"}"#)),
        (r#"{"seats":[]}"#.into(), join.into()),
        (tweak("\"seats\":[]", "\"seats\":{}"), join.into()),
        (
            tweak("\"roll_number\":0", "\"roll_number\":0,\"roll_number\":0"),
            join.into(),
        ),
        (tweak("\"point\":null", "\"point\":7"), join.into()),
        (tweak("\"min_bet\":5", "\"min_bet\":0"), join.into()),
        (
            tweak("\"max_bet\":500", "\"max_bet\":2000000000"),
            join.into(),
        ),
        (tweak("[11,2],\"3\"", "[11,0],\"3\""), join.into()),
        (
            tweak("\"working\":[]", "\"working\":[[\"ghost\",6]]"),
            join.into(),
        ),
    ];
    for (state, action) in cases {
        let out = apply_json(&state, &action);
        assert!(!ok(&out), "{state} / {action} -> {out}");
        assert_eq!(code(&out), "malformed", "{state} / {action} -> {out}");
    }
}

#[test]
fn settings_that_break_a_limit_are_bad_settings_and_the_rest_are_malformed() {
    let too_low_a_maximum = SETTINGS.replace("\"min_bet\": 5", "\"min_bet\": 600");
    assert_eq!(code(&new_game_json(&too_low_a_maximum)), "bad_settings");
    for settings in ["", "{}", "[]", "5"] {
        assert_eq!(code(&new_game_json(settings)), "malformed", "{settings}");
    }
}

#[test]
fn every_prefix_and_every_swapped_value_of_valid_input_gets_a_refusal_not_a_panic() {
    let joined = apply_json(EMPTY_TABLE, r#"{"type":"join","player":"ana"}"#);
    let Value::Obj(f) = parse(&joined).unwrap() else {
        panic!("not an object")
    };
    let state = write(&f["state"]);
    let action = r#"{"type":"set_bet","player":"ana","bet":{"kind":"pass","number":null},"amount":10,"roll_number":0}"#;
    assert!(ok(&apply_json(&state, action)));

    for end in 0..action.len() {
        if action.is_char_boundary(end) {
            let out = apply_json(&state, &action[..end]);
            assert!(!ok(&out), "{}", &action[..end]);
        }
    }
    for end in 0..state.len() {
        if state.is_char_boundary(end) {
            let out = apply_json(&state[..end], action);
            assert!(!ok(&out), "{}", &state[..end]);
        }
    }
    for end in 0..SETTINGS.len() {
        if SETTINGS.is_char_boundary(end) {
            let out = new_game_json(&SETTINGS[..end]);
            assert_eq!(code(&out), "malformed");
        }
    }
    // Every value of the state in turn becomes something of the wrong type.
    for junk in ["null", "true", "\"x\"", "[]", "{}", "-1", "1.5"] {
        let mut at = 0;
        while let Some(found) = state[at..].find(':') {
            let start = at + found + 1;
            let rest = &state[start..];
            let end = rest.find([',', '}']).unwrap_or(rest.len());
            let swapped = format!("{}{junk}{}", &state[..start], &state[start + end..]);
            let _ = apply_json(&swapped, action);
            at = start;
        }
    }
}
