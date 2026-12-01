use crate::{MAX_BYTES, Result};
use serde::de::{DeserializeOwned, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fmt;

// serde_json::Value normally keeps the last duplicate object key. Reject it before typed decoding.
struct Unique<const FLOATS: bool>(Value);
impl<'de, const FLOATS: bool> Deserialize<'de> for Unique<FLOATS> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Object<const FLOATS: bool>;
        impl<'de, const FLOATS: bool> Visitor<'de> for Object<FLOATS> {
            type Value = Unique<FLOATS>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON value with unique keys")
            }
            fn visit_bool<E: Error>(self, v: bool) -> std::result::Result<Unique<FLOATS>, E> {
                Ok(Unique(v.into()))
            }
            fn visit_u64<E: Error>(self, v: u64) -> std::result::Result<Unique<FLOATS>, E> {
                Ok(Unique(v.into()))
            }
            fn visit_i64<E: Error>(self, v: i64) -> std::result::Result<Unique<FLOATS>, E> {
                Ok(Unique(v.into()))
            }
            fn visit_f64<E: Error>(self, v: f64) -> std::result::Result<Unique<FLOATS>, E> {
                if FLOATS {
                    Ok(Unique(Value::from(v)))
                } else {
                    Err(E::custom("encode decimals as exact strings"))
                }
            }
            fn visit_str<E: Error>(self, v: &str) -> std::result::Result<Unique<FLOATS>, E> {
                Ok(Unique(v.into()))
            }
            fn visit_unit<E: Error>(self) -> std::result::Result<Unique<FLOATS>, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Unique<FLOATS>, A::Error> {
                let mut out = Vec::new();
                while let Some(Unique(v)) = seq.next_element::<Unique<FLOATS>>()? {
                    out.push(v)
                }
                Ok(Unique(out.into()))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Unique<FLOATS>, A::Error> {
                let mut out = Map::new();
                while let Some((key, Unique(v))) = map.next_entry::<String, Unique<FLOATS>>()? {
                    if out.insert(key.clone(), v).is_some() {
                        return Err(A::Error::custom(format!("duplicate JSON key {key}")));
                    }
                }
                Ok(Unique(out.into()))
            }
        }
        d.deserialize_any(Object::<FLOATS>)
    }
}
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    if bytes.len() > MAX_BYTES {
        return Err("Input exceeds the 4 MiB pack limit.".into());
    }
    let Unique(value) =
        serde_json::from_slice::<Unique<false>>(bytes).map_err(|e| e.to_string())?;
    serde_json::from_value(value).map_err(|e| e.to_string())
}
pub(crate) fn upstream(bytes: &[u8]) -> Result<Value> {
    if bytes.len() > MAX_BYTES {
        return Err("source exceeds input limit".into());
    }
    serde_json::from_slice::<Unique<true>>(bytes)
        .map(|v| v.0)
        .map_err(|e| e.to_string())
}
pub fn bytes<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
