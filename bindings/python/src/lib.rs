//! The Python binding: four functions, text in and text out, named as the oracle's boundary
//! names them (crapless `docs/core-boundary.md`). All the rules live in the `crapless` crate.
//!
//! Every call runs inside `guarded`: a panic that escaped the core (it should not; the core
//! denies `unwrap`, `expect`, `panic` and indexing) becomes a `malformed` answer and a line on
//! stderr, never a crashed server. That is the last line of defence, not the plan (spec §13),
//! and it relies on panics unwinding, so the workspace never sets `panic = "abort"`.
use std::panic::{AssertUnwindSafe, catch_unwind};

use pyo3::prelude::*;

/// Run one boundary call, turning a panic into a refusal.
pub fn guarded(name: &str, call: impl FnOnce() -> String) -> String {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_else(|_| {
        eprintln!("crapless_core: internal error in {name}; answered malformed");
        r#"{"code":"malformed","ok":false,"reason":"internal error"}"#.to_owned()
    })
}

#[pyfunction]
fn new_game_json(py: Python<'_>, settings: &str) -> String {
    py.detach(|| guarded("new_game_json", || crapless::new_game_json(settings)))
}

#[pyfunction]
fn apply_json(py: Python<'_>, state: &str, action: &str) -> String {
    py.detach(|| guarded("apply_json", || crapless::apply_json(state, action)))
}

#[pyfunction]
fn spot_options_json(py: Python<'_>, state: &str, player: &str, bet: &str) -> String {
    py.detach(|| {
        guarded("spot_options_json", || {
            crapless::spot_options_json(state, player, bet)
        })
    })
}

#[pyfunction]
fn smallest_bet_json(py: Python<'_>, state: &str, player: &str) -> String {
    py.detach(|| {
        guarded("smallest_bet_json", || {
            crapless::smallest_bet_json(state, player)
        })
    })
}

#[pymodule]
fn crapless_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(new_game_json, m)?)?;
    m.add_function(wrap_pyfunction!(apply_json, m)?)?;
    m.add_function(wrap_pyfunction!(spot_options_json, m)?)?;
    m.add_function(wrap_pyfunction!(smallest_bet_json, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::guarded;

    #[test]
    fn a_panic_becomes_malformed() {
        let out = guarded("test", || panic!("boom"));
        assert_eq!(
            out,
            r#"{"code":"malformed","ok":false,"reason":"internal error"}"#
        );
    }

    #[test]
    fn a_normal_answer_passes_through() {
        assert_eq!(guarded("test", || "ok".to_owned()), "ok");
    }
}
