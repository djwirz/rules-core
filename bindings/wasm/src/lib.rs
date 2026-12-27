//! The WebAssembly binding: the same four functions as the Python binding, text in and text
//! out, under the same names (docs/core-boundary.md). All the rules live in the `crapless`
//! crate.
//!
//! There is no panic guard here. On `wasm32-unknown-unknown` a panic is a trap, which the page
//! handles by dropping the instance (ADR 0010). The core denies `unwrap`, `expect`, `panic`
//! and indexing.
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn new_game_json(settings: &str) -> String {
    crapless::new_game_json(settings)
}

#[wasm_bindgen]
pub fn apply_json(state: &str, action: &str) -> String {
    crapless::apply_json(state, action)
}

#[wasm_bindgen]
pub fn spot_options_json(state: &str, player: &str, bet: &str) -> String {
    crapless::spot_options_json(state, player, bet)
}

#[wasm_bindgen]
pub fn smallest_bet_json(state: &str, player: &str) -> String {
    crapless::smallest_bet_json(state, player)
}
