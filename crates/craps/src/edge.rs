//! What a bet is expected to lose, per chip, each time it is decided (craps spec §4). No table of
//! house edges is kept: every throw is put through [`settle_roll`] until the bet is decided.
//!
//! A Come or Don't come bet is decided once, travelling or with a number, so its expected loss is
//! that of the whole bet, whichever way it was decided (ADR 0014).

use std::collections::BTreeMap;

use crate::model::{Bet, BetKind, Outcome, Refusal, TableState};
use crate::settings::Settings;
use crate::settle::{point_after, settle_roll};

/// Pays in whole chips on every spot.
const STAKE: i64 = 30;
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

/// The house edge of a bet under these settings. Odds pay true odds, so theirs is nothing.
pub fn house_edge(settings: &Settings, bet: Bet) -> Result<f64, Refusal> {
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
        let node = throws(settings, at)?;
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
    Ok(-values.get(&start).copied().unwrap_or(0.0))
}

/// All 36 throws of the dice against one bet alone on the table.
fn throws(settings: &Settings, (point, bet): At) -> Result<Node, Refusal> {
    let mut state = TableState::new(settings.clone())?;
    state.point = point;
    state.bets.insert((String::new(), bet), STAKE);
    let mut node = Node::default();
    for die1 in 1..=6 {
        for die2 in 1..=6 {
            let total = die1 + die2;
            let settled = settle_roll(&state, total)?;
            match settled.settlements.first().map(|s| (s.outcome, s.paid)) {
                Some((Outcome::Win, paid)) => node.decided += paid as f64 / STAKE as f64 / 36.0,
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
