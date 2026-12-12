//! Shared physical work checks for bounded fresh anchor runs.
use crate::{require, Result};
use serde_json::{json, Value};
fn n(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().ok_or_else(|| format!("invalid {k}"))
}
// Fresh runs only. Check the savings against the *independent* preview work
// counters. Cumulative memory traffic was not measured on the old pair.
pub fn work(d: &Value, fast: bool) -> Result<Value> {
    let a = &d["clock_event_audit"];
    let v = n(a, "boundary_visits")?;
    let r = n(a, "prefix_replays")?;
    let full = v
        .checked_mul(3)
        .and_then(|x| x.checked_add(r))
        .ok_or("work overflow")?;
    require(
        v > 0
            && r <= v
            && n(a, "preview_steps")? == v
            && n(a, "zero_settlements")? == 2 * v
            && a["scope"].is_string(),
        "logical counters",
    )?;
    let w = &d["event_work"];
    let (z, direct) = if fast {
        require(
            n(w, "visits")? == v && n(w, "replays")? == r,
            "visits/replays",
        )?;
        (n(w, "skipped_settlements")?, n(w, "direct_steps")?)
    } else {
        require(d.get("event_work").is_none(), "unexpected fast baseline")?;
        (0, 0)
    };
    require(z <= v && direct <= v - r, "impossible skip count")?;
    let evals = full - z;
    let copies = v - direct;
    if fast {
        require(
            n(w, "road_evaluations")? == evals && n(w, "snapshots")? == copies,
            "N or C mismatch",
        )?;
    }
    let p = &d["preview_workspace"];
    let cap = n(p, "retention_cap_bytes")?;
    let peak = n(p, "max_retained_backing_bytes")?;
    require(
        p["storage"] == "reuse"
            && n(p, "snapshots")? == copies
            && n(p, "rejected")? == r
            && n(p, "accepted")? == copies - r
            && n(p, "deep_clones")?.checked_add(n(p, "refreshes")?) == Some(copies)
            && cap == 67108864
            && n(p, "retained_backing_bytes")? <= peak
            && peak <= cap
            && peak <= n(p, "max_candidate_backing_bytes")?,
        "preview accounting",
    )?;
    Ok(
        json!({"visits":v,"replays":r,"skipped_settlements":z,"direct_steps":direct,
        "road_evaluations":evals,"snapshots":copies,
        "road_evaluations_saved_fraction":z as f64/full as f64,
        "snapshots_saved_fraction":direct as f64/v as f64}),
    )
}
