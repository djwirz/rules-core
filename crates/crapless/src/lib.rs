//! Crapless rules core: a port of the Python engine, held to it by golden traces.
//! Pure: no I/O, no clock, no randomness, no global state. The caller rolls the dice.
//!
//! Slice 3 has the first two boundary functions, `new_game_json` and `apply_json`.
//! `spot_options_json` and `smallest_bet_json` come in slice 4.
#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod actions;
pub mod apply;
pub mod events;
pub mod json;
pub mod model;
pub mod settings;
pub mod settle;
pub mod spots;
pub mod wire;

use json::{Value, write};
use model::{Refusal, TableState};

fn refusal_text(refusal: &Refusal) -> String {
    let (code, reason) = match refusal {
        Refusal::Rule(rejected) => (rejected.code.code(), rejected.reason.as_str()),
        Refusal::Malformed(reason) => ("malformed", reason.as_str()),
        Refusal::BadSettings(reason) => ("bad_settings", reason.as_str()),
    };
    write(&Value::obj([
        ("ok", Value::Bool(false)),
        ("code", Value::str(code)),
        ("reason", Value::str(reason)),
    ]))
}

fn parse(text: &str) -> Result<Value, Refusal> {
    json::parse(text).map_err(Refusal::malformed)
}

/// A new table: the canonical state, settings included, or a refusal.
pub fn new_game_json(settings: &str) -> String {
    let made = parse(settings)
        .and_then(|value| wire::settings_from_value(&value))
        .map(|settings| write(&wire::state_to_value(&TableState::new(settings))));
    made.unwrap_or_else(|refusal| refusal_text(&refusal))
}

/// One action on a state: `{"ok": true, "state", "events"}` or `{"ok": false, "code", "reason"}`.
pub fn apply_json(state: &str, action: &str) -> String {
    let run = || -> Result<String, Refusal> {
        let before = wire::state_from_value(&parse(state)?)?;
        let action = wire::action_from_value(&parse(action)?)?;
        let applied = apply::apply(&before, &action)?;
        let events = events::derive_events(&before, &action, &applied)?;
        Ok(write(&Value::obj([
            ("ok", Value::Bool(true)),
            ("state", wire::state_to_value(&applied.state)),
            (
                "events",
                Value::Arr(events.iter().map(events::Event::to_value).collect()),
            ),
        ])))
    };
    run().unwrap_or_else(|refusal| refusal_text(&refusal))
}
