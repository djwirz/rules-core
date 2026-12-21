//! Crapless rules core. Pure: no I/O, no clock, no randomness, no global state.
//! Slice 2 placeholder: one function to prove the path to Python. No game logic yet.
#![forbid(unsafe_code)]

/// Throwaway: stands in for `new_game_json` until slice 3.
pub fn hello_json() -> String {
    String::from("{\"core\":\"crapless\",\"slice\":2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_is_canonical_json_text() {
        assert_eq!(hello_json(), "{\"core\":\"crapless\",\"slice\":2}");
    }
}
