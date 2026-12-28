//! The reader and the canonical writer (spec §8, ADR 0004).
//!
//! The reader is `serde_json` underneath, with two additions it does not have: a duplicate key
//! is an error (Python would keep the last), and an integer outside ±(2^53 − 1) is an error.
//! The writer is written here because its rules are Python's `json.dumps(sort_keys=True,
//! ensure_ascii=True, separators=(",", ":"))`, not `serde_json`'s.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

/// JavaScript's largest safe integer, 2^53 − 1.
pub const MAX_SAFE: i64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    /// A number written with a fraction or exponent. Only ever read, never written: the rules
    /// refuse it where a whole number is needed.
    Float,
    Str(String),
    Arr(Vec<Value>),
    /// A `BTreeMap` iterates by UTF-8 bytes, which is Python's order by code point.
    Obj(BTreeMap<String, Value>),
}

impl Value {
    pub fn int(n: i64) -> Value {
        Value::Int(n)
    }

    pub fn str(s: &str) -> Value {
        Value::Str(s.to_owned())
    }

    pub fn opt_int(n: Option<i64>) -> Value {
        n.map_or(Value::Null, Value::Int)
    }

    pub fn opt_str(s: Option<&str>) -> Value {
        s.map_or(Value::Null, Value::str)
    }

    pub fn obj<const N: usize>(fields: [(&str, Value); N]) -> Value {
        Value::Obj(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }
}

/// Read one JSON value. The error is a sentence for a `malformed` refusal.
pub fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(text).map_err(|e| format!("not valid JSON: {e}"))
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        d.deserialize_any(ValueVisitor)
    }
}

struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        if v.unsigned_abs() > MAX_SAFE.unsigned_abs() {
            return Err(E::custom("an integer is outside ±(2^53 − 1)"));
        }
        Ok(Value::Int(v))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        match i64::try_from(v) {
            Ok(n) => self.visit_i64(n),
            Err(_) => Err(E::custom("an integer is outside ±(2^53 − 1)")),
        }
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Value, E> {
        Ok(Value::Float)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(Value::Str(v.to_owned()))
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
        Ok(Value::Str(v))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Arr(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut fields = BTreeMap::new();
        while let Some((key, value)) = map.next_entry::<String, Value>()? {
            if fields.contains_key(&key) {
                return Err(de::Error::custom(format!("duplicate key {key:?}")));
            }
            fields.insert(key, value);
        }
        Ok(Value::Obj(fields))
    }
}

/// The canonical text of a value. A `Float` cannot be produced by the core, so it is written
/// as `null` rather than crash; the tests would show it.
pub fn write(value: &Value) -> String {
    let mut out = String::new();
    put(value, &mut out);
    out
}

fn put(value: &Value, out: &mut String) {
    match value {
        Value::Null | Value::Float => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(n) => out.push_str(&n.to_string()),
        Value::Str(s) => put_str(s, out),
        Value::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put(item, out);
            }
            out.push(']');
        }
        Value::Obj(fields) => {
            out.push('{');
            for (i, (key, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put_str(key, out);
                out.push(':');
                put(item, out);
            }
            out.push('}');
        }
    }
}

/// `ensure_ascii=True`: everything outside space..`~` is `\uXXXX` in lowercase hex, characters
/// above U+FFFF as a surrogate pair. That includes U+007F (spec §8 once said otherwise; the
/// oracle escapes it).
fn put_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canon(text: &str) -> String {
        write(&parse(text).unwrap())
    }

    #[test]
    fn keys_are_sorted_and_nothing_is_spaced() {
        assert_eq!(
            canon(r#"{ "b": 1, "a": [1, 2], "c": null }"#),
            r#"{"a":[1,2],"b":1,"c":null}"#
        );
    }

    #[test]
    fn escapes_follow_python() {
        let text = write(&Value::str(
            "\u{7f} a/ \u{e9} \u{1F600} \u{0} \u{1f} \" \\ \n\r\t\u{8}\u{c}",
        ));
        assert_eq!(
            text,
            r#""\u007f a/ \u00e9 \ud83d\ude00 \u0000 \u001f \" \\ \n\r\t\b\f""#
        );
    }

    #[test]
    fn non_ascii_text_reads_back_the_same() {
        let value = Value::str("zoë 😀");
        assert_eq!(parse(&write(&value)).unwrap(), value);
    }

    #[test]
    fn a_duplicate_key_is_refused() {
        assert!(
            parse(r#"{"a":1,"a":2}"#)
                .unwrap_err()
                .contains("duplicate key")
        );
        assert!(parse(r#"{"x":{"a":1,"a":1}}"#).is_err());
    }

    #[test]
    fn integers_outside_the_safe_range_are_refused() {
        assert_eq!(parse("9007199254740991").unwrap(), Value::Int(MAX_SAFE));
        assert_eq!(parse("-9007199254740991").unwrap(), Value::Int(-MAX_SAFE));
        assert!(parse("9007199254740992").is_err());
        assert!(parse("-9007199254740992").is_err());
        assert!(parse("18446744073709551615").is_err());
    }

    #[test]
    fn a_number_with_a_fraction_or_exponent_is_not_an_integer() {
        for text in ["5.0", "5e0", "1e400"] {
            let read = parse(text);
            assert!(
                matches!(read, Ok(Value::Float) | Err(_)),
                "{text}: {read:?}"
            );
        }
        // serde_json reads "-0" as a float; Python reads it as the integer 0. A producer that
        // writes canonical JSON never emits it, so the difference is only pinned here.
        assert_eq!(parse("-0").unwrap(), Value::Float);
    }

    #[test]
    fn broken_text_is_an_error_not_a_panic() {
        for text in ["", "{", "[1,", "nul", "{\"a\":}", "\"\\ud800\"", "1 2"] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        assert!(parse(&"[".repeat(10_000)).is_err());
    }
}
