//! The canonical JSON form of settings, state, actions and bets (oracle `canonical.py`,
//! crapless `docs/events.md`). Strict where the oracle trusts its callers: a missing or unknown
//! field, a wrong type or an inconsistent state is `malformed` (spec §6), never a panic.

use std::collections::{BTreeMap, BTreeSet};

use crate::actions::{Action, Loose};
use crate::json::Value;
use crate::model::{Bet, BetKind, POINT_NUMBERS, Refusal, Seat, TableState};
use crate::settings::{Settings, ratio};
use crate::spots::SpotOptions;

type Fields = BTreeMap<String, Value>;

fn bad(what: &str, wanted: &str) -> Refusal {
    Refusal::malformed(format!("{what} must be {wanted}"))
}

fn object<'a>(value: &'a Value, what: &str) -> Result<&'a Fields, Refusal> {
    match value {
        Value::Obj(fields) => Ok(fields),
        _ => Err(bad(what, "an object")),
    }
}

/// The object has these fields and no others.
fn exactly(fields: &Fields, what: &str, keys: &[&str]) -> Result<(), Refusal> {
    for key in keys {
        if !fields.contains_key(*key) {
            return Err(Refusal::malformed(format!("{what} has no \"{key}\"")));
        }
    }
    if let Some(extra) = fields.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(Refusal::malformed(format!(
            "{what} has an unknown field \"{extra}\""
        )));
    }
    Ok(())
}

fn field<'a>(fields: &'a Fields, key: &str) -> Result<&'a Value, Refusal> {
    fields
        .get(key)
        .ok_or_else(|| Refusal::malformed(format!("\"{key}\" is missing")))
}

fn int(value: &Value, what: &str) -> Result<i64, Refusal> {
    match value {
        Value::Int(n) => Ok(*n),
        _ => Err(bad(what, "a whole number")),
    }
}

fn boolean(value: &Value, what: &str) -> Result<bool, Refusal> {
    match value {
        Value::Bool(b) => Ok(*b),
        _ => Err(bad(what, "true or false")),
    }
}

fn string<'a>(value: &'a Value, what: &str) -> Result<&'a str, Refusal> {
    match value {
        Value::Str(s) => Ok(s),
        _ => Err(bad(what, "text")),
    }
}

fn array<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, Refusal> {
    match value {
        Value::Arr(items) => Ok(items),
        _ => Err(bad(what, "a list")),
    }
}

fn opt_int(value: &Value, what: &str) -> Result<Option<i64>, Refusal> {
    match value {
        Value::Null => Ok(None),
        other => int(other, what).map(Some),
    }
}

fn loose(value: &Value) -> Loose {
    match value {
        Value::Int(n) => Loose::Int(*n),
        _ => Loose::Other,
    }
}

// Bets

pub fn bet_to_value(bet: &Bet) -> Value {
    Value::obj([
        ("kind", Value::str(bet.kind.name())),
        ("number", Value::opt_int(bet.number)),
    ])
}

pub fn bet_from_value(value: &Value) -> Result<Bet, Refusal> {
    let fields = object(value, "a bet")?;
    exactly(fields, "a bet", &["kind", "number"])?;
    let name = string(field(fields, "kind")?, "a bet's kind")?;
    let kind = BetKind::parse(name)
        .ok_or_else(|| Refusal::malformed(format!("no bet kind \"{name}\"")))?;
    let number = opt_int(field(fields, "number")?, "a bet's number")?;
    Bet::new(kind, number).map_err(Refusal::malformed)
}

// Settings

pub fn settings_to_value(settings: &Settings) -> Value {
    let pays = settings
        .place_pays
        .iter()
        .map(|(number, (top, bottom))| {
            (
                number.to_string(),
                Value::Arr(vec![Value::int(*top), Value::int(*bottom)]),
            )
        })
        .collect();
    Value::obj([
        ("min_bet", Value::int(settings.min_bet)),
        (
            "pedantic_place_min",
            Value::int(settings.pedantic_place_min),
        ),
        ("max_bet", Value::int(settings.max_bet)),
        ("odds_multiple", Value::int(settings.odds_multiple)),
        ("place_pays", Value::Obj(pays)),
        (
            "come_odds_on_come_out",
            Value::Bool(settings.come_odds_on_come_out),
        ),
        ("starting_bankroll", Value::int(settings.starting_bankroll)),
    ])
}

pub fn settings_from_value(value: &Value) -> Result<Settings, Refusal> {
    let fields = object(value, "settings")?;
    exactly(
        fields,
        "settings",
        &[
            "min_bet",
            "pedantic_place_min",
            "max_bet",
            "odds_multiple",
            "place_pays",
            "come_odds_on_come_out",
            "starting_bankroll",
        ],
    )?;
    let mut pays = BTreeMap::new();
    for (key, pair) in object(field(fields, "place_pays")?, "place_pays")? {
        let number: i64 = key
            .parse()
            .ok()
            .filter(|n: &i64| n.to_string() == *key)
            .ok_or_else(|| Refusal::malformed(format!("place_pays has a bad number \"{key}\"")))?;
        let parts = array(pair, "a place pay")?;
        let [top, bottom] = parts.as_slice() else {
            return Err(bad("a place pay", "a pair [numerator, denominator]"));
        };
        let pay = ratio(int(top, "a place pay")?, int(bottom, "a place pay")?)
            .map_err(Refusal::malformed)?;
        pays.insert(number, pay);
    }
    Settings::new(
        int(field(fields, "min_bet")?, "min_bet")?,
        int(field(fields, "pedantic_place_min")?, "pedantic_place_min")?,
        int(field(fields, "max_bet")?, "max_bet")?,
        int(field(fields, "odds_multiple")?, "odds_multiple")?,
        pays,
        boolean(
            field(fields, "come_odds_on_come_out")?,
            "come_odds_on_come_out",
        )?,
        int(field(fields, "starting_bankroll")?, "starting_bankroll")?,
    )
}

// State

/// `state_to_json`: bets and the working set sorted by seat position, then spot.
pub fn state_to_value(state: &TableState) -> Value {
    let seats = state
        .seats
        .iter()
        .map(|s| {
            Value::obj([
                ("player", Value::str(&s.player)),
                ("bankroll", Value::int(s.bankroll)),
                ("pedantic", Value::Bool(s.pedantic)),
            ])
        })
        .collect();
    let mut bets: Vec<_> = state.bets.iter().collect();
    bets.sort_by_key(|((player, bet), _)| (state.position(player), (*bet).clone()));
    let bets = bets
        .into_iter()
        .map(|((player, bet), amount)| {
            Value::obj([
                ("seat", Value::str(player)),
                ("bet", bet_to_value(bet)),
                ("amount", Value::int(*amount)),
            ])
        })
        .collect();
    let mut working: Vec<_> = state.working.iter().collect();
    working.sort_by_key(|(player, number)| (state.position(player), *number));
    let working = working
        .into_iter()
        .map(|(player, number)| Value::Arr(vec![Value::str(player), Value::int(*number)]))
        .collect();
    Value::obj([
        ("settings", settings_to_value(&state.settings)),
        ("seats", Value::Arr(seats)),
        ("shooter", Value::opt_str(state.shooter.as_deref())),
        ("point", Value::opt_int(state.point)),
        ("roll_number", Value::int(state.roll_number)),
        ("bets", Value::Arr(bets)),
        ("working", Value::Arr(working)),
    ])
}

pub fn state_from_value(value: &Value) -> Result<TableState, Refusal> {
    let fields = object(value, "a state")?;
    exactly(
        fields,
        "a state",
        &[
            "settings",
            "seats",
            "shooter",
            "point",
            "roll_number",
            "bets",
            "working",
        ],
    )?;
    // Bad settings inside a state mean the state is not well formed (ADR 0005).
    let settings =
        settings_from_value(field(fields, "settings")?).map_err(|refusal| match refusal {
            Refusal::BadSettings(reason) => {
                Refusal::malformed(format!("the state holds bad settings: {reason}"))
            }
            other => other,
        })?;

    let mut seats = Vec::new();
    for item in array(field(fields, "seats")?, "seats")? {
        let seat = object(item, "a seat")?;
        exactly(seat, "a seat", &["player", "bankroll", "pedantic"])?;
        let player = string(field(seat, "player")?, "a seat's player")?.to_owned();
        if seats.iter().any(|s: &Seat| s.player == player) {
            return Err(Refusal::malformed(format!("{player:?} has two seats")));
        }
        seats.push(Seat {
            player,
            bankroll: int(field(seat, "bankroll")?, "a bankroll")?,
            pedantic: boolean(field(seat, "pedantic")?, "pedantic")?,
        });
    }
    let seated = |player: &str| seats.iter().any(|s| s.player == player);

    let shooter = match field(fields, "shooter")? {
        Value::Null => None,
        other => Some(string(other, "the shooter")?.to_owned()),
    };
    if shooter.as_deref().is_some_and(|s| !seated(s)) {
        return Err(Refusal::malformed("the shooter has no seat"));
    }
    let point = opt_int(field(fields, "point")?, "the point")?;
    if point.is_some_and(|p| !POINT_NUMBERS.contains(&p)) {
        return Err(Refusal::malformed(
            "the point must be null or a point number",
        ));
    }

    let mut bets = BTreeMap::new();
    for item in array(field(fields, "bets")?, "bets")? {
        let entry = object(item, "a bet entry")?;
        exactly(entry, "a bet entry", &["seat", "bet", "amount"])?;
        let player = string(field(entry, "seat")?, "a bet's seat")?.to_owned();
        if !seated(&player) {
            return Err(Refusal::malformed(format!(
                "a bet belongs to {player:?}, who has no seat"
            )));
        }
        let bet = bet_from_value(field(entry, "bet")?)?;
        let amount = int(field(entry, "amount")?, "a bet's amount")?;
        if bets.insert((player, bet), amount).is_some() {
            return Err(Refusal::malformed("a spot is listed twice"));
        }
    }

    let mut working = BTreeSet::new();
    for item in array(field(fields, "working")?, "working")? {
        let [player, number] = array(item, "a working entry")?.as_slice() else {
            return Err(bad("a working entry", "a pair [player, number]"));
        };
        let player = string(player, "a working player")?.to_owned();
        if !seated(&player) {
            return Err(Refusal::malformed(format!("{player:?} has no seat")));
        }
        working.insert((player, int(number, "a working number")?));
    }

    Ok(TableState {
        settings,
        seats,
        shooter,
        point,
        roll_number: int(field(fields, "roll_number")?, "roll_number")?,
        bets,
        working,
    })
}

// Actions

pub fn action_from_value(value: &Value) -> Result<Action, Refusal> {
    let fields = object(value, "an action")?;
    let kind = string(field(fields, "type")?, "an action's type")?;
    let player = |fields: &Fields| string(field(fields, "player")?, "a player").map(str::to_owned);
    match kind {
        "join" | "leave" | "refill" => {
            exactly(fields, "an action", &["type", "player"])?;
            let player = player(fields)?;
            Ok(match kind {
                "join" => Action::Join { player },
                "leave" => Action::Leave { player },
                _ => Action::Refill { player },
            })
        }
        "set_pedantic" => {
            exactly(fields, "an action", &["type", "player", "on"])?;
            Ok(Action::SetPedantic {
                player: player(fields)?,
                on: boolean(field(fields, "on")?, "on")?,
            })
        }
        "set_bet" => {
            exactly(
                fields,
                "an action",
                &["type", "player", "bet", "amount", "roll_number"],
            )?;
            Ok(Action::SetBet {
                player: player(fields)?,
                bet: bet_from_value(field(fields, "bet")?)?,
                amount: loose(field(fields, "amount")?),
                roll_number: int(field(fields, "roll_number")?, "roll_number")?,
            })
        }
        "set_working" => {
            exactly(
                fields,
                "an action",
                &["type", "player", "number", "working", "roll_number"],
            )?;
            Ok(Action::SetWorking {
                player: player(fields)?,
                number: int(field(fields, "number")?, "number")?,
                working: boolean(field(fields, "working")?, "working")?,
                roll_number: int(field(fields, "roll_number")?, "roll_number")?,
            })
        }
        "pass_dice" => {
            exactly(fields, "an action", &["type", "player", "roll_number"])?;
            Ok(Action::PassDice {
                player: player(fields)?,
                roll_number: int(field(fields, "roll_number")?, "roll_number")?,
            })
        }
        "roll" => {
            exactly(
                fields,
                "an action",
                &["type", "player", "die1", "die2", "roll_number"],
            )?;
            Ok(Action::Roll {
                player: player(fields)?,
                die1: loose(field(fields, "die1")?),
                die2: loose(field(fields, "die2")?),
                roll_number: int(field(fields, "roll_number")?, "roll_number")?,
            })
        }
        other => Err(Refusal::malformed(format!("unknown action type {other:?}"))),
    }
}

pub fn spot_options_to_value(options: &SpotOptions) -> Value {
    Value::obj([
        ("amount", Value::int(options.amount)),
        ("step", Value::int(options.step)),
        ("low", Value::opt_int(options.low)),
        ("high", Value::opt_int(options.high)),
        ("removable", Value::Bool(options.removable)),
    ])
}
