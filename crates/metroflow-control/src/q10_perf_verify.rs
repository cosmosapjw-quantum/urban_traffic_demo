//! C05 Independent Raw-Row Performance Re-Aggregation & Verification.
//!
//! Independently parses the exact 30-column `timing.csv` emitted by `metroflow-perf-crossover`
//! / `metroflow-q10-perf` and verifies raw-row completeness, units, strict `< 600.0 s` and
//! `< 4 GiB` (`4,294,967,296` B) budgets on all 6 `B_fast` rows and both 3-row medians,
//! `AB-BA-AB` arm ordering, cross-input & binary SHA provenance, `A_plain == B_fast == resume`
//! end-state SHA-256 parity, interval work additivity across `43,200 s` save/resume, and
//! summary-vs-raw agreement.

use crate::{require, sha, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const TIMING_CSV_HEADER: &str = "phase,grid,step_s,pair_index,pair_order,slot_index,arm,fast_active,start_s,end_s,wall_s,sim_wall_s,user_cpu_s,sys_cpu_s,total_cpu_s,peak_rss_bytes,rusage_maxrss_bytes,copied_bytes,V,R,D,Z,N_road_evals,C_snapshots,meets_600s_target,meets_4gib_target,load1_before,load1_after,load5_after,state_end_sha256";

pub const HARD_WALL_S: f64 = 7200.0;
pub const DESIGN_WALL_S: f64 = 600.0;
pub const HARD_MEM_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub const DESIGN_MEM_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4_294_967_296
pub const MIN_FLAGSHIP_RSS_BYTES: u64 = 10_000_000; // catches KiB passed as bytes
pub const AB_BA_AB_FAST_ORDER: [bool; 6] = [false, true, true, false, false, true];

pub const COARSE_MANIFEST_SHA256: &str =
    "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e";
pub const COARSE_MM_SHA256: &str =
    "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff";
pub const FINE_MANIFEST_SHA256: &str =
    "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf";
pub const FINE_MM_SHA256: &str =
    "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01";

#[derive(Clone, Debug, PartialEq)]
pub struct TimingRow {
    pub phase: String,
    pub grid: String,
    pub step_s: f64,
    pub pair_index: i32,
    pub pair_order: String,
    pub slot_index: usize,
    pub arm: String,
    pub fast_active: bool,
    pub start_s: f64,
    pub end_s: f64,
    pub wall_s: f64,
    pub sim_wall_s: f64,
    pub user_cpu_s: f64,
    pub sys_cpu_s: f64,
    pub total_cpu_s: f64,
    pub peak_rss_bytes: u64,
    pub rusage_maxrss_bytes: u64,
    pub copied_bytes: u64,
    pub visits: u64,
    pub replays: u64,
    pub direct_steps: u64,
    pub skipped_settlements: u64,
    pub road_evaluations: u64,
    pub snapshots: u64,
    pub meets_600s_target: bool,
    pub meets_4gib_target: bool,
    pub load1_before: f64,
    pub load1_after: f64,
    pub load5_after: f64,
    pub state_end_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerfReaggReport {
    pub total_rows: usize,
    pub full_day_rows: usize,
    pub restart_rows: usize,
    pub coarse_plain_median_wall_s: f64,
    pub coarse_fast_median_wall_s: f64,
    pub fine_plain_median_wall_s: f64,
    pub fine_fast_median_wall_s: f64,
    pub max_fast_wall_s: f64,
    pub max_fast_rss_bytes: u64,
    pub max_any_wall_s: f64,
    pub max_any_rss_bytes: u64,
    pub coarse_state_end_sha256: String,
    pub fine_state_end_sha256: String,
    pub coarse_save_43200_sha256: String,
    pub fine_save_43200_sha256: String,
    pub all_6_fast_strict_under_600s: bool,
    pub all_6_fast_strict_under_4gib: bool,
    pub both_medians_strict_under_600s: bool,
    pub restart_parity_and_additivity_verified: bool,
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn parse_finite(tok: &str, name: &str, line_no: usize) -> Result<f64> {
    let v: f64 = tok
        .parse()
        .map_err(|_| format!("line {line_no}: invalid float {name}={tok:?}"))?;
    require(
        v.is_finite(),
        &format!("line {line_no}: non-finite {name}={tok:?}"),
    )?;
    Ok(v)
}

fn parse_u64(tok: &str, name: &str, line_no: usize) -> Result<u64> {
    tok.parse()
        .map_err(|_| format!("line {line_no}: invalid u64 {name}={tok:?}"))
}

fn parse_bool(tok: &str, name: &str, line_no: usize) -> Result<bool> {
    match tok {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("line {line_no}: invalid bool {name}={tok:?}")),
    }
}

fn median3(mut vals: [f64; 3]) -> f64 {
    vals.sort_by(f64::total_cmp);
    vals[1]
}

/// Independently parse all raw rows of `timing.csv`.
pub fn parse_timing_csv(csv_text: &str) -> Result<Vec<TimingRow>> {
    let mut lines = csv_text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
    let (_, header) = lines
        .next()
        .ok_or_else(|| "timing.csv is empty".to_string())?;
    require(
        header.trim_end_matches('\r') == TIMING_CSV_HEADER,
        "timing.csv header does not match exact 30-column contract",
    )?;
    let mut rows = Vec::new();
    for (idx, raw) in lines {
        let line_no = idx + 1;
        let parts: Vec<&str> = raw.trim_end_matches('\r').split(',').collect();
        require(
            parts.len() == 30,
            &format!("line {line_no}: expected 30 columns, got {}", parts.len()),
        )?;
        let row = TimingRow {
            phase: parts[0].to_string(),
            grid: parts[1].to_string(),
            step_s: parse_finite(parts[2], "step_s", line_no)?,
            pair_index: parts[3]
                .parse()
                .map_err(|_| format!("line {line_no}: invalid pair_index"))?,
            pair_order: parts[4].to_string(),
            slot_index: parts[5]
                .parse()
                .map_err(|_| format!("line {line_no}: invalid slot_index"))?,
            arm: parts[6].to_string(),
            fast_active: parse_bool(parts[7], "fast_active", line_no)?,
            start_s: parse_finite(parts[8], "start_s", line_no)?,
            end_s: parse_finite(parts[9], "end_s", line_no)?,
            wall_s: parse_finite(parts[10], "wall_s", line_no)?,
            sim_wall_s: parse_finite(parts[11], "sim_wall_s", line_no)?,
            user_cpu_s: parse_finite(parts[12], "user_cpu_s", line_no)?,
            sys_cpu_s: parse_finite(parts[13], "sys_cpu_s", line_no)?,
            total_cpu_s: parse_finite(parts[14], "total_cpu_s", line_no)?,
            peak_rss_bytes: parse_u64(parts[15], "peak_rss_bytes", line_no)?,
            rusage_maxrss_bytes: parse_u64(parts[16], "rusage_maxrss_bytes", line_no)?,
            copied_bytes: parse_u64(parts[17], "copied_bytes", line_no)?,
            visits: parse_u64(parts[18], "V", line_no)?,
            replays: parse_u64(parts[19], "R", line_no)?,
            direct_steps: parse_u64(parts[20], "D", line_no)?,
            skipped_settlements: parse_u64(parts[21], "Z", line_no)?,
            road_evaluations: parse_u64(parts[22], "N_road_evals", line_no)?,
            snapshots: parse_u64(parts[23], "C_snapshots", line_no)?,
            meets_600s_target: parse_bool(parts[24], "meets_600s_target", line_no)?,
            meets_4gib_target: parse_bool(parts[25], "meets_4gib_target", line_no)?,
            load1_before: parse_finite(parts[26], "load1_before", line_no)?,
            load1_after: parse_finite(parts[27], "load1_after", line_no)?,
            load5_after: parse_finite(parts[28], "load5_after", line_no)?,
            state_end_sha256: parts[29].to_string(),
        };
        rows.push(row);
    }
    Ok(rows)
}

/// Independently re-aggregate and audit raw `timing.csv` rows without trusting any summary.
pub fn reaggregate_timing_csv(csv_text: &str) -> Result<PerfReaggReport> {
    let rows = parse_timing_csv(csv_text)?;
    require(
        rows.len() == 16,
        &format!("expected exactly 16 rows (12 full_day + 4 restart), got {}", rows.len()),
    )?;

    let mut seen: BTreeSet<(String, String, usize)> = BTreeSet::new();
    let mut full_by_grid: BTreeMap<String, BTreeMap<usize, &TimingRow>> = BTreeMap::new();
    let mut restart_by_grid: BTreeMap<String, BTreeMap<String, &TimingRow>> = BTreeMap::new();

    for r in &rows {
        let key = (r.phase.clone(), r.grid.clone(), r.slot_index);
        require(
            seen.insert(key.clone()),
            &format!("duplicate timing.csv row for key {:?}", key),
        )?;
        require(
            is_hex64(&r.state_end_sha256),
            &format!("invalid state_end_sha256 on {:?}", key),
        )?;
        // Unit sanity & hard bounds
        require(
            r.wall_s > 0.0 && r.wall_s < HARD_WALL_S,
            &format!("wall_s out of (0, 7200) s on {:?}: {}", key, r.wall_s),
        )?;
        require(
            r.sim_wall_s > 0.0 && r.sim_wall_s <= r.wall_s + 1.0,
            &format!(
                "sim_wall_s inconsistent with wall_s units on {:?}: sim={} wall={}",
                key, r.sim_wall_s, r.wall_s
            ),
        )?;
        require(
            r.user_cpu_s >= 0.0
                && r.sys_cpu_s >= 0.0
                && (r.user_cpu_s + r.sys_cpu_s - r.total_cpu_s).abs() <= 0.05,
            &format!("CPU time mismatch on {:?}", key),
        )?;
        require(
            r.peak_rss_bytes >= MIN_FLAGSHIP_RSS_BYTES
                && r.rusage_maxrss_bytes >= MIN_FLAGSHIP_RSS_BYTES
                && r.peak_rss_bytes < HARD_MEM_BYTES
                && r.rusage_maxrss_bytes < HARD_MEM_BYTES,
            &format!(
                "RSS out of valid flagship byte range [10MB, 8GiB) (possible KiB unit error) on {:?}: peak={} rusage={}",
                key, r.peak_rss_bytes, r.rusage_maxrss_bytes
            ),
        )?;
        let rss_max = r.peak_rss_bytes.max(r.rusage_maxrss_bytes) as i128;
        let rss_diff = (r.peak_rss_bytes as i128 - r.rusage_maxrss_bytes as i128).abs();
        require(
            rss_diff * 4 <= rss_max,
            &format!(
                "peak_rss_bytes and rusage_maxrss_bytes disagree by >25% (possible unit error) on {:?}: {} vs {}",
                key, r.peak_rss_bytes, r.rusage_maxrss_bytes
            ),
        )?;
        // Strict target flag integrity
        require(
            r.meets_600s_target == (r.wall_s < DESIGN_WALL_S),
            &format!(
                "meets_600s_target boolean disagrees with strict wall_s < 600.0 on {:?}: wall={} flag={}",
                key, r.wall_s, r.meets_600s_target
            ),
        )?;
        require(
            r.meets_4gib_target == (r.peak_rss_bytes < DESIGN_MEM_BYTES),
            &format!(
                "meets_4gib_target boolean disagrees with strict rss < 4GiB on {:?}: rss={} flag={}",
                key, r.peak_rss_bytes, r.meets_4gib_target
            ),
        )?;
        // Work balance identities
        require(
            r.visits > 0
                && r.replays <= r.visits
                && r.skipped_settlements <= r.visits
                && r.direct_steps <= r.visits - r.replays
                && r.road_evaluations == 3 * r.visits + r.replays - r.skipped_settlements
                && r.snapshots == r.visits - r.direct_steps
                && r.copied_bytes > 0,
            &format!("event_work conservation identity failed on {:?}", key),
        )?;

        let expected_step = match r.grid.as_str() {
            "coarse" => 1.25,
            "fine" => 0.625,
            other => return Err(format!("unexpected grid {other:?}")),
        };
        require(
            (r.step_s - expected_step).abs() == 0.0,
            &format!("step_s mismatch for grid {} on {:?}", r.grid, key),
        )?;

        match r.phase.as_str() {
            "full_day_crossover" => {
                require(r.slot_index < 6, &format!("invalid slot_index {}", r.slot_index))?;
                let exp_fast = AB_BA_AB_FAST_ORDER[r.slot_index];
                let exp_pair = (r.slot_index / 2) as i32;
                let exp_order = match exp_pair {
                    0 | 2 => "AB",
                    1 => "BA",
                    _ => unreachable!(),
                };
                let exp_arm = if exp_fast { "B_fast" } else { "A_plain" };
                require(
                    r.pair_index == exp_pair
                        && r.pair_order == exp_order
                        && r.arm == exp_arm
                        && r.fast_active == exp_fast,
                    &format!(
                        "AB-BA-AB schedule or fast_active mismatch on {:?}: arm={} fast={}",
                        key, r.arm, r.fast_active
                    ),
                )?;
                require(
                    r.start_s == 0.0 && r.end_s == 86400.0,
                    &format!("full_day horizon must be [0, 86400] on {:?}", key),
                )?;
                if exp_fast {
                    require(
                        r.direct_steps > 0 && r.skipped_settlements > 0,
                        &format!("B_fast row had zero fast savings on {:?}", key),
                    )?;
                } else {
                    require(
                        r.direct_steps == 0 && r.skipped_settlements == 0,
                        &format!("A_plain row had non-zero fast counters on {:?}", key),
                    )?;
                }
                full_by_grid
                    .entry(r.grid.clone())
                    .or_default()
                    .insert(r.slot_index, r);
            }
            "restart_save_43200" => {
                require(
                    r.pair_index == -1
                        && r.pair_order == "RESTART"
                        && r.slot_index == 0
                        && r.arm == "B_fast_save"
                        && r.fast_active
                        && r.start_s == 0.0
                        && r.end_s == 43200.0,
                    &format!("invalid restart_save_43200 metadata on {:?}", key),
                )?;
                restart_by_grid
                    .entry(r.grid.clone())
                    .or_default()
                    .insert(r.phase.clone(), r);
            }
            "restart_resume_86400" => {
                require(
                    r.pair_index == -1
                        && r.pair_order == "RESTART"
                        && r.slot_index == 1
                        && r.arm == "B_fast_resume"
                        && r.fast_active
                        && r.start_s == 43200.0
                        && r.end_s == 86400.0,
                    &format!("invalid restart_resume_86400 metadata on {:?}", key),
                )?;
                restart_by_grid
                    .entry(r.grid.clone())
                    .or_default()
                    .insert(r.phase.clone(), r);
            }
            other => return Err(format!("unexpected phase {other:?}")),
        }
    }

    let mut plain_med = BTreeMap::new();
    let mut fast_med = BTreeMap::new();
    let mut grid_end_sha = BTreeMap::new();
    let mut grid_save_sha = BTreeMap::new();
    let mut max_fast_wall_s = 0.0f64;
    let mut max_fast_rss_bytes = 0u64;
    let mut max_any_wall_s = 0.0f64;
    let mut max_any_rss_bytes = 0u64;

    for grid in ["coarse", "fine"] {
        let slots = full_by_grid
            .get(grid)
            .ok_or_else(|| format!("missing full_day_crossover rows for grid {grid}"))?;
        require(
            slots.len() == 6,
            &format!("expected 6 full-day slots for grid {grid}, got {}", slots.len()),
        )?;
        let ref_sha = slots[&0].state_end_sha256.clone();
        let mut p_walls = Vec::with_capacity(3);
        let mut f_walls = Vec::with_capacity(3);
        for s in 0..6usize {
            let r = slots[&s];
            require(
                r.state_end_sha256 == ref_sha,
                &format!(
                    "state_end_sha256 mismatch on grid {grid} slot {s}: {} vs {}",
                    r.state_end_sha256, ref_sha
                ),
            )?;
            max_any_wall_s = max_any_wall_s.max(r.wall_s);
            max_any_rss_bytes = max_any_rss_bytes.max(r.peak_rss_bytes);
            if r.fast_active {
                f_walls.push(r.wall_s);
                max_fast_wall_s = max_fast_wall_s.max(r.wall_s);
                max_fast_rss_bytes = max_fast_rss_bytes.max(r.peak_rss_bytes);
                require(
                    r.wall_s < DESIGN_WALL_S,
                    &format!(
                        "strict < 600.0 s target violated on grid {grid} slot {s}: wall_s={}",
                        r.wall_s
                    ),
                )?;
                require(
                    r.peak_rss_bytes < DESIGN_MEM_BYTES,
                    &format!(
                        "strict < 4 GiB target violated on grid {grid} slot {s}: rss={}",
                        r.peak_rss_bytes
                    ),
                )?;
            } else {
                p_walls.push(r.wall_s);
            }
        }
        plain_med.insert(grid, median3([p_walls[0], p_walls[1], p_walls[2]]));
        fast_med.insert(grid, median3([f_walls[0], f_walls[1], f_walls[2]]));
        grid_end_sha.insert(grid, ref_sha.clone());

        let rest = restart_by_grid
            .get(grid)
            .ok_or_else(|| format!("missing restart rows for grid {grid}"))?;
        let sv = rest
            .get("restart_save_43200")
            .ok_or_else(|| format!("missing restart_save_43200 for grid {grid}"))?;
        let rs = rest
            .get("restart_resume_86400")
            .ok_or_else(|| format!("missing restart_resume_86400 for grid {grid}"))?;
        require(
            rs.state_end_sha256 == ref_sha,
            &format!(
                "restart 86400s state_end_sha256 mismatch on grid {grid}: {} vs {}",
                rs.state_end_sha256, ref_sha
            ),
        )?;
        let full_fast = slots[&1];
        require(
            sv.visits + rs.visits == full_fast.visits
                && sv.replays + rs.replays == full_fast.replays
                && sv.direct_steps + rs.direct_steps == full_fast.direct_steps
                && sv.skipped_settlements + rs.skipped_settlements == full_fast.skipped_settlements
                && sv.road_evaluations + rs.road_evaluations == full_fast.road_evaluations
                && sv.snapshots + rs.snapshots == full_fast.snapshots
                && sv.copied_bytes + rs.copied_bytes == full_fast.copied_bytes,
            &format!("restart 43200s interval work/copied_bytes additivity failed on grid {grid}"),
        )?;
        require(
            sv.peak_rss_bytes < DESIGN_MEM_BYTES && rs.peak_rss_bytes < DESIGN_MEM_BYTES,
            &format!("restart RSS >= 4 GiB on grid {grid}"),
        )?;
        max_any_wall_s = max_any_wall_s.max(sv.wall_s).max(rs.wall_s);
        max_any_rss_bytes = max_any_rss_bytes.max(sv.peak_rss_bytes).max(rs.peak_rss_bytes);
        grid_save_sha.insert(grid, sv.state_end_sha256.clone());
    }

    let coarse_fast_median_wall_s = fast_med["coarse"];
    let fine_fast_median_wall_s = fast_med["fine"];
    require(
        coarse_fast_median_wall_s < DESIGN_WALL_S && fine_fast_median_wall_s < DESIGN_WALL_S,
        "median B_fast wall_s must be strictly < 600.0 s on both grids",
    )?;

    Ok(PerfReaggReport {
        total_rows: rows.len(),
        full_day_rows: 12,
        restart_rows: 4,
        coarse_plain_median_wall_s: plain_med["coarse"],
        coarse_fast_median_wall_s,
        fine_plain_median_wall_s: plain_med["fine"],
        fine_fast_median_wall_s,
        max_fast_wall_s,
        max_fast_rss_bytes,
        max_any_wall_s,
        max_any_rss_bytes,
        coarse_state_end_sha256: grid_end_sha["coarse"].clone(),
        fine_state_end_sha256: grid_end_sha["fine"].clone(),
        coarse_save_43200_sha256: grid_save_sha["coarse"].clone(),
        fine_save_43200_sha256: grid_save_sha["fine"].clone(),
        all_6_fast_strict_under_600s: max_fast_wall_s < DESIGN_WALL_S,
        all_6_fast_strict_under_4gib: max_fast_rss_bytes < DESIGN_MEM_BYTES,
        both_medians_strict_under_600s: coarse_fast_median_wall_s < DESIGN_WALL_S
            && fine_fast_median_wall_s < DESIGN_WALL_S,
        restart_parity_and_additivity_verified: true,
    })
}

/// Independently verify `timing.csv` AND cross-check every provenance & summary field in `timing.json`.
pub fn verify_timing_csv_and_summary(csv_text: &str, summary: &Value) -> Result<PerfReaggReport> {
    let report = reaggregate_timing_csv(csv_text)?;
    let actual_csv_sha = sha(csv_text.as_bytes());
    let claimed_csv_sha = summary["timing_csv_sha256"]
        .as_str()
        .ok_or("missing timing_csv_sha256")?;
    require(
        claimed_csv_sha == actual_csv_sha,
        &format!("timing_csv_sha256 mismatch: claimed={claimed_csv_sha} actual={actual_csv_sha}"),
    )?;

    let exe_sha = summary["executable_sha256"]
        .as_str()
        .ok_or("missing executable_sha256")?;
    require(is_hex64(exe_sha), "invalid executable_sha256")?;
    require(
        summary["threads"].as_u64() == Some(1),
        "C05 crossover requires threads == 1",
    )?;

    let prov = summary["row_provenance"]
        .as_array()
        .ok_or("missing row_provenance array")?;
    require(
        prov.len() == 16,
        &format!("row_provenance must have 16 entries, got {}", prov.len()),
    )?;
    let mut prov_keys: BTreeSet<(String, String, u64)> = BTreeSet::new();
    for entry in prov {
        let phase = entry["phase"].as_str().ok_or("prov phase")?;
        let grid = entry["grid"].as_str().ok_or("prov grid")?;
        let slot = entry["slot_index"].as_u64().ok_or("prov slot_index")?;
        require(
            prov_keys.insert((phase.to_string(), grid.to_string(), slot)),
            "duplicate row_provenance entry",
        )?;
        require(
            entry["threads"].as_u64() == Some(1),
            "row_provenance threads != 1",
        )?;
        require(
            entry["executable_sha256"].as_str() == Some(exe_sha),
            "row_provenance executable_sha256 mismatch across rows",
        )?;
        let (exp_man, exp_mm) = match grid {
            "coarse" => (COARSE_MANIFEST_SHA256, COARSE_MM_SHA256),
            "fine" => (FINE_MANIFEST_SHA256, FINE_MM_SHA256),
            other => return Err(format!("unknown grid in row_provenance: {other}")),
        };
        require(
            entry["manifest_sha256"].as_str() == Some(exp_man)
                && entry["mm_sha256"].as_str() == Some(exp_mm),
            &format!("cross-input manifest/mm SHA mismatch on {phase}/{grid}/{slot}"),
        )?;
        if entry["fast_active"].as_bool() == Some(true) {
            require(
                entry["missed_sink_events"].as_u64() == Some(0),
                &format!("non-zero missed_sink_events on fast row {phase}/{grid}/{slot}"),
            )?;
        }
    }

    let s = &summary["reaggregated"];
    let check_f = |k: &str, expected: f64| -> Result<()> {
        let got = s[k]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("missing finite reaggregated.{k}"))?;
        require(
            (got - expected).abs() <= 1e-5,
            &format!("summary mismatch on reaggregated.{k}: claimed={got} actual={expected}"),
        )
    };
    check_f("coarse_plain_median_wall_s", report.coarse_plain_median_wall_s)?;
    check_f("coarse_fast_median_wall_s", report.coarse_fast_median_wall_s)?;
    check_f("fine_plain_median_wall_s", report.fine_plain_median_wall_s)?;
    check_f("fine_fast_median_wall_s", report.fine_fast_median_wall_s)?;
    check_f("max_fast_wall_s", report.max_fast_wall_s)?;
    require(
        s["max_fast_rss_bytes"].as_u64() == Some(report.max_fast_rss_bytes),
        "summary mismatch on reaggregated.max_fast_rss_bytes",
    )?;
    require(
        s["coarse_state_end_sha256"].as_str() == Some(report.coarse_state_end_sha256.as_str())
            && s["fine_state_end_sha256"].as_str() == Some(report.fine_state_end_sha256.as_str())
            && s["coarse_save_43200_sha256"].as_str()
                == Some(report.coarse_save_43200_sha256.as_str())
            && s["fine_save_43200_sha256"].as_str()
                == Some(report.fine_save_43200_sha256.as_str()),
        "summary state_sha256 disagrees with raw timing.csv",
    )?;

    let rc = &summary["route_certification_separate_timing"];
    let outward = rc["outward_trips"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.outward_trips")?;
    let uncensored = rc["uncensored_trips"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.uncensored_trips")?;
    let censored = rc["censored_trips"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.censored_trips")?;
    let exact_c = rc["exact_count"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.exact_count")?;
    let unres_c = rc["unresolved_count"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.unresolved_count")?;
    let unreach_c = rc["unreachable_count"]
        .as_u64()
        .ok_or("missing route_certification_separate_timing.unreachable_count")?;
    require(
        outward == 28_613
            && uncensored + censored == outward
            && exact_c + unres_c + unreach_c == outward,
        &format!(
            "route_certification_separate_timing count invariant failed: outward={outward} uncensored={uncensored} censored={censored} exact={exact_c} unres={unres_c} unreach={unreach_c}"
        ),
    )?;
    Ok(report)
}
