//! JSON identifier helpers.
//!
//! The legacy Java service annotated every `Long` identifier with Jackson's `ToStringSerializer`,
//! so identifiers travel over the wire as **strings** (`"uid": "123456"`). The browser client
//! relies on that (it even calls `.trim()` on `uid`), therefore the Rust models keep the same
//! representation while accepting plain numbers as well when parsing requests.

use serde::de::{self, Unexpected, Visitor};
use serde::Deserialize;
use serde::{Deserializer, Serializer};
use std::fmt;

struct IdVisitor;

impl<'de> Visitor<'de> for IdVisitor {
    type Value = i64;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an integer id or a numeric string")
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<i64, E> {
        Ok(v)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<i64, E> {
        i64::try_from(v).map_err(|_| E::custom("id out of range"))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<i64, E> {
        let t = v.trim();
        if t.is_empty() {
            return Err(E::invalid_value(Unexpected::Str(v), &self));
        }
        t.parse::<i64>()
            .map_err(|_| E::invalid_value(Unexpected::Str(v), &self))
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<i64, E> {
        self.visit_str(&v)
    }
}

fn de_id<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    d.deserialize_any(IdVisitor)
}

/// `i64` <-> JSON string
#[allow(clippy::module_inception)]
pub mod id {
    use super::*;

    pub fn serialize<S: Serializer>(v: &i64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
        de_id(d)
    }
}

/// `Option<i64>` <-> JSON string or null
pub mod id_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.serialize_str(&v.to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        #[derive(serde::Deserialize)]
        struct Helper(#[serde(deserialize_with = "de_id")] i64);

        Ok(Option::<Helper>::deserialize(d)?.map(|h| h.0))
    }
}

/// `Vec<i64>` <-> JSON array of strings
pub mod id_vec {
    use super::*;
    use serde::ser::SerializeSeq;

    pub fn serialize<S: Serializer>(v: &Vec<i64>, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(v.len()))?;
        for id in v {
            seq.serialize_element(&id.to_string())?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<i64>, D::Error> {
        #[derive(serde::Deserialize)]
        struct Helper(#[serde(deserialize_with = "de_id")] i64);

        Ok(Vec::<Helper>::deserialize(d)?
            .into_iter()
            .map(|h| h.0)
            .collect())
    }
}

/// `Option<Vec<i64>>` <-> JSON array of strings or null
pub mod id_vec_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<Vec<i64>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => id_vec::serialize(v, s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<i64>>, D::Error> {
        #[derive(serde::Deserialize)]
        struct Helper(#[serde(deserialize_with = "de_id")] i64);

        Ok(Option::<Vec<Helper>>::deserialize(d)?.map(|v| v.into_iter().map(|h| h.0).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct T {
        #[serde(with = "id")]
        a: i64,
        #[serde(default, with = "id_opt")]
        b: Option<i64>,
        #[serde(with = "id_vec")]
        c: Vec<i64>,
    }

    #[test]
    fn roundtrip() {
        let t: T = serde_json::from_str(r#"{"a":"5","b":null,"c":[1,"2"]}"#).unwrap();
        assert_eq!(
            t,
            T {
                a: 5,
                b: None,
                c: vec![1, 2]
            }
        );
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            r#"{"a":"5","b":null,"c":["1","2"]}"#
        );
    }
}
