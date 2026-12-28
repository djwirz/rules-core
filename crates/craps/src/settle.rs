//! What a roll does to each bet on the table (craps spec §4). Hardways need both dice, not just
//! the total.

use std::collections::BTreeMap;

use crate::model::{Bet, BetKind, Outcome, POINT_NUMBERS, Refusal, Settlement, TableState};
use crate::settings::{FieldPays, commission, hardway_pays, lay_odds, place_pays, true_odds};

pub struct Settled {
    pub settlements: Vec<Settlement>,
    pub bets: BTreeMap<(String, Bet), i64>,
}

enum Call {
    Win((i64, i64)),
    Lose,
    Push,
    Returned,
    Moved,
}

/// The point once `total` has been thrown at `point`.
pub fn point_after(point: Option<i64>, total: i64) -> Option<i64> {
    match point {
        None => POINT_NUMBERS.contains(&total).then_some(total),
        Some(p) => (total != 7 && total != p).then_some(p),
    }
}

/// Decide every bet once, against the table as it stood before the roll.
pub fn settle_roll(state: &TableState, die1: i64, die2: i64) -> Result<Settled, Refusal> {
    let total = die1.saturating_add(die2);
    let mut settlements = Vec::new();
    let mut remaining = state.bets.clone();
    let mut moves: Vec<(String, Bet, i64)> = Vec::new();

    for (key, &amount) in &state.bets {
        let (player, bet) = key;
        let Some(call) = decide(state, total, die1 == die2, *bet)? else {
            continue;
        };
        // A winning Place, Buy, Lay, hardway or line bet stays up and only the winnings are collected; every other
        // decided bet, line odds included, comes off the table.
        let stays = matches!(
            bet.kind,
            BetKind::Place
                | BetKind::Buy
                | BetKind::Lay
                | BetKind::Hardway
                | BetKind::Pass
                | BetKind::DontPass
        );
        let (outcome, paid, returned) = match call {
            Call::Win(pays) => (
                Outcome::Win,
                winnings(amount, pays)?,
                if stays { 0 } else { amount },
            ),
            Call::Lose => (Outcome::Lose, 0, 0),
            Call::Push => (Outcome::Push, 0, 0),
            Call::Returned => (Outcome::Returned, 0, amount),
            Call::Moved => (Outcome::Moved, 0, 0),
        };
        match outcome {
            Outcome::Moved => {
                remaining.remove(key);
                moves.push((player.clone(), Bet::on(bet.kind, total), amount));
            }
            Outcome::Lose => {
                remaining.remove(key);
            }
            _ if returned != 0 => {
                remaining.remove(key);
            }
            _ => {}
        }
        // With commission on a win this is that commission. With commission on placing, it is for
        // the next decision of a bet that stays up, taken from the winnings (ADR 0015).
        let commission = if outcome == Outcome::Win {
            commission(*bet, amount)
        } else {
            0
        };
        settlements.push(Settlement {
            player: player.clone(),
            bet: *bet,
            outcome,
            amount,
            paid,
            returned,
            commission,
        });
    }

    // Moves land after every bet is decided: a bet already on this number has just been decided
    // and left, so the new one never merges with it.
    for (player, bet, amount) in moves {
        if remaining.insert((player, bet), amount).is_some() {
            return Err(Refusal::malformed("two bets landed on one spot"));
        }
    }
    Ok(Settled {
        settlements,
        bets: remaining,
    })
}

/// Amounts are checked when bet, so a remainder would be a bug, never something to round.
fn winnings(amount: i64, (top, bottom): (i64, i64)) -> Result<i64, Refusal> {
    let product = i128::from(amount) * i128::from(top);
    let bottom = i128::from(bottom);
    match (product.checked_div(bottom), product.checked_rem(bottom)) {
        (Some(paid), Some(0)) => i64::try_from(paid).ok(),
        _ => None,
    }
    .ok_or_else(|| Refusal::malformed("a bet does not pay out evenly, or pays too much"))
}

/// `None` leaves the bet as it is.
fn decide(state: &TableState, total: i64, pair: bool, bet: Bet) -> Result<Option<Call>, Refusal> {
    let settings = &state.settings;
    let come_out = state.point.is_none();
    let barred = total == settings.barred.total();
    let point = || {
        state
            .point
            .ok_or_else(|| Refusal::malformed("odds with no point"))
    };
    let number = || {
        bet.number
            .ok_or_else(|| Refusal::malformed("that bet needs a number"))
    };
    let pays = |pair: Option<(i64, i64)>| {
        pair.ok_or_else(|| Refusal::malformed("no payout for that number"))
    };
    let even = (1, 1);
    // A one-roll bet: decided by this throw, whatever it is.
    let one_roll = |won: bool, to_one: i64| {
        Some(if won {
            Call::Win((to_one, 1))
        } else {
            Call::Lose
        })
    };
    let travels = || POINT_NUMBERS.contains(&total).then_some(Call::Moved);
    // Win on `win`, lose on `lose`, otherwise wait.
    let race = |win: i64, lose: i64, pair: (i64, i64)| {
        if total == win {
            Some(Call::Win(pair))
        } else if total == lose {
            Some(Call::Lose)
        } else {
            None
        }
    };
    // Pass on its come-out and a travelling Come bet.
    let first_pass = || match total {
        7 | 11 => Some(Call::Win(even)),
        2 | 3 | 12 => Some(Call::Lose),
        _ => None,
    };
    // Don't pass on its come-out and a travelling Don't come bet.
    let first_dont = || match total {
        _ if barred => Some(Call::Push),
        2 | 3 | 12 => Some(Call::Win(even)),
        7 | 11 => Some(Call::Lose),
        _ => None,
    };

    Ok(match bet.kind {
        BetKind::Pass => match state.point {
            None => first_pass(),
            Some(point) => race(point, 7, even),
        },
        BetKind::DontPass => match state.point {
            None => first_dont(),
            Some(point) => race(7, point, even),
        },
        BetKind::Come => match bet.number {
            None => first_pass().or_else(travels),
            Some(n) => race(n, 7, even),
        },
        BetKind::DontCome => match bet.number {
            None => first_dont().or_else(travels),
            Some(n) => race(7, n, even),
        },
        BetKind::PassOdds => {
            let point = point()?;
            race(point, 7, pays(true_odds(point))?)
        }
        BetKind::DontPassOdds => {
            let point = point()?;
            race(7, point, pays(lay_odds(point))?)
        }
        BetKind::ComeOdds => {
            let n = number()?;
            let call = race(n, 7, pays(true_odds(n))?);
            if come_out && !settings.come_odds_on_come_out {
                call.map(|_| Call::Returned)
            } else {
                call
            }
        }
        BetKind::DontComeOdds => {
            let n = number()?;
            let call = race(7, n, pays(lay_odds(n))?);
            if come_out && !settings.dont_come_odds_on_come_out {
                call.map(|_| Call::Returned)
            } else {
                call
            }
        }
        BetKind::Place => {
            let n = number()?;
            if come_out && !settings.place_on_come_out {
                None
            } else {
                race(n, 7, pays(place_pays(n))?)
            }
        }
        BetKind::Buy => {
            let n = number()?;
            if come_out && !settings.place_on_come_out {
                None
            } else {
                race(n, 7, pays(true_odds(n))?)
            }
        }
        BetKind::Lay => {
            let n = number()?;
            if come_out && !settings.dont_come_odds_on_come_out {
                None
            } else {
                race(7, n, pays(lay_odds(n))?)
            }
        }
        BetKind::Field => Some(match total {
            2 => Call::Win((2, 1)),
            12 => Call::Win(match settings.field_pays {
                FieldPays::LasVegas => (3, 1),
                FieldPays::Pennsylvania => (2, 1),
            }),
            3 | 4 | 9 | 10 | 11 => Call::Win(even),
            _ => Call::Lose,
        }),
        BetKind::Hardway => {
            let n = number()?;
            let pair_pays = pays(hardway_pays(n))?;
            if come_out && !settings.hardways_on_come_out {
                None
            } else if total == n && pair {
                Some(Call::Win(pair_pays))
            } else if total == n || total == 7 {
                Some(Call::Lose)
            } else {
                None
            }
        }
        BetKind::AnySeven => one_roll(total == 7, 4),
        BetKind::AnyCraps => one_roll(matches!(total, 2 | 3 | 12), 7),
        BetKind::Two => one_roll(total == 2, 30),
        BetKind::Three => one_roll(total == 3, 15),
        BetKind::Eleven => one_roll(total == 11, 15),
        BetKind::Twelve => one_roll(total == 12, 30),
    })
}
