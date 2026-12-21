//! Throwaway binding for slice 2. Real functions arrive in slice 5.
use pyo3::prelude::*;

#[pyfunction]
fn new_game_json() -> String {
    crapless::hello_json()
}

#[pymodule]
fn crapless_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(new_game_json, m)?)?;
    Ok(())
}
