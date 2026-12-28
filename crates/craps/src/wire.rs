//! The canonical JSON of settings, state, actions and the strategy values
//! (docs/craps-boundary.md). A missing or unknown field, a wrong type or a table that does not
//! hang together is `malformed`, never a panic.

use std::collections::BTreeMap;

use core_common::json::{MAX_SAFE, Value};
use core_common::read::{array, bad, boolean, exactly, field, int, object, opt_int, string};

use crate::apply::Action;
use crate::batch::{Comparison, Ended, Request, Run, Spread, Summary};
use crate::decide::{Capped, Decision, Short, Step, Stop};
use crate::model::{
    Bet, BetKind, Outcome, POINT_NUMBERS, Refusal, Rejection, Seat, Settlement, TableState,
};
use crate::observe::Roll;
use crate::settings::{Barred, Commission, FieldPays, OddsMultiples, Settings};
use crate::spots::SpotOptions;
use crate::strategy::Counters;

impl BetKind {
    pub fn name(self) -> &'static str {
        match self {
            BetKind::Pass => "pass",
            BetKind::DontPass => "dont_pass",
            BetKind::PassOdds => "pass_odds",
            BetKind::DontPassOdds => "dont_pass_odds",
            BetKind::Come => "come",
            BetKind::DontCome => "dont_come",
            BetKind::ComeOdds => "come_odds",
            BetKind::DontComeOdds => "dont_come_odds",
            BetKind::Place => "place",
            BetKind::Field => "field",
            BetKind::Buy => "buy",
            BetKind::Lay => "lay",
            BetKind::Hardway => "hardway",
            BetKind::AnySeven => "any_seven",
            BetKind::AnyCraps => "any_craps",
            BetKind::Two => "two",
            BetKind::Three => "three",
            BetKind::Eleven => "eleven",
            BetKind::Twelve => "twelve",
        }
    }
}

// Bets

pub fn bet_to_value(bet: Bet) -> Value {
    Value::obj([
        ("kind", Value::str(bet.kind.name())),
        ("number", Value::opt_int(bet.number)),
    ])
}

pub fn bet_from_value(value: &Value) -> Result<Bet, Refusal> {
    let fields = object(value, "a bet")?;
    exactly(fields, "a bet", &["kind", "number"])?;
    let name = string(field(fields, "kind")?, "a bet's kind")?;
    let kind = BetKind::ALL
        .into_iter()
        .find(|k| k.name() == name)
        .ok_or_else(|| Refusal::malformed(format!("no bet kind \"{name}\"")))?;
    let number = opt_int(field(fields, "number")?, "a bet's number")?;
    let bet = Bet { kind, number };
    if !bet.exists() {
        return Err(Refusal::malformed("there is no such spot"));
    }
    Ok(bet)
}

// Settings

pub fn settings_to_value(s: &Settings) -> Value {
    let field_pays = match s.field_pays {
        FieldPays::LasVegas => "las_vegas",
        FieldPays::Pennsylvania => "pennsylvania",
    };
    let commission = match s.commission {
        Commission::OnBet => "on_bet",
        Commission::OnWin => "on_win",
    };
    Value::obj([
        ("min_bet", Value::int(s.min_bet)),
        ("max_bet", Value::int(s.max_bet)),
        ("starting_bankroll", Value::int(s.starting_bankroll)),
        (
            "odds",
            Value::obj([
                ("four_ten", Value::int(s.odds.four_ten)),
                ("five_nine", Value::int(s.odds.five_nine)),
                ("six_eight", Value::int(s.odds.six_eight)),
            ]),
        ),
        ("lay_multiple", Value::int(s.lay_multiple)),
        ("field_pays", Value::str(field_pays)),
        ("barred", Value::int(s.barred.total())),
        ("place_on_come_out", Value::Bool(s.place_on_come_out)),
        (
            "come_odds_on_come_out",
            Value::Bool(s.come_odds_on_come_out),
        ),
        (
            "dont_come_odds_on_come_out",
            Value::Bool(s.dont_come_odds_on_come_out),
        ),
        ("commission", Value::str(commission)),
        ("hardways_on_come_out", Value::Bool(s.hardways_on_come_out)),
    ])
}

/// Any of the settings; the ones left out are the defaults. An unknown field is refused. The
/// limits are not checked here: [`TableState::new`] does that.
pub fn settings_from_value(value: &Value) -> Result<Settings, Refusal> {
    let mut s = Settings::default();
    for (key, v) in object(value, "settings")? {
        match key.as_str() {
            "min_bet" => s.min_bet = int(v, key)?,
            "max_bet" => s.max_bet = int(v, key)?,
            "starting_bankroll" => s.starting_bankroll = int(v, key)?,
            "odds" => {
                let odds = object(v, key)?;
                exactly(odds, key, &["four_ten", "five_nine", "six_eight"])?;
                s.odds = OddsMultiples {
                    four_ten: int(field(odds, "four_ten")?, "four_ten")?,
                    five_nine: int(field(odds, "five_nine")?, "five_nine")?,
                    six_eight: int(field(odds, "six_eight")?, "six_eight")?,
                };
            }
            "lay_multiple" => s.lay_multiple = int(v, key)?,
            "field_pays" => {
                s.field_pays = match string(v, key)? {
                    "las_vegas" => FieldPays::LasVegas,
                    "pennsylvania" => FieldPays::Pennsylvania,
                    _ => return Err(bad(key, "\"las_vegas\" or \"pennsylvania\"").into()),
                };
            }
            "barred" => {
                s.barred = match int(v, key)? {
                    2 => Barred::Two,
                    12 => Barred::Twelve,
                    _ => return Err(bad(key, "2 or 12").into()),
                };
            }
            "place_on_come_out" => s.place_on_come_out = boolean(v, key)?,
            "come_odds_on_come_out" => s.come_odds_on_come_out = boolean(v, key)?,
            "dont_come_odds_on_come_out" => s.dont_come_odds_on_come_out = boolean(v, key)?,
            "commission" => {
                s.commission = match string(v, key)? {
                    "on_bet" => Commission::OnBet,
                    "on_win" => Commission::OnWin,
                    _ => return Err(bad(key, "\"on_bet\" or \"on_win\"").into()),
                };
            }
            "hardways_on_come_out" => s.hardways_on_come_out = boolean(v, key)?,
            other => {
                return Err(Refusal::malformed(format!(
                    "settings has an unknown field \"{other}\""
                )));
            }
        }
    }
    Ok(s)
}

// State

/// Seats in seat order; bets by seat position, then spot.
pub fn state_to_value(state: &TableState) -> Value {
    let seats = state
        .seats
        .iter()
        .map(|s| {
            Value::obj([
                ("player", Value::str(&s.player)),
                ("bankroll", Value::int(s.bankroll)),
            ])
        })
        .collect();
    let mut bets: Vec<_> = state.bets.iter().collect();
    bets.sort_by_key(|((player, bet), _)| {
        (state.seats.iter().position(|s| &s.player == player), *bet)
    });
    let bets = bets
        .into_iter()
        .map(|((player, bet), amount)| {
            Value::obj([
                ("seat", Value::str(player)),
                ("bet", bet_to_value(*bet)),
                ("amount", Value::int(*amount)),
            ])
        })
        .collect();
    Value::obj([
        ("settings", settings_to_value(&state.settings)),
        ("seats", Value::Arr(seats)),
        ("shooter", Value::opt_str(state.shooter.as_deref())),
        ("point", Value::opt_int(state.point)),
        ("roll_number", Value::int(state.roll_number)),
        ("bets", Value::Arr(bets)),
    ])
}

const SETTING_NAMES: [&str; 12] = [
    "min_bet",
    "max_bet",
    "starting_bankroll",
    "odds",
    "lay_multiple",
    "field_pays",
    "barred",
    "place_on_come_out",
    "come_odds_on_come_out",
    "dont_come_odds_on_come_out",
    "commission",
    "hardways_on_come_out",
];

fn at_least(value: &Value, what: &str, low: i64) -> Result<i64, Refusal> {
    let n = int(value, what)?;
    if (low..=MAX_SAFE).contains(&n) {
        Ok(n)
    } else {
        Err(bad(what, &format!("at least {low}")).into())
    }
}

fn point_from(value: &Value) -> Result<Option<i64>, Refusal> {
    let point = opt_int(value, "the point")?;
    if point.is_some_and(|p| !POINT_NUMBERS.contains(&p)) {
        return Err(Refusal::malformed(
            "the point must be null or a point number",
        ));
    }
    Ok(point)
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
        ],
    )?;
    // Inside a state every setting is written, and bad ones mean the state is not well formed.
    let written = object(field(fields, "settings")?, "settings")?;
    exactly(written, "settings", &SETTING_NAMES)?;
    let settings = settings_from_value(field(fields, "settings")?)?;
    settings.check().map_err(|refusal| {
        Refusal::malformed(format!(
            "the state holds bad settings: {}",
            refusal.parts().1
        ))
    })?;

    let mut seats: Vec<Seat> = Vec::new();
    for item in array(field(fields, "seats")?, "seats")? {
        let seat = object(item, "a seat")?;
        exactly(seat, "a seat", &["player", "bankroll"])?;
        let player = string(field(seat, "player")?, "a seat's player")?.to_owned();
        if seats.iter().any(|s| s.player == player) {
            return Err(Refusal::malformed(format!("{player:?} has two seats")));
        }
        let bankroll = at_least(field(seat, "bankroll")?, "a bankroll", 0)?;
        seats.push(Seat { player, bankroll });
    }
    let seated = |player: &str| seats.iter().any(|s| s.player == player);

    let shooter = match field(fields, "shooter")? {
        Value::Null => None,
        other => Some(string(other, "the shooter")?.to_owned()),
    };
    if shooter.as_deref().is_some_and(|s| !seated(s)) {
        return Err(Refusal::malformed("the shooter has no seat"));
    }
    let point = point_from(field(fields, "point")?)?;
    let roll_number = at_least(field(fields, "roll_number")?, "roll_number", 0)?;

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
        let amount = at_least(field(entry, "amount")?, "a bet's amount", 1)?;
        if bets.insert((player, bet), amount).is_some() {
            return Err(Refusal::malformed("a spot is listed twice"));
        }
    }
    Ok(TableState {
        settings,
        seats,
        shooter,
        point,
        roll_number,
        bets,
    })
}

// Actions

pub fn action_from_value(value: &Value) -> Result<Action, Refusal> {
    let fields = object(value, "an action")?;
    let kind = string(field(fields, "type")?, "an action's type")?;
    let player = || string(field(fields, "player")?, "a player").map(str::to_owned);
    // An amount or a die that is not a whole number is a rule's refusal, not a broken message.
    let loose = |key: &str, code: Rejection, reason: &str| match field(fields, key)? {
        Value::Int(n) => Ok(*n),
        _ => Err(Refusal::rule(code, reason)),
    };
    let die = |key| loose(key, Rejection::BadDice, "Each die shows 1 to 6.");
    match kind {
        "join" | "leave" | "refill" => {
            exactly(fields, "an action", &["type", "player"])?;
            let player = player()?;
            Ok(match kind {
                "join" => Action::Join { player },
                "leave" => Action::Leave { player },
                _ => Action::Refill { player },
            })
        }
        "set_bet" => {
            exactly(
                fields,
                "an action",
                &["type", "player", "bet", "amount", "roll_number"],
            )?;
            Ok(Action::SetBet {
                player: player()?,
                bet: bet_from_value(field(fields, "bet")?)?,
                amount: loose(
                    "amount",
                    Rejection::BadAmount,
                    "A bet is a whole number of chips.",
                )?,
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
                player: player()?,
                die1: die("die1")?,
                die2: die("die2")?,
                roll_number: int(field(fields, "roll_number")?, "roll_number")?,
            })
        }
        other => Err(Refusal::malformed(format!("unknown action type {other:?}"))),
    }
}

/// Only for the `set_bet` actions `decide` makes.
fn set_bet_to_value(action: &Action) -> Value {
    match action {
        Action::SetBet {
            player,
            bet,
            amount,
            roll_number,
        } => Value::obj([
            ("type", Value::str("set_bet")),
            ("player", Value::str(player)),
            ("bet", bet_to_value(*bet)),
            ("amount", Value::int(*amount)),
            ("roll_number", Value::int(*roll_number)),
        ]),
        _ => Value::Null,
    }
}

// What a roll did

pub fn settlement_to_value(s: &Settlement) -> Value {
    let outcome = match s.outcome {
        Outcome::Win => "win",
        Outcome::Lose => "lose",
        Outcome::Push => "push",
        Outcome::Returned => "returned",
        Outcome::Moved => "moved",
    };
    Value::obj([
        ("player", Value::str(&s.player)),
        ("bet", bet_to_value(s.bet)),
        ("outcome", Value::str(outcome)),
        ("amount", Value::int(s.amount)),
        ("paid", Value::int(s.paid)),
        ("returned", Value::int(s.returned)),
        ("commission", Value::int(s.commission)),
    ])
}

pub fn roll_to_value(roll: &Roll) -> Value {
    Value::obj([
        ("die1", Value::int(roll.die1)),
        ("die2", Value::int(roll.die2)),
        ("total", Value::int(roll.total())),
        ("point", Value::opt_int(roll.point)),
        ("seven_out", Value::Bool(roll.seven_out())),
    ])
}

/// A roll as `apply` wrote it. `total` and `seven_out` must agree with the dice and the point.
pub fn roll_from_value(value: &Value) -> Result<Roll, Refusal> {
    let fields = object(value, "a roll")?;
    exactly(
        fields,
        "a roll",
        &["die1", "die2", "total", "point", "seven_out"],
    )?;
    let die = |key: &str| {
        let n = int(field(fields, key)?, "a die")?;
        if (1..=6).contains(&n) {
            Ok(n)
        } else {
            Err(Refusal::from(bad("a die", "from 1 to 6")))
        }
    };
    let roll = Roll {
        die1: die("die1")?,
        die2: die("die2")?,
        point: point_from(field(fields, "point")?)?,
    };
    if int(field(fields, "total")?, "total")? != roll.total()
        || boolean(field(fields, "seven_out")?, "seven_out")? != roll.seven_out()
    {
        return Err(Refusal::malformed("the roll does not add up"));
    }
    Ok(roll)
}

// Strategy memory and decisions

pub fn memory_to_value(counters: &Counters) -> Value {
    Value::Obj(
        counters
            .iter()
            .map(|(name, n)| (name.clone(), Value::int(*n)))
            .collect(),
    )
}

/// The memory holds exactly the strategy's counters.
pub fn memory_from_value(value: &Value, declared: &Counters) -> Result<Counters, Refusal> {
    let fields = object(value, "a memory")?;
    let names: Vec<&str> = declared.keys().map(String::as_str).collect();
    exactly(fields, "a memory", &names)?;
    fields
        .iter()
        .map(|(name, n)| Ok((name.clone(), int(n, "a counter")?)))
        .collect()
}

fn step_to_value(step: &Step) -> Value {
    Value::obj([
        ("action", set_bet_to_value(&step.action)),
        ("why", Value::str(&step.why)),
        ("capped", Value::opt_int(step.capped)),
    ])
}

fn capped_to_value(capped: &Capped) -> Value {
    Value::obj([
        ("bet", bet_to_value(capped.bet)),
        ("asked", Value::int(capped.asked)),
        ("amount", Value::int(capped.amount)),
    ])
}

fn short_to_value(short: &Short) -> Value {
    Value::obj([
        ("bet", bet_to_value(short.bet)),
        ("needed", Value::int(short.needed)),
        ("bankroll", Value::int(short.bankroll)),
    ])
}

fn stop_to_value(stop: &Stop) -> Value {
    Value::obj([
        ("code", Value::str(stop.rejected.code.code())),
        ("reason", Value::str(&stop.rejected.reason)),
        ("bet", bet_to_value(stop.bet)),
        ("amount", Value::int(stop.amount)),
        ("why", Value::str(&stop.why)),
    ])
}

/// The `actions`, `capped`, `short` and `stop` of a decision.
pub fn decision_to_values(decision: &Decision) -> [(&'static str, Value); 4] {
    [
        (
            "actions",
            Value::Arr(decision.actions.iter().map(step_to_value).collect()),
        ),
        (
            "capped",
            Value::Arr(decision.capped.iter().map(capped_to_value).collect()),
        ),
        (
            "short",
            decision.short.as_ref().map_or(Value::Null, short_to_value),
        ),
        (
            "stop",
            decision.stop.as_ref().map_or(Value::Null, stop_to_value),
        ),
    ]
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

// Many runs

pub fn request_from_value(value: &Value) -> Result<Request, Refusal> {
    let fields = object(value, "a batch request")?;
    exactly(
        fields,
        "a batch request",
        &["settings", "rolls", "seeds", "curves"],
    )?;
    let seeds = array(field(fields, "seeds")?, "seeds")?
        .iter()
        .map(|seed| Ok(string(seed, "a seed")?.to_owned()))
        .collect::<Result<_, Refusal>>()?;
    Ok(Request {
        settings: settings_from_value(field(fields, "settings")?)?,
        rolls: int(field(fields, "rolls")?, "rolls")?,
        seeds,
        curves: int(field(fields, "curves")?, "curves")?,
    })
}

fn ended_name(ended: Ended) -> &'static str {
    match ended {
        Ended::Rolls => "rolls",
        Ended::Short => "short",
        Ended::Stop => "stop",
    }
}

pub fn run_to_value(run: &Run) -> Value {
    let curve = run.curve.as_ref().map_or(Value::Null, |curve| {
        Value::Arr(curve.iter().map(|&n| Value::int(n)).collect())
    });
    Value::obj([
        ("seed", Value::str(&run.seed)),
        ("ended", Value::str(ended_name(run.ended))),
        ("rolls", Value::int(run.rolls)),
        ("start", Value::int(run.start)),
        ("end", Value::int(run.end)),
        ("high", Value::int(run.high)),
        ("low", Value::int(run.low)),
        ("total_bet", Value::int(run.total_bet)),
        ("expected_loss_micro", Value::int(run.expected_loss_micro)),
        ("capped", Value::Bool(run.capped)),
        ("stop", Value::opt_str(run.stop.as_deref())),
        ("curve", curve),
    ])
}

fn run_from_value(value: &Value) -> Result<Run, Refusal> {
    let fields = object(value, "a run")?;
    exactly(
        fields,
        "a run",
        &[
            "seed",
            "ended",
            "rolls",
            "start",
            "end",
            "high",
            "low",
            "total_bet",
            "expected_loss_micro",
            "capped",
            "stop",
            "curve",
        ],
    )?;
    let number = |key: &str| -> Result<i64, Refusal> { Ok(int(field(fields, key)?, key)?) };
    let name = string(field(fields, "ended")?, "ended")?;
    let ended = [Ended::Rolls, Ended::Short, Ended::Stop]
        .into_iter()
        .find(|&e| ended_name(e) == name)
        .ok_or_else(|| Refusal::malformed("ended is rolls, short or stop"))?;
    let stop = match field(fields, "stop")? {
        Value::Null => None,
        other => Some(string(other, "stop")?.to_owned()),
    };
    let curve = match field(fields, "curve")? {
        Value::Null => None,
        other => Some(
            array(other, "a curve")?
                .iter()
                .map(|n| Ok(int(n, "a curve")?))
                .collect::<Result<_, Refusal>>()?,
        ),
    };
    Ok(Run {
        seed: string(field(fields, "seed")?, "a seed")?.to_owned(),
        ended,
        rolls: number("rolls")?,
        start: number("start")?,
        end: number("end")?,
        high: number("high")?,
        low: number("low")?,
        total_bet: number("total_bet")?,
        expected_loss_micro: number("expected_loss_micro")?,
        capped: boolean(field(fields, "capped")?, "capped")?,
        stop,
        curve,
    })
}

pub fn runs_from_value(value: &Value) -> Result<Vec<Run>, Refusal> {
    array(value, "runs")?.iter().map(run_from_value).collect()
}

fn spread_to_value(spread: &Spread) -> Value {
    Value::obj([
        ("min", Value::int(spread.min)),
        ("p10", Value::int(spread.p10)),
        ("p25", Value::int(spread.p25)),
        ("median", Value::int(spread.median)),
        ("p75", Value::int(spread.p75)),
        ("p90", Value::int(spread.p90)),
        ("max", Value::int(spread.max)),
        ("total", Value::int(spread.total)),
    ])
}

pub fn summary_to_value(summary: &Summary) -> Value {
    Value::obj([
        ("runs", Value::int(summary.runs)),
        ("short", Value::int(summary.short)),
        ("stopped", Value::int(summary.stopped)),
        ("capped", Value::int(summary.capped)),
        ("ahead", Value::int(summary.ahead)),
        ("end", spread_to_value(&summary.end)),
        ("total_bet", spread_to_value(&summary.total_bet)),
        (
            "expected_loss_micro",
            spread_to_value(&summary.expected_loss_micro),
        ),
    ])
}

pub fn comparison_to_values(comparison: &Comparison) -> [(&'static str, Value); 6] {
    [
        ("a", summary_to_value(&comparison.a)),
        ("b", summary_to_value(&comparison.b)),
        ("difference", spread_to_value(&comparison.difference)),
        ("a_ahead", Value::int(comparison.a_ahead)),
        ("b_ahead", Value::int(comparison.b_ahead)),
        ("level", Value::int(comparison.level)),
    ]
}
