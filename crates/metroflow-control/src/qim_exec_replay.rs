//! Pure-Rust QIM replay cache, ledger conservation validator, and artifact-set verifier.
//!
//! Implements the R07/R08/C03 contract:
//! - Zero Python conservation math or verdict logic (usable directly via `metroflow qim-ledger`
//!   and `metroflow qim-exec-replay` without Python installed).
//! - Checked `u128` integer vehicle conservation (`sum(offered) == sum(completed) + on_road + pending_entry`).
//! - Independent required artifact set `R(req)` derived strictly from request parameters.
//! - Cache-hit summary ALWAYS recomputed from verified raw `day.json` (never trusting `index.json`).
//! - Kernel `File::lock()` (flock on Linux) + atomic staging + fsync.
use crate::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{BufReader, Write},
    path::{Component, Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const SCHEMA_KEY: &str = "metroflow.replay-cache-key.v2";
const INDEX_STATUS: &str = "VERIFIED";
const LOW_DISK_FIXTURE_MAX_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_QIM_SPEC: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn checked_nonneg_int(v: &Value, label: &str) -> Result<u128> {
    if let Some(u) = v.as_u64() {
        return Ok(u as u128);
    }
    if let Some(f) = v.as_f64() {
        if f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f <= ((1u64 << 53) - 1) as f64 {
            return Ok(f as u128);
        }
    }
    Err(format!("{label}: expected exact non-negative integer"))
}

pub fn parse_digest_times(csv: &str, until_s: f64) -> Result<Vec<f64>> {
    if csv.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut prev: Option<f64> = None;
    for raw in csv.split(',') {
        let s = raw.trim();
        require(!s.is_empty(), "empty entry in --digest-times")?;
        let t: f64 = s
            .parse()
            .map_err(|_| format!("invalid --digest-times value: {s}"))?;
        require(
            t.is_finite() && t > 0.0 && t <= until_s + 1e-9,
            &format!("--digest-times value out of (0, until]: {t}"),
        )?;
        let clamped = if (t - until_s).abs() <= 1e-9 { until_s } else { t };
        if let Some(p) = prev {
            require(
                clamped > p + 1e-9,
                &format!("--digest-times must be strictly increasing without duplicates: {clamped} after {p}"),
            )?;
        }
        prev = Some(clamped);
        out.push(clamped);
    }
    Ok(out)
}

pub fn format_digest_times(times: &[f64]) -> String {
    times
        .iter()
        .map(|t| {
            if t.fract() == 0.0 && *t >= 0.0 && *t < 1e15 {
                format!("{}", *t as u64)
            } else {
                format!("{t}")
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn checked_nonneg_int_u64(v: &Value, label: &str) -> Result<u64> {
    let x = checked_nonneg_int(v, label)?;
    u64::try_from(x).map_err(|_| format!("{label}: integer exceeds u64"))
}

fn validate_stuck_census(
    c: &Value,
    expected_t: f64,
    n_cells: usize,
    label: &str,
) -> Result<u64> {
    let obj = c
        .as_object()
        .ok_or_else(|| format!("{label}: stuck_census must be an object"))?;
    require(!obj.is_empty(), &format!("{label}: stuck_census is empty (missing ≠ zero)"))?;
    let t = obj
        .get("t")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| format!("{label}: stuck_census missing finite t"))?;
    require(
        (t - expected_t).abs() <= 1e-6,
        &format!("{label}: stuck_census.t {t} != digest time_s {expected_t}"),
    )?;
    for s_key in ["admission", "law"] {
        let s = obj
            .get(s_key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{label}: stuck_census missing string {s_key}"))?;
        require(!s.trim().is_empty(), &format!("{label}: stuck_census.{s_key} empty"))?;
    }
    for i_key in [
        "heads_waiting_physical",
        "heads_waiting_reservation",
        "heads_claimed_in_service",
        "heads_partly_served_unclaimed",
    ] {
        let v = obj
            .get(i_key)
            .ok_or_else(|| format!("{label}: stuck_census missing {i_key}"))?;
        let _ = checked_nonneg_int_u64(v, &format!("{label}.stuck_census.{i_key}"))?;
    }
    let gridlock = checked_nonneg_int_u64(
        obj.get("physical_gridlock_cycles")
            .ok_or_else(|| format!("{label}: stuck_census missing physical_gridlock_cycles"))?,
        &format!("{label}.stuck_census.physical_gridlock_cycles"),
    )?;
    let cells_in_cyc = checked_nonneg_int_u64(
        obj.get("cells_in_physical_cycles")
            .ok_or_else(|| format!("{label}: stuck_census missing cells_in_physical_cycles"))?,
        &format!("{label}.stuck_census.cells_in_physical_cycles"),
    )?;
    let held_m = obj
        .get("held_total_m")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| format!("{label}: stuck_census missing finite non-negative held_total_m"))?;
    let _ = held_m;
    let cycles = obj
        .get("cycles")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{label}: stuck_census missing cycles array"))?;
    let _examples = obj
        .get("reservation_examples")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{label}: stuck_census missing reservation_examples array"))?;
    let mut sum_cyc_len = 0u64;
    for (ci, cyc) in cycles.iter().enumerate() {
        let nodes = cyc
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("{label}: stuck_census.cycles[{ci}] must be non-empty array"))?;
        for (ni, nv) in nodes.iter().enumerate() {
            let idx = checked_nonneg_int_u64(nv, &format!("{label}.cycles[{ci}][{ni}]"))?;
            require(
                (idx as usize) < n_cells,
                &format!("{label}: stuck_census.cycles[{ci}][{ni}] index {idx} >= n_cells {n_cells}"),
            )?;
        }
        sum_cyc_len = sum_cyc_len
            .checked_add(nodes.len() as u64)
            .ok_or_else(|| format!("{label}: cycle length overflow"))?;
    }
    if gridlock == 0 {
        require(
            cells_in_cyc == 0 && cycles.is_empty(),
            &format!("{label}: stuck_census contradiction: physical_gridlock_cycles==0 with non-empty cycles/cells"),
        )?;
    } else {
        require(
            !cycles.is_empty() && cells_in_cyc >= gridlock,
            &format!("{label}: stuck_census contradiction: physical_gridlock_cycles={gridlock} vs cycles/cells"),
        )?;
        if gridlock <= 8 {
            require(
                cycles.len() as u64 == gridlock && sum_cyc_len == cells_in_cyc,
                &format!("{label}: stuck_census contradiction: cycles len/cells mismatch"),
            )?;
        }
    }
    Ok(gridlock)
}

/// Validates raw `day.json` receipt in pure Rust: finite strict JSON, ordered 64-hex
/// `state_digests`, terminal `time_s == until`, exact coverage of requested `digest_times`,
/// canonical vehicle modes `["car","freight","bus"]`, positive integer `replica_scale`,
/// per-cell conservation `entered - exited == mass` & monotonicity across all digests,
/// complete `stuck_census` schema, and checked `u128` vehicle conservation
/// `offered == completed + post_exit + on_road + pending_entry`.
pub fn validate_day_receipt(
    day_path: &Path,
    until_s: f64,
    expected_digest_times: &[f64],
) -> Result<Value> {
    require(until_s.is_finite() && until_s > 0.0, "until must be finite > 0")?;
    let day = read_json(day_path)?;
    let replica_scale = checked_nonneg_int_u64(
        day.get("replica_scale")
            .ok_or("simulation receipt missing replica_scale")?,
        "replica_scale",
    )?;
    require(replica_scale >= 1, "replica_scale must be >= 1")?;
    let digests = day["state_digests"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("simulation receipt missing state_digests")?;
    let integer_atoms = day
        .get("admission")
        .and_then(Value::as_str)
        .map_or(true, |a| a == "whole-footprint");
    let mut prev_t = 0.0_f64;
    let mut observed_times = Vec::with_capacity(digests.len());
    let mut n_cells: Option<usize> = None;
    let mut prev_entered: Option<Vec<u128>> = None;
    let mut prev_exited: Option<Vec<u128>> = None;
    let mut prev_entered_f: Option<Vec<f64>> = None;
    let mut prev_exited_f: Option<Vec<f64>> = None;
    let mut last_mass_sum = 0u128;
    let mut last_pending_sum = 0u128;
    let mut last_mass_sum_f = 0.0_f64;
    let mut last_pending_sum_f = 0.0_f64;
    let mut last_gridlock = 0u64;

    for (i, d) in digests.iter().enumerate() {
        let t = d["time_s"]
            .as_f64()
            .filter(|x| x.is_finite() && *x > 0.0)
            .ok_or_else(|| format!("digest[{i}] invalid time_s"))?;
        require(
            t > prev_t,
            &format!("digest[{i}] time_s not strictly increasing: {t} <= {prev_t}"),
        )?;
        prev_t = t;
        let h = d["sha256"]
            .as_str()
            .ok_or_else(|| format!("digest[{i}] missing sha256"))?;
        require(is_hex64(h), &format!("digest[{i}] malformed sha256"))?;
        observed_times.push(t);

        let cells = d
            .get("cells")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("digest[{i}] missing cells object"))?;
        let mut arrays = Vec::with_capacity(5);
        for key in ["mass", "pending", "entered", "exited", "speed"] {
            let a = cells
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("digest[{i}].cells missing array {key}"))?;
            arrays.push(a);
        }
        let nc = arrays[0].len();
        require(nc > 0, &format!("digest[{i}].cells must be non-empty"))?;
        for (k, a) in arrays.iter().enumerate() {
            require(
                a.len() == nc,
                &format!("digest[{i}].cells array {k} length {} != {nc}", a.len()),
            )?;
        }
        if let Some(exp_nc) = n_cells {
            require(
                nc == exp_nc,
                &format!("digest[{i}].cells length {nc} != earlier {exp_nc}"),
            )?;
        } else {
            n_cells = Some(nc);
        }
        for (c, sv) in arrays[4].iter().enumerate() {
            let sp = sv
                .as_f64()
                .ok_or_else(|| format!("digest[{i}].cells.speed[{c}] not number"))?;
            require(
                sp.is_finite() && sp >= 0.0,
                &format!("digest[{i}].cells.speed[{c}] invalid: {sp}"),
            )?;
        }
        if integer_atoms {
            let mut m_sum = 0u128;
            let mut p_sum = 0u128;
            let mut cur_e = Vec::with_capacity(nc);
            let mut cur_x = Vec::with_capacity(nc);
            for c in 0..nc {
                let m = checked_nonneg_int(&arrays[0][c], &format!("digest[{i}].cells.mass[{c}]"))?;
                let p = checked_nonneg_int(&arrays[1][c], &format!("digest[{i}].cells.pending[{c}]"))?;
                let e = checked_nonneg_int(&arrays[2][c], &format!("digest[{i}].cells.entered[{c}]"))?;
                let x = checked_nonneg_int(&arrays[3][c], &format!("digest[{i}].cells.exited[{c}]"))?;
                require(
                    e >= x && e - x == m,
                    &format!("digest[{i}].cells[{c}] conservation violation: entered={e} exited={x} mass={m}"),
                )?;
                if let (Some(pe), Some(px)) = (&prev_entered, &prev_exited) {
                    require(
                        e >= pe[c] && x >= px[c],
                        &format!("digest[{i}].cells[{c}] non-monotonic cumulative count: ({e},{x}) < ({},{})", pe[c], px[c]),
                    )?;
                }
                m_sum = m_sum.checked_add(m).ok_or("cells.mass sum overflow")?;
                p_sum = p_sum.checked_add(p).ok_or("cells.pending sum overflow")?;
                cur_e.push(e);
                cur_x.push(x);
            }
            prev_entered = Some(cur_e);
            prev_exited = Some(cur_x);
            last_mass_sum = m_sum;
            last_pending_sum = p_sum;
        } else {
            let mut m_sum = 0.0_f64;
            let mut p_sum = 0.0_f64;
            let mut cur_e = Vec::with_capacity(nc);
            let mut cur_x = Vec::with_capacity(nc);
            for c in 0..nc {
                let m = arrays[0][c].as_f64().filter(|v| v.is_finite() && *v >= 0.0).ok_or("invalid mass")?;
                let p = arrays[1][c].as_f64().filter(|v| v.is_finite() && *v >= 0.0).ok_or("invalid pending")?;
                let e = arrays[2][c].as_f64().filter(|v| v.is_finite() && *v >= 0.0).ok_or("invalid entered")?;
                let x = arrays[3][c].as_f64().filter(|v| v.is_finite() && *v >= 0.0).ok_or("invalid exited")?;
                require(
                    e + 1e-9 >= x && ((e - x) - m).abs() <= 1e-9,
                    &format!("digest[{i}].cells[{c}] bulk conservation violation"),
                )?;
                if let (Some(pe), Some(px)) = (&prev_entered_f, &prev_exited_f) {
                    require(
                        e + 1e-9 >= pe[c] && x + 1e-9 >= px[c],
                        &format!("digest[{i}].cells[{c}] bulk non-monotonic cumulative count"),
                    )?;
                }
                m_sum += m;
                p_sum += p;
                cur_e.push(e);
                cur_x.push(x);
            }
            prev_entered_f = Some(cur_e);
            prev_exited_f = Some(cur_x);
            last_mass_sum_f = m_sum;
            last_pending_sum_f = p_sum;
        }
        let sc = d
            .get("stuck_census")
            .ok_or_else(|| format!("digest[{i}] missing stuck_census"))?;
        last_gridlock = validate_stuck_census(sc, t, nc, &format!("digest[{i}]"))?;
    }
    let last = digests.last().unwrap();
    let last_t = last["time_s"].as_f64().unwrap();
    require(
        (last_t - until_s).abs() <= 1e-6,
        &format!("terminal digest time {last_t} != requested --until {until_s}"),
    )?;
    for col in ["cells", "totals", "ledger", "sha256", "stuck_census"] {
        require(
            last.get(col).is_some() && !last[col].is_null(),
            &format!("terminal digest missing required field {col}"),
        )?;
    }

    // Verify every requested observation time is present in exact chronological order.
    if !expected_digest_times.is_empty() {
        let mut want: Vec<f64> = expected_digest_times.to_vec();
        if (want.last().copied().unwrap_or(0.0) - until_s).abs() > 1e-6 {
            want.push(until_s);
        }
        require(
            observed_times.len() == want.len(),
            &format!(
                "RESTART-TIME mismatch: observed {} digest(s) {:?}, expected {} {:?}",
                observed_times.len(),
                observed_times,
                want.len(),
                want
            ),
        )?;
        for (i, (got, exp)) in observed_times.iter().zip(want.iter()).enumerate() {
            require(
                (got - exp).abs() <= 1e-6,
                &format!("RESTART-TIME mismatch at index {i}: got {got}, expected {exp}"),
            )?;
        }
    }

    let veh = day["vehicles"]
        .as_object()
        .ok_or("simulation receipt missing vehicles ledger")?;
    let expected_modes = json!(["car", "freight", "bus"]);
    require(
        veh.get("modes") == Some(&expected_modes),
        &format!(
            "vehicles.modes invalid: expected [\"car\",\"freight\",\"bus\"], got {}",
            veh.get("modes").unwrap_or(&Value::Null)
        ),
    )?;
    let offered_arr = veh
        .get("offered")
        .and_then(Value::as_array)
        .ok_or("vehicles.offered missing or not array")?;
    let completed_arr = veh
        .get("completed")
        .and_then(Value::as_array)
        .ok_or("vehicles.completed missing or not array")?;
    require(
        offered_arr.len() == 3 && completed_arr.len() == 3,
        "vehicles.offered and vehicles.completed must each have length 3 matching [car,freight,bus]",
    )?;
    let mut offered_vec = Vec::with_capacity(3);
    let mut offered = 0u128;
    for (i, x) in offered_arr.iter().enumerate() {
        let v = checked_nonneg_int(x, &format!("vehicles.offered[{i}]"))?;
        offered_vec.push(v);
        offered = offered.checked_add(v).ok_or("vehicles.offered sum overflow")?;
    }
    let mut completed_vec = Vec::with_capacity(3);
    let mut completed = 0u128;
    for (i, x) in completed_arr.iter().enumerate() {
        let v = checked_nonneg_int(x, &format!("vehicles.completed[{i}]"))?;
        completed_vec.push(v);
        completed = completed.checked_add(v).ok_or("vehicles.completed sum overflow")?;
    }

    // Two-stage exact conservation using state_digests[-1].ledger / totals and road_totals.
    let ledger = last["ledger"]
        .as_array()
        .ok_or("terminal digest missing ledger array")?;
    require(
        ledger.len() == 3,
        "terminal digest ledger mode count must equal 3 matching [car,freight,bus]",
    )?;
    if let Some(rl_val) = day.get("road_ledger_by_class") {
        let rl = rl_val
            .as_array()
            .ok_or("road_ledger_by_class must be array")?;
        require(rl.len() == 3, "road_ledger_by_class length must equal 3")?;
        for (k, (r_row, l_row)) in rl.iter().zip(ledger.iter()).enumerate() {
            let ra = r_row.as_array().filter(|a| a.len() >= 2).ok_or("road_ledger_by_class row shape")?;
            let la = l_row.as_array().filter(|a| a.len() >= 2).ok_or("ledger row shape")?;
            let r_off = checked_nonneg_int(&ra[0], &format!("road_ledger_by_class[{k}][0]"))?;
            let r_ex = checked_nonneg_int(&ra[1], &format!("road_ledger_by_class[{k}][1]"))?;
            let l_off = checked_nonneg_int(&la[0], &format!("ledger[{k}][0]"))?;
            let l_ex = checked_nonneg_int(&la[1], &format!("ledger[{k}][1]"))?;
            require(
                r_off == l_off && r_ex == l_ex,
                &format!("road_ledger_by_class[{k}] [{r_off},{r_ex}] != terminal ledger [{l_off},{l_ex}]"),
            )?;
        }
    }
    let mut exited = 0u128;
    let mut post_exit = 0u128;
    let mut ledger_off_sum = 0u128;
    for (k, row) in ledger.iter().enumerate() {
        let r = row
            .as_array()
            .filter(|a| a.len() >= 2)
            .ok_or_else(|| format!("terminal digest ledger[{k}] invalid shape"))?;
        let l_off = checked_nonneg_int(&r[0], &format!("ledger[{k}][0]"))?;
        let l_exit = checked_nonneg_int(&r[1], &format!("ledger[{k}][1]"))?;
        require(
            l_off == offered_vec[k],
            &format!("ledger[{k}][0] offered {l_off} != vehicles.offered[{k}] {}", offered_vec[k]),
        )?;
        require(
            l_exit <= offered_vec[k],
            &format!("ledger[{k}][1] exited {l_exit} > vehicles.offered[{k}] {}", offered_vec[k]),
        )?;
        require(
            completed_vec[k] <= l_exit,
            &format!("vehicles.completed[{k}] {} > ledger[{k}][1] exited {l_exit}", completed_vec[k]),
        )?;
        ledger_off_sum = ledger_off_sum.checked_add(l_off).ok_or("ledger offered sum overflow")?;
        exited = exited.checked_add(l_exit).ok_or("ledger exited sum overflow")?;
        post_exit = post_exit
            .checked_add(l_exit - completed_vec[k])
            .ok_or("post_exit sum overflow")?;
    }
    require(ledger_off_sum == offered, "ledger offered sum mismatch")?;

    let totals = last["totals"]
        .as_array()
        .filter(|a| a.len() >= 2)
        .ok_or("terminal digest missing totals[0..=1]")?;
    let tot_off = checked_nonneg_int(&totals[0], "totals[0]")?;
    let tot_exit = checked_nonneg_int(&totals[1], "totals[1]")?;
    require(
        tot_off == offered && tot_exit == exited,
        &format!("totals [{tot_off}, {tot_exit}] != ledger sums [{offered}, {exited}]"),
    )?;
    let road_totals = day
        .get("road_totals")
        .and_then(Value::as_array)
        .filter(|a| a.len() >= 2)
        .ok_or("simulation receipt missing road_totals[0..=1]")?;
    let rt_off = checked_nonneg_int(&road_totals[0], "road_totals[0]")?;
    let rt_exit = checked_nonneg_int(&road_totals[1], "road_totals[1]")?;
    require(
        rt_off == offered && rt_exit == exited,
        &format!("road_totals [{rt_off}, {rt_exit}] != ledger sums [{offered}, {exited}]"),
    )?;

    let on_road = checked_nonneg_int(
        veh.get("on_road").ok_or("vehicles.on_road missing")?,
        "vehicles.on_road",
    )?;
    let pending = checked_nonneg_int(
        veh.get("pending_entry")
            .ok_or("vehicles.pending_entry missing")?,
        "vehicles.pending_entry",
    )?;
    if integer_atoms {
        require(
            last_mass_sum == on_road,
            &format!("terminal cells.mass sum {last_mass_sum} != vehicles.on_road {on_road}"),
        )?;
        require(
            last_pending_sum == pending,
            &format!("terminal cells.pending sum {last_pending_sum} != vehicles.pending_entry {pending}"),
        )?;
    } else {
        require(
            (last_mass_sum_f - on_road as f64).abs() <= 1e-6,
            &format!("terminal bulk cells.mass sum {last_mass_sum_f} != vehicles.on_road {on_road}"),
        )?;
        require(
            (last_pending_sum_f - pending as f64).abs() <= 1e-6,
            &format!("terminal bulk cells.pending sum {last_pending_sum_f} != vehicles.pending_entry {pending}"),
        )?;
    }
    let rhs_road = exited
        .checked_add(on_road)
        .and_then(|s| s.checked_add(pending))
        .ok_or("road conservation RHS overflow")?;
    require(
        offered == rhs_road,
        &format!(
            "vehicle conservation residual != 0: offered={offered}, exited={exited}, completed={completed}, post_exit={post_exit}, on_road={on_road}, pending_entry={pending}"
        ),
    )?;
    let rhs_total = completed
        .checked_add(post_exit)
        .and_then(|s| s.checked_add(on_road))
        .and_then(|s| s.checked_add(pending))
        .ok_or("total vehicle conservation RHS overflow")?;
    require(offered == rhs_total, "total vehicle fate partition mismatch")?;
    let holds = checked_nonneg_int(
        day.get("cycle_guard")
            .and_then(|c| c.get("holds"))
            .unwrap_or(&json!(0)),
        "cycle_guard.holds",
    )?;
    let cg_policy = day
        .get("cycle_guard")
        .and_then(|c| c.get("policy"))
        .cloned()
        .unwrap_or(Value::Null);
    let offered_u64 = u64::try_from(offered).map_err(|_| "offered exceeds u64")?;
    let exited_u64 = u64::try_from(exited).map_err(|_| "exited exceeds u64")?;
    let completed_u64 = u64::try_from(completed).map_err(|_| "completed exceeds u64")?;
    let post_exit_u64 = u64::try_from(post_exit).map_err(|_| "post_exit exceeds u64")?;
    let on_road_u64 = u64::try_from(on_road).map_err(|_| "on_road exceeds u64")?;
    let pending_u64 = u64::try_from(pending).map_err(|_| "pending_entry exceeds u64")?;
    let holds_u64 = u64::try_from(holds).map_err(|_| "cycle_guard.holds exceeds u64")?;
    Ok(json!({
        "cycle_guard_holds": holds_u64,
        "cycle_guard_policy": cg_policy,
        "digest_times_s": observed_times,
        "last_state_sha256": last["sha256"],
        "last_time_s": last_t,
        "physical_gridlock_cycles": last_gridlock,
        "replica_scale": replica_scale,
        "vehicle_conservation_residual": 0,
        "vehicles_completed": completed_u64,
        "vehicles_exited": exited_u64,
        "vehicles_offered": offered_u64,
        "vehicles_on_road_end": on_road_u64,
        "vehicles_pending_end": pending_u64,
        "vehicles_post_exit": post_exit_u64,
    }))
}

fn validate_spatial_summary(
    spatial_path: &Path,
    day_path: &Path,
    until_s: f64,
    expected_sha: &str,
) -> Result<Value> {
    let sp = read_json(spatial_path)?;
    let day = read_json(day_path)?;
    crate::qim_frame_audit::audit_spatial_any_horizon(&sp, &day, until_s, expected_sha)
}

/// Independent required artifact set `R(req)` determined solely from request parameters.
pub fn required_artifact_set(
    has_checkpoint: bool,
    has_city: bool,
    render_html: bool,
) -> Result<BTreeSet<String>> {
    required_artifact_set_with_sides(has_checkpoint, has_city, render_html, false, false, false)
}

/// Independent required artifact set `R(req)` including requested side-output artifacts.
pub fn required_artifact_set_with_sides(
    has_checkpoint: bool,
    has_city: bool,
    render_html: bool,
    has_trip_table: bool,
    has_trip_causes: bool,
    has_move_trace: bool,
) -> Result<BTreeSet<String>> {
    if render_html && !has_city {
        return Err("HTML pre-flight rejected: --render-html requires --city".into());
    }
    let mut set = BTreeSet::new();
    set.insert("day.json".to_owned());
    if has_checkpoint {
        set.insert("checkpoint.bin".to_owned());
        set.insert("save_receipt.json".to_owned());
    }
    if has_city {
        set.insert("spatial.json".to_owned());
        set.insert("temporal.json".to_owned());
    }
    if render_html {
        set.insert("view.html".to_owned());
    }
    if has_trip_table {
        set.insert("trip_table.csv".to_owned());
    }
    if has_trip_causes {
        set.insert("trip_causes.json".to_owned());
    }
    if has_move_trace {
        set.insert("move_trace.json".to_owned());
    }
    Ok(set)
}

fn parse_trip_cells(csv: &str) -> Result<Vec<usize>> {
    if csv.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for raw in csv.split(',') {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        let idx: usize = s
            .parse()
            .map_err(|_| format!("invalid --trip-cells index: {s}"))?;
        out.push(idx);
    }
    require(out.len() <= 64, "--trip-cells: at most 64 cells")?;
    Ok(out)
}

fn audit_html_against_receipts(html_path: &Path, sp_path: &Path, tp_path: &Path) -> Result<()> {
    let html_str = fs::read_to_string(html_path).map_err(|e| format!("HTML unreadable: {e}"))?;
    require(!html_str.is_empty(), "HTML output is empty")?;
    require(!html_str.contains("<iframe"), "forbidden iframe in frontend HTML")?;
    let marker = "<script id=\"native-data\" type=\"application/json\">";
    let start = html_str
        .find(marker)
        .ok_or("missing #native-data in frontend HTML")?
        + marker.len();
    let end = html_str[start..]
        .find("</script>")
        .ok_or("unterminated #native-data in frontend HTML")?
        + start;
    let embedded: Value = crate::parse_json_strict_str(&html_str[start..end])
        .map_err(|e| format!("invalid #native-data JSON in HTML: {e}"))?;
    let sp_val = read_json(sp_path)?;
    let tp_val = read_json(tp_path)?;
    require(
        sp_val["frames"].as_array().is_some_and(|a| !a.is_empty()),
        "HTML spatial.json has no frames",
    )?;
    require(
        sp_val["unobserved_digest_times_s"] == json!([]),
        "HTML spatial.json has unobserved_digest_times_s",
    )?;
    require(
        embedded["spatial"] == sp_val,
        "HTML embedded spatial payload differs from spatial.json",
    )?;
    require(
        embedded["temporal"] == tp_val,
        "HTML embedded temporal payload differs from temporal.json",
    )?;
    require(
        html_str.contains("id=\"frame\"")
            && html_str.contains("id=\"direction\"")
            && html_str.contains("id=\"link\"")
            && html_str.contains("All listed observation times contain spatial arrays."),
        "HTML missing expected controls or full-observation message",
    )?;
    Ok(())
}

fn write_fresh_file(src: &Path, dst: &Path) -> Result<()> {
    let parent = dst.parent().ok_or("output path missing parent dir")?;
    require(
        dst.is_absolute() && parent.is_dir(),
        &format!("fresh output requires absolute path under existing directory: {}", dst.display()),
    )?;
    require(
        !dst.exists(),
        &format!("refusing to overwrite existing output: {}", dst.display()),
    )?;
    let mut r = BufReader::new(File::open(src).map_err(|e| e.to_string())?);
    let mut w = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dst)
        .map_err(|e| format!("cannot create {}: {e}", dst.display()))?;
    let res = std::io::copy(&mut r, &mut w).and_then(|_| w.sync_all());
    drop(w);
    if let Err(e) = res {
        let _ = fs::remove_file(dst);
        return Err(format!("failed writing {}: {e}", dst.display()));
    }
    fsync_dir(parent)?;
    Ok(())
}

fn strip_side_env(cmd: &mut Command) {
    for k in [
        "METROFLOW_QIM_TRIP_TABLE",
        "METROFLOW_QIM_TRIP_CELLS",
        "METROFLOW_QIM_TRIP_CAUSES",
        "METROFLOW_QIM_MOVE_TRACE",
        "METROFLOW_QIM_TRACE_WINDOW",
    ] {
        cmd.env_remove(k);
    }
}

fn check_side_dest(p: &Path, label: &str, must_be_fresh: bool) -> Result<()> {
    let parent = p
        .parent()
        .ok_or_else(|| format!("{label} missing parent directory: {}", p.display()))?;
    require(
        parent.is_dir(),
        &format!("{label} parent directory does not exist: {}", parent.display()),
    )?;
    if must_be_fresh {
        require(
            p.is_absolute(),
            &format!("{label} requires an absolute path: {}", p.display()),
        )?;
        require(
            !p.exists(),
            &format!("{label} requires a fresh non-existent path: {}", p.display()),
        )?;
    } else {
        require(
            !p.is_dir(),
            &format!("{label} destination is a directory: {}", p.display()),
        )?;
    }
    Ok(())
}

fn materialize_side_outputs(
    entry_dir: &Path,
    trip_table_out: Option<&Path>,
    trip_causes_out: Option<&Path>,
    move_trace_out: Option<&Path>,
) -> Result<()> {
    if let Some(dst) = trip_table_out {
        let src = entry_dir.join("trip_table.csv");
        require(src.is_file(), "cached trip_table.csv missing")?;
        copy_file_atomic(&src, dst)?;
    }
    if let Some(dst) = trip_causes_out {
        let src = entry_dir.join("trip_causes.json");
        require(src.is_file(), "cached trip_causes.json missing")?;
        write_fresh_file(&src, dst)?;
    }
    if let Some(dst) = move_trace_out {
        let src = entry_dir.join("move_trace.json");
        require(src.is_file(), "cached move_trace.json missing")?;
        write_fresh_file(&src, dst)?;
    }
    Ok(())
}

fn is_safe_entry_name(name: &str) -> bool {
    let p = Path::new(name);
    let mut comps = p.components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

fn fsync_file(path: &Path) -> Result<()> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}

fn fsync_dir(dir: &Path) -> Result<()> {
    let f = File::open(dir).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}

fn canonical_json_bytes(v: &Value) -> Result<Vec<u8>> {
    fn sort(v: &Value) -> Value {
        match v {
            Value::Object(m) => {
                let mut entries: Vec<_> = m.iter().collect();
                entries.sort_by_key(|(k, _)| *k);
                let mut out = serde_json::Map::new();
                for (k, val) in entries {
                    out.insert(k.clone(), sort(val));
                }
                Value::Object(out)
            }
            Value::Array(a) => Value::Array(a.iter().map(sort).collect()),
            _ => v.clone(),
        }
    }
    let mut b = serde_json::to_vec(&sort(v)).map_err(|e| e.to_string())?;
    b.push(b'\n');
    Ok(b)
}

fn write_atomic_json(path: &Path, v: &Value) -> Result<()> {
    let dir = path.parent().ok_or("missing parent dir")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let bytes = canonical_json_bytes(v)?;
    {
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    fsync_dir(dir)?;
    Ok(())
}

const TRIP_TABLE_HEADER: &str = "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered";

fn parse_opt_f64_csv(s: &str, label: &str) -> Result<Option<f64>> {
    if s == "NaN" || s == "nan" {
        return Ok(None);
    }
    let v: f64 = s
        .parse()
        .map_err(|_| format!("trip_table.csv {label} invalid float: {s}"))?;
    require(v.is_finite(), &format!("trip_table.csv {label} non-finite value: {s}"))?;
    Ok(Some(v))
}

/// Independently validates `trip_table.csv` against `manifest.json`, `mm.json`, `day.json`,
/// requested `trip_cells`, and `until_s` (`A05`). Rejects truncation, row drop/dup/permutation,
/// invalid mode/cell/mask values, timestamp disorder, forged `trips_created=0` on non-empty
/// demand manifests, and lifecycle-count divergence from `day.json`.
pub fn validate_trip_table_csv(
    csv_path: &Path,
    manifest_path: &Path,
    mm_path: &Path,
    day_path: &Path,
    trip_cells: &[usize],
    until_s: f64,
) -> Result<Value> {
    use std::io::BufRead;
    let day = read_json(day_path)?;
    let man = read_json(manifest_path)?;
    let _mm = read_json(mm_path)?;
    let n_cells = man["static"]["link_ids"]
        .as_array()
        .filter(|a| !a.is_empty())
        .map(Vec::len)
        .ok_or("trip_table validation: manifest missing static.link_ids")?;
    let has_manifest_car_demand = man["calendar"]["targets"]
        .as_array()
        .is_some_and(|ts| {
            ts.iter().any(|t| {
                t.get(6)
                    .and_then(Value::as_array)
                    .is_some_and(|pairs| !pairs.is_empty())
            })
        })
        && man["calendar"]["modes"]
            .as_array()
            .and_then(|ms| ms.first())
            .and_then(|m| m.get(2))
            .and_then(Value::as_f64)
            .is_some_and(|share| share > 0.0);

    let veh = day["vehicles"]
        .as_object()
        .ok_or("trip_table validation: day missing vehicles")?;
    let trips_created = checked_nonneg_int_u64(
        veh.get("trips_created")
            .ok_or("trip_table validation: day missing vehicles.trips_created")?,
        "vehicles.trips_created",
    )?;
    if has_manifest_car_demand {
        require(
            trips_created > 0,
            "trip_table validation: forged trips_created==0 on non-empty manifest car demand",
        )?;
    }
    let exp_off: [u64; 3] = [
        checked_nonneg_int_u64(&veh["offered"][0], "offered[0]")?,
        checked_nonneg_int_u64(&veh["offered"][1], "offered[1]")?,
        checked_nonneg_int_u64(&veh["offered"][2], "offered[2]")?,
    ];
    let exp_comp: [u64; 3] = [
        checked_nonneg_int_u64(&veh["completed"][0], "completed[0]")?,
        checked_nonneg_int_u64(&veh["completed"][1], "completed[1]")?,
        checked_nonneg_int_u64(&veh["completed"][2], "completed[2]")?,
    ];
    let last_dig = day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .ok_or("trip_table validation: missing terminal state_digest")?;
    let exp_exit: [u64; 3] = [
        checked_nonneg_int_u64(&last_dig["ledger"][0][1], "ledger[0][1]")?,
        checked_nonneg_int_u64(&last_dig["ledger"][1][1], "ledger[1][1]")?,
        checked_nonneg_int_u64(&last_dig["ledger"][2][1], "ledger[2][1]")?,
    ];
    let exp_in_flight = checked_nonneg_int_u64(&veh["on_road"], "on_road")?
        .checked_add(checked_nonneg_int_u64(&veh["pending_entry"], "pending_entry")?)
        .ok_or("trip_table validation: in-flight overflow")?;
    let exp_car_int = day
        .get("integerization")
        .and_then(|x| x.get("car_vehicles_integer"))
        .map(|v| checked_nonneg_int_u64(v, "integerization.car_vehicles_integer"))
        .transpose()?;

    let free_costs: Option<Vec<f64>> = man["static"]
        .get("route_costs")
        .and_then(Value::as_array)
        .filter(|a| a.len() == n_cells)
        .map(|arr| {
            arr.iter()
                .map(|row| {
                    row.get(1)
                        .and_then(Value::as_f64)
                        .filter(|x| x.is_finite() && *x >= 0.0)
                        .ok_or_else(|| "trip_table validation: invalid static.route_costs entry".to_owned())
                })
                .collect::<Result<Vec<_>>>()
        })
        .transpose()?;

    let allowed_mask: u64 = if trip_cells.len() >= 64 {
        u64::MAX
    } else {
        (1u64 << trip_cells.len()) - 1
    };

    let f = File::open(csv_path).map_err(|e| format!("trip_table.csv unreadable: {e}"))?;
    let mut reader = BufReader::new(f);
    let mut line = String::new();
    let n_hdr = reader.read_line(&mut line).map_err(|e| e.to_string())?;
    require(n_hdr > 0, "trip_table.csv is empty")?;
    require(
        line.trim_end_matches(['\r', '\n']) == TRIP_TABLE_HEADER,
        "trip_table.csv header mismatch",
    )?;

    let mut rows = 0u64;
    let mut got_mode = [0u64; 3];
    let mut got_off = [0u64; 3];
    let mut got_exit = [0u64; 3];
    let mut got_comp = [0u64; 3];
    let mut got_in_flight = 0u64;
    let mut got_car_out = 0u64;

    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let s = line.trim_end_matches(['\r', '\n']);
        require(!s.is_empty(), &format!("trip_table.csv blank line at row {rows}"))?;
        let cols: Vec<&str> = s.split(',').collect();
        require(
            cols.len() == 18,
            &format!("trip_table.csv row {rows} column count {} != 18", cols.len()),
        )?;
        let id: u64 = cols[0]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid id"))?;
        require(
            id == rows,
            &format!("trip_table.csv id sequence violation at row {rows}: got {id}"),
        )?;
        let mode: usize = cols[1]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid mode"))?;
        require(mode < 3, &format!("trip_table.csv row {rows} mode {mode} out of range"))?;
        let _leg: i64 = cols[2]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid leg"))?;
        let orig_tag: u64 = cols[3]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid orig_tag"))?;
        let final_tag: u64 = cols[4]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid final_tag"))?;
        let first_cell: usize = cols[5]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid first_cell"))?;
        let last_cell: usize = cols[6]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid last_cell"))?;
        require(
            first_cell < n_cells && last_cell < n_cells,
            &format!("trip_table.csv row {rows} cell index out of range ({first_cell},{last_cell} >= {n_cells})"),
        )?;
        let dep_sw: u8 = cols[7]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid dep_switch"))?;
        require(dep_sw <= 1, &format!("trip_table.csv row {rows} dep_switch > 1"))?;
        let enroute_sw: u64 = cols[8]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid enroute_switches"))?;
        let release = parse_opt_f64_csv(cols[9], "release")?
            .ok_or_else(|| format!("trip_table.csv row {rows} NaN release"))?;
        require(release >= 0.0, &format!("trip_table.csv row {rows} negative release"))?;
        let offered = parse_opt_f64_csv(cols[10], "offered")?;
        let exit = parse_opt_f64_csv(cols[11], "exit")?;
        let complete = parse_opt_f64_csv(cols[12], "complete")?;
        let orig_mask: u64 = cols[13]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid orig_mask"))?;
        let final_mask: u64 = cols[14]
            .parse()
            .map_err(|_| format!("trip_table.csv row {rows} invalid final_mask"))?;
        require(
            (orig_mask & !allowed_mask) == 0 && (final_mask & !allowed_mask) == 0,
            &format!("trip_table.csv row {rows} mask bits exceed --trip-cells width"),
        )?;
        let orig_free = parse_opt_f64_csv(cols[15], "orig_free_s")?;
        let final_free = parse_opt_f64_csv(cols[16], "final_free_s")?;
        if let Some(x) = orig_free {
            require(x >= 0.0, &format!("trip_table.csv row {rows} negative orig_free_s"))?;
            if let Some(fc) = &free_costs {
                let min_cost = if first_cell == last_cell {
                    fc[first_cell]
                } else {
                    fc[first_cell] + fc[last_cell]
                };
                require(
                    x + 0.002 >= min_cost,
                    &format!("trip_table.csv row {rows} orig_free_s {x} below endpoint route_costs lower bound {min_cost}"),
                )?;
            }
        }
        if let Some(x) = final_free {
            require(x >= 0.0, &format!("trip_table.csv row {rows} negative final_free_s"))?;
        }
        let entered = parse_opt_f64_csv(cols[17], "entered")?;

        if dep_sw == 0 && enroute_sw == 0 {
            require(
                orig_tag == final_tag && orig_mask == final_mask && orig_free == final_free,
                &format!("trip_table.csv row {rows} unswitched route inconsistency"),
            )?;
        }
        if let Some(of) = offered {
            require(of + 1e-9 >= release, &format!("trip_table.csv row {rows} offered < release"))?;
            got_off[mode] += 1;
            if exit.is_none() {
                got_in_flight += 1;
            }
        }
        if let Some(ex) = exit {
            let of = offered.ok_or_else(|| format!("trip_table.csv row {rows} exit without offered"))?;
            require(ex + 1e-9 >= of, &format!("trip_table.csv row {rows} exit < offered"))?;
            got_exit[mode] += 1;
            if let Some(ent) = entered {
                require(ent <= ex + 1e-9, &format!("trip_table.csv row {rows} entered > exit"))?;
            }
        }
        if let Some(cp) = complete {
            let ex = exit.ok_or_else(|| format!("trip_table.csv row {rows} complete without exit"))?;
            require(cp + 1e-9 >= ex, &format!("trip_table.csv row {rows} complete < exit"))?;
            if cp <= until_s + 1e-6 {
                got_comp[mode] += 1;
            }
        }
        if mode == 0 && rows < exp_car_int.unwrap_or(u64::MAX) {
            got_car_out += 1;
        }
        got_mode[mode] += 1;
        rows += 1;
    }

    require(
        rows == trips_created,
        &format!("trip_table.csv row count {rows} != vehicles.trips_created {trips_created}"),
    )?;
    if let Some(ci) = exp_car_int {
        require(
            got_mode[0] >= ci && (ci == 0 || got_car_out == ci),
            &format!("trip_table.csv car count mismatch: got_car={} got_car_out={got_car_out} vs integerization.car_vehicles_integer={ci}", got_mode[0]),
        )?;
    }
    require(
        got_off == exp_off,
        &format!("trip_table.csv offered_by_mode {got_off:?} != day {exp_off:?}"),
    )?;
    require(
        got_exit == exp_exit,
        &format!("trip_table.csv exited_by_mode {got_exit:?} != day {exp_exit:?}"),
    )?;
    require(
        got_comp == exp_comp,
        &format!("trip_table.csv completed_by_mode {got_comp:?} != day {exp_comp:?}"),
    )?;
    require(
        got_in_flight == exp_in_flight,
        &format!("trip_table.csv in_flight {got_in_flight} != on_road+pending_entry {exp_in_flight}"),
    )?;
    Ok(json!({
        "rows": rows,
        "by_mode": got_mode,
        "offered_by_mode": got_off,
        "exited_by_mode": got_exit,
        "completed_by_mode": got_comp,
        "in_flight": got_in_flight,
        "trip_cells_width": trip_cells.len(),
    }))
}

/// Extracts mandatory sidecar input bindings declared in a canonical run spec (`A01`).
/// Currently enforces `mm=<path>` whenever present; rejects empty or conflicting duplicate `mm=`.
pub fn required_spec_sidecars(spec: &str) -> Result<Vec<(&'static str, PathBuf)>> {
    let mut mm_path: Option<PathBuf> = None;
    for tok in spec.split(';') {
        if let Some((k, v)) = tok.split_once('=') {
            if k.trim() == "mm" {
                let raw = v.trim();
                require(!raw.is_empty(), "driver seal spec has empty mm= path")?;
                let pb = PathBuf::from(raw);
                if let Some(prev) = &mm_path {
                    require(prev == &pb, "driver seal spec has conflicting duplicate mm= paths")?;
                } else {
                    mm_path = Some(pb);
                }
            }
        }
    }
    Ok(mm_path.into_iter().map(|p| ("mm", p)).collect())
}

/// Strictly verifies a cached entry directory against independent `R(req)` and raw `day.json`.
/// Returns `Ok(None)` ONLY when `index.json` does not exist yet (cache miss).
/// Returns `Err(...)` on ANY integrity/CACHE-SET/CACHE-SUM/RESTART-TIME/A05 tampering!
pub fn verify_cache_entry_strict(
    entry_dir: &Path,
    expected_key: &str,
    required: &BTreeSet<String>,
    until_s: f64,
    digest_times: &[f64],
) -> Result<Option<(Value, Value)>> {
    verify_cache_entry_with_inputs(entry_dir, expected_key, required, until_s, digest_times, None)
}

pub fn verify_cache_entry_with_inputs(
    entry_dir: &Path,
    expected_key: &str,
    required: &BTreeSet<String>,
    until_s: f64,
    digest_times: &[f64],
    trip_ctx: Option<(&Path, &Path, &[usize])>,
) -> Result<Option<(Value, Value)>> {
    let index_path = entry_dir.join("index.json");
    if !entry_dir.exists() && !index_path.exists() {
        return Ok(None);
    }
    let meta_entry = fs::symlink_metadata(entry_dir)
        .map_err(|e| format!("CACHE-SET entry unreadable: {e}"))?;
    require(
        meta_entry.file_type().is_dir(),
        "CACHE-SET entry must be a real directory, not symlink",
    )?;
    require(
        index_path.is_file(),
        "CACHE-SET missing index.json in cache entry",
    )?;
    let index = read_json(&index_path)?;
    require(
        index["cache_key"].as_str() == Some(expected_key),
        "CACHE-SET index cache_key mismatch",
    )?;
    require(
        index["status"].as_str() == Some(INDEX_STATUS),
        "CACHE-SET index status is not VERIFIED",
    )?;
    let art_obj = index["artifacts"]
        .as_object()
        .ok_or("CACHE-SET index missing artifacts map")?;
    let actual_keys: BTreeSet<String> = art_obj.keys().cloned().collect();
    if actual_keys != *required {
        let missing: Vec<_> = required.difference(&actual_keys).collect();
        let extra: Vec<_> = actual_keys.difference(required).collect();
        return Err(format!(
            "CACHE-SET artifact set mismatch: missing={missing:?}, extra={extra:?}"
        ));
    }
    // Check directory contains no unexpected stray files (except index.json and required files).
    for item in fs::read_dir(entry_dir).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let name = item.file_name().to_string_lossy().into_owned();
        if name != "index.json" && !required.contains(&name) {
            return Err(format!("CACHE-SET unexpected extra file in entry dir: {name}"));
        }
    }
    let canon_entry = entry_dir.canonicalize().map_err(|e| e.to_string())?;
    for (name, meta) in art_obj {
        require(
            is_safe_entry_name(name),
            &format!("CACHE-SET unsafe artifact key: {name}"),
        )?;
        let declared_path = Path::new(
            meta["path"]
                .as_str()
                .ok_or_else(|| format!("CACHE-SET artifact {name} missing path"))?,
        );
        let expected_path = entry_dir.join(name);
        let lm = fs::symlink_metadata(&expected_path)
            .map_err(|e| format!("CACHE-SET missing artifact file {name}: {e}"))?;
        require(
            lm.file_type().is_file(),
            &format!("CACHE-SET artifact {name} must be regular file (not symlink)"),
        )?;
        require(
            declared_path.canonicalize().ok().as_ref() == Some(&canon_entry.join(name)),
            &format!("CACHE-SET artifact {name} path escapes entry dir"),
        )?;
        let want_bytes = meta["bytes"]
            .as_u64()
            .ok_or_else(|| format!("CACHE-SET artifact {name} missing bytes"))?;
        require(
            lm.len() == want_bytes,
            &format!("CACHE-SET artifact {name} size mismatch: {} != {want_bytes}", lm.len()),
        )?;
        let want_sha = meta["sha256"]
            .as_str()
            .ok_or_else(|| format!("CACHE-SET artifact {name} missing sha256"))?;
        require(
            is_hex64(want_sha) && file_sha(&expected_path)? == want_sha,
            &format!("CACHE-SET artifact {name} sha256 mismatch"),
        )?;
    }

    // Recompute simulation summary strictly from verified raw day.json (never trust index.json!).
    let spec_opt = index
        .pointer("/key_material/options/spec")
        .and_then(Value::as_str)
        .unwrap_or("");
    let spec_replica = crate::q17_io::parse_spec_replica(spec_opt)
        .map_err(|e| e.to_string())?;
    let _ = crate::q17_io::validate_day_receipt_q17(
        &entry_dir.join("day.json"),
        until_s,
        digest_times,
        spec_replica,
        None,
        None,
    )
    .map_err(|e| e.to_string())?;
    let recomputed_sim = validate_day_receipt(&entry_dir.join("day.json"), until_s, digest_times)?;
    let stored_sim = index
        .get("summary")
        .and_then(|s| s.get("rust_simulation"))
        .ok_or("CACHE-SUM index missing summary.rust_simulation")?;
    for key in [
        "vehicles_offered",
        "vehicles_exited",
        "vehicles_completed",
        "vehicles_post_exit",
        "vehicles_on_road_end",
        "vehicles_pending_end",
        "vehicle_conservation_residual",
        "last_state_sha256",
        "physical_gridlock_cycles",
        "cycle_guard_holds",
    ] {
        if stored_sim.get(key) != recomputed_sim.get(key) {
            return Err(format!(
                "CACHE-SUM mismatch on {key}: index={} != raw_ledger={}",
                stored_sim.get(key).unwrap_or(&Value::Null),
                recomputed_sim.get(key).unwrap_or(&Value::Null)
            ));
        }
    }
    let stored_t = stored_sim["last_time_s"].as_f64().unwrap_or(f64::NAN);
    let rec_t = recomputed_sim["last_time_s"].as_f64().unwrap_or(f64::NAN);
    require(
        (stored_t - rec_t).abs() <= 1e-6,
        &format!("CACHE-SUM mismatch on last_time_s: index={stored_t} != raw_ledger={rec_t}"),
    )?;

    let mut summary = json!({ "rust_simulation": recomputed_sim });
    if required.contains("spatial.json") {
        let sp_sum = validate_spatial_summary(
            &entry_dir.join("spatial.json"),
            &entry_dir.join("day.json"),
            until_s,
            recomputed_sim["last_state_sha256"].as_str().unwrap(),
        )?;
        summary["rust_spatial"] = sp_sum;
    }
    if required.contains("temporal.json") {
        let tp_val = read_json(&entry_dir.join("temporal.json"))?;
        let day_val = read_json(&entry_dir.join("day.json"))?;
        let day_sha = file_sha(&entry_dir.join("day.json"))?;
        if let Some(src_sha) = tp_val.get("source_sha256").and_then(Value::as_str) {
            require(
                src_sha == day_sha,
                &format!("TEMPORAL_SCHEMA temporal.json source_sha256 mismatch: {src_sha} != {day_sha}"),
            )?;
        }
        let spm_times: Vec<f64> = day_val
            .get("series_per_minute")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|row| row.get(0).and_then(Value::as_f64))
                    .filter(|t| t.is_finite())
                    .collect()
            })
            .unwrap_or_default();
        let expected_tp_times = if spm_times.is_empty() { digest_times } else { &spm_times };
        let bins_ok = crate::q17_io::validate_temporal_q17(&tp_val, expected_tp_times)
            .map_err(|e| e.to_string())?;
        summary["rust_temporal_bins"] = json!(bins_ok);
    }
    if required.contains("trip_table.csv") {
        let (man_p, mm_p, tcells) = trip_ctx.ok_or("CACHE-SET trip_table.csv requires manifest/mm context")?;
        let csv_sum = validate_trip_table_csv(
            &entry_dir.join("trip_table.csv"),
            man_p,
            mm_p,
            &entry_dir.join("day.json"),
            tcells,
            until_s,
        )?;
        let day_val = read_json(&entry_dir.join("day.json"))?;
        let trips_created = day_val["vehicles"]["trips_created"]
            .as_u64()
            .ok_or("day.json missing vehicles.trips_created")?;
        let n_cells = day_val["state_digests"][0]["cells"]["mass"]
            .as_array()
            .map(Vec::len)
            .ok_or("day.json missing state_digests[0].cells.mass")?;
        let admit_offer = spec_opt.contains("admit=offer");
        let (_, comp_le_until) = crate::q17_io::validate_trip_table_with_completed_q17(
            &entry_dir.join("trip_table.csv"),
            trips_created,
            n_cells,
            true,
            admit_offer,
            None,
            until_s,
        )
        .map_err(|e| e.to_string())?;
        let _ = crate::q17_io::validate_day_receipt_q17(
            &entry_dir.join("day.json"),
            until_s,
            digest_times,
            spec_replica,
            None,
            Some(comp_le_until),
        )
        .map_err(|e| e.to_string())?;
        summary["rust_trip_table"] = csv_sum;
    }
    if required.contains("view.html") {
        let html_path = entry_dir.join("view.html");
        let html_bytes = fs::metadata(&html_path)
            .map_err(|e| format!("HTML cached view.html missing: {e}"))?
            .len();
        require(html_bytes > 0, "HTML cached view.html is empty")?;
        audit_html_against_receipts(
            &html_path,
            &entry_dir.join("spatial.json"),
            &entry_dir.join("temporal.json"),
        )?;
    }
    Ok(Some((index, summary)))
}

fn check_city_seed(city_path: Option<&Path>, expected_seed: Option<&str>) -> Result<Option<String>> {
    let Some(cp) = city_path else {
        return Ok(expected_seed.map(str::to_owned));
    };
    let raw = read_json(cp)?;
    let observed = raw
        .get("landscape")
        .and_then(|l| l.get("seed"))
        .or_else(|| raw.get("seed"))
        .map(|v| match v {
            Value::String(s) => s.clone(),
            _ => v.to_string(),
        });
    if let (Some(exp), Some(obs)) = (expected_seed, observed.as_deref()) {
        require(
            exp == obs,
            &format!("city seed mismatch: requested --seed={exp}, observed {obs}"),
        )?;
    }
    Ok(observed.or_else(|| expected_seed.map(str::to_owned)))
}

fn copy_file_atomic(src: &Path, dst: &Path) -> Result<()> {
    let parent = dst.parent().ok_or("output path missing parent dir")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        dst.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let mut r = BufReader::new(File::open(src).map_err(|e| e.to_string())?);
    {
        let mut w = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut r, &mut w).map_err(|e| e.to_string())?;
        w.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    fsync_dir(parent)?;
    Ok(())
}

/// CLI: `metroflow qim-ledger DAY_JSON --until SECONDS [--digest-times CSV] [--replica R] [--expected-completed N]`
pub fn qim_ledger_command(args: &[String]) -> Result<Value> {
    require(
        args.len() >= 3 && args[1] == "--until",
        "usage: metroflow qim-ledger DAY_JSON --until SECONDS [--digest-times CSV] [--replica R] [--expected-completed N]",
    )?;
    let day_path = Path::new(&args[0]);
    let until_s: f64 = args[2]
        .parse()
        .map_err(|_| format!("invalid --until: {}", args[2]))?;
    let mut digest_csv = "";
    let mut replica_opt: Option<u64> = None;
    let mut exp_comp_opt: Option<u64> = None;
    let mut i = 3usize;
    while i < args.len() {
        match args[i].as_str() {
            "--digest-times" if i + 1 < args.len() => {
                digest_csv = &args[i + 1];
                i += 2;
            }
            "--replica" if i + 1 < args.len() => {
                replica_opt = Some(
                    args[i + 1]
                        .parse()
                        .map_err(|_| format!("invalid --replica: {}", args[i + 1]))?,
                );
                i += 2;
            }
            "--expected-completed" if i + 1 < args.len() => {
                exp_comp_opt = Some(
                    args[i + 1]
                        .parse()
                        .map_err(|_| format!("invalid --expected-completed: {}", args[i + 1]))?,
                );
                i += 2;
            }
            _ => {
                return Err("usage: metroflow qim-ledger DAY_JSON --until SECONDS [--digest-times CSV] [--replica R] [--expected-completed N]".into());
            }
        }
    }
    let dt = parse_digest_times(digest_csv, until_s)?;
    let _ = crate::q17_io::validate_day_receipt_q17(
        day_path,
        until_s,
        &dt,
        replica_opt,
        None,
        exp_comp_opt,
    )
    .map_err(|e| {
        eprintln!("{}", e.to_compact_json_line());
        e.to_string()
    })?;
    validate_day_receipt(day_path, until_s, &dt)
}

fn make_temp_stage(staging_root: &Path, prefix: &str) -> Result<PathBuf> {
    fs::create_dir_all(staging_root).map_err(|e| e.to_string())?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let p = staging_root.join(format!("{prefix}-{}-{nanos}", std::process::id()));
    fs::create_dir(&p).map_err(|e| e.to_string())?;
    Ok(p)
}

struct StageGuard(PathBuf);
impl Drop for StageGuard {
    fn drop(&mut self) {
        if self.0.exists() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// CLI: `metroflow qim-exec-replay ...`
pub fn qim_exec_replay_command(bin_dir: &Path, args: &[String]) -> Result<Value> {
    let mut manifest: Option<PathBuf> = None;
    let mut mm: Option<PathBuf> = None;
    let mut city: Option<PathBuf> = None;
    let mut until_s: Option<f64> = None;
    let mut digest_times_raw = String::new();
    let mut spec = DEFAULT_QIM_SPEC.to_owned();
    let mut seed: Option<String> = None;
    let mut threads: usize = 1;
    let mut replay_bins: usize = 4;
    let mut render_html = false;
    let mut save_ckpt_s: Option<f64> = None;
    let mut cache_dir: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut isolated = false;
    let mut admit_bytes: u64 = 0;
    let mut allow_low_disk_fixture = false;
    let mut git_head = String::new();
    let mut dirty_diff_sha = String::new();
    let mut cargo_lock_sha = String::new();
    let mut rustc_vv = String::new();
    let mut python_version = String::new();
    let mut runner_sha = String::new();
    let mut html_stage_in: Option<PathBuf> = None;
    let mut pending_html = false;
    let mut trip_table_out: Option<PathBuf> = None;
    let mut trip_cells_raw: Option<String> = None;
    let mut trip_causes_out: Option<PathBuf> = None;
    let mut move_trace_out: Option<PathBuf> = None;
    let mut trace_window_raw: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        let k = args[i].as_str();
        match k {
            "--render-html" => { render_html = true; i += 1; }
            "--isolated" => { isolated = true; i += 1; }
            "--allow-low-disk-fixture" => { allow_low_disk_fixture = true; i += 1; }
            "--pending-html" => { pending_html = true; i += 1; }
            "--manifest" | "--mm" | "--city" | "--until" | "--digest-times" | "--spec"
            | "--seed" | "--threads" | "--replay-bins" | "--save-checkpoint-s"
            | "--cache-dir" | "--out-dir" | "--admit-bytes" | "--git-head"
            | "--dirty-diff-sha256" | "--cargo-lock-sha256" | "--rustc-vv"
            | "--python-version" | "--runner-sha256" | "--html-file"
            | "--trip-table-out" | "--trip-cells" | "--trip-causes-out"
            | "--move-trace-out" | "--trace-window" => {
                require(i + 1 < args.len(), &format!("missing value for {k}"))?;
                let v = &args[i + 1];
                match k {
                    "--manifest" => manifest = Some(PathBuf::from(v)),
                    "--mm" => mm = Some(PathBuf::from(v)),
                    "--city" => city = Some(PathBuf::from(v)),
                    "--until" => until_s = Some(v.parse().map_err(|_| format!("invalid --until: {v}"))?),
                    "--digest-times" => digest_times_raw = v.clone(),
                    "--spec" => spec = v.clone(),
                    "--seed" => seed = Some(v.clone()),
                    "--threads" => threads = v.parse().map_err(|_| format!("invalid --threads: {v}"))?,
                    "--replay-bins" => replay_bins = v.parse().map_err(|_| format!("invalid --replay-bins: {v}"))?,
                    "--save-checkpoint-s" => save_ckpt_s = Some(v.parse().map_err(|_| format!("invalid --save-checkpoint-s: {v}"))?),
                    "--cache-dir" => cache_dir = Some(PathBuf::from(v)),
                    "--out-dir" => out_dir = Some(PathBuf::from(v)),
                    "--admit-bytes" => admit_bytes = v.parse().map_err(|_| format!("invalid --admit-bytes: {v}"))?,
                    "--git-head" => git_head = v.clone(),
                    "--dirty-diff-sha256" => dirty_diff_sha = v.clone(),
                    "--cargo-lock-sha256" => cargo_lock_sha = v.clone(),
                    "--rustc-vv" => rustc_vv = v.clone(),
                    "--python-version" => python_version = v.clone(),
                    "--runner-sha256" => runner_sha = v.clone(),
                    "--html-file" => html_stage_in = Some(PathBuf::from(v)),
                    "--trip-table-out" => trip_table_out = Some(PathBuf::from(v)),
                    "--trip-cells" => trip_cells_raw = Some(v.clone()),
                    "--trip-causes-out" => trip_causes_out = Some(PathBuf::from(v)),
                    "--move-trace-out" => move_trace_out = Some(PathBuf::from(v)),
                    "--trace-window" => trace_window_raw = Some(v.clone()),
                    _ => unreachable!(),
                }
                i += 2;
            }
            _ => return Err(format!("unknown qim-exec-replay option: {k}")),
        }
    }

    let manifest_p = manifest.ok_or("missing --manifest")?.canonicalize().map_err(|e| format!("manifest: {e}"))?;
    let mm_p = mm.ok_or("missing --mm")?.canonicalize().map_err(|e| format!("mm: {e}"))?;
    let city_p = match city {
        Some(c) => Some(c.canonicalize().map_err(|e| format!("city: {e}"))?),
        None => None,
    };
    let until = until_s.ok_or("missing --until")?;
    require(until.is_finite() && until > 0.0, "--until must be finite > 0")?;
    require(threads > 0, "--threads must be > 0")?;
    if let Some(c) = save_ckpt_s {
        require(c.is_finite() && c > 0.0 && c < until, "--save-checkpoint-s must satisfy 0 < t < --until")?;
    }
    // Pre-flight side-output checks BEFORE any cache lookup or simulation!
    let has_any_side = trip_table_out.is_some() || trip_causes_out.is_some() || move_trace_out.is_some();
    if trip_cells_raw.is_some() {
        require(trip_table_out.is_some(), "--trip-cells requires --trip-table-out")?;
    }
    if trace_window_raw.is_some() {
        require(move_trace_out.is_some(), "--trace-window requires --move-trace-out")?;
    }
    let trip_cells_vec = match &trip_cells_raw {
        Some(s) => parse_trip_cells(s)?,
        None => Vec::new(),
    };
    let trip_cells_csv = trip_cells_vec
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if has_any_side && save_ckpt_s.is_some() {
        return Err("unsupported combination: --save-checkpoint-s does not persist trip_table/trip_causes/move_trace across checkpoints".into());
    }
    if let Some(p) = &trip_table_out {
        check_side_dest(p, "METROFLOW_QIM_TRIP_TABLE", false)?;
    }
    if let Some(p) = &trip_causes_out {
        check_side_dest(p, "METROFLOW_QIM_TRIP_CAUSES", true)?;
    }
    if let Some(p) = &move_trace_out {
        check_side_dest(p, "METROFLOW_QIM_MOVE_TRACE", true)?;
    }
    // Pre-flight HTML and digest-times validation BEFORE any cache lookup or simulation!
    let required = required_artifact_set_with_sides(
        save_ckpt_s.is_some(),
        city_p.is_some(),
        render_html,
        trip_table_out.is_some(),
        trip_causes_out.is_some(),
        move_trace_out.is_some(),
    )?;
    let digest_times = parse_digest_times(&digest_times_raw, until)?;
    let canon_digest_csv = format_digest_times(&digest_times);

    let mf_bin = bin_dir.join("metroflow").canonicalize().map_err(|e| format!("metroflow bin: {e}"))?;
    let qim_bin = bin_dir.join("metroflow-qim-run").canonicalize().map_err(|e| format!("metroflow-qim-run bin: {e}"))?;
    let effective_seed = check_city_seed(city_p.as_deref(), seed.as_deref())?;
    let manifest_sha = file_sha(&manifest_p)?;
    let mm_sha = file_sha(&mm_p)?;
    let city_sha = match &city_p {
        Some(p) => Some(file_sha(p)?),
        None => None,
    };
    let mut pre_snap_inputs: Vec<(&str, &Path)> = vec![
        ("manifest", manifest_p.as_path()),
        ("mm", mm_p.as_path()),
    ];
    if let Some(cp) = &city_p {
        pre_snap_inputs.push(("city", cp.as_path()));
    }
    let mut key_material = json!({
        "cargo_lock_sha256": cargo_lock_sha,
        "city_sha256": city_sha,
        "dirty_source_diff_sha256": dirty_diff_sha,
        "git_head": git_head,
        "manifest_sha256": manifest_sha,
        "metroflow_bin_sha256": file_sha(&mf_bin)?,
        "mm_sha256": mm_sha,
        "options": {
            "digest_times": canon_digest_csv,
            "render_html": render_html,
            "replay_bins": replay_bins,
            "save_checkpoint_s": save_ckpt_s,
            "seed": effective_seed,
            "spec": spec,
            "threads": threads,
            "until": until,
        },
        "python_version": python_version,
        "qim_run_bin_sha256": file_sha(&qim_bin)?,
        "runner_sha256": runner_sha,
        "rustc_vV": rustc_vv,
        "schema": SCHEMA_KEY,
    });
    if has_any_side {
        key_material["side_outputs"] = json!({
            "move_trace": move_trace_out.is_some(),
            "trace_window": trace_window_raw.clone().unwrap_or_default(),
            "trip_causes": trip_causes_out.is_some(),
            "trip_cells": trip_cells_csv,
            "trip_table": trip_table_out.is_some(),
        });
    }
    let cache_key = sha(&canonical_json_bytes(&key_material)?);
    let cache_root = cache_dir.ok_or("missing --cache-dir")?;
    let locks_dir = cache_root.join("locks");
    let entries_dir = cache_root.join("entries");
    let staging_root = cache_root.join("staging");
    fs::create_dir_all(&locks_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&entries_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&staging_root).map_err(|e| e.to_string())?;
    let entry_dir = if isolated {
        let iso_dir = cache_root.join("isolated");
        fs::create_dir_all(&iso_dir).map_err(|e| e.to_string())?;
        iso_dir.join(format!("{}-{}", &cache_key[..12], std::process::id()))
    } else {
        entries_dir.join(&cache_key)
    };
    let pending_dir = staging_root.join(format!("pending-{cache_key}"));

    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(locks_dir.join(format!("{cache_key}.lock")))
        .map_err(|e| e.to_string())?;
    lock_file.lock().map_err(|e| format!("flock failed: {e}"))?;

    // Handle seal-html second phase: audit & seal strictly from staging/pending-<key> -> entries/<key>.
    if let Some(html_in) = html_stage_in {
        require(render_html && city_p.is_some(), "--html-file requires --render-html and --city")?;
        // Concurrent seal safety (`A03`): if another worker already published a verified entry
        // while we waited on `flock`, verify & reuse it cleanly without overwriting `entries/`.
        if entry_dir.exists() {
            let (existing_idx, summary) = verify_cache_entry_with_inputs(
                &entry_dir,
                &cache_key,
                &required,
                until,
                &digest_times,
                Some((&manifest_p, &mm_p, &trip_cells_vec)),
            )?
            .ok_or("concurrent HTML entry vanished")?;
            if pending_dir.exists() {
                let _ = fs::remove_dir_all(&pending_dir);
            }
            materialize_side_outputs(
                &entry_dir,
                trip_table_out.as_deref(),
                trip_causes_out.as_deref(),
                move_trace_out.as_deref(),
            )?;
            let mut result = json!({
                "artifacts": existing_idx["artifacts"],
                "cache_files_written": 0,
                "cache_key": cache_key,
                "new_large_copies": 0,
                "reused": true,
                "summary": summary,
            });
            if let Some(od) = out_dir {
                let ref_p = od.join("artifact_ref.json");
                write_atomic_json(&ref_p, &result)?;
                result["artifact_ref"] = json!(ref_p.to_string_lossy());
            }
            return Ok(result);
        }
        require(pending_dir.is_dir(), "HTML seal staging directory missing")?;
        let mut index = read_json(&pending_dir.join("index.json"))?;
        require(
            index["cache_key"].as_str() == Some(cache_key.as_str())
                && index["status"].as_str() == Some("PENDING_HTML"),
            "HTML seal staging index mismatch",
        )?;
        audit_html_against_receipts(
            &html_in,
            &pending_dir.join("spatial.json"),
            &pending_dir.join("temporal.json"),
        )?;
        let html_staged = pending_dir.join("view.html");
        copy_file_atomic(&html_in, &html_staged)?;
        let html_sha = file_sha(&html_staged)?;
        let html_bytes = fs::metadata(&html_staged).map_err(|e| e.to_string())?.len();
        let art_map = index["artifacts"]
            .as_object_mut()
            .ok_or("HTML seal index missing artifacts map")?;
        for (name, meta) in art_map.iter_mut() {
            meta["path"] = json!(entry_dir.join(name).to_string_lossy());
        }
        art_map.insert(
            "view.html".to_owned(),
            json!({
                "bytes": html_bytes,
                "path": entry_dir.join("view.html").to_string_lossy(),
                "sha256": html_sha,
            }),
        );
        index["status"] = json!(INDEX_STATUS);
        write_atomic_json(&pending_dir.join("index.json"), &index)?;
        require(
            !entry_dir.exists(),
            "refusing to overwrite existing cache entry during HTML seal",
        )?;
        fs::rename(&pending_dir, &entry_dir).map_err(|e| e.to_string())?;
        fsync_dir(entry_dir.parent().unwrap())?;
        let (_idx, summary) = verify_cache_entry_with_inputs(
            &entry_dir,
            &cache_key,
            &required,
            until,
            &digest_times,
            Some((&manifest_p, &mm_p, &trip_cells_vec)),
        )?
        .ok_or("sealed entry missing after HTML write")?;
        materialize_side_outputs(
            &entry_dir,
            trip_table_out.as_deref(),
            trip_causes_out.as_deref(),
            move_trace_out.as_deref(),
        )?;
        let mut result = json!({
            "artifacts": index["artifacts"],
            "cache_files_written": required.len(),
            "cache_key": cache_key,
            "new_large_copies": required.len(),
            "reused": false,
            "summary": summary,
        });
        if let Some(od) = out_dir {
            let ref_p = od.join("artifact_ref.json");
            write_atomic_json(&ref_p, &result)?;
            result["artifact_ref"] = json!(ref_p.to_string_lossy());
        }
        return Ok(result);
    }

    // Check cache hit strictly (if not isolated).
    if !isolated {
        if let Some((index, summary)) = verify_cache_entry_with_inputs(
            &entry_dir,
            &cache_key,
            &required,
            until,
            &digest_times,
            Some((&manifest_p, &mm_p, &trip_cells_vec)),
        )? {
            materialize_side_outputs(
                &entry_dir,
                trip_table_out.as_deref(),
                trip_causes_out.as_deref(),
                move_trace_out.as_deref(),
            )?;
            let mut result = json!({
                "artifacts": index["artifacts"],
                "cache_files_written": 0,
                "cache_key": cache_key,
                "new_large_copies": 0,
                "reused": true,
                "summary": summary,
            });
            if let Some(od) = out_dir {
                let ref_p = od.join("artifact_ref.json");
                write_atomic_json(&ref_p, &result)?;
                result["artifact_ref"] = json!(ref_p.to_string_lossy());
            }
            return Ok(result);
        }
    }

    // Pre-flight `A03`: on a cache miss (or --isolated), direct CLI `--render-html` without
    // `--pending-html` or `--html-file` cannot produce `view.html` and must NEVER publish an
    // incomplete cache entry.
    if render_html && !pending_html {
        let err = crate::q17_error::q17_err(
            "HTML_PENDING_REQUIRED",
            "html_publish",
            "view.html",
            "A03 HTML direct CLI cache miss: --render-html requires two-phase --pending-html followed by --html-file (refusing to publish entry without view.html)",
        );
        eprintln!("{}", err.to_compact_json_line());
        return Err(err.to_string());
    }

    if isolated && entry_dir.exists() {
        fs::remove_dir_all(&entry_dir).map_err(|e| e.to_string())?;
    }

    // Optional admission check (exit 75 respected unless low-disk fixture).
    if admit_bytes > 0 {
        if let Some(home) = std::env::var_os("HOME") {
            let rs = PathBuf::from(home).join(".local/bin/research-storage");
            if rs.is_file() {
                let st = Command::new(rs)
                    .args(["admit", &admit_bytes.to_string()])
                    .status()
                    .map_err(|e| e.to_string())?;
                if !st.success() {
                    let code = st.code().unwrap_or(1);
                    if !(allow_low_disk_fixture && admit_bytes <= LOW_DISK_FIXTURE_MAX_BYTES && code == 75) {
                        return Err(format!("storage admit denied with exit {code}"));
                    }
                }
            }
        }
    }

    let stage_guard = StageGuard(make_temp_stage(&staging_root, &cache_key[..12])?);
    let stage = &stage_guard.0;
    let snap_guard = StageGuard(make_temp_stage(&staging_root, &format!("snap-{}", &cache_key[..12]))?);
    let input_snap = crate::q17_io::create_input_snapshot_q17(&pre_snap_inputs, &snap_guard.0)
        .map_err(|e| e.to_string())?;
    let day_path = stage.join("day.json");
    let mut produced: Vec<(&str, PathBuf)> = Vec::new();

    if let Some(ckpt_s) = save_ckpt_s {
        let ckpt_path = stage.join("checkpoint.bin");
        let save_receipt = stage.join("save_receipt.json");
        let mut save_cmd = Command::new(&mf_bin);
        strip_side_env(&mut save_cmd);
        save_cmd.args(["--bin-dir"]).arg(bin_dir).args([
            "run",
            "--manifest",
        ]).arg(&manifest_p).args(["--mm"]).arg(&mm_p).args([
            "--until", &ckpt_s.to_string(),
            "--threads", &threads.to_string(),
            "--spec", &spec,
            "--checkpoint",
        ]).arg(&ckpt_path).args(["--out"]).arg(&save_receipt);
        if !canon_digest_csv.is_empty() {
            save_cmd.args(["--digest-times", &canon_digest_csv]);
        }
        let st = save_cmd.output().map_err(|e| e.to_string())?;
        require(
            st.status.success(),
            &format!("checkpoint save failed rc={:?}: {}", st.status.code(), String::from_utf8_lossy(&st.stderr).trim()),
        )?;

        let mut res_cmd = Command::new(&mf_bin);
        strip_side_env(&mut res_cmd);
        res_cmd.args(["--bin-dir"]).arg(bin_dir).args(["run", "--manifest"]).arg(&manifest_p).args(["--mm"]).arg(&mm_p).args([
            "--until", &until.to_string(),
            "--threads", &threads.to_string(),
            "--resume",
        ]).arg(&ckpt_path).args(["--prior-receipt"]).arg(&save_receipt).args(["--out"]).arg(&day_path);
        if !canon_digest_csv.is_empty() {
            res_cmd.args(["--digest-times", &canon_digest_csv]);
        }
        let st = res_cmd.output().map_err(|e| e.to_string())?;
        require(
            st.status.success(),
            &format!("checkpoint resume failed rc={:?}: {}", st.status.code(), String::from_utf8_lossy(&st.stderr).trim()),
        )?;
        produced.push(("checkpoint.bin", ckpt_path));
        produced.push(("save_receipt.json", save_receipt));
    } else {
        let mut run_cmd = Command::new(&mf_bin);
        strip_side_env(&mut run_cmd);
        if trip_table_out.is_some() {
            let tt_stage = stage.join("trip_table.csv");
            run_cmd.env("METROFLOW_QIM_TRIP_TABLE", &tt_stage);
            if !trip_cells_csv.is_empty() {
                run_cmd.env("METROFLOW_QIM_TRIP_CELLS", &trip_cells_csv);
            }
            produced.push(("trip_table.csv", tt_stage));
        }
        if trip_causes_out.is_some() {
            let tc_stage = stage.join("trip_causes.json");
            run_cmd.env("METROFLOW_QIM_TRIP_CAUSES", &tc_stage);
            produced.push(("trip_causes.json", tc_stage));
        }
        if move_trace_out.is_some() {
            let mt_stage = stage.join("move_trace.json");
            run_cmd.env("METROFLOW_QIM_MOVE_TRACE", &mt_stage);
            if let Some(w) = &trace_window_raw {
                run_cmd.env("METROFLOW_QIM_TRACE_WINDOW", w);
            }
            produced.push(("move_trace.json", mt_stage));
        }
        run_cmd.args(["--bin-dir"]).arg(bin_dir).args(["run", "--manifest"]).arg(&manifest_p).args(["--mm"]).arg(&mm_p).args([
            "--until", &until.to_string(),
            "--threads", &threads.to_string(),
            "--spec", &spec,
            "--digest-times", &canon_digest_csv,
            "--out",
        ]).arg(&day_path);
        let st = run_cmd.output().map_err(|e| e.to_string())?;
        require(
            st.status.success(),
            &format!("simulation run failed rc={:?}: {}", st.status.code(), String::from_utf8_lossy(&st.stderr).trim()),
        )?;
    }

    for (name, p) in &produced {
        require(
            p.is_file(),
            &format!("expected produced artifact {name} missing at {}", p.display()),
        )?;
    }

    let spec_replica = crate::q17_io::parse_spec_replica(&spec).map_err(|e| e.to_string())?;
    let _ = crate::q17_io::validate_day_receipt_q17(
        &day_path,
        until,
        &digest_times,
        spec_replica,
        None,
        None,
    )
    .map_err(|e| e.to_string())?;
    let sim_summary = validate_day_receipt(&day_path, until, &digest_times)?;
    let day_sha = file_sha(&day_path)?;
    produced.push(("day.json", day_path.clone()));
    let mut summary = json!({ "rust_simulation": sim_summary });
    if trip_table_out.is_some() {
        let csv_sum = validate_trip_table_csv(
            &stage.join("trip_table.csv"),
            &manifest_p,
            &mm_p,
            &day_path,
            &trip_cells_vec,
            until,
        )?;
        let day_val = read_json(&day_path)?;
        let trips_created = day_val["vehicles"]["trips_created"]
            .as_u64()
            .ok_or("day.json missing vehicles.trips_created")?;
        let n_cells = day_val["state_digests"][0]["cells"]["mass"]
            .as_array()
            .map(Vec::len)
            .ok_or("day.json missing state_digests[0].cells.mass")?;
        let admit_offer = spec.contains("admit=offer");
        let (_, comp_le_until) = crate::q17_io::validate_trip_table_with_completed_q17(
            &stage.join("trip_table.csv"),
            trips_created,
            n_cells,
            true,
            admit_offer,
            None,
            until,
        )
        .map_err(|e| e.to_string())?;
        let _ = crate::q17_io::validate_day_receipt_q17(
            &day_path,
            until,
            &digest_times,
            spec_replica,
            None,
            Some(comp_le_until),
        )
        .map_err(|e| e.to_string())?;
        summary["rust_trip_table"] = csv_sum;
    }

    if let (Some(cp), Some(c_sha)) = (&city_p, &city_sha) {
        let mut sp_cmd = Command::new(&mf_bin);
        strip_side_env(&mut sp_cmd);
        let sp_out = sp_cmd
            .args(["--bin-dir"])
            .arg(bin_dir)
            .args(["qim-spatial"])
            .arg(cp)
            .arg(c_sha)
            .arg(&manifest_p)
            .arg(&manifest_sha)
            .arg(&day_path)
            .arg(&day_sha)
            .output()
            .map_err(|e| e.to_string())?;
        require(
            sp_out.status.success(),
            &format!("qim-spatial failed: {}", String::from_utf8_lossy(&sp_out.stderr).trim()),
        )?;
        let sp_path = stage.join("spatial.json");
        fs::write(&sp_path, &sp_out.stdout).map_err(|e| e.to_string())?;
        let sp_sum = validate_spatial_summary(
            &sp_path,
            &day_path,
            until,
            sim_summary["last_state_sha256"].as_str().unwrap(),
        )?;
        summary["rust_spatial"] = sp_sum;
        produced.push(("spatial.json", sp_path));

        let mut tp_cmd = Command::new(&mf_bin);
        strip_side_env(&mut tp_cmd);
        let tp_out = tp_cmd
            .args(["--bin-dir"])
            .arg(bin_dir)
            .args(["qim-replay"])
            .arg(&day_path)
            .arg(&day_sha)
            .arg(replay_bins.to_string())
            .output()
            .map_err(|e| e.to_string())?;
        require(
            tp_out.status.success(),
            &format!("qim-replay failed: {}", String::from_utf8_lossy(&tp_out.stderr).trim()),
        )?;
        let tp_path = stage.join("temporal.json");
        fs::write(&tp_path, &tp_out.stdout).map_err(|e| e.to_string())?;
        let tp_val = read_json(&tp_path)?;
        let day_val = read_json(&day_path)?;
        if let Some(src_sha) = tp_val.get("source_sha256").and_then(Value::as_str) {
            require(
                src_sha == day_sha,
                &format!("TEMPORAL_SCHEMA temporal.json source_sha256 mismatch: {src_sha} != {day_sha}"),
            )?;
        }
        let spm_times: Vec<f64> = day_val
            .get("series_per_minute")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|row| row.get(0).and_then(Value::as_f64))
                    .filter(|t| t.is_finite())
                    .collect()
            })
            .unwrap_or_default();
        let expected_tp_times = if spm_times.is_empty() { &digest_times } else { &spm_times };
        let bins_ok = crate::q17_io::validate_temporal_q17(&tp_val, expected_tp_times)
            .map_err(|e| e.to_string())?;
        summary["rust_temporal_bins"] = json!(bins_ok);
        produced.push(("temporal.json", tp_path));
    }

    // Post-run TOCTOU check (`D05_N07`): reject sealing if any source input changed mid-run!
    crate::q17_io::verify_inputs_unchanged_q17(&input_snap)
        .map_err(|e| e.to_string())?;

    let is_pending_html = render_html && pending_html;
    let publish_dir = if is_pending_html { &pending_dir } else { &entry_dir };
    if is_pending_html && pending_dir.exists() {
        fs::remove_dir_all(&pending_dir).map_err(|e| e.to_string())?;
    }

    produced.sort_by_key(|(name, _)| *name);
    let mut artifacts = serde_json::Map::new();
    for (name, p) in &produced {
        fsync_file(p)?;
        artifacts.insert(
            (*name).to_owned(),
            json!({
                "bytes": fs::metadata(p).map_err(|e| e.to_string())?.len(),
                "path": publish_dir.join(name).to_string_lossy(),
                "sha256": file_sha(p)?,
            }),
        );
    }
    let status = if is_pending_html {
        "PENDING_HTML"
    } else {
        INDEX_STATUS
    };
    let index = json!({
        "artifacts": Value::Object(artifacts.clone()),
        "cache_key": cache_key,
        "inputs_referenced_in_place": {
            "city": city_p.as_ref().map(|p| json!({"path": p.to_string_lossy(), "sha256": city_sha})),
            "manifest": {"path": manifest_p.to_string_lossy(), "sha256": manifest_sha},
            "mm": {"path": mm_p.to_string_lossy(), "sha256": mm_sha},
        },
        "key_material": key_material,
        "status": status,
        "summary": summary,
    });
    write_atomic_json(&stage.join("index.json"), &index)?;
    fs::rename(stage, publish_dir).map_err(|e| e.to_string())?;
    fsync_dir(publish_dir.parent().unwrap())?;

    if !is_pending_html {
        materialize_side_outputs(
            publish_dir,
            trip_table_out.as_deref(),
            trip_causes_out.as_deref(),
            move_trace_out.as_deref(),
        )?;
    }

    let mut result = json!({
        "artifacts": Value::Object(artifacts),
        "cache_files_written": produced.len(),
        "cache_key": cache_key,
        "new_large_copies": produced.len(),
        "pending_html": is_pending_html,
        "reused": false,
        "summary": summary,
    });
    if is_pending_html {
        result["pending_dir"] = json!(pending_dir.to_string_lossy());
    } else if let Some(od) = out_dir {
        let ref_p = od.join("artifact_ref.json");
        write_atomic_json(&ref_p, &result)?;
        result["artifact_ref"] = json!(ref_p.to_string_lossy());
    }
    Ok(result)
}

/// Writes a content-addressed driver seal JSON binding the executable SHA-256,
/// every input file SHA-256, canonical spec, thread count, horizon, digest times,
/// and every output file's byte count and SHA-256. Optionally validates `day.json`
/// via the two-stage checked `u128` conservation verifier before sealing.
#[allow(clippy::too_many_arguments)]
pub fn write_driver_seal(
    seal_path: &Path,
    solver_sha: &str,
    inputs: &[(&str, &Path)],
    spec: &str,
    threads: usize,
    horizon_s: f64,
    digest_times: &[f64],
    outputs: &[(&str, &Path)],
    validate_day_file: Option<&Path>,
) -> Result<Value> {
    require(is_hex64(solver_sha), "driver seal: invalid solver_sha")?;
    require(horizon_s.is_finite() && horizon_s > 0.0, "driver seal: invalid horizon_s")?;
    require(!outputs.is_empty(), "driver seal: empty outputs")?;
    let ledger = if let Some(dp) = validate_day_file {
        Some(validate_day_receipt(dp, horizon_s, digest_times)?)
    } else {
        None
    };
    let mut in_map = serde_json::Map::new();
    for &(label, p) in inputs {
        require(!in_map.contains_key(label), &format!("driver seal duplicate input label: {label}"))?;
        let meta = fs::metadata(p).map_err(|e| format!("driver seal input {label}: {e}"))?;
        require(meta.is_file(), &format!("driver seal input {label} is not a regular file"))?;
        in_map.insert(
            label.to_owned(),
            json!({"bytes": meta.len(), "sha256": file_sha(p)?}),
        );
    }
    require(in_map.contains_key("manifest"), "driver seal missing mandatory input manifest")?;
    for (label, spec_p) in required_spec_sidecars(spec)? {
        let ent = in_map
            .get(label)
            .ok_or_else(|| format!("driver seal missing spec-required sidecar input {label} ({})", spec_p.display()))?;
        let sm = fs::metadata(&spec_p)
            .map_err(|e| format!("driver seal spec sidecar {label} unreadable: {e}"))?;
        require(sm.is_file(), &format!("driver seal spec sidecar {label} not regular file"))?;
        require(
            ent["bytes"].as_u64() == Some(sm.len())
                && ent["sha256"].as_str() == Some(file_sha(&spec_p)?.as_str()),
            &format!("driver seal spec sidecar {label} bytes/sha256 diverges from bound input"),
        )?;
    }
    let mut out_map = serde_json::Map::new();
    for &(label, p) in outputs {
        require(!out_map.contains_key(label), &format!("driver seal duplicate output label: {label}"))?;
        let meta = fs::metadata(p).map_err(|e| format!("driver seal output {label}: {e}"))?;
        require(meta.is_file(), &format!("driver seal output {label} is not a regular file"))?;
        out_map.insert(
            label.to_owned(),
            json!({"bytes": meta.len(), "sha256": file_sha(p)?}),
        );
    }
    let seal = json!({
        "schema": "metroflow.driver_seal.v1",
        "executable_sha256": solver_sha,
        "inputs": Value::Object(in_map),
        "canonical_spec": spec,
        "threads": threads,
        "horizon_s": horizon_s,
        "digest_times_s": digest_times,
        "outputs": Value::Object(out_map),
        "ledger": ledger,
    });
    write_atomic_json(seal_path, &seal)?;
    Ok(seal)
}

/// Strictly verifies a previously written `driver_seal.json`.
/// Rejects missing seals, partial output directories, altered executable/inputs/spec/
/// threads/horizon/digest_times, mismatched output byte lengths or SHA-256 digests,
/// and invalid two-stage conservation ledgers.
#[allow(clippy::too_many_arguments)]
pub fn verify_driver_seal(
    seal_path: &Path,
    solver_sha: &str,
    inputs: &[(&str, &Path)],
    spec: &str,
    threads: usize,
    horizon_s: f64,
    digest_times: &[f64],
    outputs: &[(&str, &Path)],
    validate_day_file: Option<&Path>,
) -> Result<Value> {
    require(seal_path.is_file(), "driver seal missing")?;
    let seal = read_json(seal_path)?;
    require(
        seal["schema"] == "metroflow.driver_seal.v1",
        "driver seal schema mismatch",
    )?;
    require(
        seal["executable_sha256"].as_str() == Some(solver_sha),
        "driver seal executable_sha256 mismatch",
    )?;
    require(
        seal["canonical_spec"].as_str() == Some(spec),
        "driver seal canonical_spec mismatch",
    )?;
    require(
        seal["threads"].as_u64() == Some(threads as u64),
        "driver seal threads mismatch",
    )?;
    require(
        seal["horizon_s"].as_f64() == Some(horizon_s),
        "driver seal horizon_s mismatch",
    )?;
    let sealed_dt = seal["digest_times_s"]
        .as_array()
        .ok_or("driver seal missing digest_times_s")?;
    require(
        sealed_dt.len() == digest_times.len()
            && sealed_dt
                .iter()
                .zip(digest_times.iter())
                .all(|(v, &w)| v.as_f64() == Some(w)),
        "driver seal digest_times_s mismatch",
    )?;
    let in_obj = seal["inputs"].as_object().ok_or("driver seal missing inputs")?;
    require(in_obj.len() == inputs.len(), "driver seal input count mismatch")?;
    require(in_obj.contains_key("manifest"), "driver seal missing mandatory input manifest")?;
    let mut seen_in = BTreeSet::new();
    for &(label, p) in inputs {
        require(seen_in.insert(label), &format!("driver seal duplicate input label: {label}"))?;
        let ent = in_obj
            .get(label)
            .ok_or_else(|| format!("driver seal missing input {label}"))?;
        let meta = fs::metadata(p).map_err(|e| format!("missing input {label}: {e}"))?;
        require(meta.is_file(), &format!("input {label} not regular file"))?;
        require(
            ent["bytes"].as_u64() == Some(meta.len())
                && ent["sha256"].as_str() == Some(file_sha(p)?.as_str()),
            &format!("driver seal input {label} mismatch"),
        )?;
    }
    for (label, spec_p) in required_spec_sidecars(spec)? {
        let ent = in_obj
            .get(label)
            .ok_or_else(|| format!("driver seal missing spec-required sidecar input {label}"))?;
        let sm = fs::metadata(&spec_p)
            .map_err(|e| format!("driver seal spec sidecar {label} unreadable: {e}"))?;
        require(sm.is_file(), &format!("driver seal spec sidecar {label} not regular file"))?;
        require(
            ent["bytes"].as_u64() == Some(sm.len())
                && ent["sha256"].as_str() == Some(file_sha(&spec_p)?.as_str()),
            &format!("driver seal spec sidecar {label} content mismatch"),
        )?;
    }
    let out_obj = seal["outputs"].as_object().ok_or("driver seal missing outputs")?;
    require(out_obj.len() == outputs.len(), "driver seal output count mismatch")?;
    let mut seen_out = BTreeSet::new();
    for &(label, p) in outputs {
        require(seen_out.insert(label), &format!("driver seal duplicate output label: {label}"))?;
        let ent = out_obj
            .get(label)
            .ok_or_else(|| format!("driver seal missing output {label}"))?;
        let meta = fs::metadata(p).map_err(|e| format!("missing output {label}: {e}"))?;
        require(meta.is_file(), &format!("output {label} not regular file"))?;
        require(
            ent["bytes"].as_u64() == Some(meta.len())
                && ent["sha256"].as_str() == Some(file_sha(p)?.as_str()),
            &format!("driver seal output {label} mismatch"),
        )?;
    }
    if let Some(dp) = validate_day_file {
        let ledger = validate_day_receipt(dp, horizon_s, digest_times)?;
        require(
            seal["ledger"] == ledger,
            "driver seal cached ledger diverges from recomputed Rust ledger",
        )?;
    }
    Ok(seal)
}
