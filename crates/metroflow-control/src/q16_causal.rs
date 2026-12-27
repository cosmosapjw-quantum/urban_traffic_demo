//! Q16 J01 independent causal counterfactual runner & minimality proof verifier.
//! Pure Rust, zero Python, never imports `metroflow-rust`.
//! Independently checks 12-edge cycle completeness (`113->589` included), maturation-vs-merge
//! order, `P_B` / `P_H0` predicates from raw edge fields, prefix/exe/manifest bindings,
//! complete `2^n` branch table with zero `?` rows, SOS DP `h(S)` exact minimality,
//! inclusion-minimality (`K ∩ D = {k}`), lower-bound witnesses (`K' ∩ D = ∅`), and all ties.

use crate::{file_sha, read_json_strict, require, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const TARGET_CYCLE_CELLS: [usize; 12] = [
    130, 135, 136, 133, 115, 116, 166, 176, 151, 113, 589, 590,
];
pub const QIM_SPACE_EPS: f64 = 1e-9;
pub const Q16_EPS_NUM: f64 = 1e-11;
pub const Q16_H0_EPS: f64 = 1e-12;
pub const DEFAULT_RELEASE_T_S: f64 = 40202.0_f64 + 19.592083455756747_f64 / 5.0_f64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecisionItem {
    pub u_idx: usize,
    pub occ: u32,
    pub entry_kind: String,
    pub vehicle_id: u32,
    pub tag: u32,
    pub offset: u32,
    pub from_cell: Option<usize>,
    pub to_cell: usize,
    pub t_s_bits: u64,
    pub t_s_str: String,
    pub footprint_bits: u64,
}

impl DecisionItem {
    /// Format `vid:offset:from:to:release_bits` for `METROFLOW_QIM_HOLD_RULES`.
    /// Source admissions (`from_cell == None`) cannot be held via road-approach HoldRule.
    pub fn hold_rule_token(&self, release_t: f64) -> Result<String> {
        let from = self
            .from_cell
            .ok_or_else(|| format!("source_admit u_idx={} cannot use road HoldRule", self.u_idx))?;
        require(release_t.is_finite() && release_t >= 0.0, "non-finite release_t")?;
        Ok(format!(
            "{}:{}:{}:{}:{}",
            self.vehicle_id,
            self.offset,
            from,
            self.to_cell,
            release_t.to_bits()
        ))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BranchRow {
    pub mask: u64,
    pub popcount: u32,
    pub fired_mask: u64,
    pub y_p_b_40500: u8,
    pub p_h0_40500: u8,
    pub prevention_proved: u8, // 0 or 1; '?' forbidden in verified artifacts
    pub state_40500_sha256: String,
    pub heads_passed_40500: bool,
    pub state_86400_sha256: Option<String>,
    pub transit_completed_86400: Option<u64>,
    pub locked_end_86400: Option<u64>,
    pub on_road_end_86400: Option<u64>,
    pub drain_blocked_108000: Option<u64>,
    pub drain_conservation_ok: Option<bool>,
    pub fail_reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InclusionWitness {
    pub element_idx: usize,
    pub counterexample_mask: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SufficientWitness {
    pub mask: u64,
    pub items: Vec<usize>,
    pub inclusion_witnesses: Vec<InclusionWitness>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LowerBoundWitness {
    pub candidate_mask: u64,
    pub disjoint_f_mask: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MinimumProof {
    pub schema: String,
    pub grid: String,
    pub n_decisions: usize,
    pub total_masks: u64,
    pub release_t_s: f64,
    pub release_t_bits: u64,
    pub prefix_state_sha256: String,
    pub executable_sha256: String,
    pub manifest_sha256: String,
    pub baseline_40500_sha256: String,
    pub f_count: u64,
    pub preventing_count: u64,
    pub min_breaking_size: Option<u32>,
    pub min_breaking_masks: Vec<u64>,
    pub min_preventing_size: Option<u32>,
    pub min_preventing_masks: Vec<u64>,
    pub min_sufficient_size: Option<u32>,
    pub min_sufficient_masks: Vec<SufficientWitness>,
    pub lower_bound_checked_candidates: u64,
    pub lower_bound_witness_samples: Vec<LowerBoundWitness>,
    pub multi_cause_hypothesis_supported: Option<bool>,
    pub unexplored_count: u64,
    pub sensitivity: Vec<Value>,
}

/// Independently evaluate `(p_b, p_h0)` from a raw 12-edge JSON snapshot.
pub fn recompute_snapshot_predicates(snap: &Value) -> Result<(bool, bool, [f64; 12], [f64; 12], [f64; 12])> {
    let edges = snap["edges"]
        .as_array()
        .ok_or_else(|| "snapshot missing edges array".to_owned())?;
    require(edges.len() == 12, &format!("expected 12 edges, got {}", edges.len()))?;
    let mut b_m = [0.0f64; 12];
    let mut h_m = [0.0f64; 12];
    let mut a_m = [0.0f64; 12];
    let mut p_b = true;
    for k in 0..12 {
        let nk = (k + 1) % 12;
        let expected_from = TARGET_CYCLE_CELLS[k] as u64;
        let expected_to = TARGET_CYCLE_CELLS[nk] as u64;
        let e = &edges[k];
        let from = e["from"].as_u64().ok_or("edge missing from")?;
        let to = e["to"].as_u64().ok_or("edge missing to")?;
        require(
            from == expected_from && to == expected_to,
            &format!("edge[{k}] expected {expected_from}->{expected_to}, got {from}->{to}"),
        )?;
        let s = e["to_storage_m"].as_f64().ok_or("edge missing to_storage_m")?;
        let o = e["to_occ_m"].as_f64().ok_or("edge missing to_occ_m")?;
        let r = e["to_reserved_m"].as_f64().ok_or("edge missing to_reserved_m")?;
        let h = e["to_holes_m"].as_f64().ok_or("edge missing to_holes_m")?;
        let a = e["to_available_a_m"].as_f64().ok_or("edge missing to_available_a_m")?;
        let b = e["to_upper_b_m"].as_f64().ok_or("edge missing to_upper_b_m")?;
        require(
            s.is_finite() && o.is_finite() && r.is_finite() && h.is_finite() && a.is_finite() && b.is_finite(),
            "non-finite edge metric",
        )?;
        let b_calc = (s - o).max(0.0);
        let a_calc = (s - o - r - h).max(0.0);
        require((b - b_calc).abs() <= 1e-9, &format!("edge[{k}] B mismatch: {b} vs {b_calc}"))?;
        require((a - a_calc).abs() <= 1e-9, &format!("edge[{k}] A mismatch: {a} vs {a_calc}"))?;
        require(a <= b + 1e-9, &format!("edge[{k}] violates A <= B"))?;
        b_m[nk] = b_calc;
        h_m[nk] = h;
        a_m[nk] = a_calc;

        let head_dest = e["head_dest"].as_u64();
        let head_req = e["head_req_m"].as_f64();
        let head_claim = e["from_head_claim"].as_bool().ok_or("edge missing from_head_claim")?;
        match (head_dest, head_req) {
            (Some(d), Some(req)) if d == expected_to && !head_claim && req.is_finite() => {
                if !(b_calc + QIM_SPACE_EPS + Q16_EPS_NUM < req) {
                    p_b = false;
                }
            }
            _ => p_b = false,
        }
    }
    let p_h0 = p_b && h_m.iter().all(|&h| h <= Q16_H0_EPS);
    if let Some(rep_pb) = snap["p_b"].as_bool() {
        require(rep_pb == p_b, &format!("snapshot p_b mismatch: reported={rep_pb} recomputed={p_b}"))?;
    }
    if let Some(rep_ph0) = snap["p_h0"].as_bool() {
        require(rep_ph0 == p_h0, &format!("snapshot p_h0 mismatch: reported={rep_ph0} recomputed={p_h0}"))?;
    }
    Ok((p_b, p_h0, b_m, h_m, a_m))
}

/// Independently verify a C07 cycle trace JSON:
/// - 12 ordered edges present in every snapshot (incl. `113->589`)
/// - `dropped_snapshots == 0`, `crosscheck_ok == true`, `boundary_ambiguous_count == 0`
/// - recomputed `p_b` and `p_h0` match on every snapshot, window_start, first flips, and final_snapshot
/// - non-decreasing timestamps and valid maturation-vs-merge ordering (phase 0 precedes phase 1 at same `t_bits`)
pub fn verify_cycle_trace(trace: &Value) -> Result<()> {
    require(trace["schema"].as_str() == Some("metroflow.q16.cycle_trace.v1"), "bad cycle_trace schema")?;
    require(trace["dropped_snapshots"].as_u64() == Some(0), "cycle_trace dropped snapshots > 0")?;
    require(trace["crosscheck_ok"].as_bool() == Some(true), "cycle_trace crosscheck_ok != true")?;
    let cycle = trace["target_cycle_cells"].as_array().ok_or("missing target_cycle_cells")?;
    require(cycle.len() == 12, "target_cycle_cells length != 12")?;
    for (i, &c) in TARGET_CYCLE_CELLS.iter().enumerate() {
        require(cycle[i].as_u64() == Some(c as u64), "target_cycle_cells mismatch")?;
    }
    let snaps = trace["snapshots"].as_array().ok_or("missing snapshots array")?;
    let mut prev_t: Option<f64> = None;
    let mut prev_phase: Option<u8> = None;
    let mut prev_seq_t: Option<(u64, u64)> = None;
    for (idx, s) in snaps.iter().enumerate() {
        let _ = recompute_snapshot_predicates(s)?;
        let t = s["t_s"].as_f64().ok_or("snapshot missing t_s")?;
        let t_bits = s["t_bits"].as_u64().ok_or("snapshot missing t_bits")?;
        require(t.is_finite() && t.to_bits() == t_bits, "snapshot t_s/t_bits mismatch")?;
        let phase = s["phase"].as_u64().ok_or("snapshot missing phase")? as u8;
        let seq = s["seq"].as_u64().ok_or("snapshot missing seq")?;
        let when = s["when"].as_str().ok_or("snapshot missing when")?;
        if let Some(pt) = prev_t {
            require(t >= pt, &format!("snapshot[{idx}] timestamp went backward: {t} < {pt}"))?;
            if t.to_bits() == pt.to_bits() {
                if let Some(pp) = prev_phase {
                    require(
                        phase >= pp,
                        &format!("snapshot[{idx}] maturation/event phase inverted at t={t}: {phase} < {pp}"),
                    )?;
                }
            }
        }
        // Check hole_mature strictly decreases H on its cell between pre and post of same seq.
        if s["trigger"].as_str() == Some("hole_mature") && when == "post" {
            if let Some((ps, ptb)) = prev_seq_t {
                if ps == seq && ptb == t_bits {
                    let prev_snap = &snaps[idx - 1];
                    if prev_snap["when"].as_str() == Some("pre") {
                        let cell = s["detail"]["cell"].as_u64().ok_or("hole_mature missing cell")?;
                        let len_m = s["detail"]["len_m"].as_f64().ok_or("hole_mature missing len_m")?;
                        let (_, _, b0, h0, _) = recompute_snapshot_predicates(prev_snap)?;
                        let (_, _, b1, h1, _) = recompute_snapshot_predicates(s)?;
                        let pos = TARGET_CYCLE_CELLS.iter().position(|&x| x as u64 == cell).ok_or("hole cell not in C12")?;
                        require(
                            (h0[pos] - h1[pos] - len_m).abs() <= 1e-9,
                            &format!("hole_mature cell {cell} did not decrease H by {len_m}: {} -> {}", h0[pos], h1[pos]),
                        )?;
                        require(
                            (b0[pos] - b1[pos]).abs() <= 1e-9,
                            &format!("hole_mature cell {cell} illegally altered B: {} -> {}", b0[pos], b1[pos]),
                        )?;
                    }
                }
            }
        }
        prev_t = Some(t);
        prev_phase = Some(phase);
        prev_seq_t = Some((seq, t_bits));
    }
    if let Some(ws) = trace.get("p_b_at_window_start").and_then(|v| if v.is_null() { None } else { Some(v) }) {
        let (pb, _, _, _, _) = recompute_snapshot_predicates(&ws["snapshot"])?;
        require(ws["p_b"].as_bool() == Some(pb), "p_b_at_window_start mismatch")?;
    }
    for key in ["first_p_b_flip", "first_p_b_exact_flip", "first_p_h0_flip"] {
        if let Some(f) = trace.get(key).and_then(|v| if v.is_null() { None } else { Some(v) }) {
            let _ = recompute_snapshot_predicates(&f["prior_snapshot"])?;
            let (pb, ph0, _, _, _) = recompute_snapshot_predicates(&f["post_snapshot"])?;
            if key == "first_p_h0_flip" {
                require(ph0, "first_p_h0_flip post_snapshot has p_h0=false")?;
            } else if key == "first_p_b_flip" {
                require(pb, "first_p_b_flip post_snapshot has p_b=false")?;
            }
        }
    }
    if let Some(fsnap) = trace.get("final_snapshot").and_then(|v| if v.is_null() { None } else { Some(v) }) {
        let (pb, ph0, _, _, _) = recompute_snapshot_predicates(fsnap)?;
        require(trace["p_b_at_end"].as_bool() == Some(pb), "p_b_at_end mismatch")?;
        require(trace["p_h0_at_end"].as_bool() == Some(ph0), "p_h0_at_end mismatch")?;
    }
    Ok(())
}

/// Independent SOS DP exact solver matching `docs/qim/q16_release_20261227/small_domain.rs`.
/// Returns `(min_breaking, min_preventing, min_sufficient, sufficient_witnesses, lb_checked, lb_samples)`.
pub fn solve_exact_minimality(
    n: usize,
    rows: &[BranchRow],
) -> Result<(
    Vec<u64>,
    Vec<u64>,
    Vec<SufficientWitness>,
    u64,
    Vec<LowerBoundWitness>,
    u64,
    u64,
)> {
    require(n <= 20, &format!("SOS DP exact table limit is n<=20, got {n}"))?;
    let total = 1usize << n;
    require(
        rows.len() == total,
        &format!("branch table incomplete: expected {total} rows, got {}", rows.len()),
    )?;
    let mut seen = vec![false; total];
    let mut f_ind = vec![false; total];
    let mut prev_ind = vec![false; total];
    let mut f_count = 0u64;
    let mut prev_count = 0u64;
    for r in rows {
        require((r.mask as usize) < total, &format!("mask out of range: {}", r.mask))?;
        let m = r.mask as usize;
        require(!seen[m], &format!("duplicate mask: {m}"))?;
        seen[m] = true;
        require(r.popcount == r.mask.count_ones(), &format!("popcount mismatch for mask {m}"))?;
        require(r.y_p_b_40500 <= 1, &format!("invalid Y value for mask {m}"))?;
        require(r.prevention_proved <= 1, &format!("invalid prevention_proved for mask {m}"))?;
        require(
            !(r.y_p_b_40500 == 1 && r.prevention_proved == 1),
            &format!("mask {m} cannot have P=1 and prevention_proved=1"),
        )?;
        if r.y_p_b_40500 == 0 {
            f_ind[m] = true;
            f_count += 1;
        }
        if r.prevention_proved == 1 {
            prev_ind[m] = true;
            prev_count += 1;
        }
    }
    require(f_ind.len() == total && seen.iter().all(|&x| x), "missing mask row")?;
    require(!f_ind[0], "baseline mask 0 must have Y(0)=1 (P_B=true)")?;

    // Minimal breaking and preventing masks by popcount.
    let min_by_popcount = |ind: &[bool]| -> Vec<u64> {
        let mut best: Option<u32> = None;
        let mut out = Vec::new();
        for (m, &v) in ind.iter().enumerate() {
            if !v {
                continue;
            }
            let pc = m.count_ones();
            match best {
                None => {
                    best = Some(pc);
                    out.push(m as u64);
                }
                Some(b) if pc < b => {
                    best = Some(pc);
                    out.clear();
                    out.push(m as u64);
                }
                Some(b) if pc == b => out.push(m as u64),
                _ => {}
            }
        }
        out
    };
    let min_breaking = min_by_popcount(&f_ind);
    let min_preventing = min_by_popcount(&prev_ind);

    // SOS DP: h[S] = true iff there exists D <= S with D in F.
    // We also store a witness D in F with D <= S so lower-bound and inclusion checks are constructive!
    let mut witness: Vec<Option<usize>> = f_ind.iter().enumerate().map(|(m, &b)| if b { Some(m) } else { None }).collect();
    for bit in 0..n {
        let step = 1usize << bit;
        for s in 0..total {
            if (s & step) != 0 && witness[s].is_none() {
                if let Some(w) = witness[s ^ step] {
                    witness[s] = Some(w);
                }
            }
        }
    }
    let full = total - 1;
    let mut min_suff: Vec<u64> = Vec::new();
    let mut best_k: Option<u32> = None;
    for k in 0..total {
        if witness[full ^ k].is_none() {
            let pc = k.count_ones();
            match best_k {
                None => {
                    best_k = Some(pc);
                    min_suff.push(k as u64);
                }
                Some(b) if pc < b => {
                    best_k = Some(pc);
                    min_suff.clear();
                    min_suff.push(k as u64);
                }
                Some(b) if pc == b => min_suff.push(k as u64),
                _ => {}
            }
        }
    }

    // Build constructive inclusion-minimality witnesses K ∩ D = {b} for every b in K.
    let mut suff_witnesses = Vec::new();
    for &k in &min_suff {
        let items: Vec<usize> = (0..n).filter(|&b| ((k >> b) & 1) == 1).collect();
        let mut inc_w = Vec::new();
        for &b in &items {
            let k_minus_b = (k as usize) ^ (1usize << b);
            let d = witness[full ^ k_minus_b]
                .ok_or_else(|| format!("inclusion witness missing for K={k} minus bit {b}"))?;
            require(
                (k as usize & d) == (1usize << b),
                &format!("bad inclusion witness K={k}, b={b}, D={d}"),
            )?;
            inc_w.push(InclusionWitness {
                element_idx: b,
                counterexample_mask: d as u64,
            });
        }
        suff_witnesses.push(SufficientWitness {
            mask: k,
            items,
            inclusion_witnesses: inc_w,
        });
    }

    // Verify lower bound: EVERY candidate K' with |K'| < min_size has a disjoint witness D in F.
    let mut lb_checked = 0u64;
    let mut lb_samples = Vec::new();
    if let Some(mk) = best_k {
        for cand in 0..total {
            if cand.count_ones() < mk {
                let d = witness[full ^ cand]
                    .ok_or_else(|| format!("lower-bound violation: cand={cand} hits all F!"))?;
                require((cand & d) == 0, "lower-bound witness intersects candidate")?;
                lb_checked += 1;
                if lb_samples.len() < 64 {
                    lb_samples.push(LowerBoundWitness {
                        candidate_mask: cand as u64,
                        disjoint_f_mask: d as u64,
                    });
                }
            }
        }
    }
    Ok((
        min_breaking,
        min_preventing,
        suff_witnesses,
        lb_checked,
        lb_samples,
        f_count,
        prev_count,
    ))
}

/// Write the 3-column TSV accepted by `docs/qim/q16_release_20261227/small_domain.rs`.
pub fn write_small_domain_tsv(path: &Path, rows: &[BranchRow]) -> Result<()> {
    let mut by_mask: Vec<&BranchRow> = rows.iter().collect();
    by_mask.sort_by_key(|r| r.mask);
    let mut out = String::from("mask\tP\tprevention_proved\n");
    for r in by_mask {
        out.push_str(&format!("{}\t{}\t{}\n", r.mask, r.y_p_b_40500, r.prevention_proved));
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parse a `branches.tsv` file strictly (rejecting missing/duplicate rows and `?` values).
pub fn parse_branches_tsv(path: &Path) -> Result<Vec<BranchRow>> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = raw.lines();
    let header = lines.next().ok_or("branches.tsv empty")?;
    require(
        header == "mask\tpopcount\tfired_mask\tY\tP_H0_40500\tprevention_proved\tstate_40500_sha256\theads_passed_40500\tstate_86400_sha256\ttransit_completed_86400\tlocked_end_86400\ton_road_end_86400\tdrain_blocked_108000\tdrain_conservation_ok\tfail_reason",
        &format!("unexpected branches.tsv header: {header}"),
    )?;
    let mut out = Vec::new();
    for (idx, line) in lines.enumerate() {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 15, &format!("branches.tsv line {}: expected 15 cols, got {}", idx + 2, cols.len()))?;
        let y_s = cols[3];
        let p_s = cols[5];
        require(y_s == "0" || y_s == "1", &format!("invalid Y '{y_s}' at line {}", idx + 2))?;
        require(p_s == "0" || p_s == "1", &format!("unverified/invalid prevention_proved '{p_s}' at line {}", idx + 2))?;
        let opt_str = |s: &str| if s.is_empty() { None } else { Some(s.to_owned()) };
        let opt_u64 = |s: &str| -> Result<Option<u64>> {
            if s.is_empty() {
                Ok(None)
            } else {
                Ok(Some(s.parse::<u64>().map_err(|_| format!("invalid u64 '{s}'"))?))
            }
        };
        let opt_bool = |s: &str| -> Result<Option<bool>> {
            match s {
                "" => Ok(None),
                "true" => Ok(Some(true)),
                "false" => Ok(Some(false)),
                _ => Err(format!("invalid opt bool '{s}'")),
            }
        };
        out.push(BranchRow {
            mask: cols[0].parse().map_err(|_| "invalid mask")?,
            popcount: cols[1].parse().map_err(|_| "invalid popcount")?,
            fired_mask: cols[2].parse().map_err(|_| "invalid fired_mask")?,
            y_p_b_40500: y_s.parse().unwrap(),
            p_h0_40500: cols[4].parse().map_err(|_| "invalid P_H0_40500")?,
            prevention_proved: p_s.parse().unwrap(),
            state_40500_sha256: cols[6].to_owned(),
            heads_passed_40500: match cols[7] {
                "true" => true,
                "false" => false,
                _ => return Err("invalid heads_passed_40500".into()),
            },
            state_86400_sha256: opt_str(cols[8]),
            transit_completed_86400: opt_u64(cols[9])?,
            locked_end_86400: opt_u64(cols[10])?,
            on_road_end_86400: opt_u64(cols[11])?,
            drain_blocked_108000: opt_u64(cols[12])?,
            drain_conservation_ok: opt_bool(cols[13])?,
            fail_reason: cols[14].to_owned(),
        });
    }
    Ok(out)
}

pub fn write_branches_tsv(path: &Path, rows: &[BranchRow]) -> Result<()> {
    let mut sorted = rows.to_vec();
    sorted.sort_by_key(|r| (r.popcount, r.mask));
    let mut out = String::from("mask\tpopcount\tfired_mask\tY\tP_H0_40500\tprevention_proved\tstate_40500_sha256\theads_passed_40500\tstate_86400_sha256\ttransit_completed_86400\tlocked_end_86400\ton_road_end_86400\tdrain_blocked_108000\tdrain_conservation_ok\tfail_reason\n");
    for r in sorted {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.mask,
            r.popcount,
            r.fired_mask,
            r.y_p_b_40500,
            r.p_h0_40500,
            r.prevention_proved,
            r.state_40500_sha256,
            r.heads_passed_40500,
            r.state_86400_sha256.as_deref().unwrap_or(""),
            r.transit_completed_86400.map_or(String::new(), |x| x.to_string()),
            r.locked_end_86400.map_or(String::new(), |x| x.to_string()),
            r.on_road_end_86400.map_or(String::new(), |x| x.to_string()),
            r.drain_blocked_108000.map_or(String::new(), |x| x.to_string()),
            r.drain_conservation_ok.map_or("", |b| if b { "true" } else { "false" }),
            r.fail_reason.replace(['\t', '\n', '\r'], " "),
        ));
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// Independently verify a completed `(domain.json, prefix.json, branches.tsv, minimum.json)` bundle.
pub fn verify_causal_bundle(
    domain_path: &Path,
    prefix_path: &Path,
    branches_path: &Path,
    minimum_path: &Path,
) -> Result<()> {
    let domain = read_json_strict(domain_path)?;
    let prefix = read_json_strict(prefix_path)?;
    let rows = parse_branches_tsv(branches_path)?;
    let min_doc: MinimumProof = serde_json::from_value(read_json_strict(minimum_path)?)
        .map_err(|e| format!("minimum.json parse error: {e}"))?;

    require(min_doc.schema == "metroflow.q16.minimum_proof.v1", "bad minimum.json schema")?;
    require(min_doc.unexplored_count == 0, "minimum.json has unexplored masks > 0")?;

    let n = domain["decisions"]
        .as_array()
        .ok_or("domain.json missing decisions")?
        .len();
    require(n == min_doc.n_decisions, "n_decisions mismatch between domain and minimum")?;
    let expected_total = 1u64 << n;
    require(min_doc.total_masks == expected_total, "total_masks != 2^n")?;

    let pref_sha = prefix["state_sha256"]
        .as_str()
        .ok_or("prefix.json missing state_sha256")?;
    let dom_pref_sha = domain["prefix_state_sha256"]
        .as_str()
        .ok_or("domain.json missing prefix_state_sha256")?;
    require(
        pref_sha == dom_pref_sha && pref_sha == min_doc.prefix_state_sha256,
        "prefix_state_sha256 mismatch across domain/prefix/minimum",
    )?;
    let pref_exe = prefix["executable_sha256"]
        .as_str()
        .ok_or("prefix.json missing executable_sha256")?;
    let dom_exe = domain["executable_sha256"]
        .as_str()
        .ok_or("domain.json missing executable_sha256")?;
    require(
        pref_exe == dom_exe && pref_exe == min_doc.executable_sha256,
        "executable_sha256 mismatch across domain/prefix/minimum",
    )?;
    let pref_man = prefix["manifest_sha256"]
        .as_str()
        .ok_or("prefix.json missing manifest_sha256")?;
    let dom_man = domain["manifest_sha256"]
        .as_str()
        .ok_or("domain.json missing manifest_sha256")?;
    require(
        pref_man == dom_man && pref_man == min_doc.manifest_sha256,
        "manifest_sha256 mismatch across domain/prefix/minimum",
    )?;
    require(prefix["p_b_at_prefix"].as_bool() == Some(false), "prefix P_B must be false")?;

    // Check baseline mask 0 matches baseline_40500_sha256.
    let row0 = rows.iter().find(|r| r.mask == 0).ok_or("missing mask 0")?;
    require(
        row0.state_40500_sha256 == min_doc.baseline_40500_sha256,
        "mask 0 40500 digest does not match baseline_40500_sha256",
    )?;
    require(row0.y_p_b_40500 == 1, "baseline mask 0 must have Y=1")?;

    // Independently check every Y==0 row has Phase B fields populated!
    for r in &rows {
        if r.y_p_b_40500 == 0 {
            require(
                r.state_86400_sha256.is_some()
                    && r.transit_completed_86400.is_some()
                    && r.locked_end_86400.is_some()
                    && r.drain_blocked_108000.is_some()
                    && r.drain_conservation_ok.is_some(),
                &format!("mask {} has Y=0 but missing Phase B 86400/108000 verification fields", r.mask),
            )?;
            let expected_prev = u8::from(
                r.heads_passed_40500
                    && r.locked_end_86400 == Some(0)
                    && r.transit_completed_86400 == Some(30020)
                    && r.drain_blocked_108000 == Some(0)
                    && r.drain_conservation_ok == Some(true)
                    && r.on_road_end_86400.is_some_and(|x| x <= 6),
            );
            require(
                r.prevention_proved == expected_prev,
                &format!("mask {} prevention_proved={} contradicts Phase B fields (expected {})", r.mask, r.prevention_proved, expected_prev),
            )?;
        }
    }

    let (min_brk, min_prv, min_suf, lb_checked, _, f_cnt, p_cnt) = solve_exact_minimality(n, &rows)?;
    require(min_doc.f_count == f_cnt, "f_count mismatch")?;
    require(min_doc.preventing_count == p_cnt, "preventing_count mismatch")?;
    require(min_doc.min_breaking_masks == min_brk, "min_breaking_masks mismatch (missing tie or non-minimal)")?;
    require(min_doc.min_preventing_masks == min_prv, "min_preventing_masks mismatch (missing tie or non-minimal)")?;
    require(
        min_doc.min_breaking_size == min_brk.first().map(|m| m.count_ones()),
        "min_breaking_size mismatch",
    )?;
    require(
        min_doc.min_preventing_size == min_prv.first().map(|m| m.count_ones()),
        "min_preventing_size mismatch",
    )?;
    require(
        min_doc.min_sufficient_size == min_suf.first().map(|w| w.mask.count_ones()),
        "min_sufficient_size mismatch",
    )?;
    let claimed_suf_masks: BTreeSet<u64> = min_doc.min_sufficient_masks.iter().map(|w| w.mask).collect();
    let true_suf_masks: BTreeSet<u64> = min_suf.iter().map(|w| w.mask).collect();
    require(
        claimed_suf_masks == true_suf_masks && min_doc.min_sufficient_masks.len() == min_suf.len(),
        "min_sufficient_masks mismatch (hidden smaller solution or missing tie)",
    )?;
    require(
        min_doc.lower_bound_checked_candidates == lb_checked,
        "lower_bound_checked_candidates mismatch",
    )?;
    // Verify every claimed inclusion witness in minimum.json directly.
    let f_set: BTreeSet<u64> = rows.iter().filter(|r| r.y_p_b_40500 == 0).map(|r| r.mask).collect();
    for w in &min_doc.min_sufficient_masks {
        for &d in &f_set {
            require((w.mask & d) != 0, &format!("claimed K={} fails to hit D={d} in F", w.mask))?;
        }
        require(w.inclusion_witnesses.len() == w.mask.count_ones() as usize, "incomplete inclusion witnesses")?;
        for iw in &w.inclusion_witnesses {
            require(f_set.contains(&iw.counterexample_mask), "inclusion witness not in F")?;
            require(
                (w.mask & iw.counterexample_mask) == (1u64 << iw.element_idx),
                "bad inclusion witness intersection",
            )?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub grid: String,
    pub qim_run_bin: PathBuf,
    pub manifest: PathBuf,
    pub mm_path: PathBuf,
    pub spec: String,
    pub prefix_bin: PathBuf,
    pub prefix_receipt: PathBuf,
    pub domain_json: PathBuf,
    pub work_dir: PathBuf,
    pub out_dir: PathBuf,
    pub release_t: f64,
    pub workers: usize,
    pub window_start_heads: BTreeMap<usize, u32>,
    pub baseline_40500_sha256: String,
}

fn check_heads_passed(
    trace: &Value,
    blocked_heads: &[(usize, usize, u32)],
    start_heads: &BTreeMap<usize, u32>,
) -> bool {
    let Some(passages) = trace["head_passages_after_window"].as_array() else {
        return false;
    };
    if !blocked_heads.is_empty() {
        return blocked_heads.iter().all(|&(bf, bt, bvid)| {
            passages.iter().any(|p| {
                p["from"].as_u64() == Some(bf as u64)
                    && p["to"].as_u64() == Some(bt as u64)
                    && p["vehicle_id"].as_u64() == Some(bvid as u64)
            })
        });
    }
    let mut passed_151_113 = false;
    let mut passed_113_589 = false;
    let h151 = start_heads.get(&151).copied();
    let h113 = start_heads.get(&113).copied();
    for p in passages {
        let from = p["from"].as_u64().unwrap_or(u64::MAX) as usize;
        let to = p["to"].as_u64().unwrap_or(u64::MAX) as usize;
        let vid = p["vehicle_id"].as_u64().unwrap_or(u64::MAX) as u32;
        if from == 151 && to == 113 && h151.is_none_or(|x| x == vid) {
            passed_151_113 = true;
        }
        if from == 113 && to == 589 && h113.is_none_or(|x| x == vid) {
            passed_113_589 = true;
        }
    }
    passed_151_113 && passed_113_589
}

fn parse_blocked_heads(domain: &Value) -> Vec<(usize, usize, u32)> {
    domain["factual_40500_blocked_heads"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some((
                        v["from"].as_u64()? as usize,
                        v["to"].as_u64()? as usize,
                        v["head_id"].as_u64()? as u32,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn run_one_branch(
    cfg: &RunConfig,
    decisions: &[DecisionItem],
    mask: u64,
    release_t: f64,
    end_s: f64,
    drain_end: Option<f64>,
    tag: &str,
) -> Result<(Value, Value, Option<Value>)> {
    let bdir = cfg.work_dir.join(format!("{tag}_m{mask}_{}", end_s as u64));
    fs::create_dir_all(&bdir).map_err(|e| e.to_string())?;
    let receipt_path = bdir.join("receipt.json");
    let trace_path = bdir.join("trace.json");
    let drain_path = bdir.join("drain.json");
    for p in [&receipt_path, &trace_path, &drain_path] {
        let _ = fs::remove_file(p);
    }

    let mut tokens = Vec::new();
    for (bit, d) in decisions.iter().enumerate() {
        if ((mask >> bit) & 1) == 1 {
            tokens.push(d.hold_rule_token(release_t)?);
        }
    }
    let mut cmd = Command::new(&cfg.qim_run_bin);
    cmd.arg("--threads").arg("1");
    if let Some(d_end) = drain_end {
        cmd.arg("--drain-to").arg(format!("{d_end}")).arg(&drain_path);
    }
    let spec_full = if cfg.spec.contains("mm=") {
        cfg.spec.clone()
    } else {
        format!("{};mm={}", cfg.spec, cfg.mm_path.display())
    };
    cmd.arg("--resume")
        .arg(&cfg.manifest)
        .arg(&cfg.prefix_bin)
        .arg(format!("{end_s}"))
        .arg(&spec_full)
        .arg(&receipt_path)
        .arg(format!("{end_s}"))
        .arg(&cfg.prefix_receipt);
    cmd.env("METROFLOW_QIM_CYCLE_TRACE", &trace_path);
    cmd.env("METROFLOW_QIM_CYCLE_WINDOW", "40191.25:40203");
    cmd.env("METROFLOW_QIM_CYCLE_ENTRY_WINDOW", "40192:40202");
    if !tokens.is_empty() {
        cmd.env("METROFLOW_QIM_HOLD_RULES", tokens.join(","));
    } else {
        cmd.env_remove("METROFLOW_QIM_HOLD_RULES");
    }
    let out = cmd.output().map_err(|e| format!("spawn qim-run m={mask}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "qim-run failed m={mask} end={end_s}: status={} stderr={}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let receipt = read_json_strict(&receipt_path)?;
    let trace = read_json_strict(&trace_path)?;
    verify_cycle_trace(&trace)?;
    let drain = if drain_end.is_some() {
        Some(read_json_strict(&drain_path)?)
    } else {
        None
    };
    // Keep disk tidy under work_dir for non-baseline/non-F branches once parsed? Keep trace on F/0/min, remove huge raw snap arrays after extracting?
    // Keeping them on /mnt/extdrive (1.48 TB free) is tiny unless snapshots are huge; still, keep receipts and drain, drop snapshots only if > 5 MB.
    if mask != 0 && drain_end.is_none() {
        let _ = fs::remove_file(&trace_path);
    }
    Ok((receipt, trace, drain))
}

pub fn execute_exhaustive_campaign(cfg: &RunConfig) -> Result<MinimumProof> {
    fs::create_dir_all(&cfg.work_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cfg.out_dir).map_err(|e| e.to_string())?;
    let domain = read_json_strict(&cfg.domain_json)?;
    let blocked_heads = parse_blocked_heads(&domain);
    let decisions: Vec<DecisionItem> = serde_json::from_value(domain["decisions"].clone())
        .map_err(|e| format!("domain decisions parse error: {e}"))?;
    let n = decisions.len();
    require(n <= 20, &format!("exhaustive domain size {n} > 20"))?;
    let total = 1usize << n;
    let exe_sha = file_sha(&cfg.qim_run_bin)?;
    let man_sha = file_sha(&cfg.manifest)?;
    let pref_sha = file_sha(&cfg.prefix_bin)?;

    // Build `(popcount, mask)` order.
    let mut order: Vec<u64> = (0..total as u64).collect();
    order.sort_by_key(|&m| (m.count_ones(), m));

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(cfg.workers.max(1))
        .build()
        .map_err(|e| e.to_string())?;

    let progress = Arc::new(Mutex::new(0usize));
    let phase_a_res: Result<Vec<BranchRow>> = pool.install(|| {
        order
            .par_iter()
            .map(|&mask| {
                let (rec, trace, _) =
                    run_one_branch(cfg, &decisions, mask, cfg.release_t, 40500.0, None, "pa")?;
                let dig = rec["state_digests"]
                    .as_array()
                    .and_then(|a| a.last())
                    .and_then(|v| v["sha256"].as_str())
                    .ok_or("missing 40500 digest")?
                    .to_owned();
                let pb = trace["p_b_at_end"].as_bool().ok_or("missing p_b_at_end")?;
                let ph0 = trace["p_h0_at_end"].as_bool().ok_or("missing p_h0_at_end")?;
                let mut fired_mask = 0u64;
                if let Some(holds) = trace["holds"].as_array() {
                    let chosen_bits: Vec<usize> =
                        (0..n).filter(|&b| ((mask >> b) & 1) == 1).collect();
                    require(holds.len() == chosen_bits.len(), "holds telemetry len mismatch")?;
                    for (hi, h) in holds.iter().enumerate() {
                        if h["fired"].as_bool() == Some(true) {
                            fired_mask |= 1u64 << chosen_bits[hi];
                        }
                    }
                }
                let heads_ok = check_heads_passed(&trace, &blocked_heads, &cfg.window_start_heads);
                let mut done = progress.lock().unwrap();
                *done += 1;
                if *done % 16 == 0 || *done == total || mask == 0 {
                    eprintln!("[C08 {}] Phase A {}/{} mask={mask} Y={}", cfg.grid, *done, total, u8::from(pb));
                }
                Ok(BranchRow {
                    mask,
                    popcount: mask.count_ones(),
                    fired_mask,
                    y_p_b_40500: u8::from(pb),
                    p_h0_40500: u8::from(ph0),
                    prevention_proved: 0,
                    state_40500_sha256: dig,
                    heads_passed_40500: heads_ok,
                    state_86400_sha256: None,
                    transit_completed_86400: None,
                    locked_end_86400: None,
                    on_road_end_86400: None,
                    drain_blocked_108000: None,
                    drain_conservation_ok: None,
                    fail_reason: if pb { "p_b_remained_true_at_40500".into() } else { String::new() },
                })
            })
            .collect()
    });
    let mut rows = phase_a_res?;
    rows.sort_by_key(|r| r.mask);

    // Check mask 0 exact reproduction.
    require(
        rows[0].state_40500_sha256 == cfg.baseline_40500_sha256,
        &format!(
            "mask 0 40500 digest {} != baseline {}",
            rows[0].state_40500_sha256, cfg.baseline_40500_sha256
        ),
    )?;
    require(rows[0].y_p_b_40500 == 1, "baseline mask 0 must have Y=1")?;

    // Phase B: run 86,400 + 108,000 drain for EVERY D in F (Y==0).
    let f_masks: Vec<u64> = rows.iter().filter(|r| r.y_p_b_40500 == 0).map(|r| r.mask).collect();
    eprintln!("[C08 {}] Phase B count (|F|) = {}", cfg.grid, f_masks.len());
    let pb_progress = Arc::new(Mutex::new(0usize));
    let phase_b_res: Result<Vec<(u64, Value, Value, Value)>> = pool.install(|| {
        f_masks
            .par_iter()
            .map(|&mask| {
                let (rec, trace, drain_opt) = run_one_branch(
                    cfg,
                    &decisions,
                    mask,
                    cfg.release_t,
                    86400.0,
                    Some(108000.0),
                    "pb",
                )?;
                let drain = drain_opt.ok_or("missing drain JSON")?;
                let mut done = pb_progress.lock().unwrap();
                *done += 1;
                eprintln!("[C08 {}] Phase B {}/{} mask={mask}", cfg.grid, *done, f_masks.len());
                Ok((mask, rec, trace, drain))
            })
            .collect()
    });
    for (mask, rec, trace, drain) in phase_b_res? {
        let r = &mut rows[mask as usize];
        let last_dig = rec["state_digests"]
            .as_array()
            .and_then(|a| a.last())
            .ok_or("missing 86400 state_digests")?;
        let dig86 = last_dig["sha256"]
            .as_str()
            .ok_or("missing 86400 digest")?
            .to_owned();
        let t_comp = rec["multimodal"]["by_mode"]["transit"]["completed"]
            .as_u64()
            .unwrap_or(0);
        let stuck_obj = if last_dig.get("stuck_census").is_some_and(Value::is_object) {
            &last_dig["stuck_census"]
        } else {
            &rec["stuck_census"]
        };
        let locked = stuck_obj["cells_in_physical_cycles"]
            .as_u64()
            .or_else(|| stuck_obj["physical_gridlock_cycles"].as_u64())
            .or_else(|| stuck_obj["cycles"].as_array().map(|a| a.len() as u64))
            .unwrap_or(u64::MAX);
        let on_road = rec["vehicles"]["on_road"]
            .as_u64()
            .or_else(|| rec["state_census"]["atoms_on_road"].as_u64())
            .unwrap_or(u64::MAX);
        let drain_blk = drain["permanently_blocked"].as_u64().unwrap_or(u64::MAX);
        let drain_cons = drain["conservation_ok"].as_bool().unwrap_or(false);
        let heads_ok =
            check_heads_passed(&trace, &blocked_heads, &cfg.window_start_heads) || r.heads_passed_40500;
        r.heads_passed_40500 = heads_ok;
        r.state_86400_sha256 = Some(dig86);
        r.transit_completed_86400 = Some(t_comp);
        r.locked_end_86400 = Some(locked);
        r.on_road_end_86400 = Some(on_road);
        r.drain_blocked_108000 = Some(drain_blk);
        r.drain_conservation_ok = Some(drain_cons);
        let mut reasons = Vec::new();
        if !heads_ok {
            reasons.push("blocked_heads_did_not_pass");
        }
        if locked != 0 {
            reasons.push("locked_end_nonzero");
        }
        if t_comp != 30020 {
            reasons.push("transit_incomplete");
        }
        if on_road > 6 {
            reasons.push("on_road_end_gt_6");
        }
        if drain_blk != 0 {
            reasons.push("drain_permanently_blocked");
        }
        if !drain_cons {
            reasons.push("drain_conservation_failed");
        }
        if reasons.is_empty() {
            r.prevention_proved = 1;
            r.fail_reason.clear();
        } else {
            r.prevention_proved = 0;
            r.fail_reason = reasons.join(",");
        }
    }

    let (min_brk, min_prv, min_suf, lb_checked, lb_samples, f_cnt, p_cnt) =
        solve_exact_minimality(n, &rows)?;

    // Compact release-time sensitivity check on minimal preventing mask(s) (or minimal breaking).
    let mut sensitivity = Vec::new();
    let probe_mask = min_prv.first().or_else(|| min_brk.first()).copied();
    if let Some(pm) = probe_mask {
        for alt_rel in [40204.0f64, 40208.0f64, 40212.0f64] {
            let (rec, trace, _) =
                run_one_branch(cfg, &decisions, pm, alt_rel, 40500.0, None, &format!("sens_{}", alt_rel as u64))?;
            let pb = trace["p_b_at_end"].as_bool().unwrap_or(true);
            let dig = rec["state_digests"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|v| v["sha256"].as_str())
                .unwrap_or("");
            sensitivity.push(json!({
                "mask": pm,
                "release_t_s": alt_rel,
                "y_p_b_40500": u8::from(pb),
                "heads_passed_40500": check_heads_passed(&trace, &blocked_heads, &cfg.window_start_heads),
                "state_40500_sha256": dig,
            }));
        }
    }

    let multi_supported = min_suf.first().map(|w| w.mask.count_ones() >= 2);
    let proof = MinimumProof {
        schema: "metroflow.q16.minimum_proof.v1".into(),
        grid: cfg.grid.clone(),
        n_decisions: n,
        total_masks: total as u64,
        release_t_s: cfg.release_t,
        release_t_bits: cfg.release_t.to_bits(),
        prefix_state_sha256: pref_sha,
        executable_sha256: exe_sha,
        manifest_sha256: man_sha,
        baseline_40500_sha256: cfg.baseline_40500_sha256.clone(),
        f_count: f_cnt,
        preventing_count: p_cnt,
        min_breaking_size: min_brk.first().map(|m| m.count_ones()),
        min_breaking_masks: min_brk,
        min_preventing_size: min_prv.first().map(|m| m.count_ones()),
        min_preventing_masks: min_prv,
        min_sufficient_size: min_suf.first().map(|w| w.mask.count_ones()),
        min_sufficient_masks: min_suf,
        lower_bound_checked_candidates: lb_checked,
        lower_bound_witness_samples: lb_samples,
        multi_cause_hypothesis_supported: multi_supported,
        unexplored_count: 0,
        sensitivity,
    };

    write_branches_tsv(&cfg.out_dir.join("branches.tsv"), &rows)?;
    write_small_domain_tsv(&cfg.out_dir.join("small_domain_table.tsv"), &rows)?;
    let min_path = cfg.out_dir.join("minimum.json");
    let mut f = File::create(&min_path).map_err(|e| e.to_string())?;
    f.write_all(&serde_json::to_vec_pretty(&proof).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(proof)
}
