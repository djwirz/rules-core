//! The data the rules take and return (oracle `model.py`). All of it is plain values.

use std::collections::{BTreeMap, BTreeSet};

use crate::settings::Settings;

/// Every total but 7 (spec §4).
pub const POINT_NUMBERS: [i64; 10] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12];

/// The order here is the order of spots: it is the sort order of `bet_settled` events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BetKind {
    Pass,
    PassOdds,
    Come,
    ComeOdds,
    Place,
}

impl BetKind {
    pub fn name(self) -> &'static str {
        match self {
            BetKind::Pass => "pass",
            BetKind::PassOdds => "pass_odds",
            BetKind::Come => "come",
            BetKind::ComeOdds => "come_odds",
            BetKind::Place => "place",
        }
    }

    pub fn parse(name: &str) -> Option<BetKind> {
        [
            BetKind::Pass,
            BetKind::PassOdds,
            BetKind::Come,
            BetKind::ComeOdds,
            BetKind::Place,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
    }
}

/// Which spot a player's chips are on. Derived ordering is the oracle's `spot_key`: by kind,
/// then no number before a number, then the number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bet {
    pub kind: BetKind,
    pub number: Option<i64>,
}

impl Bet {
    /// The oracle raises `ValueError` for a bet that cannot exist, such as Pass on 6.
    pub fn new(kind: BetKind, number: Option<i64>) -> Result<Bet, String> {
        let on_a_point = number.is_some_and(|n| POINT_NUMBERS.contains(&n));
        let valid = match kind {
            BetKind::Pass | BetKind::PassOdds => number.is_none(),
            BetKind::Come => number.is_none() || on_a_point,
            BetKind::ComeOdds | BetKind::Place => on_a_point,
        };
        if valid {
            Ok(Bet { kind, number })
        } else {
            Err(format!("{} cannot be on {number:?}", kind.name()))
        }
    }

    pub fn pass() -> Bet {
        Bet {
            kind: BetKind::Pass,
            number: None,
        }
    }

    pub fn come(number: i64) -> Bet {
        Bet {
            kind: BetKind::Come,
            number: Some(number),
        }
    }

    pub fn place(number: i64) -> Bet {
        Bet {
            kind: BetKind::Place,
            number: Some(number),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// An opaque id chosen by the caller.
    pub player: String,
    pub bankroll: i64,
    pub pedantic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableState {
    pub settings: Settings,
    /// In seat order. The player "to the left" is the next one, wrapping round.
    pub seats: Vec<Seat>,
    pub shooter: Option<String>,
    /// `None` means the next roll is a come-out roll.
    pub point: Option<i64>,
    pub roll_number: i64,
    pub bets: BTreeMap<(String, Bet), i64>,
    /// (player, number) of Place bets turned on for the come-out.
    pub working: BTreeSet<(String, i64)>,
}

impl TableState {
    pub fn new(settings: Settings) -> TableState {
        TableState {
            settings,
            seats: Vec::new(),
            shooter: None,
            point: None,
            roll_number: 0,
            bets: BTreeMap::new(),
            working: BTreeSet::new(),
        }
    }

    pub fn seat(&self, player: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.player == player)
    }

    pub fn bet(&self, player: &str, bet: &Bet) -> i64 {
        self.bets
            .get(&(player.to_owned(), bet.clone()))
            .copied()
            .unwrap_or(0)
    }

    /// Where a seat sits, for ordering by seat position.
    pub fn position(&self, player: &str) -> usize {
        self.seats
            .iter()
            .position(|s| s.player == player)
            .unwrap_or(usize::MAX)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Lose,
    /// Odds that were off when their bet was decided: the chips go back, nothing is won.
    Returned,
    /// A Come bet moving to its number. No chips change hands.
    Moved,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Win => "win",
            Outcome::Lose => "lose",
            Outcome::Returned => "returned",
            Outcome::Moved => "moved",
        }
    }
}

/// What one roll did to one bet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settlement {
    pub player: String,
    pub bet: Bet,
    pub outcome: Outcome,
    /// The bet as it stood when the dice landed.
    pub amount: i64,
    /// Winnings the house adds to the bankroll.
    pub paid: i64,
    /// Chips moved from the table back to the bankroll.
    pub returned: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotSeated,
    AlreadySeated,
    StaleRoll,
    NotShooter,
    NoOneToPassTo,
    ShooterNeedsPassBet,
    BadDice,
    BadAmount,
    NotNow,
    Locked,
    NoFlatBet,
    UnevenAmount,
    BelowMinimum,
    AboveMaximum,
    NotEnoughChips,
}

impl Rejection {
    pub const ALL: [Rejection; 15] = [
        Rejection::NotSeated,
        Rejection::AlreadySeated,
        Rejection::StaleRoll,
        Rejection::NotShooter,
        Rejection::NoOneToPassTo,
        Rejection::ShooterNeedsPassBet,
        Rejection::BadDice,
        Rejection::BadAmount,
        Rejection::NotNow,
        Rejection::Locked,
        Rejection::NoFlatBet,
        Rejection::UnevenAmount,
        Rejection::BelowMinimum,
        Rejection::AboveMaximum,
        Rejection::NotEnoughChips,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Rejection::NotSeated => "not_seated",
            Rejection::AlreadySeated => "already_seated",
            Rejection::StaleRoll => "stale_roll",
            Rejection::NotShooter => "not_shooter",
            Rejection::NoOneToPassTo => "no_one_to_pass_to",
            Rejection::ShooterNeedsPassBet => "shooter_needs_pass_bet",
            Rejection::BadDice => "bad_dice",
            Rejection::BadAmount => "bad_amount",
            Rejection::NotNow => "not_now",
            Rejection::Locked => "locked",
            Rejection::NoFlatBet => "no_flat_bet",
            Rejection::UnevenAmount => "uneven_amount",
            Rejection::BelowMinimum => "below_minimum",
            Rejection::AboveMaximum => "above_maximum",
            Rejection::NotEnoughChips => "not_enough_chips",
        }
    }
}

/// Why the rules turned an action down. `reason` is the sentence shown to a player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub code: Rejection,
    pub reason: String,
}

/// Anything that stops an action: the rules said no, or the input could not be used at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Rule(Rejected),
    /// Spec §6 and ADR 0004: not valid JSON, the wrong shape, a number out of range, an
    /// overflow. Never a panic.
    Malformed(String),
    /// Settings that parse and are within bounds but break a limit the oracle's `Settings`
    /// checks. Only `new_game_json` answers with it (ADR 0005); inside a state they are
    /// `Malformed`.
    BadSettings(String),
}

impl From<core_common::read::Malformed> for Refusal {
    fn from(bad: core_common::read::Malformed) -> Refusal {
        Refusal::Malformed(bad.0)
    }
}

impl Refusal {
    pub fn rule(code: Rejection, reason: impl Into<String>) -> Refusal {
        Refusal::Rule(Rejected {
            code,
            reason: reason.into(),
        })
    }

    pub fn malformed(reason: impl Into<String>) -> Refusal {
        Refusal::Malformed(reason.into())
    }

    pub fn bad_settings(reason: impl Into<String>) -> Refusal {
        Refusal::BadSettings(reason.into())
    }
}

/// Checked arithmetic that turns an overflow into a refusal instead of a wrap or a panic.
pub fn add(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_add(b)
        .ok_or_else(|| Refusal::malformed("a number overflowed"))
}

pub fn sub(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_sub(b)
        .ok_or_else(|| Refusal::malformed("a number overflowed"))
}

pub fn mul(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_mul(b)
        .ok_or_else(|| Refusal::malformed("a number overflowed"))
}
