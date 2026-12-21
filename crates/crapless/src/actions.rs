//! What a caller can ask the rules to do (oracle `actions.py`).

use crate::model::Bet;

/// An amount or a die as sent. Not checked on the way in: the rules refuse a wrong one with a
/// reason (`bad_amount`, `bad_dice`), so a float, string, bool or null reaches them and is not
/// a crash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loose {
    Int(i64),
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Join {
        player: String,
    },
    Leave {
        player: String,
    },
    /// Top the bankroll back up to the starting bankroll.
    Refill {
        player: String,
    },
    SetPedantic {
        player: String,
        on: bool,
    },
    /// Make the chips on one spot total `amount`. 0 takes the bet down.
    SetBet {
        player: String,
        bet: Bet,
        amount: Loose,
        roll_number: i64,
    },
    SetWorking {
        player: String,
        number: i64,
        working: bool,
        roll_number: i64,
    },
    PassDice {
        player: String,
        roll_number: i64,
    },
    Roll {
        player: String,
        die1: Loose,
        die2: Loose,
        roll_number: i64,
    },
}
