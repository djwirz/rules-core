//! The WebAssembly package the craps page loads: the craps crate's boundary, text in and text
//! out (docs/craps-boundary.md). All the rules live in the `craps` crate.
//!
//! There is no panic guard: a panic is a trap, which the page handles by dropping the instance
//! (ADR 0010). The core denies `unwrap`, `expect`, `panic` and indexing.
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn rules_version() -> u32 {
    craps::RULES_VERSION
}

#[wasm_bindgen]
pub fn new_table_json(settings: &str) -> String {
    craps::new_table_json(settings)
}

#[wasm_bindgen]
pub fn apply_json(state: &str, action: &str) -> String {
    craps::apply_json(state, action)
}

#[wasm_bindgen]
pub fn expected_loss_json(settings: &str, bet: &str, amount: u32) -> String {
    craps::expected_loss_json(settings, bet, amount)
}

#[wasm_bindgen]
pub fn spot_options_json(state: &str, player: &str, bet: &str) -> String {
    craps::spot_options_json(state, player, bet)
}

#[wasm_bindgen]
pub fn start_json(strategy: &str) -> String {
    craps::start_json(strategy)
}

#[wasm_bindgen]
pub fn observe_json(strategy: &str, memory: &str, roll: &str) -> String {
    craps::observe_json(strategy, memory, roll)
}

#[wasm_bindgen]
pub fn decide_json(strategy: &str, state: &str, player: &str, memory: &str) -> String {
    craps::decide_json(strategy, state, player, memory)
}

#[wasm_bindgen]
pub fn throw_json(seed: &str, roll_number: u32) -> String {
    craps::throw_json(seed, roll_number)
}

#[wasm_bindgen]
pub fn batch_json(strategy: &str, request: &str) -> String {
    craps::batch_json(strategy, request)
}

#[wasm_bindgen]
pub fn batch_summary_json(runs: &str) -> String {
    craps::batch_summary_json(runs)
}

#[wasm_bindgen]
pub fn compare_json(a: &str, b: &str) -> String {
    craps::compare_json(a, b)
}
