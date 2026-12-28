//! What may be put on a spot, or taken off it. `apply` validates with this.

use crate::model::{Bet, BetKind, Refusal, Rejection, TableState, mul};
use crate::settings::{charge, lay_odds, place_pays, true_odds};

/// The flat bet behind an odds bet.
pub fn flat_of(odds: Bet) -> Option<Bet> {
    let kind = match odds.kind {
        BetKind::PassOdds => BetKind::Pass,
        BetKind::DontPassOdds => BetKind::DontPass,
        BetKind::ComeOdds => BetKind::Come,
        BetKind::DontComeOdds => BetKind::DontCome,
        _ => return None,
    };
    Some(Bet { kind, ..odds })
}

/// The odds bet behind a flat bet, if it can have one as it stands.
pub fn odds_of(flat: Bet) -> Option<Bet> {
    let kind = match flat.kind {
        BetKind::Pass => BetKind::PassOdds,
        BetKind::DontPass => BetKind::DontPassOdds,
        BetKind::Come if flat.number.is_some() => BetKind::ComeOdds,
        BetKind::DontCome if flat.number.is_some() => BetKind::DontComeOdds,
        _ => return None,
    };
    Some(Bet { kind, ..flat })
}

/// Pass and Come bets cannot be removed or reduced once they have a number.
pub fn is_locked(state: &TableState, bet: Bet) -> bool {
    match bet.kind {
        BetKind::Pass => state.point.is_some(),
        BetKind::Come => bet.number.is_some(),
        _ => false,
    }
}

/// A don't bet with a number can be reduced or taken down, but not added to.
pub fn is_reduce_only(state: &TableState, bet: Bet) -> bool {
    match bet.kind {
        BetKind::DontPass => state.point.is_some(),
        BetKind::DontCome => bet.number.is_some(),
        _ => false,
    }
}

/// The number an odds, Place, Buy or Lay bet is on: the point for line odds.
fn number_for(state: &TableState, bet: Bet) -> Option<i64> {
    match bet.kind {
        BetKind::PassOdds | BetKind::DontPassOdds => state.point,
        _ => bet.number,
    }
}

/// A bet here must be a multiple of this to pay out in whole chips.
pub fn step_of(state: &TableState, bet: Bet) -> i64 {
    let number = number_for(state, bet);
    let pays = match bet.kind {
        BetKind::PassOdds | BetKind::ComeOdds | BetKind::Buy => number.and_then(true_odds),
        BetKind::DontPassOdds | BetKind::DontComeOdds | BetKind::Lay => number.and_then(lay_odds),
        BetKind::Place => number.and_then(place_pays),
        _ => None,
    };
    pays.map_or(1, |(_, bottom)| bottom)
}

/// The table's own limits for a spot that is open, before steps and bankroll.
fn table_bounds(state: &TableState, player: &str, bet: Bet) -> Result<(i64, i64), Refusal> {
    let settings = &state.settings;
    let Some(flat) = flat_of(bet) else {
        return Ok((settings.min_bet, settings.max_bet));
    };
    let multiple = match bet.kind {
        BetKind::DontPassOdds | BetKind::DontComeOdds => Some(settings.lay_multiple),
        _ => number_for(state, bet).and_then(|n| settings.odds_multiple(n)),
    }
    .ok_or_else(|| Refusal::malformed("no odds for that number"))?;
    Ok((1, mul(multiple, state.bet(player, flat))?))
}

/// The least a reduce-only don't bet can be cut to: the table minimum, and enough to carry the
/// odds already laid behind it.
fn least_kept(state: &TableState, player: &str, bet: Bet) -> i64 {
    let laid = odds_of(bet).map_or(0, |odds| state.bet(player, odds));
    let multiple = state.settings.lay_multiple;
    let carries = laid
        .checked_div(multiple)
        .map_or(0, |whole| whole + i64::from(laid % multiple != 0));
    state.settings.min_bet.max(carries)
}

/// Whether chips may be put on this spot at this point in the hand.
pub fn check_open(state: &TableState, player: &str, bet: Bet) -> Result<(), Refusal> {
    let not_now = |reason: &str| Err(Refusal::rule(Rejection::NotNow, reason));
    match bet.kind {
        BetKind::Pass | BetKind::DontPass => {
            if state.point.is_some() {
                return not_now("Line bets are made on the come-out.");
            }
        }
        BetKind::Come | BetKind::DontCome => {
            if bet.number.is_some() {
                return not_now("A Come or Don't come bet gets its number by being rolled.");
            }
            if state.point.is_none() {
                return not_now("Come and Don't come bets wait until there is a point.");
            }
        }
        BetKind::PassOdds | BetKind::DontPassOdds | BetKind::ComeOdds | BetKind::DontComeOdds => {
            let flat = flat_of(bet).map_or(0, |flat| state.bet(player, flat));
            if matches!(bet.kind, BetKind::PassOdds | BetKind::DontPassOdds)
                && state.point.is_none()
            {
                return not_now("Line odds wait until there is a point.");
            }
            if flat == 0 {
                return Err(Refusal::rule(
                    Rejection::NoFlatBet,
                    "Odds need a bet behind them.",
                ));
            }
        }
        BetKind::Place
        | BetKind::Field
        | BetKind::Buy
        | BetKind::Lay
        | BetKind::Hardway
        | BetKind::AnySeven
        | BetKind::AnyCraps
        | BetKind::Two
        | BetKind::Three
        | BetKind::Eleven
        | BetKind::Twelve => {}
    }
    Ok(())
}

/// Whether `amount` (above 0) may be the new total on a spot that now holds something else.
pub fn check_change(
    state: &TableState,
    player: &str,
    bet: Bet,
    amount: i64,
) -> Result<(), Refusal> {
    let held = state.bet(player, bet);
    if held != 0 && is_reduce_only(state, bet) {
        if amount > held {
            return Err(Refusal::rule(
                Rejection::NotNow,
                "A don't bet with a number can be reduced, not added to.",
            ));
        }
        let least = least_kept(state, player, bet);
        if amount < least {
            return Err(Refusal::rule(
                Rejection::BelowMinimum,
                format!("The least that can stay here is {least}."),
            ));
        }
        return Ok(());
    }
    check_open(state, player, bet)?;
    let step = step_of(state, bet);
    // Never round: a bet that cannot be paid exactly is refused.
    if amount.checked_rem(step) != Some(0) {
        return Err(Refusal::rule(
            Rejection::UnevenAmount,
            format!("This bet goes in multiples of {step}."),
        ));
    }
    let (least, most) = table_bounds(state, player, bet)?;
    if amount < least {
        return Err(Refusal::rule(
            Rejection::BelowMinimum,
            format!("The minimum bet is {least}."),
        ));
    }
    if amount > most {
        return Err(Refusal::rule(
            Rejection::AboveMaximum,
            format!("The most here is {most}."),
        ));
    }
    Ok(())
}

/// The most, up to `most`, that the bankroll can make the spot hold, commission included.
fn affordable(state: &TableState, bet: Bet, held: i64, bankroll: i64, most: i64) -> i64 {
    let top = most.min(held.saturating_add(bankroll));
    // The cost only rises with the amount, so halve the gap between what fits and what may not.
    let (mut fits, mut over) = (held.min(top), top);
    while fits < over {
        let middle = over - (over - fits) / 2;
        let cost = (middle - held).saturating_add(charge(&state.settings, bet, held, middle));
        if cost <= bankroll {
            fits = middle;
        } else {
            over = middle - 1;
        }
    }
    fits
}

/// What a caller may do with one spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpotOptions {
    /// The chips there now.
    pub amount: i64,
    /// A bet here must be a multiple of this.
    pub step: i64,
    /// The smallest total that can be set now. `None` if no amount can be set.
    pub low: Option<i64>,
    /// The largest, allowing for the table limit and the player's bankroll.
    pub high: Option<i64>,
    /// Whether the chips there can be taken down.
    pub removable: bool,
}

pub fn spot_options(state: &TableState, player: &str, bet: Bet) -> Result<SpotOptions, Refusal> {
    let seat = state
        .seat(player)
        .ok_or_else(|| Refusal::rule(Rejection::NotSeated, "You are not at this table."))?;
    if !bet.exists() {
        return Err(Refusal::rule(Rejection::NoSuchBet, "There is no such bet."));
    }
    let held = state.bet(player, bet);
    let locked = held != 0 && is_locked(state, bet);
    let step = step_of(state, bet);
    let range = if locked {
        None
    } else if held != 0 && is_reduce_only(state, bet) {
        Some((least_kept(state, player, bet), held))
    } else {
        match check_open(state, player, bet) {
            Ok(()) => {
                let (least, most) = table_bounds(state, player, bet)?;
                Some((least, affordable(state, bet, held, seat.bankroll, most)))
            }
            Err(Refusal::Rule(_)) => None,
            Err(other) => return Err(other),
        }
    };
    // Round the ends inwards to whole steps.
    let range = range.and_then(|(least, most)| {
        let below = least.div_euclid(step) * step;
        let first = if below < least { below + step } else { below };
        let last = most.div_euclid(step) * step;
        (first <= last).then_some((first, last))
    });
    Ok(SpotOptions {
        amount: held,
        step,
        low: range.map(|r| r.0),
        high: range.map(|r| r.1),
        removable: held != 0 && !locked,
    })
}
