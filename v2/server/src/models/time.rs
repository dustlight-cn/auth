//! Timestamp (de)serialization.
//!
//! The legacy service used `java.util.Date`. Requests from the browser client send epoch
//! milliseconds (`expiredAt: 1699999999999`), while the OpenAPI contract advertises
//! `string/date-time`. Input therefore accepts **both**; output is RFC 3339 UTC, which
//! `new Date(value)` in the browser parses identically to a millisecond timestamp.

use chrono::{DateTime, TimeZone, Utc};
use serde::de::{self, Unexpected, Visitor};
use serde::Deserialize;
use serde::{Deserializer, Serializer};
use std::fmt;

/// Parse epoch milliseconds, RFC3339 or a naive `YYYY-MM-DD[ HH:MM:SS]` value.
pub fn parse_str(value: &str) -> Option<DateTime<Utc>> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(t) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(ms) = t.parse::<i64>() {
        return Utc.timestamp_millis_opt(ms).single();
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(t, fmt) {
            return Some(Utc.from_utc_datetime(&naive));
        }
    }
    chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|naive| Utc.from_utc_datetime(&naive))
}

/// Parse a user supplied timestamp into an API error on failure.
pub fn parse_value(value: &str) -> Result<DateTime<Utc>, crate::error::ApiError> {
    parse_str(value).ok_or_else(|| {
        crate::error::ApiError::input_invalid(format!("Invalid timestamp '{value}'"))
    })
}

#[derive(Clone)]
struct TimeVisitor;

impl<'de> Visitor<'de> for TimeVisitor {
    type Value = DateTime<Utc>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an RFC3339 timestamp or epoch milliseconds")
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
        Utc.timestamp_millis_opt(v)
            .single()
            .ok_or_else(|| E::custom("timestamp out of range"))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
        self.visit_i64(v as i64)
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
        self.visit_i64(v as i64)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        parse_str(v).ok_or_else(|| E::invalid_value(Unexpected::Str(v), &self))
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
        self.visit_str(&v)
    }
}

/// Deserialize a required timestamp.
pub fn deserialize_required<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
    d.deserialize_any(TimeVisitor)
}

/// A required timestamp.
pub mod req {
    use super::*;

    pub fn serialize<S: Serializer>(v: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        deserialize_required(d)
    }
}

/// An optional timestamp (`null` allowed).
pub mod opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<DateTime<Utc>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.serialize_str(&v.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DateTime<Utc>>, D::Error> {
        #[derive(serde::Deserialize)]
        struct Helper(#[serde(deserialize_with = "super::deserialize_required")] DateTime<Utc>);

        Option::<Helper>::deserialize(d).map(|o| o.map(|h| h.0))
    }
}

impl serde::Serialize for crate::models::JsonTime {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        opt::serialize(&Some(self.0), s)
    }
}

impl<'de> serde::Deserialize<'de> for crate::models::JsonTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(TimeVisitor).map(crate::models::JsonTime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct T {
        #[serde(with = "opt")]
        at: Option<DateTime<Utc>>,
    }

    #[test]
    fn parse_forms() {
        let a: T = serde_json::from_str(r#"{"at":1699999999999}"#).unwrap();
        let b: T = serde_json::from_str(r#"{"at":"1699999999999"}"#).unwrap();
        let c: T = serde_json::from_str(r#"{"at":"2023-11-14T22:13:19.999Z"}"#).unwrap();
        let d: T = serde_json::from_str(r#"{"at":null}"#).unwrap();
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(d.at, None);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            r#"{"at":"2023-11-14T22:13:19.999Z"}"#
        );
    }
}
