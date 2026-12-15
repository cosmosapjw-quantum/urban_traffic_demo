//! Duplicate-rejecting JSON for scientific state/configuration consumers.
//! A second key must not silently replace the value whose identity/meaning was reviewed.
use super::R;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::{fmt, fs::File, io::BufReader, path::Path};

struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("JSON with unique object keys") }
            fn visit_unit<E: de::Error>(self) -> Result<Unique, E> { Ok(Unique(Value::Null)) }
            fn visit_none<E: de::Error>(self) -> Result<Unique, E> { Ok(Unique(Value::Null)) }
            fn visit_bool<E: de::Error>(self, x: bool) -> Result<Unique, E> { Ok(Unique(Value::Bool(x))) }
            fn visit_i64<E: de::Error>(self, x: i64) -> Result<Unique, E> { Ok(Unique(Value::Number(x.into()))) }
            fn visit_u64<E: de::Error>(self, x: u64) -> Result<Unique, E> { Ok(Unique(Value::Number(x.into()))) }
            fn visit_f64<E: de::Error>(self, x: f64) -> Result<Unique, E> {
                Number::from_f64(x).map(|n| Unique(Value::Number(n))).ok_or_else(|| E::custom("nonfinite JSON number"))
            }
            fn visit_str<E: de::Error>(self, x: &str) -> Result<Unique, E> { Ok(Unique(Value::String(x.to_owned()))) }
            fn visit_string<E: de::Error>(self, x: String) -> Result<Unique, E> { Ok(Unique(Value::String(x))) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut out = Vec::new();
                while let Some(Unique(v)) = a.next_element()? { out.push(v); }
                Ok(Unique(Value::Array(out)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut out = Map::new();
                while let Some(k) = a.next_key::<String>()? {
                    if out.contains_key(&k) { return Err(de::Error::custom(format!("duplicate JSON key: {k}"))); }
                    let Unique(v) = a.next_value()?;
                    out.insert(k, v);
                }
                Ok(Unique(Value::Object(out)))
            }
        }
        d.deserialize_any(V)
    }
}
pub(super) fn read(p: &Path) -> R<Value> {
    let mut d = serde_json::Deserializer::from_reader(BufReader::new(File::open(p)?));
    let Unique(v) = Unique::deserialize(&mut d)?;
    d.end()?;
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Result<Value, serde_json::Error> {
        let mut d = serde_json::Deserializer::from_str(s);
        let Unique(v) = Unique::deserialize(&mut d)?;
        d.end()?;
        Ok(v)
    }
    #[test]
    fn duplicate_science_keys_fail_at_any_depth() {
        for s in [r#"{"passed":false,"passed":true}"#,r#"{"state":[{"epoch":1,"epoch":26}]}"#] {
            assert!(parse(s).unwrap_err().to_string().contains("duplicate JSON key"));
        }
        assert!(parse("{} {}").is_err());
        assert!(parse("{\"cost\":1e309}").is_err());
    }
    #[test]
    fn valid_serialization_controls_keep_exact_values() {
        let a = r#"{"b":[null,true,0.15,-0.0,18446744073709551615],"a":{"r":0.4}}"#;
        let b = " {\n \"a\" : {\"r\": 0.4}, \"b\": [null,true,0.15,-0.0,18446744073709551615] } ";
        assert_eq!(parse(a).unwrap(), parse(b).unwrap());
        assert_eq!(parse(a).unwrap(), serde_json::from_str::<Value>(a).unwrap());
    }
}
