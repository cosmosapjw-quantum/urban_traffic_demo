//! Historical V03 conditional-budget reporting only; no replay or acceptance promotion.
use super::Res;
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

const CAP: u64 = 8 * 1024 * 1024 * 1024;
#[derive(Default)]
struct Events {
    first: Option<Value>,
    binding: Option<Value>,
    rebound: Option<Value>,
    restored: Option<Value>,
    rejection: Option<Value>,
    last_attempt: Option<Value>,
    validated: Vec<Value>,
    ticks: Vec<Value>,
}
fn field<'a>(v: &'a Value, key: &str) -> Res<&'a Value> {
    v.get(key).ok_or_else(|| format!("missing {key}").into())
}
fn req(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn read(p: &Path) -> Res<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn scan(p: &Path) -> Res<Events> {
    let mut x = Events::default();
    let mut rd = BufReader::new(File::open(p)?);
    let mut line = String::new();
    loop {
        line.clear();
        if rd.read_line(&mut line)? == 0 {
            break;
        }
        let row: Value = serde_json::from_str(&line)?;
        if x.first.is_none() {
            x.first = Some(row.clone());
        }
        match field(&row, "phase")?.as_str().ok_or("phase")? {
            "binding" => {
                if x.binding.is_none() {
                    x.binding = Some(row)
                }
            }
            "rebound" => {
                if x.rebound.is_none() {
                    x.rebound = Some(row)
                }
            }
            "restored" => {
                if x.restored.is_none() {
                    x.restored = Some(row)
                }
            }
            "rejected" => {
                if x.rejection.is_none() {
                    x.rejection = Some(row)
                }
            }
            "attempt" => x.last_attempt = Some(row),
            "validated" => {
                x.validated.push(field(&row, "time_s")?.clone());
                x.ticks.push(
                    row.get("wall_s")
                        .or_else(|| row.get("tick_wall_s"))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
            _ => {}
        }
    }
    Ok(x)
}
fn summarize(e: &Events, budget: u64, peak: &Value, exit: &Value, start: &Value) -> Res<Value> {
    let at = e.last_attempt.as_ref().ok_or("attempt missing")?;
    let t = at
        .get("target")
        .or_else(|| at.get("time_s"))
        .cloned()
        .unwrap_or(Value::Null);
    let reject = e
        .rejection
        .as_ref()
        .and_then(|x| x.get("message").or_else(|| x.get("error")))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(
        json!({"internal_bytes":budget,"outer_bytes":CAP,"child_exit":exit,"max_validated_time_s":e.validated.last().unwrap_or(start),
        "validated_s":e.validated,"tick_wall_s":e.ticks,"last_attempt_s":t,"rejection":reject,"high_water_bytes":peak}),
    )
}
pub fn run(control: &Path, cm: &Path, wide: &Path, wm: &Path) -> Res<Value> {
    let (l, h) = rayon::join(|| scan(control), || scan(wide));
    let (l, h) = (l?, h?);
    let lm = read(cm)?;
    let hm = read(wm)?;
    let b = l.binding.as_ref().ok_or("control binding")?;
    let r = h.rebound.as_ref().ok_or("wide rebound")?;
    let ls = l.restored.as_ref().ok_or("control restore")?;
    let hs = h.restored.as_ref().ok_or("wide restore")?;
    let f = h.first.as_ref().ok_or("wide first row")?;
    let t = field(ls, "time_s")?;
    req(
        field(ls, "original_ledger_exact")? == true && t == field(hs, "time_s")?,
        "restored physical time",
    )?;
    req(
        field(field(f, "native")?, "sha256")? == field(b, "binary")?
            && field(f, "outer_bytes")?.as_u64() == Some(CAP)
            && field(b, "address_cap")?.as_u64() == Some(CAP)
            && field(f, "reference_sha256")? == field(b, "reference_sha")?
            && field(f, "matrix_sha256")? == field(b, "matrix_sha")?
            && field(r, "original_sha256")? == field(b, "raw_sha")?
            && field(r, "new_native_identity")? == field(hs, "runtime_identity")?
            && field(hs, "construction_byte_budget")? == field(f, "budget")?,
        "conditional budget binding",
    )?;
    let wb = field(f, "budget")?.as_u64().ok_or("wide budget")?;
    Ok(
        json!({"schema":"metroflow.research.conditional-budget-comparison.v1",
        "same_matrix_sha256":field(b,"matrix_sha")?,"common_native_sha256":field(b,"binary")?,
        "reference_sha256":field(b,"reference_sha")?,"starting_time_s":t,"restoration_physics":field(hs,"matched_keys")?,
        "identity_rebind":r,
        "control":summarize(&l,6*1024*1024*1024,field(&lm,"sampled_process_high_water_bytes")?,field(&lm,"child_exit")?,t)?,
        "experimental":summarize(&h,wb,field(&hm,"observed_bytes")?,field(&hm,"child_exit")?,t)?,
        "release_eligible":false}),
    )
}
