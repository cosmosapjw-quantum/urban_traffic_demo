//! Historical checkpointability refusal arithmetic; never changes admission.
use super::Res;
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};
fn req(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn n(v: &Value, k: &str) -> Res<i128> {
    Ok(v[k]
        .as_u64()
        .ok_or_else(|| format!("missing exact nonnegative {k}"))? as i128)
}
fn out(x: i128) -> Res<i64> {
    Ok(i64::try_from(x)?)
}
fn audit(r: &Value) -> Res<Value> {
    req(r["phase"] == "rejected", "not an observed rejection")?;
    let k = &r["trace"]["sites"]["journey_commit:checkpointability"];
    let t = &k["terms_at_max"];
    let road = n(t, "input_road")?
        + n(t, "current_road")?
        + n(t, "candidate_road")?.max(n(t, "decoded_road")?);
    let journey = n(t, "journey_retained_input")?
        + n(t, "old_journey")?
        + n(t, "new_journey")?.max(n(t, "decoded_journey")?);
    let events = n(t, "input_event")? + n(t, "current_event")? + n(t, "candidate_event")?;
    req(
        road == n(t, "phase_road_charge")?
            && journey == n(t, "phase_journey_charge")?
            && events == n(t, "phase_event_charge")?,
        "owner category equation",
    )?;
    let owners = road + journey + events;
    let required = n(k, "max_required")?;
    let scratch = required - owners;
    req(
        scratch == n(t, "road_decode_scratch")?,
        "decoder scratch equation",
    )?;
    let validation = (n(t, "validation_scratch")? - n(t, "call_binding_reserve")?).max(0);
    let limit = n(k, "limit_at_max")?;
    Ok(
        json!({"owners_bytes":out(owners)?,"road_bytes":out(road)?,"journey_bytes":out(journey)?,"event_bytes":out(events)?,
        "charged_decoder_scratch_bytes":out(scratch)?,"nondecoder_validation_bytes":out(validation)?,
        "allowed_bytes":out(limit)?,"required_bytes":out(required)?,"excess_bytes":out(required-limit)?,
        "maximum_scratch_if_owner_terms_unchanged_bytes":out(limit-owners)?,
        "conditional_required_if_only_validation_scratch_remained_bytes":out(owners+validation)?,
        "conditional_headroom_if_only_validation_scratch_remained_bytes":out(limit-owners-validation)?,
        "interpretation":"conditional arithmetic only: must bound actual uninterned decoder and restore; no cap or admission changed"}),
    )
}
pub fn run(path: &Path) -> Res<Value> {
    let mut r = BufReader::new(File::open(path)?);
    let mut last = String::new();
    let mut scratch = String::new();
    loop {
        scratch.clear();
        if r.read_line(&mut scratch)? == 0 {
            break;
        }
        std::mem::swap(&mut last, &mut scratch);
    }
    req(!last.is_empty(), "empty historical JSONL")?;
    audit(&serde_json::from_str(&last)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_archived_refusal_and_negative_ledger() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/v03_owner_access_20261126/strict-service.jsonl"
        ));
        let mut row: Value = serde_json::from_str(source.lines().last().unwrap()).unwrap();
        let expected: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/v03_owner_access_20261126/S08_checkpointability.json"
        )))
        .unwrap();
        assert_eq!(audit(&row).unwrap(), expected);
        row["trace"]["sites"]["journey_commit:checkpointability"]["terms_at_max"]
            ["phase_road_charge"] = json!(0);
        assert!(audit(&row).is_err());
    }
}
