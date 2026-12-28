//! The data the rules take and return. All of it is plain values.

use std::collections::BTreeMap;

use crate::settings::Settings;

/// The totals that can be a point or take a Come, Don't come or Place bet.
pub const POINT_NUMBERS: [i64; 6] = [4, 5, 6, 8, 9, 10];

/// The totals that can be bet the hard way.
pub const HARD_NUMBERS: [i64; 4] = [4, 6, 8, 10];

/// The order here is the order of spots: it is the order of a roll's settlements within a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BetKind {
    Pass,
    DontPass,
    PassOdds,
    /// Odds laid behind Don't pass.
    DontPassOdds,
    Come,
    DontCome,
    ComeOdds,
    /// Odds laid behind Don't come.
    DontComeOdds,
    Place,
    Field,
    /// A number to roll before a 7, at true odds, less commission.
    Buy,
    /// A 7 to roll before the number, at true odds, less commission.
    Lay,
    /// A number to be rolled as a pair, before a 7 or the same total any other way.
    Hardway,
    /// The one-roll bets: a 7; a 2, 3 or 12; and each of 2, 3, 11 and 12.
    AnySeven,
    AnyCraps,
    Two,
    Three,
    Eleven,
    Twelve,
}

impl BetKind {
    pub const ALL: [BetKind; 19] = [
        BetKind::Pass,
        BetKind::DontPass,
        BetKind::PassOdds,
        BetKind::DontPassOdds,
        BetKind::Come,
        BetKind::DontCome,
        BetKind::ComeOdds,
        BetKind::DontComeOdds,
        BetKind::Place,
        BetKind::Field,
        BetKind::Buy,
        BetKind::Lay,
        BetKind::Hardway,
        BetKind::AnySeven,
        BetKind::AnyCraps,
        BetKind::Two,
        BetKind::Three,
        BetKind::Eleven,
        BetKind::Twelve,
    ];
}

/// Which spot a player's chips are on. A Come or Don't come bet with no number is still
/// travelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bet {
    pub kind: BetKind,
    pub number: Option<i64>,
}

impl Bet {
    pub const PASS: Bet = Bet::unnumbered(BetKind::Pass);
    pub const DONT_PASS: Bet = Bet::unnumbered(BetKind::DontPass);
    pub const PASS_ODDS: Bet = Bet::unnumbered(BetKind::PassOdds);
    pub const DONT_PASS_ODDS: Bet = Bet::unnumbered(BetKind::DontPassOdds);
    pub const COME: Bet = Bet::unnumbered(BetKind::Come);
    pub const DONT_COME: Bet = Bet::unnumbered(BetKind::DontCome);
    pub const FIELD: Bet = Bet::unnumbered(BetKind::Field);

    const fn unnumbered(kind: BetKind) -> Bet {
        Bet { kind, number: None }
    }

    pub const fn on(kind: BetKind, number: i64) -> Bet {
        Bet {
            kind,
            number: Some(number),
        }
    }

    /// Whether this spot exists on the layout: Pass has no number, Place needs one.
    pub fn exists(self) -> bool {
        let on_a_point = self.number.is_some_and(|n| POINT_NUMBERS.contains(&n));
        match self.kind {
            BetKind::Pass
            | BetKind::DontPass
            | BetKind::PassOdds
            | BetKind::DontPassOdds
            | BetKind::Field
            | BetKind::AnySeven
            | BetKind::AnyCraps
            | BetKind::Two
            | BetKind::Three
            | BetKind::Eleven
            | BetKind::Twelve => self.number.is_none(),
            BetKind::Hardway => self.number.is_some_and(|n| HARD_NUMBERS.contains(&n)),
            BetKind::Come | BetKind::DontCome => self.number.is_none() || on_a_point,
            BetKind::ComeOdds
            | BetKind::DontComeOdds
            | BetKind::Place
            | BetKind::Buy
            | BetKind::Lay => on_a_point,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// An opaque id chosen by the caller.
    pub player: String,
    pub bankroll: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableState {
    pub settings: Settings,
    /// In seat order. The player "to the left" is the next one, wrapping round.
    pub seats: Vec<Seat>,
    pub shooter: Option<String>,
    /// `None` means the next roll is a come-out roll.
    pub point: Option<i64>,
    pub roll_number: i64,
    pub bets: BTreeMap<(String, Bet), i64>,
}

impl TableState {
    /// An empty table, or why the settings cannot be used.
    pub fn new(settings: Settings) -> Result<TableState, Refusal> {
        settings.check()?;
        Ok(TableState {
            settings,
            seats: Vec::new(),
            shooter: None,
            point: None,
            roll_number: 0,
            bets: BTreeMap::new(),
        })
    }

    pub fn seat(&self, player: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.player == player)
    }

    pub fn bet(&self, player: &str, bet: Bet) -> i64 {
        self.bets
            .get(&(player.to_owned(), bet))
            .copied()
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Lose,
    /// The barred number on a don't bet: nothing changes hands and the bet stays up.
    Push,
    /// Odds that were off when their bet was decided: the chips go back, nothing is won.
    Returned,
    /// A Come or Don't come bet travelling to its number. No chips change hands.
    Moved,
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
    /// Commission the house takes from the bankroll on this decision (a winning Buy or Lay).
    pub commission: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotSeated,
    AlreadySeated,
    StaleRoll,
    NotShooter,
    BadDice,
    BadAmount,
    NoSuchBet,
    NotNow,
    Locked,
    NoFlatBet,
    UnevenAmount,
    BelowMinimum,
    AboveMaximum,
    NotEnoughChips,
}

impl Rejection {
    /// The code on the boundary. The names are crapless's where the meaning is the same.
    pub fn code(self) -> &'static str {
        match self {
            Rejection::NotSeated => "not_seated",
            Rejection::AlreadySeated => "already_seated",
            Rejection::StaleRoll => "stale_roll",
            Rejection::NotShooter => "not_shooter",
            Rejection::BadDice => "bad_dice",
            Rejection::BadAmount => "bad_amount",
            Rejection::NoSuchBet => "no_such_bet",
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

/// Anything that stops an action. Never a panic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Rule(Rejected),
    /// A table that does not hang together (odds with no point, say), or an overflow.
    Malformed(String),
    BadSettings(String),
}

impl From<core_common::read::Malformed> for Refusal {
    fn from(bad: core_common::read::Malformed) -> Refusal {
        Refusal::Malformed(bad.0)
    }
}

impl Refusal {
    /// The `code` and `reason` the boundary answers with.
    pub fn parts(&self) -> (&'static str, &str) {
        match self {
            Refusal::Rule(rejected) => (rejected.code.code(), &rejected.reason),
            Refusal::Malformed(reason) => ("malformed", reason),
            Refusal::BadSettings(reason) => ("bad_settings", reason),
        }
    }

    pub fn rule(code: Rejection, reason: impl Into<String>) -> Refusal {
        Refusal::Rule(Rejected {
            code,
            reason: reason.into(),
        })
    }

    pub fn malformed(reason: impl Into<String>) -> Refusal {
        Refusal::Malformed(reason.into())
    }
}

fn overflow() -> Refusal {
    Refusal::malformed("a number overflowed")
}

/// Checked arithmetic that turns an overflow into a refusal instead of a wrap or a panic.
pub(crate) fn add(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_add(b).ok_or_else(overflow)
}

pub(crate) fn sub(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_sub(b).ok_or_else(overflow)
}

pub(crate) fn mul(a: i64, b: i64) -> Result<i64, Refusal> {
    a.checked_mul(b).ok_or_else(overflow)
}
