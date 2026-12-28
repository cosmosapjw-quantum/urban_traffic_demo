//! Strict pure-Rust Q17 validators for:
//! - `C03` / `D06`: per-digest ledger, `totals.len() == 7`, `replica_scale` range & binding,
//!   empty-road-first cycle checks, turn/head checks, cross-artifact completion check.
//! - `C04` / `D05`: immutable input snapshot isolation (`INPUT_CHANGED` TOCTOU guard),
//!   static trip reconstruction (`LEG_MISMATCH`, `TRIP_ROW_COUNT`), closed tri-state
//!   `entered` rules (`ENTERED_NEGATIVE`, `TRIP_EVENT_ORDER`, `TRIP_EVENT_MISSING`,
//!   `TRIP_EVENT_MISMATCH`).
//! - `C05` / `D04`: external observation-anchor bijection (`OBSERVATION_ANCHOR_MISSING`,
//!   `OBSERVATION_ANCHOR_MISMATCH`, `FRAME_COVERAGE`, `FRAME_STATE_MISMATCH`) and
//!   unconditional `temporal.json` schema/coverage validation (`TEMPORAL_SCHEMA`,
//!   `TEMPORAL_COVERAGE`).

use crate::{
    file_sha,
    q10_gate::read_strict_json,
    q17_error::{q17_err, q17_require, Q17Result},
    qim_frame_audit::audit_spatial_any_horizon,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn nonneg_u64(v: &Value, code: &'static str, stage: &'static str, field: &'static str, label: &str) -> Q17Result<u64> {
    if let Some(u) = v.as_u64() {
        return Ok(u);
    }
    if let Some(f) = v.as_f64() {
        if f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f <= ((1u64 << 53) - 1) as f64 {
            return Ok(f as u64);
        }
    }
    Err(q17_err(code, stage, field, format!("{label}: expected non-negative integer")))
}

/// Extract `replica=<r>` from a semicolon-delimited `run_spec` if present.
pub fn parse_spec_replica(spec: &str) -> Q17Result<Option<u64>> {
    let mut found: Option<u64> = None;
    for tok in spec.split(';') {
        if let Some((k, v)) = tok.split_once('=') {
            if k.trim() == "replica" {
                let r: u64 = v.trim().parse().map_err(|_| {
                    q17_err("REPLICA_RANGE", "ledger_replica", "replica_scale", format!("invalid replica={v}"))
                })?;
                q17_require(
                    found.is_none_or(|p| p == r),
                    "REPLICA_BINDING",
                    "ledger_replica",
                    "replica_scale",
                    "conflicting duplicate replica= in run_spec",
                )?;
                found = Some(r);
            }
        }
    }
    Ok(found)
}

/// Strict Q17 day-receipt validator (`C03`, `D06_P01..D06_N09`).
/// Preserves legacy `qim_exec_replay::validate_day_receipt` untouched for Q16 tests.
pub fn validate_day_receipt_q17(
    day_path: &Path,
    until_s: f64,
    expected_digest_times: &[f64],
    expected_replica_override: Option<u64>,
    allowed_turns: Option<&BTreeSet<(usize, usize)>>,
    expected_completed_total: Option<u64>,
) -> Q17Result<Value> {
    let day = read_strict_json(day_path).map_err(|e| {
        q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", e)
    })?;

    // 1. REPLICA_RANGE (`1..=64`) & REPLICA_BINDING
    let r = nonneg_u64(
        day.get("replica_scale").ok_or_else(|| {
            q17_err("REPLICA_RANGE", "ledger_replica", "replica_scale", "missing replica_scale")
        })?,
        "REPLICA_RANGE",
        "ledger_replica",
        "replica_scale",
        "replica_scale",
    )?;
    q17_require(
        (1..=64).contains(&r),
        "REPLICA_RANGE",
        "ledger_replica",
        "replica_scale",
        format!("replica_scale={r} outside [1, 64]"),
    )?;
    if let Some(exp_r) = expected_replica_override {
        q17_require(
            r == exp_r,
            "REPLICA_BINDING",
            "ledger_replica",
            "replica_scale",
            format!("receipt replica_scale={r} != requested {exp_r}"),
        )?;
    }
    if let Some(spec) = day.get("run_spec").and_then(Value::as_str) {
        if let Some(sr) = parse_spec_replica(spec)? {
            q17_require(
                r == sr,
                "REPLICA_BINDING",
                "ledger_replica",
                "replica_scale",
                format!("receipt replica_scale={r} != run_spec replica={sr}"),
            )?;
        }
    }
    if let Some(int_r_v) = day.get("integerization").and_then(|o| o.get("replica_scale")) {
        let ir = nonneg_u64(int_r_v, "REPLICA_BINDING", "ledger_replica", "replica_scale", "integerization.replica_scale")?;
        q17_require(
            r == ir,
            "REPLICA_BINDING",
            "ledger_replica",
            "replica_scale",
            format!("receipt replica_scale={r} != integerization.replica_scale={ir}"),
        )?;
    }

    let digests = day["state_digests"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing state_digests"))?;

    let mut prev_ledger: Option<[u128; 6]> = None; // [off0,ex0,off1,ex1,off2,ex2]
    let mut prev_t = 0.0_f64;
    let mut obs_times = Vec::with_capacity(digests.len());
    let mut last_mass_sum = 0u128;
    let mut last_pending_sum = 0u128;
    let mut last_ledger_off = 0u128;
    let mut last_ledger_ex = 0u128;
    let mut last_ledger_ex_mode = [0u128; 3];
    let mut last_ledger_off_mode = [0u128; 3];
    let mut last_gridlock = 0u64;

    for (i, d) in digests.iter().enumerate() {
        let t = d["time_s"].as_f64().filter(|x| x.is_finite() && *x > 0.0).ok_or_else(|| {
            q17_err("DIGEST_TIMES", "ledger_time", "digest_times_s", format!("digest[{i}] invalid time_s"))
        })?;
        q17_require(t > prev_t, "DIGEST_TIMES", "ledger_time", "digest_times_s", format!("digest[{i}] non-monotonic time"))?;
        prev_t = t;
        obs_times.push(t);
        let h = d["sha256"].as_str().unwrap_or("");
        q17_require(is_hex64(h), "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] bad sha256"))?;

        // Cells
        let cells = d["cells"].as_object().ok_or_else(|| {
            q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] missing cells"))
        })?;
        let mass_a = cells.get("mass").and_then(Value::as_array).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing mass"))?;
        let pend_a = cells.get("pending").and_then(Value::as_array).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing pending"))?;
        let ent_a = cells.get("entered").and_then(Value::as_array).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing entered"))?;
        let ex_a = cells.get("exited").and_then(Value::as_array).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing exited"))?;
        let nc = mass_a.len();
        q17_require(
            nc > 0 && pend_a.len() == nc && ent_a.len() == nc && ex_a.len() == nc,
            "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "cells array len mismatch",
        )?;
        let mut masses = Vec::with_capacity(nc);
        let mut m_sum = 0u128;
        let mut p_sum = 0u128;
        for c in 0..nc {
            let m = nonneg_u64(&mass_a[c], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "mass")?;
            let p = nonneg_u64(&pend_a[c], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "pending")?;
            let e = nonneg_u64(&ent_a[c], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "entered")?;
            let x = nonneg_u64(&ex_a[c], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "exited")?;
            q17_require(e >= x && e - x == m, "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] cell[{c}] e-x != m"))?;
            masses.push(m);
            m_sum = m_sum.checked_add(m as u128).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "mass overflow"))?;
            p_sum = p_sum.checked_add(p as u128).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "pending overflow"))?;
        }
        last_mass_sum = m_sum;
        last_pending_sum = p_sum;

        // Per-digest ledger (D06_N02)
        let ledger = d.get("ledger").and_then(Value::as_array).ok_or_else(|| {
            q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] missing ledger"))
        })?;
        q17_require(ledger.len() == 3, "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] ledger len != 3"))?;
        let mut cur_l = [0u128; 6];
        let mut sum_off = 0u128;
        let mut sum_ex = 0u128;
        for k in 0..3 {
            let row = ledger[k].as_array().filter(|a| a.len() >= 2).ok_or_else(|| {
                q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] bad ledger[{k}]"))
            })?;
            let lo = nonneg_u64(&row[0], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "ledger.off")? as u128;
            let lx = nonneg_u64(&row[1], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "ledger.ex")? as u128;
            q17_require(lx <= lo, "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("digest[{i}] ledger[{k}] exited {lx} > offered {lo}"))?;
            cur_l[2 * k] = lo;
            cur_l[2 * k + 1] = lx;
            sum_off = sum_off.checked_add(lo).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "ledger off overflow"))?;
            sum_ex = sum_ex.checked_add(lx).ok_or_else(|| q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "ledger ex overflow"))?;
            last_ledger_off_mode[k] = lo;
            last_ledger_ex_mode[k] = lx;
        }
        if let Some(pl) = prev_ledger {
            for j in 0..6 {
                q17_require(
                    cur_l[j] >= pl[j],
                    "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger",
                    format!("digest[{i}] ledger[{j}] regressed from {} to {}", pl[j], cur_l[j]),
                )?;
            }
        }
        // Per-digest aggregate conservation against cells.mass + cells.pending (catches D06_N02 ledger[0][0]=999999!)
        let rhs_d = sum_ex.checked_add(m_sum).and_then(|s| s.checked_add(p_sum)).ok_or_else(|| {
            q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "digest balance overflow")
        })?;
        q17_require(
            sum_off == rhs_d,
            "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger",
            format!("digest[{i}] ledger offered {sum_off} != exited({sum_ex})+mass({m_sum})+pending({p_sum})"),
        )?;
        prev_ledger = Some(cur_l);
        last_ledger_off = sum_off;
        last_ledger_ex = sum_ex;

        // Per-digest totals (`TOTALS_DIMENSION` len == 7 per R03/3 + `TOTALS_VALUE`)
        let totals = d.get("totals").and_then(Value::as_array).ok_or_else(|| {
            q17_err("TOTALS_DIMENSION", "ledger_totals", "state_digests.totals", format!("digest[{i}] missing totals"))
        })?;
        q17_require(
            totals.len() == 7,
            "TOTALS_DIMENSION", "ledger_totals", "state_digests.totals",
            format!("digest[{i}] totals.len()={} != 7", totals.len()),
        )?;
        let tot0 = nonneg_u64(&totals[0], "TOTALS_VALUE", "ledger_totals", "state_digests.totals", "totals[0]")? as u128;
        let tot1 = nonneg_u64(&totals[1], "TOTALS_VALUE", "ledger_totals", "state_digests.totals", "totals[1]")? as u128;
        q17_require(
            tot0 == sum_off && tot1 == sum_ex,
            "TOTALS_VALUE", "ledger_totals", "state_digests.totals",
            format!("digest[{i}] totals [{tot0},{tot1}] != ledger sums [{sum_off},{sum_ex}]"),
        )?;
        for (ti, tv) in totals.iter().enumerate().skip(2) {
            q17_require(
                tv.as_f64().is_some_and(f64::is_finite),
                "TOTALS_VALUE", "ledger_totals", "state_digests.totals",
                format!("digest[{i}] totals[{ti}] non-finite"),
            )?;
        }

        // stuck_census (`CENSUS_MISSING`, then `CYCLE_ON_EMPTY_ROAD` strictly BEFORE vertex/turn checks!)
        let sc = d.get("stuck_census").and_then(Value::as_object).filter(|o| !o.is_empty()).ok_or_else(|| {
            q17_err("CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", format!("digest[{i}] missing or empty stuck_census"))
        })?;
        let gridlock = nonneg_u64(
            sc.get("physical_gridlock_cycles").ok_or_else(|| q17_err("CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", "missing physical_gridlock_cycles"))?,
            "CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", "physical_gridlock_cycles",
        )?;
        let cycles = sc.get("cycles").and_then(Value::as_array).ok_or_else(|| {
            q17_err("CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", "missing cycles array")
        })?;
        if !cycles.is_empty() || gridlock > 0 {
            // Priority 1: CYCLE_ON_EMPTY_ROAD strictly BEFORE vertex dup/OOB/turn checks (`D06_N01`)!
            q17_require(
                m_sum > 0,
                "CYCLE_ON_EMPTY_ROAD", "ledger_cycle", "stuck_census.cycles",
                format!("digest[{i}] claims {gridlock} cycle(s) on empty road (sum(mass)==0)"),
            )?;
            let mut sum_cyc_len = 0u64;
            for (ci, cyc) in cycles.iter().enumerate() {
                let verts = cyc.as_array().filter(|a| !a.is_empty()).ok_or_else(|| {
                    q17_err("CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles", format!("cycle[{ci}] empty"))
                })?;
                let mut parsed_v = Vec::with_capacity(verts.len());
                let mut seen_v = BTreeSet::new();
                for vv in verts {
                    let u = nonneg_u64(vv, "CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles", "vertex")? as usize;
                    q17_require(
                        u < nc && masses[u] > 0 && seen_v.insert(u),
                        "CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles",
                        format!("cycle[{ci}] invalid, empty, or duplicate vertex {u}"),
                    )?;
                    parsed_v.push(u);
                }
                q17_require(parsed_v.len() >= 2, "CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles", "cycle length < 2")?;
                if let Some(turns) = allowed_turns {
                    for k in 0..parsed_v.len() {
                        let u = parsed_v[k];
                        let v = parsed_v[(k + 1) % parsed_v.len()];
                        q17_require(
                            turns.contains(&(u, v)),
                            "CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles",
                            format!("cycle[{ci}] illegal turn edge {u}->{v}"),
                        )?;
                    }
                }
                // Optional head-destination cross-check (`D06_N08`)
                if let Some(heads) = sc.get("cycle_head_dests").and_then(Value::as_object) {
                    for k in 0..parsed_v.len() {
                        let u = parsed_v[k];
                        let v = parsed_v[(k + 1) % parsed_v.len()];
                        let hd = heads.get(&u.to_string()).and_then(Value::as_u64).ok_or_else(|| {
                            q17_err("CYCLE_HEAD_MISMATCH", "ledger_cycle", "stuck_census.heads", format!("missing cycle_head_dests[{u}]"))
                        })?;
                        q17_require(
                            hd as usize == v,
                            "CYCLE_HEAD_MISMATCH", "ledger_cycle", "stuck_census.heads",
                            format!("cell {u} head dest {hd} != cycle next {v}"),
                        )?;
                    }
                }
                sum_cyc_len += parsed_v.len() as u64;
            }
            let cells_in = nonneg_u64(
                sc.get("cells_in_physical_cycles").ok_or_else(|| q17_err("CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", "missing cells_in_physical_cycles"))?,
                "CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", "cells_in_physical_cycles",
            )?;
            q17_require(
                cycles.len() as u64 == gridlock && sum_cyc_len == cells_in,
                "CYCLE_EDGE_INVALID", "ledger_cycle", "stuck_census.cycles",
                "cycle count or vertex sum contradiction",
            )?;
        }
        last_gridlock = gridlock;
    }

    // Requested digest times check (`DIGEST_TIMES`, `D08_N03`)
    let last_t = *obs_times.last().unwrap();
    q17_require((last_t - until_s).abs() <= 1e-6, "DIGEST_TIMES", "ledger_time", "digest_times_s", format!("terminal {last_t} != {until_s}"))?;
    if !expected_digest_times.is_empty() {
        let mut want = expected_digest_times.to_vec();
        if (want.last().copied().unwrap_or(0.0) - until_s).abs() > 1e-6 {
            want.push(until_s);
        }
        q17_require(
            obs_times.len() == want.len()
                && obs_times.iter().zip(want.iter()).all(|(a, b)| (a - b).abs() <= 1e-6),
            "DIGEST_TIMES", "ledger_time", "digest_times_s",
            format!("observed {obs_times:?} != expected {want:?}"),
        )?;
    }

    // Vehicles terminal ledger (`COMPLETED_GT_EXITED`, `COMPLETION_MISMATCH`)
    let veh = day["vehicles"].as_object().ok_or_else(|| {
        q17_err("INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "missing vehicles object")
    })?;
    q17_require(
        veh.get("modes") == Some(&json!(["car", "freight", "bus"])),
        "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "vehicles.modes != [car,freight,bus]",
    )?;
    let mut comp_sum = 0u128;
    for k in 0..3 {
        let vo = nonneg_u64(&veh["offered"][k], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "offered")? as u128;
        let vc = nonneg_u64(&veh["completed"][k], "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", "completed")? as u128;
        q17_require(vo == last_ledger_off_mode[k], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", format!("vehicles.offered[{k}] != ledger[{k}][0]"))?;
        q17_require(vc <= last_ledger_ex_mode[k], "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", format!("vehicles.completed[{k}]={vc} > exited {}", last_ledger_ex_mode[k]))?;
        comp_sum += vc;
    }
    if let Some(exp_comp) = expected_completed_total {
        q17_require(
            comp_sum == exp_comp as u128,
            "COMPLETION_MISMATCH", "ledger_cross", "vehicles.completed",
            format!("receipt completed={comp_sum} != independent trip completed={exp_comp}"),
        )?;
    }
    let on_road = nonneg_u64(&veh["on_road"], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "on_road")? as u128;
    let pending = nonneg_u64(&veh["pending_entry"], "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "pending_entry")? as u128;
    q17_require(on_road == last_mass_sum && pending == last_pending_sum, "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "on_road/pending != terminal cells sum")?;
    q17_require(last_ledger_off == last_ledger_ex + on_road + pending, "INTERMEDIATE_LEDGER", "ledger_mode", "state_digests.ledger", "conservation residual != 0")?;

    Ok(json!({
        "ok": true,
        "replica_scale": r,
        "vehicles_offered": last_ledger_off as u64,
        "vehicles_exited": last_ledger_ex as u64,
        "vehicles_completed": comp_sum as u64,
        "vehicles_on_road_end": on_road as u64,
        "vehicles_pending_end": pending as u64,
        "physical_gridlock_cycles": last_gridlock,
        "digest_times_s": obs_times,
    }))
}

/// Immutable pre-run input snapshot (`C04`, `D05_N07`).
pub struct InputSnapshot {
    pub files: Vec<(String, PathBuf, PathBuf, String)>, // (label, orig_path, snap_path, sha_pre)
}

pub fn create_input_snapshot_q17(inputs: &[(&str, &Path)], snap_dir: &Path) -> Q17Result<InputSnapshot> {
    fs::create_dir_all(snap_dir).map_err(|e| q17_err("INPUT_CHANGED", "input_snapshot", "input.sha256", e.to_string()))?;
    let mut files = Vec::with_capacity(inputs.len());
    for &(label, orig) in inputs {
        let sp = snap_dir.join(format!("{label}.snap"));
        fs::copy(orig, &sp).map_err(|e| q17_err("INPUT_CHANGED", "input_snapshot", "input.sha256", e.to_string()))?;
        let sha_pre = file_sha(&sp).map_err(|e| q17_err("INPUT_CHANGED", "input_snapshot", "input.sha256", e))?;
        files.push((label.to_owned(), orig.to_path_buf(), sp, sha_pre));
    }
    Ok(InputSnapshot { files })
}

pub fn verify_inputs_unchanged_q17(snap: &InputSnapshot) -> Q17Result<()> {
    for (label, orig, _sp, sha_pre) in &snap.files {
        let sha_post = file_sha(orig).map_err(|e| q17_err("INPUT_CHANGED", "input_snapshot", "input.sha256", format!("{label}: {e}")))?;
        q17_require(
            sha_post == *sha_pre,
            "INPUT_CHANGED", "input_snapshot", "input.sha256",
            format!("input {label} changed between snapshot ({sha_pre}) and seal ({sha_post})"),
        )?;
    }
    Ok(())
}

/// Static expectation row for independent `trip_table.csv` verification (`D05_N02`).
#[derive(Clone, Debug, PartialEq)]
pub struct StaticTripExpect {
    pub id: u64,
    pub mode: usize,
    pub leg: i64,
    pub first_cell: usize,
    pub last_cell: usize,
    pub raw_entered_s: Option<f64>,
}

const TRIP_HDR: &str = "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered";

fn parse_csv_opt_t(s: &str, code: &'static str, stage: &'static str, field: &'static str) -> Q17Result<Option<f64>> {
    if s == "NaN" || s == "nan" {
        return Ok(None);
    }
    if s == "-0.0" || s == "-0" {
        return Err(q17_err(code, stage, field, "forbidden negative zero timestamp"));
    }
    let v: f64 = s.parse().map_err(|_| q17_err(code, stage, field, format!("invalid float {s:?}")))?;
    q17_require(v.is_finite(), code, stage, field, format!("non-finite timestamp {s:?}"))?;
    Ok(Some(v))
}

/// Strict Q17 `trip_table.csv` verifier (`C04`, `D05_P01..D05_N06`).
pub fn validate_trip_table_q17(
    csv_path: &Path,
    expected_rows: u64,
    n_cells: usize,
    src_enter_active: bool,
    admit_offer: bool,
    expected_static: Option<&BTreeMap<u64, StaticTripExpect>>,
) -> Q17Result<u64> {
    let (rows, _) = validate_trip_table_with_completed_q17(
        csv_path,
        expected_rows,
        n_cells,
        src_enter_active,
        admit_offer,
        expected_static,
        f64::INFINITY,
    )?;
    Ok(rows)
}

/// Strict Q17 `trip_table.csv` verifier returning `(rows, completed_le_until)` for cross-checking
/// `day.json`'s `sum(vehicles.completed)` (`D06_N07`).
#[allow(clippy::too_many_arguments)]
pub fn validate_trip_table_with_completed_q17(
    csv_path: &Path,
    expected_rows: u64,
    n_cells: usize,
    src_enter_active: bool,
    admit_offer: bool,
    expected_static: Option<&BTreeMap<u64, StaticTripExpect>>,
    until_s: f64,
) -> Q17Result<(u64, u64)> {
    let f = File::open(csv_path).map_err(|e| q17_err("TRIP_ROW_COUNT", "trip_csv", "trip.rows", e.to_string()))?;
    let mut rdr = BufReader::new(f);
    let mut line = String::new();
    let n_hdr = rdr.read_line(&mut line).map_err(|e| q17_err("TRIP_ROW_COUNT", "trip_csv", "trip.rows", e.to_string()))?;
    q17_require(n_hdr > 0 && line.trim_end_matches(['\r', '\n']) == TRIP_HDR, "TRIP_ROW_COUNT", "trip_csv", "trip.rows", "header mismatch")?;
    let mut rows = 0u64;
    let mut completed_le_until = 0u64;
    loop {
        line.clear();
        let n = rdr.read_line(&mut line).map_err(|e| q17_err("TRIP_ROW_COUNT", "trip_csv", "trip.rows", e.to_string()))?;
        if n == 0 {
            break;
        }
        let s = line.trim_end_matches(['\r', '\n']);
        let cols: Vec<&str> = s.split(',').collect();
        q17_require(cols.len() == 18, "TRIP_ROW_COUNT", "trip_csv", "trip.rows", format!("row {rows} col count != 18"))?;
        let id: u64 = cols[0].parse().map_err(|_| q17_err("TRIP_ROW_COUNT", "trip_csv", "trip.rows", "invalid id"))?;
        q17_require(id == rows, "TRIP_ROW_COUNT", "trip_csv", "trip.rows", format!("id sequence mismatch {id} != {rows}"))?;
        let mode: usize = cols[1].parse().map_err(|_| q17_err("LEG_MISMATCH", "trip_csv", "trip.leg", "invalid mode"))?;
        let leg: i64 = cols[2].parse().map_err(|_| q17_err("LEG_MISMATCH", "trip_csv", "trip.leg", "invalid leg"))?;
        let first_cell: usize = cols[5].parse().map_err(|_| q17_err("LEG_MISMATCH", "trip_csv", "trip.leg", "invalid first_cell"))?;
        let last_cell: usize = cols[6].parse().map_err(|_| q17_err("LEG_MISMATCH", "trip_csv", "trip.leg", "invalid last_cell"))?;
        q17_require(mode < 3 && leg >= -1 && first_cell < n_cells && last_cell < n_cells, "LEG_MISMATCH", "trip_csv", "trip.leg", format!("row {rows} invalid mode/leg/cell"))?;

        let rel = parse_csv_opt_t(cols[9], "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps")?
            .ok_or_else(|| q17_err("TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", "NaN release"))?;
        let off = parse_csv_opt_t(cols[10], "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps")?;
        let ex = parse_csv_opt_t(cols[11], "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps")?;
        let cp = parse_csv_opt_t(cols[12], "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps")?;
        let ent = parse_csv_opt_t(cols[17], "ENTERED_NEGATIVE", "trip_csv", "trip.entered")?;

        // Tri-state `entered` validation (R04/2)
        if let Some(ev) = ent {
            q17_require(ev >= 0.0, "ENTERED_NEGATIVE", "trip_csv", "trip.entered", format!("row {rows} entered={ev} < 0"))?;
            q17_require(ev + 1e-9 >= rel, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} entered < release"))?;
            if admit_offer {
                if let Some(ov) = off {
                    q17_require(ev + 1e-9 >= ov, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} entered < offered"))?;
                }
            }
            if let Some(xv) = ex {
                q17_require(ev <= xv + 1e-9, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} entered={ev} > exit={xv}"))?;
            }
        } else if src_enter_active && ex.is_some() {
            return Err(q17_err("TRIP_EVENT_MISSING", "trip_csv", "trip.entered", format!("row {rows} exited vehicle missing entered timestamp")));
        }
        if let Some(ov) = off {
            q17_require(ov + 1e-9 >= rel, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} offered < release"))?;
        }
        if let (Some(ov), Some(xv)) = (off, ex) {
            q17_require(xv + 1e-9 >= ov, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} exit < offered"))?;
        }
        if let (Some(xv), Some(cv)) = (ex, cp) {
            q17_require(cv + 1e-9 >= xv, "TRIP_EVENT_ORDER", "trip_csv", "trip.timestamps", format!("row {rows} complete < exit"))?;
        }
        if let Some(cv) = cp {
            if cv <= until_s + 1e-6 {
                completed_le_until += 1;
            }
        }
        if let Some(map) = expected_static {
            if let Some(st) = map.get(&id) {
                q17_require(
                    mode == st.mode && leg == st.leg && first_cell == st.first_cell && last_cell == st.last_cell,
                    "LEG_MISMATCH", "trip_csv", "trip.leg",
                    format!("row {rows} static (mode={mode},leg={leg},{first_cell}->{last_cell}) != expected (mode={},leg={},{})", st.mode, st.leg, st.first_cell),
                )?;
                if let (Some(got_e), Some(exp_e)) = (ent, st.raw_entered_s) {
                    q17_require(
                        (got_e - exp_e).abs() <= 1e-9,
                        "TRIP_EVENT_MISMATCH", "trip_csv", "trip.entered",
                        format!("row {rows} entered={got_e} != raw event {exp_e}"),
                    )?;
                }
            }
        }
        rows += 1;
    }
    q17_require(rows == expected_rows, "TRIP_ROW_COUNT", "trip_csv", "trip.rows", format!("rows={rows} != expected {expected_rows}"))?;
    Ok((rows, completed_le_until))
}

/// Strict Q17 `temporal.json` schema & horizon coverage validator (`C05`, `D04_N03`, `D04_N04`).
/// Unconditional even when `--render-html` is false!
pub fn validate_temporal_q17(tp: &Value, expected_times_s: &[f64]) -> Q17Result<usize> {
    let obj = tp.as_object().filter(|o| !o.is_empty()).ok_or_else(|| {
        q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", "temporal.json is empty or not an object")
    })?;
    q17_require(
        obj.get("schema").and_then(Value::as_str) == Some("metroflow_qim_replay_v1"),
        "TEMPORAL_SCHEMA", "temporal_schema", "temporal.json",
        "temporal.json schema != metroflow_qim_replay_v1",
    )?;
    let bin_count = obj.get("bin_count").and_then(Value::as_u64).ok_or_else(|| {
        q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", "temporal.json missing bin_count")
    })?;
    let sample_count = obj.get("sample_count").and_then(Value::as_u64).ok_or_else(|| {
        q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", "temporal.json missing sample_count")
    })?;
    let bins = obj
        .get("bins")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", "temporal.json missing non-empty bins"))?;
    q17_require(
        bins.len() as u64 == bin_count,
        "TEMPORAL_COVERAGE", "temporal_coverage", "temporal.bins",
        format!("bins.len()={} != bin_count={bin_count}", bins.len()),
    )?;
    let mut ranges = Vec::with_capacity(bins.len());
    let mut total_samples = 0u64;
    for (bi, b) in bins.iter().enumerate() {
        let s = b.get("samples").and_then(Value::as_u64).ok_or_else(|| {
            q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", format!("bin[{bi}] missing samples"))
        })?;
        let t0 = b.get("first_s").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| {
            q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", format!("bin[{bi}] missing finite first_s"))
        })?;
        let t1 = b.get("last_s").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= t0).ok_or_else(|| {
            q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", format!("bin[{bi}] missing finite last_s >= first_s"))
        })?;
        q17_require(s > 0, "TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", format!("bin[{bi}] has 0 samples"))?;
        total_samples = total_samples.checked_add(s).ok_or_else(|| {
            q17_err("TEMPORAL_SCHEMA", "temporal_schema", "temporal.json", "sample sum overflow")
        })?;
        ranges.push((t0, t1));
    }
    q17_require(
        total_samples == sample_count,
        "TEMPORAL_COVERAGE", "temporal_coverage", "temporal.bins",
        format!("sum(samples)={total_samples} != sample_count={sample_count}"),
    )?;
    if !expected_times_s.is_empty() {
        for &et in expected_times_s {
            q17_require(
                ranges.iter().any(|&(t0, t1)| et + 1e-6 >= t0 && et <= t1 + 1e-6),
                "TEMPORAL_COVERAGE", "temporal_coverage", "temporal.bins",
                format!("temporal.json bins do not cover observation time {et}"),
            )?;
        }
    }
    Ok(bins.len())
}

/// Strict Q17 spatial frame + external observation-anchor bijection auditor (`C05`, `D04_P01..D04_N06`).
pub fn audit_spatial_with_anchor_q17(
    sp: &Value,
    day: &Value,
    until_s: f64,
    anchor: Option<&[(f64, String)]>,
) -> Q17Result<Value> {
    // Priority 1: OBSERVATION_ANCHOR_MISSING (`D04_N06`)
    let anc = anchor.filter(|a| !a.is_empty()).ok_or_else(|| {
        q17_err("OBSERVATION_ANCHOR_MISSING", "spatial_anchor", "anchor", "required external observation anchor missing")
    })?;
    let frames = sp["frames"].as_array().ok_or_else(|| {
        q17_err("FRAME_COVERAGE", "spatial_coverage", "frames.len", "spatial.json missing frames")
    })?;
    let digests = day["state_digests"].as_array().ok_or_else(|| {
        q17_err("FRAME_COVERAGE", "spatial_coverage", "frames.len", "day.json missing state_digests")
    })?;
    // Priority 2: FRAME_COVERAGE (`D04_N05`)
    q17_require(
        frames.len() == digests.len() && frames.len() == anc.len(),
        "FRAME_COVERAGE", "spatial_coverage", "frames.len",
        format!("length mismatch: frames={} digests={} anchor={}", frames.len(), digests.len(), anc.len()),
    )?;
    // Priority 3: FRAME_STATE_MISMATCH (disp != raw, `D04_N01`) then OBSERVATION_ANCHOR_MISMATCH (dual swap, `D04_N02`)
    for (i, ((f, d), (at, asha))) in frames.iter().zip(digests.iter()).zip(anc.iter()).enumerate() {
        let ft = f["time_s"].as_f64().unwrap_or(f64::NAN);
        q17_require(
            (ft - *at).abs() <= 1e-6,
            "FRAME_COVERAGE", "spatial_coverage", "frames.len",
            format!("frame[{i}] time {ft} != anchor time {at}"),
        )?;
        let disp_sha = f["state_sha256"].as_str().unwrap_or("");
        let raw_sha = d["sha256"].as_str().unwrap_or("");
        q17_require(
            is_hex64(disp_sha) && is_hex64(raw_sha) && disp_sha == raw_sha,
            "FRAME_STATE_MISMATCH", "spatial_hash", "frames.state_sha256",
            format!("frame[{i}] display sha {disp_sha} != raw sha {raw_sha}"),
        )?;
        q17_require(
            is_hex64(asha) && raw_sha == asha,
            "OBSERVATION_ANCHOR_MISMATCH", "spatial_anchor", "anchor.sha256",
            format!("frame[{i}] jointly forged raw/display sha {raw_sha} != anchor {asha}"),
        )?;
    }
    let last_anchor_sha = &anc.last().unwrap().1;
    audit_spatial_any_horizon(sp, day, until_s, last_anchor_sha).map_err(|e| {
        q17_err("FRAME_COVERAGE", "spatial_coverage", "frames.len", e)
    })
}
