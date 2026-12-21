//! Events: what an accepted action did, read off `apply`'s result (oracle `events.py`,
//! crapless `docs/events.md`). Nothing here decides anything.

use std::collections::BTreeMap;

use crate::actions::Action;
use crate::apply::Applied;
use crate::json::Value;
use crate::model::{Refusal, TableState, add};
use crate::settings::Settings;
use crate::wire;

/// Raised when a rule change alters what a past action sequence does.
pub const RULES_VERSION: i64 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Without the `crapless.` prefix.
    pub name: &'static str,
    pub data: BTreeMap<String, Value>,
}

impl Event {
    fn new<const N: usize>(name: &'static str, data: [(&str, Value); N]) -> Event {
        Event {
            name,
            data: data.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        }
    }

    /// `{"type", "v", "data"}`, the core layer of an event.
    pub fn to_value(&self) -> Value {
        Value::obj([
            ("type", Value::Str(format!("crapless.{}", self.name))),
            ("v", Value::int(1)),
            ("data", Value::Obj(self.data.clone())),
        ])
    }
}

/// The first entry of a room. Its cause is the opening of the table, not an action.
pub fn table_opened(settings: &Settings) -> Event {
    Event::new(
        "table_opened",
        [
            ("settings", wire::settings_to_value(settings)),
            ("rules_version", Value::int(RULES_VERSION)),
        ],
    )
}

/// The events of one accepted action. An accepted action that changed nothing has none.
pub fn derive_events(
    before: &TableState,
    action: &Action,
    applied: &Applied,
) -> Result<Vec<Event>, Refusal> {
    let after = &applied.state;
    if after == before && applied.settlements.is_empty() {
        return Ok(Vec::new());
    }
    let mut events = Vec::new();
    match action {
        Action::Join { player } => {
            let bankroll = after.seat(player).map_or(0, |s| s.bankroll);
            events.push(Event::new(
                "seat_joined",
                [
                    ("seat", Value::str(player)),
                    ("bankroll", Value::int(bankroll)),
                ],
            ));
        }
        Action::Leave { player } => {
            let bankroll = before.seat(player).map_or(0, |s| s.bankroll);
            let taken: Vec<Value> = before
                .bets
                .iter()
                .filter(|((p, _), _)| p == player)
                .map(|((_, bet), amount)| {
                    Value::obj([
                        ("bet", wire::bet_to_value(bet)),
                        ("amount", Value::int(*amount)),
                    ])
                })
                .collect();
            events.push(Event::new(
                "seat_left",
                [
                    ("seat", Value::str(player)),
                    ("bankroll", Value::int(bankroll)),
                    ("bets", Value::Arr(taken)),
                ],
            ));
        }
        Action::Refill { player } => {
            let from = before.seat(player).map_or(0, |s| s.bankroll);
            let to = after.seat(player).map_or(0, |s| s.bankroll);
            events.push(Event::new(
                "bankroll_refilled",
                [
                    ("seat", Value::str(player)),
                    ("from", Value::int(from)),
                    ("to", Value::int(to)),
                ],
            ));
        }
        Action::SetPedantic { player, on } => {
            events.push(Event::new(
                "pedantic_set",
                [("seat", Value::str(player)), ("on", Value::Bool(*on))],
            ));
        }
        Action::SetBet { player, bet, .. } => {
            events.push(Event::new(
                "bet_set",
                [
                    ("seat", Value::str(player)),
                    ("bet", wire::bet_to_value(bet)),
                    ("from", Value::int(before.bet(player, bet))),
                    ("to", Value::int(after.bet(player, bet))),
                ],
            ));
        }
        Action::SetWorking {
            player,
            number,
            working,
            ..
        } => {
            events.push(Event::new(
                "working_set",
                [
                    ("seat", Value::str(player)),
                    ("number", Value::int(*number)),
                    ("working", Value::Bool(*working)),
                ],
            ));
        }
        Action::PassDice { .. } => {}
        Action::Roll {
            player,
            die1,
            die2,
            roll_number,
        } => {
            let (crate::actions::Loose::Int(a), crate::actions::Loose::Int(b)) = (die1, die2)
            else {
                return Err(Refusal::malformed("an accepted roll has whole-number dice"));
            };
            events.push(Event::new(
                "dice_rolled",
                [
                    ("seat", Value::str(player)),
                    ("die1", Value::int(*a)),
                    ("die2", Value::int(*b)),
                    ("total", Value::int(add(*a, *b)?)),
                    ("roll_number", Value::int(*roll_number)),
                ],
            ));
            let mut settlements = applied.settlements.clone();
            settlements.sort_by_key(|s| (before.position(&s.player), s.bet.clone()));
            for s in &settlements {
                events.push(Event::new(
                    "bet_settled",
                    [
                        ("seat", Value::str(&s.player)),
                        ("bet", wire::bet_to_value(&s.bet)),
                        ("outcome", Value::str(s.outcome.name())),
                        ("amount", Value::int(s.amount)),
                        ("paid", Value::int(s.paid)),
                        ("returned", Value::int(s.returned)),
                    ],
                ));
            }
        }
    }

    if before.point != after.point {
        events.push(Event::new(
            "point_changed",
            [
                ("from", Value::opt_int(before.point)),
                ("to", Value::opt_int(after.point)),
            ],
        ));
    }
    if before.shooter != after.shooter {
        events.push(Event::new(
            "shooter_changed",
            [
                ("from", Value::opt_str(before.shooter.as_deref())),
                ("to", Value::opt_str(after.shooter.as_deref())),
            ],
        ));
    }
    Ok(events)
}
