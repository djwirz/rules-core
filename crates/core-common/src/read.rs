//! Typed reads from a [`Value`]. A wrong shape is a sentence for a `malformed` refusal; each
//! game turns it into its own refusal type through `From<Malformed>`.

use std::collections::BTreeMap;

use crate::json::Value;

/// Why a value could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

pub type Fields = BTreeMap<String, Value>;

/// "`what` must be `wanted`".
pub fn bad(what: &str, wanted: &str) -> Malformed {
    Malformed(format!("{what} must be {wanted}"))
}

pub fn object<'a>(value: &'a Value, what: &str) -> Result<&'a Fields, Malformed> {
    match value {
        Value::Obj(fields) => Ok(fields),
        _ => Err(bad(what, "an object")),
    }
}

/// The object has these fields and no others.
pub fn exactly(fields: &Fields, what: &str, keys: &[&str]) -> Result<(), Malformed> {
    for key in keys {
        if !fields.contains_key(*key) {
            return Err(Malformed(format!("{what} has no \"{key}\"")));
        }
    }
    if let Some(extra) = fields.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(Malformed(format!(
            "{what} has an unknown field \"{extra}\""
        )));
    }
    Ok(())
}

pub fn field<'a>(fields: &'a Fields, key: &str) -> Result<&'a Value, Malformed> {
    fields
        .get(key)
        .ok_or_else(|| Malformed(format!("\"{key}\" is missing")))
}

pub fn int(value: &Value, what: &str) -> Result<i64, Malformed> {
    match value {
        Value::Int(n) => Ok(*n),
        _ => Err(bad(what, "a whole number")),
    }
}

pub fn boolean(value: &Value, what: &str) -> Result<bool, Malformed> {
    match value {
        Value::Bool(b) => Ok(*b),
        _ => Err(bad(what, "true or false")),
    }
}

pub fn string<'a>(value: &'a Value, what: &str) -> Result<&'a str, Malformed> {
    match value {
        Value::Str(s) => Ok(s),
        _ => Err(bad(what, "text")),
    }
}

pub fn array<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, Malformed> {
    match value {
        Value::Arr(items) => Ok(items),
        _ => Err(bad(what, "a list")),
    }
}

pub fn opt_int(value: &Value, what: &str) -> Result<Option<i64>, Malformed> {
    match value {
        Value::Null => Ok(None),
        other => int(other, what).map(Some),
    }
}
