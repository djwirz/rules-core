//! What a roll does to each bet on the table (oracle `settle.py`, spec §4).

use std::collections::BTreeMap;

use crate::model::{Bet, BetKind, Outcome, Refusal, Settlement, TableState};
use crate::settings::true_odds;

pub struct Settled {
    pub settlements: Vec<Settlement>,
    pub bets: BTreeMap<(String, Bet), i64>,
}

/// Decide every bet once, against the table as it stood before the roll.
pub fn settle_roll(state: &TableState, total: i64) -> Result<Settled, Refusal> {
    let mut settlements = Vec::new();
    let mut remaining = state.bets.clone();
    let mut moves: Vec<(String, i64, i64)> = Vec::new();

    for ((player, bet), amount) in &state.bets {
        let Some(settlement) = decide(state, total, player, bet, *amount)? else {
            continue;
        };
        let key = (player.clone(), bet.clone());
        match settlement.outcome {
            Outcome::Moved => {
                remaining.remove(&key);
                moves.push((player.clone(), total, *amount));
            }
            Outcome::Lose => {
                remaining.remove(&key);
            }
            _ if settlement.returned != 0 => {
                remaining.remove(&key);
            }
            _ => {}
        }
        settlements.push(settlement);
    }

    // Moves land after every bet is decided: a Come bet already on this number has just won
    // and left, so the new one never merges with it.
    for (player, number, amount) in moves {
        remaining.insert((player, Bet::come(number)), amount);
    }
    Ok(Settled {
        settlements,
        bets: remaining,
    })
}

fn ratio_of(pair: Option<(i64, i64)>) -> Result<(i64, i64), Refusal> {
    pair.ok_or_else(|| Refusal::malformed("no payout for that number"))
}

fn decide(
    state: &TableState,
    total: i64,
    player: &str,
    bet: &Bet,
    amount: i64,
) -> Result<Option<Settlement>, Refusal> {
    let come_out = state.point.is_none();
    let settle = |outcome: Outcome, paid: i64, returned: i64| Settlement {
        player: player.to_owned(),
        bet: bet.clone(),
        outcome,
        amount,
        paid,
        returned,
    };
    let lose = || Ok(Some(settle(Outcome::Lose, 0, 0)));
    let give_back = || Ok(Some(settle(Outcome::Returned, 0, amount)));
    let win = |(numerator, denominator): (i64, i64), stays_up: bool| {
        let product = i128::from(amount) * i128::from(numerator);
        let divisor = i128::from(denominator);
        let (paid, remainder) = (product.checked_div(divisor), product.checked_rem(divisor));
        // Amounts are checked when bet, so a remainder would be a bug, never something to round.
        let paid = match (paid, remainder) {
            (Some(paid), Some(0)) => i64::try_from(paid).ok(),
            _ => None,
        }
        .ok_or_else(|| {
            Refusal::malformed("a bet does not pay out evenly, or the payout is too large")
        })?;
        Ok(Some(settle(
            Outcome::Win,
            paid,
            if stays_up { 0 } else { amount },
        )))
    };
    let number = bet.number;

    match bet.kind {
        BetKind::Pass => {
            if come_out {
                return if total == 7 {
                    win((1, 1), false)
                } else {
                    Ok(None)
                };
            }
            if Some(total) == state.point {
                return win((1, 1), false);
            }
            if total == 7 { lose() } else { Ok(None) }
        }
        BetKind::PassOdds => {
            let point = state
                .point
                .ok_or_else(|| Refusal::malformed("pass odds with no point"))?;
            if total == point {
                return win(ratio_of(true_odds(point))?, false);
            }
            if total == 7 { lose() } else { Ok(None) }
        }
        BetKind::Come => match number {
            None => {
                if total == 7 {
                    win((1, 1), false)
                } else {
                    Ok(Some(settle(Outcome::Moved, 0, 0)))
                }
            }
            Some(n) => {
                if total == n {
                    return win((1, 1), false);
                }
                if total == 7 { lose() } else { Ok(None) }
            }
        },
        BetKind::ComeOdds => {
            let n = number.ok_or_else(|| Refusal::malformed("come odds need a number"))?;
            if total != n && total != 7 {
                return Ok(None);
            }
            if come_out && !state.settings.come_odds_on_come_out {
                return give_back();
            }
            if total == 7 {
                return lose();
            }
            win(ratio_of(true_odds(n))?, false)
        }
        BetKind::Place => {
            let n = number.ok_or_else(|| Refusal::malformed("a place bet needs a number"))?;
            if come_out && !state.working.contains(&(player.to_owned(), n)) {
                return Ok(None);
            }
            if total == n {
                return win(ratio_of(state.settings.place_pays.get(&n).copied())?, true);
            }
            if total == 7 { lose() } else { Ok(None) }
        }
    }
}
