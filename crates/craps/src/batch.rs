//! Many runs and comparing (craps spec §6, ADR 0014). A run is what playing by hand through
//! `decide`, `apply`, `throw` and `observe` gives for that seed; a batch is those runs one after
//! another, so the caller can ask for them in chunks of any size and join the answers.
//!
//! A run ends when the throws asked for are made, or, before a throw, when the bankroll does not
//! cover the strategy's bets (it has run short: no free refill in a batch) or the rules refuse
//! one. Two strategies given the same seeds meet the same dice: a throw depends on the seed and
//! the roll number alone.

use std::collections::BTreeMap;

use core_common::json::MAX_SAFE;

use crate::apply::{Action, apply};
use crate::decide::decide;
use crate::dice::throw;
use crate::edge::{expected_loss, house_edge};
use crate::model::{Bet, BetKind, Outcome, Refusal, TableState, add, sub};
use crate::observe::{Roll, observe, start};
use crate::settings::Settings;
use crate::strategy::Strategy;

/// The most throws in a run, and the most runs in one call. They bound the memory one call takes.
pub const MAX_ROLLS: i64 = 10_000;
pub const MAX_RUNS: usize = 10_000;
/// Expected loss is carried in millionths of a chip, so that the boundary stays whole numbers.
const MICRO: f64 = 1_000_000.0;
const PLAYER: &str = "p";

#[derive(Clone, Debug)]
pub struct Request {
    pub settings: Settings,
    /// The throws in a run that does not end early.
    pub rolls: i64,
    /// One run for each, in this order.
    pub seeds: Vec<String>,
    /// How many of the first runs keep their bankroll curve.
    pub curves: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Rolls,
    Short,
    Stop,
}

/// One run. "Chips" are the bankroll and what is on the table together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub seed: String,
    pub ended: Ended,
    /// Throws made.
    pub rolls: i64,
    pub start: i64,
    pub end: i64,
    pub high: i64,
    pub low: i64,
    /// The bets won or lost, added up. A push, a return and a move are not counted.
    pub total_bet: i64,
    pub expected_loss_micro: i64,
    /// The table maximum cut a bet the strategy asked for.
    pub capped: bool,
    /// The rules' sentence, if `ended` is [`Ended::Stop`].
    pub stop: Option<String>,
    /// Chips at the start and after each throw.
    pub curve: Option<Vec<i64>>,
}

pub fn batch(strategy: &Strategy, request: &Request) -> Result<Vec<Run>, Refusal> {
    if !(1..=MAX_ROLLS).contains(&request.rolls) {
        return Err(Refusal::malformed(format!(
            "rolls must be 1 to {MAX_ROLLS}"
        )));
    }
    if request.seeds.len() > MAX_RUNS {
        return Err(Refusal::malformed(format!(
            "one call takes at most {MAX_RUNS} seeds"
        )));
    }
    if request.curves < 0 {
        return Err(Refusal::malformed("curves cannot be negative"));
    }
    let empty = TableState::new(request.settings.clone())?;
    let join = Action::Join {
        player: PLAYER.to_owned(),
    };
    let table = apply(&empty, &join)?.state;
    let mut edges = BTreeMap::new();
    let mut curves = request.curves;
    let mut runs = Vec::with_capacity(request.seeds.len());
    for seed in &request.seeds {
        let keep = curves > 0;
        curves = curves.saturating_sub(1);
        runs.push(play(
            strategy,
            &table,
            seed,
            request.rolls,
            keep,
            &mut edges,
        )?);
    }
    Ok(runs)
}

fn play(
    strategy: &Strategy,
    table: &TableState,
    seed: &str,
    rolls: i64,
    keep_curve: bool,
    edges: &mut BTreeMap<Bet, f64>,
) -> Result<Run, Refusal> {
    let mut state = table.clone();
    let mut memory = start(strategy);
    let first = chips(&state)?;
    let mut run = Run {
        seed: seed.to_owned(),
        ended: Ended::Rolls,
        rolls: 0,
        start: first,
        end: first,
        high: first,
        low: first,
        total_bet: 0,
        expected_loss_micro: 0,
        capped: false,
        stop: None,
        curve: keep_curve.then(|| vec![first]),
    };
    let mut loss = 0.0_f64;
    for n in 0..rolls {
        let decision = decide(strategy, &state, PLAYER, &memory)?;
        if decision.short.is_some() {
            run.ended = Ended::Short;
            break;
        }
        if let Some(stop) = decision.stop {
            run.ended = Ended::Stop;
            run.stop = Some(stop.rejected.reason);
            break;
        }
        run.capped |= !decision.capped.is_empty();
        for step in &decision.actions {
            state = apply(&state, &step.action)?.state;
        }

        let number = u32::try_from(n).map_err(|_| Refusal::malformed("too many rolls"))?;
        let (die1, die2) = throw(seed, number)?;
        let point = state.point;
        let action = Action::Roll {
            player: PLAYER.to_owned(),
            die1,
            die2,
            roll_number: state.roll_number,
        };
        let applied = apply(&state, &action)?;
        for s in &applied.settlements {
            if !matches!(s.outcome, Outcome::Win | Outcome::Lose) {
                continue;
            }
            run.total_bet = safe(add(run.total_bet, s.amount)?)?;
            // A Buy or Lay bet's commission is rounded, so its loss goes by the amount.
            if matches!(s.bet.kind, BetKind::Buy | BetKind::Lay) {
                loss += expected_loss(&state.settings, s.bet, s.amount)?;
                continue;
            }
            let edge = match edges.get(&s.bet) {
                Some(&edge) => edge,
                None => {
                    let edge = house_edge(&state.settings, s.bet)?;
                    edges.insert(s.bet, edge);
                    edge
                }
            };
            loss += s.amount as f64 * edge;
        }
        state = applied.state;
        memory = observe(strategy, &memory, &Roll { die1, die2, point })?;

        run.rolls = add(run.rolls, 1)?;
        run.end = chips(&state)?;
        run.high = run.high.max(run.end);
        run.low = run.low.min(run.end);
        if let Some(curve) = &mut run.curve {
            curve.push(run.end);
        }
    }
    run.expected_loss_micro = safe((loss * MICRO).round() as i64)?;
    Ok(run)
}

fn chips(state: &TableState) -> Result<i64, Refusal> {
    let bankroll = state.seat(PLAYER).map_or(0, |s| s.bankroll);
    state
        .bets
        .values()
        .try_fold(bankroll, |sum, &amount| add(sum, amount))
        .and_then(safe)
}

/// A number the boundary can carry.
fn safe(n: i64) -> Result<i64, Refusal> {
    if n.unsigned_abs() > MAX_SAFE.unsigned_abs() {
        return Err(Refusal::malformed("a number overflowed"));
    }
    Ok(n)
}

/// Where a list of numbers lies. A percentile is the nearest rank: the smallest value with at
/// least that share of the list at or below it, so it is always one of the values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub min: i64,
    pub p10: i64,
    pub p25: i64,
    pub median: i64,
    pub p75: i64,
    pub p90: i64,
    pub max: i64,
    /// Every value added up, for a mean.
    pub total: i64,
}

fn spread(mut values: Vec<i64>) -> Result<Spread, Refusal> {
    values.sort_unstable();
    let at = |percent: usize| {
        let rank = percent.saturating_mul(values.len()).div_ceil(100);
        values
            .get(rank.saturating_sub(1))
            .copied()
            .ok_or_else(|| Refusal::malformed("there are no runs to sum up"))
    };
    Ok(Spread {
        min: at(0)?,
        p10: at(10)?,
        p25: at(25)?,
        median: at(50)?,
        p75: at(75)?,
        p90: at(90)?,
        max: at(100)?,
        total: values
            .iter()
            .try_fold(0, |sum, &v| add(sum, v).and_then(safe))?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub runs: i64,
    /// Runs that ended early with the bankroll short.
    pub short: i64,
    /// Runs the rules stopped.
    pub stopped: i64,
    /// Runs in which the table maximum cut a bet.
    pub capped: i64,
    /// Runs that ended with more chips than they started with.
    pub ahead: i64,
    pub end: Spread,
    pub total_bet: Spread,
    pub expected_loss_micro: Spread,
}

fn count<T>(items: impl Iterator<Item = T>) -> i64 {
    items.fold(0, |n, _| n + 1)
}

pub fn summarize(runs: &[Run]) -> Result<Summary, Refusal> {
    let of = |f: fn(&Run) -> i64| spread(runs.iter().map(f).collect());
    Ok(Summary {
        runs: count(runs.iter()),
        short: count(runs.iter().filter(|r| r.ended == Ended::Short)),
        stopped: count(runs.iter().filter(|r| r.ended == Ended::Stop)),
        capped: count(runs.iter().filter(|r| r.capped)),
        ahead: count(runs.iter().filter(|r| r.end > r.start)),
        end: of(|r| r.end)?,
        total_bet: of(|r| r.total_bet)?,
        expected_loss_micro: of(|r| r.expected_loss_micro)?,
    })
}

/// Two lists of runs over the same seeds, set against each other seed by seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub a: Summary,
    pub b: Summary,
    /// `a`'s end chips less `b`'s, run by run.
    pub difference: Spread,
    pub a_ahead: i64,
    pub b_ahead: i64,
    pub level: i64,
}

pub fn compare(a: &[Run], b: &[Run]) -> Result<Comparison, Refusal> {
    let paired = a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.seed == b.seed && a.start == b.start);
    if !paired {
        return Err(Refusal::malformed(
            "to compare, both lists need the same seeds in the same order and the same start",
        ));
    }
    let differences = a
        .iter()
        .zip(b)
        .map(|(a, b)| sub(a.end, b.end))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Comparison {
        a: summarize(a)?,
        b: summarize(b)?,
        a_ahead: count(differences.iter().filter(|&&d| d > 0)),
        b_ahead: count(differences.iter().filter(|&&d| d < 0)),
        level: count(differences.iter().filter(|&&d| d == 0)),
        difference: spread(differences)?,
    })
}
