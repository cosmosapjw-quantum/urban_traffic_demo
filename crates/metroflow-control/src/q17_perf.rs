//! Pure-Rust Q17 performance reaggregator & profiler validator (`C06`, `D07`).
//! Preserves legacy `q16_perf.rs` untouched while adding strict structured `Q17Error` codes:
//! - `<digits><arm>` slot parser (supports multi-digit slot indices, `PERF_SLOT_ARM`).
//! - Mandatory 64-lowercase-hex `binary_sha256` (`PERF_BINARY_FORMAT`) and lane binding
//!   (`PERF_BINARY_BINDING`).
//! - Exact observation count AND timestamps matching `[28800, 43200, 64800, 86400]`
//!   (`PERF_OBSERVATION_COUNT`).
//! - Mandatory arm A and B (and full 7-slot `ABBAAB+6P` when required, `PERF_ARM_MISSING`).
//! - Pure-Rust accept re-judgement (`PERF_IDLE_DECISION`).
//! - Intra-arm (`0A==3A==4A`, `1B==2B==5B`) and cross-arm (`A==B`) parity (`PERF_PARITY_MISMATCH`).
//! - Raw `attempts.jsonl` vs summary attempt-loss guard (`PERF_ATTEMPT_LOSS`).
//! - Pure-Rust guard (`PURE_RUST_VIOLATION`) and `6P` clean-finish check (`CLEAN_FINISH_FAILED`).

use crate::{
    q10_gate::read_strict_json,
    q16_perf::{self, ABBAAB_6P_SLOTS, DEFAULT_MAX_RSS_BYTES, DEFAULT_MAX_WALL_S, DEFAULT_SAMPLE_MIN_IDLE},
    q17_error::{q17_err, q17_require, Q17Result},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

pub const DEFAULT_PERF_TIMES: [f64; 4] = [28800.0, 43200.0, 64800.0, 86400.0];

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Parses `<digits><arm>` where `arm ∈ {'A','B','P'}` (handles multi-digit slot numbers).
pub fn parse_slot_arm(slot: &str) -> Q17Result<(u32, char)> {
    let bytes = slot.as_bytes();
    q17_require(
        bytes.len() >= 2,
        "PERF_SLOT_ARM",
        "perf_schema",
        "attempts.slot_arm",
        format!("slot too short: {slot:?}"),
    )?;
    let arm = bytes[bytes.len() - 1] as char;
    q17_require(
        matches!(arm, 'A' | 'B' | 'P'),
        "PERF_SLOT_ARM",
        "perf_schema",
        "attempts.slot_arm",
        format!("invalid slot arm suffix: {slot:?}"),
    )?;
    let num_s = &slot[..slot.len() - 1];
    q17_require(
        !num_s.is_empty() && num_s.bytes().all(|b| b.is_ascii_digit()),
        "PERF_SLOT_ARM",
        "perf_schema",
        "attempts.slot_arm",
        format!("invalid slot index prefix: {slot:?}"),
    )?;
    let idx: u32 = num_s
        .parse()
        .map_err(|_| q17_err("PERF_SLOT_ARM", "perf_schema", "attempts.slot_arm", slot))?;
    Ok((idx, arm))
}

/// Strictly reaggregates and verifies a Q16/Q17 single-lane perf JSON (`D07_P01..D07_N08`).
pub fn verify_perf_lane_q17(
    doc: &Value,
    expected_times: &[f64],
    raw_attempts_jsonl: Option<&Path>,
    require_full_schedule: bool,
) -> Q17Result<Value> {
    if doc.get("python_used") == Some(&json!(true)) {
        return Err(q17_err(
            "PURE_RUST_VIOLATION",
            "gate_semantic",
            "profile.python_used",
            "profile declares python_used=true",
        ));
    }
    let bin_a = doc
        .get("bin_a_sha256")
        .and_then(Value::as_str)
        .filter(|s| is_hex64(s))
        .ok_or_else(|| {
            q17_err(
                "PERF_BINARY_FORMAT",
                "perf_schema",
                "attempts.binary_sha256",
                "lane missing valid 64-hex bin_a_sha256",
            )
        })?;
    let bin_b = doc
        .get("bin_b_sha256")
        .and_then(Value::as_str)
        .filter(|s| is_hex64(s))
        .ok_or_else(|| {
            q17_err(
                "PERF_BINARY_FORMAT",
                "perf_schema",
                "attempts.binary_sha256",
                "lane missing valid 64-hex bin_b_sha256",
            )
        })?;
    let min_idle = doc["sample_min_idle"].as_f64().unwrap_or(DEFAULT_SAMPLE_MIN_IDLE);
    let max_wall = doc["max_wall_s"].as_f64().unwrap_or(DEFAULT_MAX_WALL_S);
    let max_rss = doc["max_rss_bytes"].as_u64().unwrap_or(DEFAULT_MAX_RSS_BYTES);
    let attempts = doc
        .get("attempts")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            q17_err("PERF_ATTEMPT_LOSS", "perf_history", "summary.discarded", "missing attempts array")
        })?;

    // D07_N08: verify no raw attempt row dropped from summary!
    if let Some(rp) = raw_attempts_jsonl {
        let raw_txt = fs::read_to_string(rp).map_err(|e| {
            q17_err("PERF_ATTEMPT_LOSS", "perf_history", "summary.discarded", format!("read raw attempts: {e}"))
        })?;
        let raw_count = raw_txt.lines().filter(|l| !l.trim().is_empty()).count();
        q17_require(
            attempts.len() == raw_count,
            "PERF_ATTEMPT_LOSS",
            "perf_history",
            "summary.discarded",
            format!("summary attempts ({}) != raw attempts.jsonl ({raw_count})", attempts.len()),
        )?;
    }

    let mut accepted_by_slot: BTreeMap<String, (char, Vec<(f64, String)>, f64, u64)> = BTreeMap::new();
    let mut discarded_count = 0usize;
    let mut walls_a = Vec::new();
    let mut walls_b = Vec::new();
    let mut walls_p = Vec::new();

    for (idx, a) in attempts.iter().enumerate() {
        let slot = a["slot"].as_str().ok_or_else(|| {
            q17_err("PERF_SLOT_ARM", "perf_schema", "attempts.slot_arm", format!("attempt[{idx}] missing slot"))
        })?;
        let (_sidx, slot_arm) = parse_slot_arm(slot)?;
        let arm_str = a["arm"].as_str().ok_or_else(|| {
            q17_err("PERF_SLOT_ARM", "perf_schema", "attempts.slot_arm", format!("attempt[{idx}] missing arm"))
        })?;
        q17_require(
            arm_str.len() == 1 && arm_str.starts_with(slot_arm),
            "PERF_SLOT_ARM",
            "perf_schema",
            "attempts.slot_arm",
            format!("attempt[{idx}] slot={slot} arm={arm_str} mismatch"),
        )?;

        // D07_N02: format; D07_N05: binding to lane bin_a / bin_b
        let bsha = a["binary_sha256"].as_str().unwrap_or("");
        q17_require(
            is_hex64(bsha),
            "PERF_BINARY_FORMAT",
            "perf_schema",
            "attempts.binary_sha256",
            format!("attempt[{idx}] invalid binary_sha256={bsha:?}"),
        )?;
        let want_bin = if slot_arm == 'A' { bin_a } else { bin_b };
        q17_require(
            bsha == want_bin,
            "PERF_BINARY_BINDING",
            "perf_bind",
            "attempts.binary_sha256",
            format!("attempt[{idx}] slot={slot} binary {bsha} != expected {want_bin}"),
        )?;

        // D07_N06: re-judge acceptance in pure Rust
        let idle = a["idle_fraction"].as_f64().unwrap_or(f64::NAN);
        let rc = a["exit_code"].as_i64().unwrap_or(-1) as i32;
        let wall_s = a["wall_s"].as_f64().unwrap_or(f64::NAN);
        let rss = a["peak_rss_bytes"].as_u64().unwrap_or(0);
        let stored_acc = a["accepted"].as_bool().ok_or_else(|| {
            q17_err("PERF_IDLE_DECISION", "perf_rejudge", "attempts.accepted", format!("attempt[{idx}] missing accepted"))
        })?;
        let dec = q16_perf::decide_sample_accept(idle, min_idle, rc, wall_s, max_wall, rss, max_rss);
        q17_require(
            dec.accepted == stored_acc,
            "PERF_IDLE_DECISION",
            "perf_rejudge",
            "attempts.accepted",
            format!("attempt[{idx}] slot={slot} stored accepted={stored_acc} contradicts Rust re-judgement {}", dec.accepted),
        )?;

        if dec.accepted {
            // D07_N01: exact observation count AND timestamps
            let digs = a["state_digests_sha"].as_array().ok_or_else(|| {
                q17_err("PERF_OBSERVATION_COUNT", "perf_schema", "attempts.state_digests_sha", format!("attempt[{idx}] missing state_digests_sha"))
            })?;
            q17_require(
                digs.len() == expected_times.len(),
                "PERF_OBSERVATION_COUNT",
                "perf_schema",
                "attempts.state_digests_sha",
                format!("attempt[{idx}] slot={slot} got {} digests, expected {}", digs.len(), expected_times.len()),
            )?;
            let mut parsed = Vec::with_capacity(digs.len());
            for (di, (dv, &exp_t)) in digs.iter().zip(expected_times.iter()).enumerate() {
                let pair = dv.as_array().filter(|x| x.len() == 2).ok_or_else(|| {
                    q17_err("PERF_OBSERVATION_COUNT", "perf_schema", "attempts.state_digests_sha", format!("attempt[{idx}] digest[{di}] not pair"))
                })?;
                let t_val = pair[0]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .or_else(|| pair[0].as_f64())
                    .filter(|t| t.is_finite())
                    .ok_or_else(|| {
                        q17_err("PERF_OBSERVATION_COUNT", "perf_schema", "attempts.state_digests_sha", format!("attempt[{idx}] digest[{di}] invalid time"))
                    })?;
                q17_require(
                    (t_val - exp_t).abs() <= 1e-6,
                    "PERF_OBSERVATION_COUNT",
                    "perf_schema",
                    "attempts.state_digests_sha",
                    format!("attempt[{idx}] digest[{di}] time {t_val} != {exp_t}"),
                )?;
                let h = pair[1].as_str().unwrap_or("");
                q17_require(
                    is_hex64(h),
                    "PERF_OBSERVATION_COUNT",
                    "perf_schema",
                    "attempts.state_digests_sha",
                    format!("attempt[{idx}] digest[{di}] invalid sha256"),
                )?;
                parsed.push((t_val, h.to_owned()));
            }
            q17_require(
                !accepted_by_slot.contains_key(slot),
                "PERF_IDLE_DECISION",
                "perf_rejudge",
                "attempts.accepted",
                format!("duplicate accepted sample for slot {slot}"),
            )?;
            match slot_arm {
                'A' => walls_a.push(wall_s),
                'B' => walls_b.push(wall_s),
                'P' => walls_p.push(wall_s),
                _ => unreachable!(),
            }
            accepted_by_slot.insert(slot.to_owned(), (slot_arm, parsed, wall_s, rss));
        } else {
            discarded_count += 1;
        }
    }

    // D07_N04: required arms / slots
    if require_full_schedule {
        for &slot in ABBAAB_6P_SLOTS {
            q17_require(
                accepted_by_slot.contains_key(slot),
                "PERF_ARM_MISSING",
                "perf_coverage",
                "summary.arms",
                format!("missing accepted sample for required slot {slot}"),
            )?;
        }
    } else {
        q17_require(
            !walls_a.is_empty() && !walls_b.is_empty(),
            "PERF_ARM_MISSING",
            "perf_coverage",
            "summary.arms",
            "missing required arm A or B",
        )?;
    }

    // D07_N08: check summary discarded_count if stored summary is present
    if let Some(sum) = doc.get("summary") {
        if let Some(sd) = sum.get("discarded_count").and_then(Value::as_u64) {
            q17_require(
                sd as usize == discarded_count,
                "PERF_ATTEMPT_LOSS",
                "perf_history",
                "summary.discarded",
                format!("summary discarded_count={sd} != raw discarded={discarded_count}"),
            )?;
        }
        if let Some(st) = sum.get("total_attempts").and_then(Value::as_u64) {
            q17_require(
                st as usize == attempts.len(),
                "PERF_ATTEMPT_LOSS",
                "perf_history",
                "summary.discarded",
                format!("summary total_attempts={st} != raw attempts={}", attempts.len()),
            )?;
        }
    }

    // D07_N07: intra-arm & cross-arm A==B state parity
    let mut ref_a: Option<&[(f64, String)]> = None;
    let mut ref_b: Option<&[(f64, String)]> = None;
    let mut ab_equal = true;
    for (slot, (arm, digs, _, _)) in &accepted_by_slot {
        if *arm == 'A' {
            if let Some(ra) = ref_a {
                if digs.as_slice() != ra {
                    return Err(q17_err(
                        "PERF_PARITY_MISMATCH",
                        "perf_parity",
                        "summary.a_eq_b_state_parity",
                        format!("intra-arm A state divergence at slot {slot}"),
                    ));
                }
            } else {
                ref_a = Some(digs);
            }
        } else if *arm == 'B' {
            if let Some(rb) = ref_b {
                if digs.as_slice() != rb {
                    return Err(q17_err(
                        "PERF_PARITY_MISMATCH",
                        "perf_parity",
                        "summary.a_eq_b_state_parity",
                        format!("intra-arm B state divergence at slot {slot}"),
                    ));
                }
            } else {
                ref_b = Some(digs);
            }
        }
    }
    if ref_a != ref_b {
        ab_equal = false;
    }
    let claimed_parity = doc
        .get("summary")
        .and_then(|s| s.get("a_eq_b_state_parity"))
        .and_then(Value::as_bool);
    if claimed_parity == Some(true) && !ab_equal {
        return Err(q17_err(
            "PERF_PARITY_MISMATCH",
            "perf_parity",
            "summary.a_eq_b_state_parity",
            "stored a_eq_b_state_parity=true contradicts differing A vs B digests",
        ));
    }
    if require_full_schedule && !ab_equal {
        return Err(q17_err(
            "PERF_PARITY_MISMATCH",
            "perf_parity",
            "summary.a_eq_b_state_parity",
            "A and B state digests differ on full schedule",
        ));
    }
    // Check 6P clean-finish fields if present in runs[]
    if let Some(runs) = doc.get("runs").and_then(Value::as_array) {
        for r in runs {
            if r["slot"].as_str() == Some("6P") {
                if r.get("locked_end").and_then(Value::as_u64).unwrap_or(0) != 0
                    || r.get("on_road_end").and_then(Value::as_u64).unwrap_or(0) != 0
                {
                    return Err(q17_err(
                        "CLEAN_FINISH_FAILED",
                        "gate_semantic",
                        "profile.6P",
                        "6P run did not finish clean (locked_end or on_road_end > 0)",
                    ));
                }
            }
        }
    }
    let med_a = q16_perf::median(&walls_a).map_err(|e| q17_err("PERF_ARM_MISSING", "perf_coverage", "summary.arms", e))?;
    let med_b = q16_perf::median(&walls_b).map_err(|e| q17_err("PERF_ARM_MISSING", "perf_coverage", "summary.arms", e))?;
    let med_p = if walls_p.is_empty() {
        None
    } else {
        Some(q16_perf::median(&walls_p).map_err(|e| q17_err("PERF_ARM_MISSING", "perf_coverage", "summary.arms", e))?)
    };
    Ok(json!({
        "ok": true,
        "schema": "metroflow.q17.perf_summary.v1",
        "slots_accepted": accepted_by_slot.keys().cloned().collect::<Vec<_>>(),
        "total_attempts": attempts.len(),
        "discarded_count": discarded_count,
        "a_eq_b_state_parity": ab_equal,
        "median_wall_s_A": med_a,
        "median_wall_s_B": med_b,
        "median_wall_s_P": med_p,
        "B_over_A": med_b / med_a,
        "P_over_A": med_p.map(|p| p / med_a),
        "python_used": false,
    }))
}

pub fn verify_perf_file_q17(
    path: &Path,
    raw_attempts: Option<&Path>,
    require_full_schedule: bool,
) -> Q17Result<Value> {
    let doc = read_strict_json(path).map_err(|e| {
        q17_err("PERF_BINARY_FORMAT", "perf_schema", "attempts.binary_sha256", e)
    })?;
    if doc.get("python_used") == Some(&json!(true)) {
        return Err(q17_err(
            "PURE_RUST_VIOLATION",
            "gate_semantic",
            "profile.python_used",
            "profile declares python_used=true",
        ));
    }
    if let Some(lanes) = doc.get("lanes").and_then(Value::as_object) {
        q17_require(
            !lanes.is_empty(),
            "PERF_ARM_MISSING",
            "perf_coverage",
            "summary.arms",
            "profile.lanes is empty",
        )?;
        if require_full_schedule {
            for req in ["coarse", "fine"] {
                q17_require(
                    lanes.contains_key(req),
                    "PERF_ARM_MISSING",
                    "perf_coverage",
                    "summary.arms",
                    format!("profile.lanes missing required lane {req}"),
                )?;
            }
        }
        let mut lane_results = serde_json::Map::new();
        for (lname, ldoc) in lanes {
            let res = verify_perf_lane_q17(ldoc, &DEFAULT_PERF_TIMES, raw_attempts, require_full_schedule)?;
            lane_results.insert(lname.clone(), res);
        }
        return Ok(json!({
            "ok": true,
            "schema": "metroflow.q17.perf_summary.v1",
            "python_used": false,
            "lanes": lane_results,
        }));
    }
    verify_perf_lane_q17(&doc, &DEFAULT_PERF_TIMES, raw_attempts, require_full_schedule)
}
