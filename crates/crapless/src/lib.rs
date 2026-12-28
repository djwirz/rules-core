//! Crapless rules core: a port of the Python engine, held to it by golden traces.
//! Pure: no I/O, no clock, no randomness, no global state. The caller rolls the dice.
//!
//! The four boundary functions (docs/spec.md §5): `new_game_json`, `apply_json`,
//! `spot_options_json` and `smallest_bet_json`.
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
pub mod model;
pub mod settings;
pub mod settle;
pub mod spots;
pub mod wire;

/// Shared with craps; re-exported so the paths here stay as they were.
pub use core_common::json;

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

/// What a player may do with one spot: `{"ok": true, "options": {…}}` or a refusal.
pub fn spot_options_json(state: &str, player: &str, bet: &str) -> String {
    let run = || -> Result<String, Refusal> {
        let table = wire::state_from_value(&parse(state)?)?;
        let bet = wire::bet_from_value(&parse(bet)?)?;
        let options = spots::spot_options(&table, player, &bet)?;
        Ok(write(&Value::obj([
            ("ok", Value::Bool(true)),
            ("options", wire::spot_options_to_value(&options)),
        ])))
    };
    run().unwrap_or_else(|refusal| refusal_text(&refusal))
}

/// The least this player may put on any spot before multiples, as an integer; a refusal object
/// for a state that is not well formed. A player with no seat gets the table minimum.
pub fn smallest_bet_json(state: &str, player: &str) -> String {
    let run = || -> Result<String, Refusal> {
        let table = wire::state_from_value(&parse(state)?)?;
        Ok(spots::smallest_bet(&table, player).to_string())
    };
    run().unwrap_or_else(|refusal| refusal_text(&refusal))
}
