//! Craps core: pass, don't pass, come, don't come, odds taken and laid, place, field, buy and lay, hardways
//! and the one-roll bets;
//! strategies (`observe` and `decide`), seeded dice, many runs and the text boundary.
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
pub mod batch;
pub mod boundary;
pub mod decide;
pub mod dice;
pub mod edge;
pub mod model;
pub mod observe;
pub mod settings;
pub mod settle;
pub mod spots;
pub mod strategy;
pub mod wire;

pub use apply::{Action, Applied, apply};
pub use boundary::{
    RULES_VERSION, apply_json, batch_json, batch_summary_json, compare_json, decide_json,
    expected_loss_json, new_table_json, observe_json, spot_options_json, start_json, throw_json,
};
pub use model::{
    Bet, BetKind, HARD_NUMBERS, Outcome, POINT_NUMBERS, Refusal, Rejected, Rejection, Seat,
    Settlement, TableState,
};
pub use settings::{Barred, Commission, FieldPays, OddsMultiples, Settings, commission};
pub use spots::{SpotOptions, spot_options};
