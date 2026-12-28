//! Craps rules core: pass, don't pass, come, don't come, odds taken and laid, place and field.
//! What the bets do is the craps repo's `docs/spec.md` §4; how this crate reads the points it
//! leaves open is `docs/craps.md` here.
//! Pure: no I/O, no clock, no randomness, no global state. The caller rolls the dice.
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

pub mod apply;
pub mod model;
pub mod settings;
pub mod settle;
pub mod spots;

pub use apply::{Action, Applied, apply};
pub use model::{
    Bet, BetKind, Outcome, POINT_NUMBERS, Refusal, Rejected, Rejection, Seat, Settlement,
    TableState,
};
pub use settings::{Barred, FieldPays, OddsMultiples, Settings};
pub use spots::{SpotOptions, spot_options};
