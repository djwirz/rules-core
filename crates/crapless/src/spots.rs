//! What may be put on a spot (oracle `spots.py`). `apply` validates with this. The caller-facing
//! `spot_options` and `smallest_bet` arrive in slice 4.

use crate::model::{Bet, BetKind, Refusal, Rejection, TableState, mul};
use crate::settings::true_odds;

fn number_of(bet: &Bet) -> Result<i64, Refusal> {
    bet.number
        .ok_or_else(|| Refusal::malformed("that bet needs a number"))
}

/// Pass and Come bets cannot be removed or reduced once they have a point (spec §4).
pub fn is_locked(state: &TableState, bet: &Bet) -> bool {
    match bet.kind {
        BetKind::Pass => state.point.is_some(),
        BetKind::Come => bet.number.is_some(),
        _ => false,
    }
}

fn flat_for(state: &TableState, player: &str, odds: &Bet) -> Result<i64, Refusal> {
    let flat = if odds.kind == BetKind::PassOdds {
        Bet::pass()
    } else {
        Bet::come(number_of(odds)?)
    };
    Ok(state.bet(player, &flat))
}

/// A bet here must be a multiple of this to pay out evenly.
pub fn step_of(state: &TableState, bet: &Bet) -> Result<i64, Refusal> {
    let denominator = |pair: Option<(i64, i64)>| {
        pair.map(|(_, d)| d)
            .ok_or_else(|| Refusal::malformed("no odds for that number"))
    };
    match bet.kind {
        BetKind::PassOdds => match state.point {
            Some(point) => denominator(true_odds(point)),
            None => Ok(1),
        },
        BetKind::ComeOdds => denominator(true_odds(number_of(bet)?)),
        BetKind::Place => denominator(state.settings.place_pays.get(&number_of(bet)?).copied()),
        BetKind::Pass | BetKind::Come => Ok(1),
    }
}

/// The table's own limits for a spot that is open, before multiples and bankroll.
pub fn table_bounds(state: &TableState, player: &str, bet: &Bet) -> Result<(i64, i64), Refusal> {
    let settings = &state.settings;
    match bet.kind {
        BetKind::PassOdds | BetKind::ComeOdds => Ok((
            1,
            mul(settings.odds_multiple, flat_for(state, player, bet)?)?,
        )),
        BetKind::Place => Ok((smallest_bet(state, player), settings.max_bet)),
        BetKind::Pass | BetKind::Come => Ok((settings.min_bet, settings.max_bet)),
    }
}

/// The least this player may put anywhere, before multiples: lower in pedantic mode, and only
/// for Place bets.
pub fn smallest_bet(state: &TableState, player: &str) -> i64 {
    match state.seat(player) {
        Some(seat) if seat.pedantic => state.settings.pedantic_place_min,
        _ => state.settings.min_bet,
    }
}

/// Whether chips may be put on this spot at this point in the hand.
pub fn check_open(state: &TableState, player: &str, bet: &Bet) -> Result<(), Refusal> {
    match bet.kind {
        BetKind::Pass => {
            if state.point.is_some() {
                return Err(Refusal::rule(
                    Rejection::NotNow,
                    "Pass bets are made on the come-out.",
                ));
            }
        }
        BetKind::Come => {
            if bet.number.is_some() {
                return Err(Refusal::rule(
                    Rejection::NotNow,
                    "A Come bet moves to a number by being rolled.",
                ));
            }
            if state.point.is_none() {
                return Err(Refusal::rule(
                    Rejection::NotNow,
                    "Come bets wait until there is a point.",
                ));
            }
        }
        BetKind::PassOdds => {
            if state.point.is_none() {
                return Err(Refusal::rule(
                    Rejection::NotNow,
                    "Pass odds wait until there is a point.",
                ));
            }
            if flat_for(state, player, bet)? == 0 {
                return Err(Refusal::rule(
                    Rejection::NoFlatBet,
                    "Odds need a Pass bet behind them.",
                ));
            }
        }
        BetKind::ComeOdds => {
            if flat_for(state, player, bet)? == 0 {
                return Err(Refusal::rule(
                    Rejection::NoFlatBet,
                    "Odds need a Come bet on that number.",
                ));
            }
        }
        BetKind::Place => {}
    }
    Ok(())
}

pub fn check_amount(
    state: &TableState,
    player: &str,
    bet: &Bet,
    amount: i64,
) -> Result<(), Refusal> {
    let step = step_of(state, bet)?;
    // Never round (crapless ADR 0006): a bet that cannot be paid exactly is refused.
    if amount.checked_rem(step).unwrap_or(1) != 0 {
        return Err(Refusal::rule(
            Rejection::UnevenAmount,
            format!("This bet goes in multiples of {step}."),
        ));
    }
    let (least, most) = table_bounds(state, player, bet)?;
    if matches!(bet.kind, BetKind::PassOdds | BetKind::ComeOdds) {
        if amount > most {
            return Err(Refusal::rule(
                Rejection::AboveMaximum,
                format!("The most odds here is {most}."),
            ));
        }
    } else if amount < least {
        return Err(Refusal::rule(
            Rejection::BelowMinimum,
            format!("The minimum bet is {least}."),
        ));
    } else if amount > most {
        return Err(Refusal::rule(
            Rejection::AboveMaximum,
            format!("The maximum bet is {most}."),
        ));
    }
    Ok(())
}
