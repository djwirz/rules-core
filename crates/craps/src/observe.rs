//! `observe`: what a strategy remembers about a throw.

use crate::model::Refusal;
use crate::strategy::{Change, Counters, RollCondition, Strategy};

/// One throw, as `observe` sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub die1: i64,
    pub die2: i64,
    /// The point when the dice were thrown.
    pub point: Option<i64>,
}

impl Roll {
    pub fn total(&self) -> i64 {
        self.die1.saturating_add(self.die2)
    }

    pub fn seven_out(&self) -> bool {
        self.point.is_some() && self.total() == 7
    }
}

/// The counters as a strategy starts with them.
pub fn start(strategy: &Strategy) -> Counters {
    strategy.counters.clone()
}

/// The counters after a throw. Rules are tried in order, each against the counters as they were
/// before the throw, and only the first match changes a given counter.
pub fn observe(strategy: &Strategy, before: &Counters, roll: &Roll) -> Result<Counters, Refusal> {
    let mut after = before.clone();
    let mut changed: Vec<&str> = Vec::new();
    for rule in &strategy.observe {
        if !holds(&rule.on, before, roll) {
            continue;
        }
        for (name, change) in &rule.set {
            if changed.contains(&name.as_str()) {
                continue;
            }
            let value = after
                .get_mut(name)
                .ok_or_else(|| Refusal::malformed(format!("no counter \"{name}\"")))?;
            *value = match *change {
                Change::To(n) => n,
                Change::Add(n) => value
                    .checked_add(n)
                    .ok_or_else(|| Refusal::malformed("a number overflowed"))?,
            };
            changed.push(name);
        }
    }
    Ok(after)
}

fn holds(on: &RollCondition, counters: &Counters, roll: &Roll) -> bool {
    on.total.as_ref().is_none_or(|t| t.contains(&roll.total()))
        && on.point.is_none_or(|p| p == roll.point.is_some())
        && on.seven_out.is_none_or(|s| s == roll.seven_out())
        && on
            .counters
            .iter()
            .all(|(name, test)| counters.get(name).is_some_and(|&n| test.holds(n)))
}
