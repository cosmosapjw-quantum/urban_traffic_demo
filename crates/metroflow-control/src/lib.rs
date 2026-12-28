use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::fmt;
use std::path::Path;
pub mod compare;
pub mod event_work;
pub mod inventory;
pub mod plan;
pub mod plan4;
pub mod qim_plan;
pub mod qim_corpus;
pub mod qim_acceptance;
pub mod q03_campaign;
pub type Result<T> = std::result::Result<T, String>;
pub fn require(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.to_owned())
    }
}
pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn file_sha(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut b = [0u8; 65536];
    loop {
        let n = f.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
struct StrictValue;

impl<'de> DeserializeSeed<'de> for StrictValue {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> std::result::Result<Value, D::Error> {
        de.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value without duplicate object keys")
    }
    fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<Value, E> {
        Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }
    fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }
    fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_none<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(elem) = seq.next_element_seed(StrictValue)? {
            out.push(elem);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if out.contains_key(&key) {
                return Err(serde::de::Error::custom(format!(
                    "duplicate JSON key: {key:?}"
                )));
            }
            let val = map.next_value_seed(StrictValue)?;
            out.insert(key, val);
        }
        Ok(Value::Object(out))
    }
}

pub fn parse_json_strict_bytes(bytes: &[u8]) -> Result<Value> {
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let val = StrictValue
        .deserialize(&mut de)
        .map_err(|e| format!("strict JSON parse error: {e}"))?;
    de.end()
        .map_err(|e| format!("strict JSON trailing data: {e}"))?;
    Ok(val)
}

pub fn parse_json_strict_str(s: &str) -> Result<Value> {
    parse_json_strict_bytes(s.as_bytes())
}

pub fn read_json_strict(path: &Path) -> Result<Value> {
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut de = serde_json::Deserializer::from_reader(std::io::BufReader::new(f));
    let val = StrictValue
        .deserialize(&mut de)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    de.end()
        .map_err(|e| format!("{}: trailing data: {e}", path.display()))?;
    Ok(val)
}

pub fn read_json(path: &Path) -> Result<Value> {
    read_json_strict(path)
}

pub mod terminal;

pub mod q03_gate;

pub mod qim_replay;

pub mod qim_spatial;

pub mod qim_review;

pub mod q05_validate;

pub mod qim_converge;

pub mod qim_zones;
pub mod qim_grid_run;
pub mod qim_grid;
pub mod qim_physics_audit;
pub mod q10_theory;
pub mod q10_tdsp;
pub mod q10_perf_verify;
pub mod q10_gate;
pub mod q13_gate;
pub mod q14_gate;
pub mod q15_gate;
pub mod qim_exec_replay;
pub mod qim_frame_audit;
pub mod q16_perf;
pub mod q16_causal;
pub mod q16_gate;
pub mod q17_causal;
pub mod q17_error;
pub mod q17_gate;
pub mod q17_io;
pub mod q17_perf;
