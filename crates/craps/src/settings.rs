//! Table settings, the pays and the commission. The defaults are the craps spec's §4 table.

use crate::model::{Bet, BetKind, Refusal};

/// Chip amounts and limits at most this (ADR 0004), so that the sums the rules make fit.
pub const MAX_CHIPS: i64 = 1_000_000_000;
/// The largest odds multiple a table may set.
pub const MAX_MULTIPLE: i64 = 100;

/// What the field pays on 2 and on 12. Houses differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPays {
    /// 2 to 1 on the 2, 3 to 1 on the 12.
    LasVegas,
    /// 2 to 1 on both.
    Pennsylvania,
}

/// The come-out total that pushes the don'ts instead of winning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barred {
    Two,
    Twelve,
}

impl Barred {
    pub fn total(self) -> i64 {
        match self {
            Barred::Two => 2,
            Barred::Twelve => 12,
        }
    }
}

/// When the commission on a Buy or Lay bet is paid. Houses differ (ADR 0015).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commission {
    /// As the bet is made, and not returned if it is taken down.
    OnBet,
    /// Only when the bet wins.
    OnWin,
}

/// Commission is one twentieth, 5%.
const COMMISSION_PART: i128 = 20;

/// The commission on a Buy or Lay bet of `amount`: 5% of a Buy bet, or of what a Lay bet would
/// win, in whole chips, rounded down and at least 1. Nothing on other bets or on no chips.
pub fn commission(bet: Bet, amount: i64) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let base = match (bet.kind, bet.number.and_then(lay_odds)) {
        (BetKind::Buy, _) => i128::from(amount),
        (BetKind::Lay, Some((top, bottom))) => {
            i128::from(amount) * i128::from(top) / i128::from(bottom)
        }
        _ => return 0,
    };
    i64::try_from((base / COMMISSION_PART).max(1)).unwrap_or(i64::MAX)
}

/// What making the chips on a spot go from `held` to `amount` costs in commission now. More
/// chips pay the difference, so a bet built up in parts pays what it would have in one; fewer
/// chips get nothing back.
pub fn charge(settings: &Settings, bet: Bet, held: i64, amount: i64) -> i64 {
    match settings.commission {
        Commission::OnBet => commission(bet, amount)
            .saturating_sub(commission(bet, held))
            .max(0),
        Commission::OnWin => 0,
    }
}

/// The most odds behind a Pass or Come bet, as multiples of it, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OddsMultiples {
    pub four_ten: i64,
    pub five_nine: i64,
    pub six_eight: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Smallest and largest flat (Pass, Don't pass, Come, Don't come), Place or Field bet.
    /// Odds have no minimum beyond paying out evenly, and are capped by a multiple.
    pub min_bet: i64,
    pub max_bet: i64,
    pub starting_bankroll: i64,
    pub odds: OddsMultiples,
    /// The most laid odds behind a don't bet, as a multiple of it.
    pub lay_multiple: i64,
    pub field_pays: FieldPays,
    pub barred: Barred,
    /// Also whether Buy bets work then.
    pub place_on_come_out: bool,
    pub come_odds_on_come_out: bool,
    /// Also whether Lay bets work then.
    pub dont_come_odds_on_come_out: bool,
    pub commission: Commission,
    pub hardways_on_come_out: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            min_bet: 5,
            max_bet: 500,
            starting_bankroll: 1000,
            odds: OddsMultiples {
                four_ten: 3,
                five_nine: 4,
                six_eight: 5,
            },
            lay_multiple: 6,
            field_pays: FieldPays::LasVegas,
            barred: Barred::Twelve,
            place_on_come_out: false,
            come_odds_on_come_out: false,
            dont_come_odds_on_come_out: true,
            commission: Commission::OnBet,
            hardways_on_come_out: true,
        }
    }
}

impl Settings {
    pub fn check(&self) -> Result<(), Refusal> {
        let bad = |reason: &str| Err(Refusal::BadSettings(reason.to_owned()));
        if !(1 <= self.min_bet && self.min_bet <= self.max_bet && self.max_bet <= MAX_CHIPS) {
            return bad("limits must satisfy 1 <= min_bet <= max_bet <= 1000000000");
        }
        if !(1..=MAX_CHIPS).contains(&self.starting_bankroll) {
            return bad("starting_bankroll must be from 1 to 1000000000");
        }
        let multiples = [
            self.odds.four_ten,
            self.odds.five_nine,
            self.odds.six_eight,
            self.lay_multiple,
        ];
        if multiples.iter().any(|m| !(0..=MAX_MULTIPLE).contains(m)) {
            return bad("an odds multiple must be from 0 to 100");
        }
        // Place 4, 5, 9 and 10 go in fives and 6 and 8 in sixes: both must fit the limits.
        for unit in [5_i64, 6] {
            let first = self.min_bet.div_euclid(unit) * unit;
            let first = if first < self.min_bet {
                first + unit
            } else {
                first
            };
            if first > self.max_bet {
                return bad("no Place bet fits the limits");
            }
        }
        Ok(())
    }

    /// The odds multiple for a Pass or Come bet on this number.
    pub fn odds_multiple(&self, number: i64) -> Option<i64> {
        match number {
            4 | 10 => Some(self.odds.four_ten),
            5 | 9 => Some(self.odds.five_nine),
            6 | 8 => Some(self.odds.six_eight),
            _ => None,
        }
    }
}

/// What taken odds pay, which is what makes them free of house edge. Laid odds pay the inverse.
pub fn true_odds(number: i64) -> Option<(i64, i64)> {
    match number {
        4 | 10 => Some((2, 1)),
        5 | 9 => Some((3, 2)),
        6 | 8 => Some((6, 5)),
        _ => None,
    }
}

pub fn lay_odds(number: i64) -> Option<(i64, i64)> {
    true_odds(number).map(|(top, bottom)| (bottom, top))
}

pub fn place_pays(number: i64) -> Option<(i64, i64)> {
    match number {
        4 | 10 => Some((9, 5)),
        5 | 9 => Some((7, 5)),
        6 | 8 => Some((7, 6)),
        _ => None,
    }
}

pub fn hardway_pays(number: i64) -> Option<(i64, i64)> {
    match number {
        4 | 10 => Some((7, 1)),
        6 | 8 => Some((9, 1)),
        _ => None,
    }
}
