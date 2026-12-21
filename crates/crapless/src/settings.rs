//! Table settings: limits and payouts (oracle `settings.py`). Whole chips only, ratios exact.

use std::collections::BTreeMap;

use crate::model::{POINT_NUMBERS, Refusal};

/// Chip amounts and limits at most this (ADR 0004), so that the sums the rules make fit.
pub const MAX_CHIPS: i64 = 1_000_000_000;

/// Odds bets pay true odds, which is what makes them free of house edge. Not a setting.
pub fn true_odds(number: i64) -> Option<(i64, i64)> {
    match number {
        2 | 12 => Some((6, 1)),
        3 | 11 => Some((3, 1)),
        4 | 10 => Some((2, 1)),
        5 | 9 => Some((3, 2)),
        6 | 8 => Some((6, 5)),
        _ => None,
    }
}

pub const DEFAULT_PLACE_PAYS: [(i64, (i64, i64)); 10] = [
    (2, (11, 2)),
    (3, (11, 4)),
    (4, (9, 5)),
    (5, (7, 5)),
    (6, (7, 6)),
    (8, (7, 6)),
    (9, (7, 5)),
    (10, (9, 5)),
    (11, (11, 4)),
    (12, (11, 2)),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Smallest Pass, Come or Place bet. Odds have no minimum beyond paying out evenly.
    pub min_bet: i64,
    /// Smallest Place bet for a player in pedantic mode (ADR 0010 in crapless).
    pub pedantic_place_min: i64,
    /// Largest Pass, Come or Place bet. Odds are capped by the multiple instead.
    pub max_bet: i64,
    pub odds_multiple: i64,
    /// Number to `(numerator, denominator)` in lowest terms. All ten numbers are present.
    pub place_pays: BTreeMap<i64, (i64, i64)>,
    pub come_odds_on_come_out: bool,
    pub starting_bankroll: i64,
}

/// A ratio as Python's `Fraction(top, bottom)` keeps it: lowest terms, denominator positive.
pub fn ratio(top: i64, bottom: i64) -> Result<(i64, i64), String> {
    if bottom == 0 {
        return Err("a ratio cannot have 0 as its denominator".to_owned());
    }
    let divisor = gcd(i128::from(top).abs(), i128::from(bottom).abs());
    let sign = if bottom < 0 { -1 } else { 1 };
    let top = i128::from(top) / divisor * sign;
    let bottom = i128::from(bottom) / divisor * sign;
    match (i64::try_from(top), i64::try_from(bottom)) {
        (Ok(t), Ok(b)) => Ok((t, b)),
        _ => Err("a ratio is too large".to_owned()),
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

impl Settings {
    /// The chip bound first (a number outside it is `malformed`), then the checks of the
    /// oracle's `Settings.__post_init__` in its order (a failure is `bad_settings`).
    pub fn new(
        min_bet: i64,
        pedantic_place_min: i64,
        max_bet: i64,
        odds_multiple: i64,
        place_pays: BTreeMap<i64, (i64, i64)>,
        come_odds_on_come_out: bool,
        starting_bankroll: i64,
    ) -> Result<Settings, Refusal> {
        for (name, value) in [
            ("min_bet", min_bet),
            ("pedantic_place_min", pedantic_place_min),
            ("max_bet", max_bet),
            ("odds_multiple", odds_multiple),
            ("starting_bankroll", starting_bankroll),
        ] {
            if value > MAX_CHIPS {
                return Err(Refusal::malformed(format!("{name} is above {MAX_CHIPS}")));
            }
        }
        if !(1 <= min_bet && min_bet <= max_bet) {
            return Err(Refusal::bad_settings(
                "limits must satisfy 1 <= min_bet <= max_bet".to_owned(),
            ));
        }
        if !(1 <= pedantic_place_min && pedantic_place_min <= min_bet) {
            return Err(Refusal::bad_settings(
                "pedantic_place_min must satisfy 1 <= it <= min_bet".to_owned(),
            ));
        }
        if odds_multiple < 0 {
            return Err(Refusal::bad_settings(
                "odds_multiple cannot be negative".to_owned(),
            ));
        }
        if starting_bankroll < 1 {
            return Err(Refusal::bad_settings(
                "starting_bankroll must be at least 1".to_owned(),
            ));
        }
        let numbers: Vec<i64> = place_pays.keys().copied().collect();
        if numbers != POINT_NUMBERS {
            return Err(Refusal::bad_settings(
                "place_pays needs a ratio for each of the ten numbers".to_owned(),
            ));
        }
        for (number, (top, unit)) in &place_pays {
            if *top <= 0 || *unit <= 0 {
                return Err(Refusal::bad_settings(format!(
                    "place pay for {number} must be positive"
                )));
            }
            // The first multiple of the unit at or above the minimum must still be allowed.
            let unit = i128::from(*unit);
            let first = (i128::from(min_bet) + unit - 1) / unit * unit;
            if first > i128::from(max_bet) {
                return Err(Refusal::bad_settings(format!(
                    "no Place {number} bet fits the limits"
                )));
            }
        }
        Ok(Settings {
            min_bet,
            pedantic_place_min,
            max_bet,
            odds_multiple,
            place_pays,
            come_odds_on_come_out,
            starting_bankroll,
        })
    }

    /// The oracle's defaults, for tests. A new table takes its settings from the caller.
    #[cfg(test)]
    pub fn standard() -> Settings {
        Settings::new(
            5,
            4,
            500,
            3,
            DEFAULT_PLACE_PAYS.into_iter().collect(),
            false,
            1000,
        )
        .expect("the default settings are valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios_are_kept_in_lowest_terms() {
        assert_eq!(ratio(14, 12), Ok((7, 6)));
        assert_eq!(ratio(1, -2), Ok((-1, 2)));
        assert!(ratio(1, 0).is_err());
    }

    #[test]
    fn the_defaults_are_valid_and_limits_are_checked() {
        let defaults = Settings::standard();
        assert_eq!(defaults.place_pays.len(), 10);
        let bad = Settings::new(5, 4, 4, 3, defaults.place_pays.clone(), false, 1000);
        assert!(matches!(bad, Err(Refusal::BadSettings(_))));
        let huge = Settings::new(
            5,
            4,
            2_000_000_000,
            3,
            defaults.place_pays.clone(),
            false,
            1000,
        );
        assert!(matches!(huge, Err(Refusal::Malformed(_))));
        // Bounds come first: this breaks both, and is `malformed`.
        let both = Settings::new(2_000_000_000, 4, 5, 3, defaults.place_pays, false, 1000);
        assert!(matches!(both, Err(Refusal::Malformed(_))));
    }
}
