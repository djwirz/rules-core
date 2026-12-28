//! What both games' text boundaries share: the JSON reader and canonical writer, and the
//! readers that turn a value into a typed field or say what is wrong with it. Nothing about a
//! game lives here. Pure.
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

pub mod json;
pub mod read;
