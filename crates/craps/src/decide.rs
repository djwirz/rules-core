//! `decide`: what a strategy wants on the table, and the actions that put it there.
//!
//! It sees only what its player sees: the point, their bankroll and bets, the settings. Every
//! action is tried through [`apply`] on a copy of the table, so what is legal is decided in one
//! place. The answer is all or nothing: if the bankroll does not cover the whole set there are
//! no actions, only what did not fit (craps spec §5, [ADR 0012]). A flat or Place amount over
//! the table maximum is cut to the largest allowed one and listed (craps spec §4).
//!
//! [ADR 0012]: ../../../docs/adr/0012-craps-boundary-and-strategies.md

use crate::apply::{Action, apply};
use core_common::json::MAX_SAFE;

use crate::model::{Bet, BetKind, POINT_NUMBERS, Refusal, Rejected, Rejection, Seat, TableState};
use crate::spots::{flat_of, step_of};
use crate::strategy::{Amount, Condition, Counters, DontCome, Spot, Strategy};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Always a [`Action::SetBet`].
    pub action: Action,
    pub why: String,
    /// What the strategy asked for, if the table maximum cut it.
    pub capped: Option<i64>,
}

/// A spot the strategy wants more on than the table takes, whether or not it changes now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capped {
    pub bet: Bet,
    pub asked: i64,
    pub amount: i64,
}

/// The bankroll does not cover this roll's changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Short {
    /// The first bet that does not fit.
    pub bet: Bet,
    /// The new money all the changes take, after what the take-downs give back.
    pub needed: i64,
    pub bankroll: i64,
}

/// A bet the rules will not take now. A shipped strategy that meets this has a bug.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub bet: Bet,
    pub amount: i64,
    pub rejected: Rejected,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// Take-downs and reductions first, then additions as the strategy wrote them.
    pub actions: Vec<Step>,
    pub capped: Vec<Capped>,
    /// If set, `actions` is empty.
    pub short: Option<Short>,
    /// If set, `actions` is empty.
    pub stop: Option<Stop>,
}

/// A spot the strategy has spoken for, and the total it wants there.
struct Wanted<'a> {
    bet: Bet,
    amount: i64,
    asked: Option<i64>,
    why: &'a str,
}

pub fn decide(
    strategy: &Strategy,
    state: &TableState,
    player: &str,
    counters: &Counters,
) -> Result<Decision, Refusal> {
    let Some(seat) = state.seat(player) else {
        return Err(Refusal::rule(
            Rejection::NotSeated,
            "You are not at this table.",
        ));
    };
    let mut wanted: Vec<Wanted> = Vec::new();
    let mut named: Vec<Bet> = Vec::new();
    for rule in &strategy.rules {
        if !holds(&rule.when, state, player, counters) {
            continue;
        }
        for want in &rule.want {
            for bet in spots(want.spot, state, player) {
                // The first matching rule that names a spot decides it.
                if named.contains(&bet) {
                    continue;
                }
                named.push(bet);
                if let Some((amount, asked)) =
                    amount_for(strategy, state, player, bet, want.amount)?
                {
                    wanted.push(Wanted {
                        bet,
                        amount,
                        asked,
                        why: &rule.why,
                    });
                }
            }
        }
    }

    let capped = wanted
        .iter()
        .filter_map(|w| {
            w.asked.map(|asked| Capped {
                bet: w.bet,
                asked,
                amount: w.amount,
            })
        })
        .collect();
    let held = |w: &Wanted| state.bet(player, w.bet);
    let less = wanted.iter().filter(|w| w.amount < held(w));
    let more = wanted.iter().filter(|w| w.amount > held(w));

    // Try the changes with money no bankroll limits, to tell a bet the rules refuse from one
    // the player cannot afford.
    let mut table = with_bankroll(state, player, MAX_SAFE);
    let mut actions = Vec::new();
    let mut first_over = None;
    let mut needed = 0;
    for w in less.chain(more) {
        let action = Action::SetBet {
            player: player.to_owned(),
            bet: w.bet,
            amount: w.amount,
            roll_number: state.roll_number,
        };
        match apply(&table, &action) {
            Ok(applied) => table = applied.state,
            Err(Refusal::Rule(rejected)) => {
                return Ok(Decision {
                    capped,
                    stop: Some(Stop {
                        bet: w.bet,
                        amount: w.amount,
                        rejected,
                        why: w.why.to_owned(),
                    }),
                    ..Decision::default()
                });
            }
            Err(other) => return Err(other),
        }
        needed = MAX_SAFE - table.seat(player).map_or(MAX_SAFE, |s| s.bankroll);
        if needed > seat.bankroll {
            first_over.get_or_insert(w.bet);
        }
        actions.push(Step {
            action,
            why: w.why.to_owned(),
            capped: w.asked,
        });
    }
    let short = first_over.map(|bet| Short {
        bet,
        needed,
        bankroll: seat.bankroll,
    });
    if short.is_some() {
        actions.clear();
    }
    Ok(Decision {
        actions,
        capped,
        short,
        stop: None,
    })
}

fn with_bankroll(state: &TableState, player: &str, bankroll: i64) -> TableState {
    let seats = state.seats.iter().map(|s| Seat {
        player: s.player.clone(),
        bankroll: if s.player == player {
            bankroll
        } else {
            s.bankroll
        },
    });
    TableState {
        seats: seats.collect(),
        ..state.clone()
    }
}

/// How many different numbers have a Pass or Come bet of this player's.
fn covered(state: &TableState, player: &str) -> i64 {
    POINT_NUMBERS
        .iter()
        .filter(|&&n| {
            (state.point == Some(n) && state.bet(player, Bet::PASS) > 0)
                || state.bet(player, Bet::on(BetKind::Come, n)) > 0
        })
        .fold(0, |count, _| count + 1)
}

fn dont_come_is(state: &TableState, player: &str, wanted: DontCome) -> bool {
    let waiting = state.bet(player, Bet::DONT_COME) > 0;
    let numbered = POINT_NUMBERS
        .iter()
        .any(|&n| state.bet(player, Bet::on(BetKind::DontCome, n)) > 0);
    match wanted {
        DontCome::None => !waiting && !numbered,
        DontCome::Waiting => waiting,
        DontCome::Numbered => numbered,
    }
}

fn holds(when: &Condition, state: &TableState, player: &str, counters: &Counters) -> bool {
    when.point.is_none_or(|on| on == state.point.is_some())
        && when.covered.is_none_or(|t| t.holds(covered(state, player)))
        && when
            .dont_come
            .is_none_or(|d| dont_come_is(state, player, d))
        && when
            .counters
            .iter()
            .all(|(name, test)| counters.get(name).is_some_and(|&n| test.holds(n)))
}

fn spots(spot: Spot, state: &TableState, player: &str) -> Vec<Bet> {
    match spot {
        Spot::Pass => vec![Bet::PASS],
        Spot::DontPass => vec![Bet::DONT_PASS],
        Spot::Come => vec![Bet::COME],
        Spot::DontCome => vec![Bet::DONT_COME],
        Spot::Field => vec![Bet::FIELD],
        Spot::Place(n) => vec![Bet::on(BetKind::Place, n)],
        Spot::OddsEach => {
            let line = (state.point.is_some() && state.bet(player, Bet::PASS) > 0)
                .then_some(Bet::PASS_ODDS);
            let come = POINT_NUMBERS
                .iter()
                .filter(|&&n| state.bet(player, Bet::on(BetKind::Come, n)) > 0)
                .map(|&n| Bet::on(BetKind::ComeOdds, n));
            line.into_iter().chain(come).collect()
        }
    }
}

/// The total to have on a spot, after rounding (craps spec §4 "Amounts"), and what was asked
/// for if the table maximum cut it. `None` leaves the spot alone: odds too small to be made.
fn amount_for(
    strategy: &Strategy,
    state: &TableState,
    player: &str,
    bet: Bet,
    amount: Amount,
) -> Result<Option<(i64, Option<i64>)>, Refusal> {
    let overflow = || Refusal::malformed("a number overflowed");
    let settings = &state.settings;
    let step = step_of(state, bet);
    let raw = match amount {
        Amount::Units(n) => Some(n.checked_mul(settings.min_bet).ok_or_else(overflow)?),
        Amount::Chips(n) => {
            let base = strategy
                .base_minimum
                .filter(|&b| b > 0)
                .ok_or_else(|| Refusal::malformed("\"chips\" amounts need a base_minimum"))?;
            let scale = up_to_multiple(settings.min_bet, base).ok_or_else(overflow)? / base;
            Some(n.checked_mul(scale).ok_or_else(overflow)?)
        }
        Amount::Full => None,
    };
    if raw == Some(0) {
        return Ok(Some((0, None)));
    }

    let Some(flat) = flat_of(bet) else {
        // Flat, Place and Field: up to the next amount the table allows, and no more than the
        // most it takes.
        let raw = raw.ok_or_else(|| Refusal::malformed("only odds can be \"full\""))?;
        let up = up_to_multiple(raw.max(settings.min_bet), step).ok_or_else(overflow)?;
        return Ok(Some(if up > settings.max_bet {
            (settings.max_bet.div_euclid(step) * step, Some(raw))
        } else {
            (up, None)
        }));
    };
    // Odds: down to the largest amount allowed under the limit.
    let number = match bet.kind {
        BetKind::PassOdds => state.point,
        _ => bet.number,
    };
    let multiple = number
        .and_then(|n| settings.odds_multiple(n))
        .ok_or_else(|| Refusal::malformed("no odds for that number"))?;
    let limit = multiple
        .checked_mul(state.bet(player, flat))
        .ok_or_else(overflow)?;
    if limit == 0 {
        return Ok(Some((0, None)));
    }
    let down = raw.map_or(limit, |r| r.min(limit)).div_euclid(step) * step;
    Ok((down > 0).then_some((down, None)))
}

/// The smallest multiple of `unit` (above 0) that is at least `n` (not negative).
fn up_to_multiple(n: i64, unit: i64) -> Option<i64> {
    let below = n.checked_div(unit)?.checked_mul(unit)?;
    if below < n {
        below.checked_add(unit)
    } else {
        Some(below)
    }
}
