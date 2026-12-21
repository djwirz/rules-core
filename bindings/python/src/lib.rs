//! Throwaway binding for slice 3: one function, to keep the path to Python proven.
//! The four-function binding, with a `catch_unwind` at the boundary, is slice 5.
use pyo3::prelude::*;

#[pyfunction]
fn new_game_json(settings: &str) -> String {
    crapless::new_game_json(settings)
}

#[pymodule]
fn crapless_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(new_game_json, m)?)?;
    Ok(())
}
