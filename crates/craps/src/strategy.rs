//! A strategy as data (craps ADR 0005, format 1, the craps repo's `docs/strategies.md`). It is
//! read strictly: a field or a word this format does not have is `malformed`, so a strategy
//! never does something other than what it says.

use std::collections::BTreeMap;

use core_common::json::Value;
use core_common::read::{Fields, array, bad, boolean, field, int, object, string};

use crate::model::{POINT_NUMBERS, Refusal};
use crate::settings::MAX_CHIPS;

pub const FORMAT: i64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strategy {
    pub id: String,
    pub version: i64,
    pub name: String,
    /// The table minimum its `chips` amounts are written for.
    pub base_minimum: Option<i64>,
    /// Each counter and where it starts.
    pub counters: BTreeMap<String, i64>,
    pub observe: Vec<Observe>,
    pub rules: Vec<Rule>,
}

/// Counter values, or one roll's effect on them.
pub type Counters = BTreeMap<String, i64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Is(i64),
    Within {
        at_least: Option<i64>,
        at_most: Option<i64>,
    },
}

impl Test {
    pub fn holds(self, n: i64) -> bool {
        match self {
            Test::Is(wanted) => n == wanted,
            Test::Within { at_least, at_most } => {
                at_least.is_none_or(|low| n >= low) && at_most.is_none_or(|high| n <= high)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DontCome {
    /// No Don't come bet anywhere.
    None,
    /// One still travelling.
    Waiting,
    /// One on a number.
    Numbered,
}

/// Every part given must hold. `point` is whether there is a point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub point: Option<bool>,
    pub covered: Option<Test>,
    pub dont_come: Option<DontCome>,
    pub counters: Vec<(String, Test)>,
}

/// What the throw just settled must have been.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RollCondition {
    pub total: Option<Vec<i64>>,
    /// Whether there was a point when the dice were thrown.
    pub point: Option<bool>,
    pub seven_out: Option<bool>,
    pub counters: Vec<(String, Test)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    To(i64),
    Add(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observe {
    pub on: RollCondition,
    pub set: Vec<(String, Change)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Pass,
    DontPass,
    Come,
    DontCome,
    /// Odds on every Pass and Come bet that has a number.
    OddsEach,
    Place(i64),
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    /// Times the table minimum.
    Units(i64),
    /// Times the strategy's scale.
    Chips(i64),
    /// Odds at the limit.
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub spot: Spot,
    pub amount: Amount,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub when: Condition,
    pub want: Vec<Want>,
    pub why: String,
}

/// The object holds these fields, may hold those, and holds no others.
fn shape<'a>(
    value: &'a Value,
    what: &str,
    required: &[&str],
    optional: &[&str],
) -> Result<&'a Fields, Refusal> {
    let fields = object(value, what)?;
    for key in required {
        if !fields.contains_key(*key) {
            return Err(Refusal::malformed(format!("{what} has no \"{key}\"")));
        }
    }
    let known = |k: &String| required.contains(&k.as_str()) || optional.contains(&k.as_str());
    if let Some(extra) = fields.keys().find(|k| !known(k)) {
        return Err(Refusal::malformed(format!(
            "{what} has an unknown field \"{extra}\""
        )));
    }
    Ok(fields)
}

fn list<T>(
    value: &Value,
    what: &str,
    read: impl FnMut(&Value) -> Result<T, Refusal>,
) -> Result<Vec<T>, Refusal> {
    array(value, what)?.iter().map(read).collect()
}

fn text(value: &Value, what: &str) -> Result<String, Refusal> {
    Ok(string(value, what)?.to_owned())
}

/// A chip amount or a multiple of one: 0 to 10^9.
fn count(value: &Value, what: &str) -> Result<i64, Refusal> {
    let n = int(value, what)?;
    if (0..=MAX_CHIPS).contains(&n) {
        Ok(n)
    } else {
        Err(bad(what, "from 0 to 1000000000").into())
    }
}

fn on_or_off(value: &Value, what: &str) -> Result<bool, Refusal> {
    match string(value, what)? {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(bad(what, "\"on\" or \"off\"").into()),
    }
}

fn test(value: &Value) -> Result<Test, Refusal> {
    let fields = shape(value, "a test", &[], &["is", "at_least", "at_most"])?;
    let get = |key: &str| fields.get(key).map(|v| int(v, "a test's number"));
    match (get("is"), get("at_least"), get("at_most")) {
        (Some(n), None, None) => Ok(Test::Is(n?)),
        (None, None, None) => Err(bad("a test", "{is} or {at_least, at_most}").into()),
        (None, low, high) => Ok(Test::Within {
            at_least: low.transpose()?,
            at_most: high.transpose()?,
        }),
        _ => Err(bad("a test", "{is} or {at_least, at_most}").into()),
    }
}

/// `{name: something}`, where every name is a declared counter.
fn by_counter<T>(
    value: &Value,
    what: &str,
    declared: &Counters,
    read: impl Fn(&Value) -> Result<T, Refusal>,
) -> Result<Vec<(String, T)>, Refusal> {
    object(value, what)?
        .iter()
        .map(|(name, item)| {
            if !declared.contains_key(name) {
                return Err(Refusal::malformed(format!("no counter \"{name}\"")));
            }
            Ok((name.clone(), read(item)?))
        })
        .collect()
}

fn condition(value: &Value, declared: &Counters) -> Result<Condition, Refusal> {
    let fields = shape(
        value,
        "a condition",
        &[],
        &["point", "covered", "dont_come", "counter"],
    )?;
    let dont_come = |v: &Value| match string(v, "dont_come")? {
        "none" => Ok(DontCome::None),
        "waiting" => Ok(DontCome::Waiting),
        "numbered" => Ok(DontCome::Numbered),
        _ => Err(Refusal::from(bad(
            "dont_come",
            "\"none\", \"waiting\" or \"numbered\"",
        ))),
    };
    Ok(Condition {
        point: fields
            .get("point")
            .map(|v| on_or_off(v, "point"))
            .transpose()?,
        covered: fields.get("covered").map(test).transpose()?,
        dont_come: fields.get("dont_come").map(dont_come).transpose()?,
        counters: match fields.get("counter") {
            Some(v) => by_counter(v, "counter", declared, test)?,
            None => Vec::new(),
        },
    })
}

fn roll_condition(value: &Value, declared: &Counters) -> Result<RollCondition, Refusal> {
    let fields = shape(
        value,
        "a roll condition",
        &[],
        &["total", "point", "seven_out", "counter"],
    )?;
    let totals = |v: &Value| list(v, "total", |n| Ok(int(n, "a total")?));
    Ok(RollCondition {
        total: fields.get("total").map(totals).transpose()?,
        point: fields
            .get("point")
            .map(|v| on_or_off(v, "point"))
            .transpose()?,
        seven_out: fields
            .get("seven_out")
            .map(|v| boolean(v, "seven_out"))
            .transpose()?,
        counters: match fields.get("counter") {
            Some(v) => by_counter(v, "counter", declared, test)?,
            None => Vec::new(),
        },
    })
}

fn change(value: &Value) -> Result<Change, Refusal> {
    let fields = shape(value, "a change", &[], &["to", "add"])?;
    match (fields.get("to"), fields.get("add")) {
        (Some(n), None) => Ok(Change::To(int(n, "to")?)),
        (None, Some(n)) => Ok(Change::Add(int(n, "add")?)),
        _ => Err(bad("a change", "{to} or {add}").into()),
    }
}

fn want(value: &Value, has_base: bool) -> Result<Want, Refusal> {
    let fields = shape(value, "a want", &["spot", "amount"], &["on", "number"])?;
    let spot = match string(field(fields, "spot")?, "a spot")? {
        "pass" => Spot::Pass,
        "dont_pass" => Spot::DontPass,
        "come" => Spot::Come,
        "dont_come" => Spot::DontCome,
        "field" => Spot::Field,
        "odds" => Spot::OddsEach,
        "place" => {
            let number = int(field(fields, "number")?, "a place number")?;
            if !POINT_NUMBERS.contains(&number) {
                return Err(bad("a place number", "4, 5, 6, 8, 9 or 10").into());
            }
            Spot::Place(number)
        }
        other => return Err(Refusal::malformed(format!("no spot \"{other}\""))),
    };
    let on = fields.get("on").map(|v| string(v, "on")).transpose()?;
    if on != (spot == Spot::OddsEach).then_some("each") {
        return Err(Refusal::malformed("\"on\": \"each\" goes with odds only"));
    }
    if fields.contains_key("number") != matches!(spot, Spot::Place(_)) {
        return Err(Refusal::malformed("\"number\" goes with place only"));
    }
    let amount = match field(fields, "amount")? {
        Value::Str(s) if s == "full" && spot == Spot::OddsEach => Amount::Full,
        other => {
            let fields = shape(other, "an amount", &[], &["units", "chips"])?;
            match (fields.get("units"), fields.get("chips")) {
                (Some(n), None) => Amount::Units(count(n, "units")?),
                (None, Some(n)) if has_base => Amount::Chips(count(n, "chips")?),
                (None, Some(_)) => {
                    return Err(Refusal::malformed("\"chips\" amounts need a base_minimum"));
                }
                _ => return Err(bad("an amount", "{units}, {chips} or odds' \"full\"").into()),
            }
        }
    };
    Ok(Want { spot, amount })
}

impl Strategy {
    pub fn from_value(value: &Value) -> Result<Strategy, Refusal> {
        let fields = shape(
            value,
            "a strategy",
            &[
                "format", "id", "version", "name", "sources", "choices", "counters", "observe",
                "rules",
            ],
            &["base_minimum"],
        )?;
        if int(field(fields, "format")?, "format")? != FORMAT {
            return Err(Refusal::malformed("this core reads strategy format 1"));
        }
        // Read for their shape only: the page shows them, the core does not use them.
        list(field(fields, "sources")?, "sources", |v| {
            let source = shape(v, "a source", &["name", "url"], &[])?;
            text(field(source, "name")?, "a source's name")?;
            text(field(source, "url")?, "a source's url")
        })?;
        list(field(fields, "choices")?, "choices", |v| {
            text(v, "a choice")
        })?;

        let base_minimum = fields
            .get("base_minimum")
            .map(|v| count(v, "base_minimum"))
            .transpose()?;
        if base_minimum == Some(0) {
            return Err(bad("base_minimum", "at least 1").into());
        }
        let counters: Counters = object(field(fields, "counters")?, "counters")?
            .iter()
            .map(|(name, start)| Ok((name.clone(), int(start, "a counter's start")?)))
            .collect::<Result<_, Refusal>>()?;
        let observe = list(field(fields, "observe")?, "observe", |v| {
            let rule = shape(v, "an observe rule", &["on", "set"], &[])?;
            Ok(Observe {
                on: roll_condition(field(rule, "on")?, &counters)?,
                set: by_counter(field(rule, "set")?, "set", &counters, change)?,
            })
        })?;
        let rules = list(field(fields, "rules")?, "rules", |v| {
            let rule = shape(v, "a rule", &["when", "want", "why"], &[])?;
            Ok(Rule {
                when: condition(field(rule, "when")?, &counters)?,
                want: list(field(rule, "want")?, "want", |w| {
                    want(w, base_minimum.is_some())
                })?,
                why: text(field(rule, "why")?, "why")?,
            })
        })?;
        Ok(Strategy {
            id: text(field(fields, "id")?, "id")?,
            version: int(field(fields, "version")?, "version")?,
            name: text(field(fields, "name")?, "name")?,
            base_minimum,
            counters,
            observe,
            rules,
        })
    }
}
