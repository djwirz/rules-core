//! What a bet is expected to lose, per chip, each time it is decided (craps spec §4). No table of
//! house edges is kept: every throw is put through [`settle_roll`] until the bet is decided.
//!
//! A Buy or Lay bet's commission is part of what it is expected to lose. It is rounded to whole
//! chips, so those two bets' edge depends on the amount (ADR 0015).
//!
//! A Come or Don't come bet is decided once, travelling or with a number, so its expected loss is
//! that of the whole bet, whichever way it was decided (ADR 0014).

use std::collections::BTreeMap;

use crate::model::{Bet, BetKind, Outcome, Refusal, TableState};
use crate::settings::{Commission, Settings, commission};
use crate::settle::{point_after, settle_roll};

/// Pays in whole chips on every spot, and 5% of it, or of what it would win laid, is whole.
const STAKE: i64 = 600;
/// Far more than the longest race needs to settle to the last bit of an `f64`.
const PASSES: u32 = 200;
/// Where a bet can be while undecided: the table's point and the bet's own number.
type At = (Option<i64>, Bet);

#[derive(Default)]
struct Node {
    /// What the throws that decide the bet are worth.
    decided: f64,
    /// Where each other throw leaves it.
    next: Vec<At>,
}

/// The house edge of a bet under these settings, per chip of the bet: with commission paid on
/// placing, the commission is on top of those chips. Odds pay true odds and carry no commission,
/// so theirs is nothing.
pub fn house_edge(settings: &Settings, bet: Bet) -> Result<f64, Refusal> {
    edge_of(settings, bet, STAKE)
}

/// What `amount` on this spot is expected to lose, in chips, each time it is decided. The amount
/// has to be one the spot pays out evenly.
pub fn expected_loss(settings: &Settings, bet: Bet, amount: i64) -> Result<f64, Refusal> {
    Ok(edge_of(settings, bet, amount)? * amount as f64)
}

fn edge_of(settings: &Settings, bet: Bet, stake: i64) -> Result<f64, Refusal> {
    let start = match bet.kind {
        BetKind::PassOdds | BetKind::DontPassOdds | BetKind::ComeOdds | BetKind::DontComeOdds => {
            return Ok(0.0);
        }
        BetKind::Come => Bet::COME,
        BetKind::DontCome => Bet::DONT_COME,
        _ => bet,
    };
    let start = (None, start);
    let mut nodes: BTreeMap<At, Node> = BTreeMap::new();
    let mut open = vec![start];
    while let Some(at) = open.pop() {
        if nodes.contains_key(&at) {
            continue;
        }
        let node = throws(settings, at, stake)?;
        open.extend(node.next.iter().copied());
        nodes.insert(at, node);
    }

    let mut values: BTreeMap<At, f64> = nodes.keys().map(|&at| (at, 0.0)).collect();
    for _ in 0..PASSES {
        for (at, node) in &nodes {
            let value = node.next.iter().fold(node.decided, |sum, to| {
                sum + values.get(to).copied().unwrap_or(0.0) / 36.0
            });
            values.insert(*at, value);
        }
    }
    let placed = match settings.commission {
        Commission::OnBet => commission(bet, stake) as f64 / stake as f64,
        Commission::OnWin => 0.0,
    };
    Ok(placed - values.get(&start).copied().unwrap_or(0.0))
}

/// All 36 throws of the dice against one bet alone on the table.
fn throws(settings: &Settings, (point, bet): At, stake: i64) -> Result<Node, Refusal> {
    let mut state = TableState::new(settings.clone())?;
    state.point = point;
    state.bets.insert((String::new(), bet), stake);
    let mut node = Node::default();
    for die1 in 1..=6 {
        for die2 in 1..=6 {
            let total = die1 + die2;
            let settled = settle_roll(&state, die1, die2)?;
            // What a win leaves. Commission on placing is counted once, by the caller; what a
            // win takes then is for the next decision.
            let won = |paid: i64, taken: i64| match settings.commission {
                Commission::OnBet => paid,
                Commission::OnWin => paid - taken,
            };
            match settled
                .settlements
                .first()
                .map(|s| (s.outcome, won(s.paid, s.commission)))
            {
                Some((Outcome::Win, won)) => node.decided += won as f64 / stake as f64 / 36.0,
                Some((Outcome::Lose, _)) => node.decided -= 1.0 / 36.0,
                // Odds that are off; no bet followed here can be.
                Some((Outcome::Returned, _)) => {}
                _ => {
                    if let Some((_, moved)) = settled.bets.into_keys().next() {
                        node.next.push((point_after(point, total), moved));
                    }
                }
            }
        }
    }
    Ok(node)
}
