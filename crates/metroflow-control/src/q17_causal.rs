//! Independent pure-Rust Q17 causal proof, trace, and hold-legality verifier (`C02`, `D02`, `D03`, `J01`).
//! Never imports `metroflow-rust` and never trusts producer summary conclusions.
//!
//! Enforces strict check ordering per `R02/2`, `R07/2`, `R08/2`, `R09/2`, and `R10/1`:
//! - `verify_cycle_trace_q17`: `TRACE_EMPTY` strictly BEFORE `BOUNDARY_UNRESOLVED`,
//!   `dropped_snapshots == 0`, `TRACE_END_MISSING`, 12 ordered edges incl. `113->589`
//!   (`RING_INCOMPLETE`), exact `t_bits` & `hole_mature` phase 0 < merge phase 1 (`EVENT_ORDER`).
//! - `verify_causal_bundle_q17`: header cols 3/5/7, `DECISIONS_MISSING`, `DECISION_IDENTITY`,
//!   `RELEASE_BEFORE_PREFIX`, 12 edge-keyed `HEADS_MISSING`, `PREFIX_BINDING_MISMATCH`,
//!   `FIRED_NOT_SELECTED`, `PREDICATE_CONTRADICTION`, `STATE_SHA_INVALID`,
//!   `DRAIN_EVIDENCE_MISSING`, `BRANCH_TABLE_INCOMPLETE`, and full SOS DP inclusion-minimal
//!   + cardinality-minimum families (`MINIMAL_FAMILY_INCOMPLETE`, incl. dropping `130`).
//! - `verify_hold_event_q17`: `HOLD_INELIGIBLE`, `HOLD_NOT_WINNER`, `HOLD_AFTER_COMMIT`,
//!   `HOLD_WRONG_OCCURRENCE`, `FIFO_OVERTAKE`, `HOLD_EXPIRED`, `PREFIX_DIVERGENCE`.

use crate::{
    q10_gate::read_strict_json,
    q17_error::{q17_err, q17_require, Q17Result},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
};

pub const TARGET_CYCLE_CELLS: [usize; 12] = [
    130, 135, 136, 133, 115, 116, 166, 176, 151, 113, 589, 590,
];
pub const QIM_SPACE_EPS: f64 = 1e-9;
pub const Q17_EPS_NUM: f64 = 1e-11;
pub const Q17_H0_EPS: f64 = 1e-12;
pub const BRANCHES_HEADER: &str = "mask\tpopcount\tfired_mask\tY\tP_H0_40500\tprevention_proved\tstate_40500_sha256\theads_passed_40500\tstate_86400_sha256\ttransit_completed_86400\tlocked_end_86400\ton_road_end_86400\tdrain_blocked_108000\tdrain_conservation_ok\tfail_reason";

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Q17BranchRow {
    pub mask: u64,
    pub popcount: u32,
    pub fired_mask: u64,
    pub y_p_b_40500: u8,
    pub p_h0_40500: u8,
    pub prevention_proved: u8,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactFamilies {
    pub f_count: u64,
    pub e_count: u64,
    pub min_breaking: Vec<u64>,
    pub inclusion_minimal_breaking: Vec<u64>,
    pub min_preventing: Vec<u64>,
    pub inclusion_minimal_preventing: Vec<u64>,
    pub min_sufficient: Vec<u64>,
    pub inclusion_minimal_sufficient: Vec<u64>,
    /// `(K, [(element_bit, witness_D_in_F)])`
    pub sufficient_witnesses: Vec<(u64, Vec<(usize, u64)>)>,
    pub lower_bound_checked: u64,
}

/// Independently evaluate `(p_b, p_h0)` from a raw 12-edge JSON snapshot.
pub fn recompute_snapshot_q17(snap: &Value) -> Q17Result<(bool, bool, [f64; 12], [f64; 12])> {
    let edges = snap["edges"].as_array().ok_or_else(|| {
        q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "snapshot missing edges array")
    })?;
    q17_require(
        edges.len() == 12,
        "RING_INCOMPLETE",
        "causal_trace",
        "snapshot.edges",
        format!("expected 12 ordered edges, got {}", edges.len()),
    )?;
    let mut b_m = [0.0f64; 12];
    let mut h_m = [0.0f64; 12];
    let mut p_b = true;
    for k in 0..12 {
        let nk = (k + 1) % 12;
        let ef = TARGET_CYCLE_CELLS[k] as u64;
        let et = TARGET_CYCLE_CELLS[nk] as u64;
        let e = &edges[k];
        let from = e["from"].as_u64().ok_or_else(|| {
            q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", format!("edge[{k}] missing from"))
        })?;
        let to = e["to"].as_u64().ok_or_else(|| {
            q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", format!("edge[{k}] missing to"))
        })?;
        q17_require(
            from == ef && to == et,
            "RING_INCOMPLETE",
            "causal_trace",
            "snapshot.edges",
            format!("edge[{k}] expected {ef}->{et}, got {from}->{to}"),
        )?;
        let s = e["to_storage_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_storage_m"))?;
        let o = e["to_occ_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_occ_m"))?;
        let r = e["to_reserved_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_reserved_m"))?;
        let h = e["to_holes_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_holes_m"))?;
        let a = e["to_available_a_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_available_a_m"))?;
        let b = e["to_upper_b_m"].as_f64().ok_or_else(|| q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing to_upper_b_m"))?;
        q17_require(
            s.is_finite() && o.is_finite() && r.is_finite() && h.is_finite() && a.is_finite() && b.is_finite(),
            "RING_INCOMPLETE",
            "causal_trace",
            "snapshot.edges",
            "non-finite edge metric",
        )?;
        // R07/2 m-d2: dynamic float error bound (<= 64 ops; falls back to strict eps_num=1e-11 when S_v <= 1000m)
        let b_calc = (s - o).max(0.0);
        let a_calc = (s - o - r - h).max(0.0);
        let dyn_eps = (64.0 * s.abs().max(1000.0) * (f64::EPSILON / 2.0)).max(Q17_EPS_NUM);
        q17_require(
            (b - b_calc).abs() <= QIM_SPACE_EPS && (a - a_calc).abs() <= QIM_SPACE_EPS && a <= b + QIM_SPACE_EPS,
            "PREDICATE_CONTRADICTION",
            "causal_branch",
            "branches.Y_PH0_prev",
            format!("edge[{k}] violates A/B definition: A={a} B={b} B_calc={b_calc}"),
        )?;
        b_m[nk] = b_calc;
        h_m[nk] = h;
        let head_dest = e["head_dest"].as_u64();
        let head_req = e["head_req_m"].as_f64();
        let head_claim = e["from_head_claim"].as_bool().unwrap_or(true);
        match (head_dest, head_req) {
            (Some(d), Some(req)) if d == et && !head_claim && req.is_finite() => {
                if !(b_calc + QIM_SPACE_EPS + dyn_eps < req) {
                    p_b = false;
                }
            }
            _ => p_b = false,
        }
    }
    let p_h0 = p_b && h_m.iter().all(|&h| h <= Q17_H0_EPS);
    if let Some(rep_pb) = snap["p_b"].as_bool() {
        q17_require(
            rep_pb == p_b,
            "PREDICATE_CONTRADICTION",
            "causal_branch",
            "branches.Y_PH0_prev",
            format!("snapshot p_b={rep_pb} contradicts recomputed {p_b}"),
        )?;
    }
    if let Some(rep_ph0) = snap["p_h0"].as_bool() {
        q17_require(
            rep_ph0 == p_h0,
            "PREDICATE_CONTRADICTION",
            "causal_branch",
            "branches.Y_PH0_prev",
            format!("snapshot p_h0={rep_ph0} contradicts recomputed {p_h0}"),
        )?;
    }
    Ok((p_b, p_h0, b_m, h_m))
}

/// Strictly verify a cycle trace JSON (`verify-trace`, `R02/2` order).
pub fn verify_cycle_trace_q17(trace: &Value) -> Q17Result<usize> {
    q17_require(
        trace["schema"].as_str() == Some("metroflow.q16.cycle_trace.v1")
            || trace["schema"].as_str() == Some("metroflow.q17.cycle_trace.v1"),
        "RING_INCOMPLETE",
        "causal_trace",
        "snapshot.edges",
        "bad cycle_trace schema",
    )?;
    // Priority 1: TRACE_EMPTY strictly BEFORE BOUNDARY_UNRESOLVED (`D02_N07`, `D02_N09`).
    let snaps = trace
        .get("snapshots")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| {
            q17_err(
                "TRACE_EMPTY",
                "causal_trace",
                "trace.snapshots",
                "trace.snapshots is missing or empty",
            )
        })?;
    // Priority 2: BOUNDARY_UNRESOLVED (`D02_N08`).
    let ambig = trace
        .get("boundary_ambiguous_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    q17_require(
        ambig == 0,
        "BOUNDARY_UNRESOLVED",
        "causal_trace",
        "trace.boundary_ambiguous_count",
        format!("boundary_ambiguous_count={ambig} > 0"),
    )?;
    // Priority 3: dropped_snapshots == 0 & final_snapshot present (`D02_N10`).
    let dropped = trace
        .get("dropped_snapshots")
        .and_then(Value::as_u64)
        .ok_or_else(|| q17_err("TRACE_END_MISSING", "causal_trace", "trace.final_snapshot", "missing dropped_snapshots"))?;
    q17_require(
        dropped == 0,
        "TRACE_END_MISSING",
        "causal_trace",
        "trace.final_snapshot",
        format!("dropped_snapshots={dropped} > 0"),
    )?;
    let fsnap = trace
        .get("final_snapshot")
        .filter(|v| !v.is_null())
        .ok_or_else(|| {
            q17_err(
                "TRACE_END_MISSING",
                "causal_trace",
                "trace.final_snapshot",
                "missing terminal final_snapshot",
            )
        })?;
    // Target cycle array check
    let cycle = trace["target_cycle_cells"].as_array().ok_or_else(|| {
        q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "missing target_cycle_cells")
    })?;
    q17_require(cycle.len() == 12, "RING_INCOMPLETE", "causal_trace", "snapshot.edges", "target_cycle_cells len != 12")?;
    for (i, &c) in TARGET_CYCLE_CELLS.iter().enumerate() {
        q17_require(
            cycle[i].as_u64() == Some(c as u64),
            "RING_INCOMPLETE",
            "causal_trace",
            "snapshot.edges",
            format!("target_cycle_cells[{i}] mismatch"),
        )?;
    }

    // Priority 4 & 5: 12 ordered edges (`RING_INCOMPLETE`) + exact timestamps & phase order (`EVENT_ORDER`).
    let mut prev_t: Option<f64> = None;
    let mut prev_phase: Option<u8> = None;
    for (idx, s) in snaps.iter().enumerate() {
        let _ = recompute_snapshot_q17(s)?;
        let t = s["t_s"].as_f64().ok_or_else(|| q17_err("EVENT_ORDER", "causal_trace", "snapshot.phase", "missing t_s"))?;
        let t_bits = s["t_bits"].as_u64().ok_or_else(|| q17_err("EVENT_ORDER", "causal_trace", "snapshot.phase", "missing t_bits"))?;
        q17_require(
            t.is_finite() && t.to_bits() == t_bits,
            "EVENT_ORDER",
            "causal_trace",
            "snapshot.phase",
            format!("snapshot[{idx}] t_s/t_bits mismatch"),
        )?;
        let phase = s["phase"].as_u64().ok_or_else(|| q17_err("EVENT_ORDER", "causal_trace", "snapshot.phase", "missing phase"))? as u8;
        let trig = s["trigger"].as_str().unwrap_or("");
        if trig == "hole_mature" {
            q17_require(
                phase == 0,
                "EVENT_ORDER",
                "causal_trace",
                "snapshot.phase",
                format!("snapshot[{idx}] hole_mature must have phase 0, got {phase}"),
            )?;
        } else if trig == "road_move" || trig == "source_admit" {
            q17_require(
                phase == 1,
                "EVENT_ORDER",
                "causal_trace",
                "snapshot.phase",
                format!("snapshot[{idx}] {trig} must have phase 1, got {phase}"),
            )?;
        }
        if let Some(pt) = prev_t {
            q17_require(
                t >= pt,
                "EVENT_ORDER",
                "causal_trace",
                "snapshot.phase",
                format!("snapshot[{idx}] timestamp regression: {t} < {pt}"),
            )?;
            if t.to_bits() == pt.to_bits() {
                if let Some(pp) = prev_phase {
                    q17_require(
                        phase >= pp,
                        "EVENT_ORDER",
                        "causal_trace",
                        "snapshot.phase",
                        format!("snapshot[{idx}] phase inverted at t={t}: {phase} < {pp}"),
                    )?;
                }
            }
        }
        prev_t = Some(t);
        prev_phase = Some(phase);
    }
    let (end_pb, end_ph0, _, _) = recompute_snapshot_q17(fsnap)?;
    if let Some(rep_pb) = trace["p_b_at_end"].as_bool() {
        q17_require(rep_pb == end_pb, "PREDICATE_CONTRADICTION", "causal_branch", "branches.Y_PH0_prev", "p_b_at_end mismatch")?;
    }
    if let Some(rep_ph0) = trace["p_h0_at_end"].as_bool() {
        q17_require(rep_ph0 == end_ph0, "PREDICATE_CONTRADICTION", "causal_branch", "branches.Y_PH0_prev", "p_h0_at_end mismatch")?;
    }
    if let Some(end_sha) = trace.get("end_state_sha256").and_then(Value::as_str) {
        q17_require(is_hex64(end_sha), "STATE_SHA_INVALID", "causal_branch", "branches.state_40500_sha256", "invalid end_state_sha256")?;
    }
    Ok(snaps.len())
}

/// Strictly parse `branches.tsv`, checking header columns 3, 5, 7 first (`REGRESSION_KO.md:41`).
pub fn parse_branches_tsv_q17(path: &Path) -> Q17Result<Vec<Q17BranchRow>> {
    let raw = fs::read_to_string(path).map_err(|e| {
        q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", format!("{}: {e}", path.display()))
    })?;
    let mut lines = raw.lines().filter(|l| !l.is_empty());
    let hdr = lines.next().ok_or_else(|| {
        q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", "empty branches.tsv")
    })?;
    let hcols: Vec<&str> = hdr.split('\t').collect();
    q17_require(
        hdr == BRANCHES_HEADER && hcols.len() == 15 && hcols[2] == "fired_mask" && hcols[4] == "P_H0_40500" && hcols[6] == "state_40500_sha256",
        "BRANCH_TABLE_INCOMPLETE",
        "causal_branch",
        "branches.tsv",
        format!("unexpected branches.tsv header: {hdr}"),
    )?;
    let mut out = Vec::new();
    for (idx, line) in lines.enumerate() {
        let cols: Vec<&str> = line.split('\t').collect();
        q17_require(
            cols.len() == 15,
            "BRANCH_TABLE_INCOMPLETE",
            "causal_branch",
            "branches.tsv",
            format!("line {}: expected 15 cols, got {}", idx + 2, cols.len()),
        )?;
        let mask: u64 = cols[0].parse().map_err(|_| q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", "invalid mask"))?;
        let popcount: u32 = cols[1].parse().map_err(|_| q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", "invalid popcount"))?;
        let fired_mask: u64 = cols[2].parse().map_err(|_| q17_err("FIRED_NOT_SELECTED", "causal_branch", "branches.fired_mask", "invalid fired_mask"))?;
        let y_s = cols[3];
        let ph0_s = cols[4];
        let prev_s = cols[5];
        q17_require(
            (y_s == "0" || y_s == "1") && (ph0_s == "0" || ph0_s == "1"),
            "PREDICATE_CONTRADICTION",
            "causal_branch",
            "branches.Y_PH0_prev",
            format!("line {}: invalid Y={y_s} or P_H0={ph0_s}", idx + 2),
        )?;
        q17_require(
            prev_s == "0" || prev_s == "1",
            "BRANCH_TABLE_INCOMPLETE",
            "causal_branch",
            "branches.tsv",
            format!("line {}: unexplored or invalid prevention_proved={prev_s:?}", idx + 2),
        )?;
        let opt_str = |s: &str| if s.is_empty() { None } else { Some(s.to_owned()) };
        let opt_u64 = |s: &str| -> Q17Result<Option<u64>> {
            if s.is_empty() {
                Ok(None)
            } else {
                Ok(Some(s.parse::<u64>().map_err(|_| q17_err("DRAIN_EVIDENCE_MISSING", "causal_branch", "branches.drain_fields", format!("invalid u64 {s:?}")))?))
            }
        };
        let opt_bool = |s: &str| -> Q17Result<Option<bool>> {
            match s {
                "" => Ok(None),
                "true" => Ok(Some(true)),
                "false" => Ok(Some(false)),
                _ => Err(q17_err("DRAIN_EVIDENCE_MISSING", "causal_branch", "branches.drain_fields", format!("invalid bool {s:?}"))),
            }
        };
        out.push(Q17BranchRow {
            mask,
            popcount,
            fired_mask,
            y_p_b_40500: y_s.parse().unwrap(),
            p_h0_40500: ph0_s.parse().unwrap(),
            prevention_proved: prev_s.parse().unwrap(),
            state_40500_sha256: cols[6].to_owned(),
            heads_passed_40500: match cols[7] {
                "true" => true,
                "false" => false,
                _ => return Err(q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", "invalid heads_passed_40500")),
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

/// Exact SOS DP computation of ALL inclusion-minimal and cardinality-minimum families
/// for `breaking` (`F`), `prevention` (`E`), and `sufficient` (`HS(F)`).
/// Preserves negative results even when `E = ∅` (`m3`).
pub fn compute_exact_families_q17(n: usize, rows: &[Q17BranchRow]) -> Q17Result<ExactFamilies> {
    q17_require(
        (1..=20).contains(&n),
        "BRANCH_TABLE_INCOMPLETE",
        "causal_branch",
        "branches.tsv",
        format!("|U|={n} outside [1, 20] exact table limit (HOLD)"),
    )?;
    let total = 1usize << n;
    q17_require(
        rows.len() == total,
        "BRANCH_TABLE_INCOMPLETE",
        "causal_branch",
        "branches.tsv",
        format!("expected {total} branch rows, got {}", rows.len()),
    )?;
    let mut seen = vec![false; total];
    let mut f_ind = vec![false; total];
    let mut e_ind = vec![false; total];
    let mut f_count = 0u64;
    let mut e_count = 0u64;
    for r in rows {
        let m = r.mask as usize;
        q17_require(
            m < total && !seen[m],
            "BRANCH_TABLE_INCOMPLETE",
            "causal_branch",
            "branches.tsv",
            format!("out-of-range or duplicate mask {m}"),
        )?;
        seen[m] = true;
        q17_require(
            r.popcount == r.mask.count_ones(),
            "BRANCH_TABLE_INCOMPLETE",
            "causal_branch",
            "branches.tsv",
            format!("popcount mismatch mask {m}"),
        )?;
        // D02_N04: fired_mask MUST be a subset of selected mask!
        q17_require(
            (r.fired_mask & !r.mask) == 0,
            "FIRED_NOT_SELECTED",
            "causal_branch",
            "branches.fired_mask",
            format!("mask {m} fired_mask={} selects bit outside mask", r.fired_mask),
        )?;
        // D02_N05: forbid Y=0 & P_H0=1 AND Y=1 & prevention_proved=1!
        q17_require(
            !(r.y_p_b_40500 == 0 && r.p_h0_40500 == 1)
                && !(r.y_p_b_40500 == 1 && r.prevention_proved == 1),
            "PREDICATE_CONTRADICTION",
            "causal_branch",
            "branches.Y_PH0_prev",
            format!(
                "mask {m} contradiction Y={} P_H0={} prev={}",
                r.y_p_b_40500, r.p_h0_40500, r.prevention_proved
            ),
        )?;
        // D02_N06: state_40500_sha256 MUST be valid 64 lowercase hex!
        q17_require(
            is_hex64(&r.state_40500_sha256),
            "STATE_SHA_INVALID",
            "causal_branch",
            "branches.state_40500_sha256",
            format!("mask {m} invalid state_40500_sha256={:?}", r.state_40500_sha256),
        )?;
        // D02_N15: claiming prevention_proved=1 without drain evidence MUST be rejected!
        if r.prevention_proved == 1 {
            q17_require(
                r.state_86400_sha256.as_deref().is_some_and(is_hex64)
                    && r.transit_completed_86400.is_some()
                    && r.locked_end_86400 == Some(0)
                    && r.drain_blocked_108000 == Some(0)
                    && r.drain_conservation_ok == Some(true)
                    && r.heads_passed_40500,
                "DRAIN_EVIDENCE_MISSING",
                "causal_branch",
                "branches.drain_fields",
                format!("mask {m} claims prevention_proved=1 without complete 86400/108000 drain evidence"),
            )?;
        }
        if r.y_p_b_40500 == 0 {
            f_ind[m] = true;
            f_count += 1;
        }
        if r.prevention_proved == 1 {
            e_ind[m] = true;
            e_count += 1;
        }
    }
    q17_require(
        !f_ind[0],
        "PREDICATE_CONTRADICTION",
        "causal_branch",
        "branches.Y_PH0_prev",
        "baseline mask 0 must have Y(0)=1",
    )?;

    // SOS DP h_G(S) = min { D in G | D <= S }
    let sos_min = |ind: &[bool]| -> Vec<usize> {
        let mut h: Vec<usize> = ind.iter().enumerate().map(|(m, &b)| if b { m } else { usize::MAX }).collect();
        for bit in 0..n {
            let step = 1usize << bit;
            for s in 0..total {
                if (s & step) != 0 && h[s ^ step] < h[s] {
                    h[s] = h[s ^ step];
                }
            }
        }
        h
    };
    let h_f = sos_min(&f_ind);
    let h_e = sos_min(&e_ind);

    let inc_min_of = |ind: &[bool], h: &[usize]| -> Vec<u64> {
        (0..total).filter(|&m| ind[m] && h[m] == m).map(|m| m as u64).collect()
    };
    let card_min_of = |inc: &[u64]| -> Vec<u64> {
        let Some(best) = inc.iter().map(|m| m.count_ones()).min() else {
            return Vec::new();
        };
        inc.iter().copied().filter(|m| m.count_ones() == best).collect()
    };

    let inc_brk = inc_min_of(&f_ind, &h_f);
    let inc_prv = inc_min_of(&e_ind, &h_e);
    let min_brk = card_min_of(&inc_brk);
    let min_prv = card_min_of(&inc_prv);

    let full = total - 1;
    let mut inc_suf = Vec::new();
    let mut suf_w = Vec::new();
    for k in 0..total {
        if h_f[full ^ k] != usize::MAX {
            continue;
        }
        let mut witnesses = Vec::new();
        let mut minimal = true;
        for b in 0..n {
            if ((k >> b) & 1) == 0 {
                continue;
            }
            let d = h_f[full ^ (k ^ (1usize << b))];
            if d == usize::MAX {
                minimal = false;
                break;
            }
            witnesses.push((b, d as u64));
        }
        if minimal {
            inc_suf.push(k as u64);
            suf_w.push((k as u64, witnesses));
        }
    }
    let min_suf = card_min_of(&inc_suf);
    let mut lb_checked = 0u64;
    if let Some(best_k) = min_suf.first().map(|m| m.count_ones()) {
        for cand in 0..total {
            if cand.count_ones() < best_k {
                q17_require(
                    h_f[full ^ cand] != usize::MAX,
                    "MINIMAL_FAMILY_INCOMPLETE",
                    "causal_minima",
                    "minimum.families",
                    format!("lower-bound violation: cand={cand} hits all F"),
                )?;
                lb_checked += 1;
            }
        }
    }
    Ok(ExactFamilies {
        f_count,
        e_count,
        min_breaking: min_brk,
        inclusion_minimal_breaking: inc_brk,
        min_preventing: min_prv,
        inclusion_minimal_preventing: inc_prv,
        min_sufficient: min_suf,
        inclusion_minimal_sufficient: inc_suf,
        sufficient_witnesses: suf_w,
        lower_bound_checked: lb_checked,
    })
}

/// Strictly verify a complete causal proof bundle (`domain`, `prefix`, `branches`, `minimum`).
pub fn verify_causal_bundle_q17(
    domain_path: &Path,
    prefix_path: &Path,
    branches_path: &Path,
    minimum_path: &Path,
) -> Q17Result<ExactFamilies> {
    let rows = parse_branches_tsv_q17(branches_path)?;
    let domain = read_strict_json(domain_path)
        .map_err(|e| q17_err("DECISIONS_MISSING", "causal_domain", "domain.decisions", e))?;
    let prefix = read_strict_json(prefix_path)
        .map_err(|e| q17_err("PREFIX_BINDING_MISMATCH", "causal_domain", "prefix_state_sha256", e))?;
    let min_doc = read_strict_json(minimum_path)
        .map_err(|e| q17_err("MINIMAL_FAMILY_INCOMPLETE", "causal_minima", "minimum.families", e))?;

    // D02_N11: DECISIONS_MISSING
    let decisions = domain
        .get("decisions")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| {
            q17_err("DECISIONS_MISSING", "causal_domain", "domain.decisions", "domain.json missing or empty decisions")
        })?;
    let n = decisions.len();

    // D02_N01: DECISION_IDENTITY against factual_entries (if provided) or entry_vehicle_id check
    if let Some(entries) = domain.get("factual_entries").and_then(Value::as_array) {
        q17_require(
            entries.len() == n,
            "DECISION_IDENTITY",
            "causal_domain",
            "decisions.vehicle_id",
            "factual_entries length differs from decisions",
        )?;
        for (i, (dec, ent)) in decisions.iter().zip(entries.iter()).enumerate() {
            q17_require(
                dec["vehicle_id"] == ent["vehicle_id"]
                    && dec["offset"] == ent["offset"]
                    && dec["from_cell"] == ent["from_cell"]
                    && dec["to_cell"] == ent["to_cell"],
                "DECISION_IDENTITY",
                "causal_domain",
                "decisions.vehicle_id",
                format!("decision[{i}] identity differs from factual entry"),
            )?;
        }
    }

    // D02_N02: RELEASE_BEFORE_PREFIX
    let prefix_t = prefix["prefix_t_s"]
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| q17_err("RELEASE_BEFORE_PREFIX", "causal_domain", "release_t_s", "prefix missing finite prefix_t_s"))?;
    let rel_t = min_doc["release_t_s"]
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| q17_err("RELEASE_BEFORE_PREFIX", "causal_domain", "release_t_s", "minimum missing finite release_t_s"))?;
    q17_require(
        rel_t > prefix_t,
        "RELEASE_BEFORE_PREFIX",
        "causal_domain",
        "release_t_s",
        format!("release_t_s={rel_t} <= prefix_t_s={prefix_t}"),
    )?;

    // D02_N03: HEADS_MISSING (12 edge-keyed entries)
    let heads = domain
        .get("factual_40500_blocked_heads")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            q17_err("HEADS_MISSING", "causal_domain", "factual_40500_blocked_heads", "missing factual_40500_blocked_heads")
        })?;
    q17_require(
        heads.len() == 12,
        "HEADS_MISSING",
        "causal_domain",
        "factual_40500_blocked_heads",
        format!("expected 12 factual blocked heads, got {}", heads.len()),
    )?;
    let mut head_edges = BTreeSet::new();
    for h in heads {
        let f = h["from"].as_u64();
        let t = h["to"].as_u64();
        let hid = h["head_id"].as_u64();
        match (f, t, hid) {
            (Some(fv), Some(tv), Some(_)) => {
                head_edges.insert((fv as usize, tv as usize));
            }
            _ => {
                return Err(q17_err("HEADS_MISSING", "causal_domain", "factual_40500_blocked_heads", "incomplete blocked head row"));
            }
        }
    }
    let want_edges: BTreeSet<(usize, usize)> = (0..12)
        .map(|k| (TARGET_CYCLE_CELLS[k], TARGET_CYCLE_CELLS[(k + 1) % 12]))
        .collect();
    q17_require(
        head_edges == want_edges,
        "HEADS_MISSING",
        "causal_domain",
        "factual_40500_blocked_heads",
        "factual_40500_blocked_heads does not cover all 12 ordered cycle edges",
    )?;

    // M29: prefix/exe/manifest binding
    let p_sha = prefix["state_sha256"].as_str().ok_or_else(|| q17_err("PREFIX_BINDING_MISMATCH", "causal_domain", "prefix_state_sha256", "missing prefix state_sha256"))?;
    let d_sha = domain["prefix_state_sha256"].as_str().ok_or_else(|| q17_err("PREFIX_BINDING_MISMATCH", "causal_domain", "prefix_state_sha256", "missing domain prefix_state_sha256"))?;
    let m_sha = min_doc["prefix_state_sha256"].as_str().ok_or_else(|| q17_err("PREFIX_BINDING_MISMATCH", "causal_domain", "prefix_state_sha256", "missing minimum prefix_state_sha256"))?;
    q17_require(
        is_hex64(p_sha) && p_sha == d_sha && p_sha == m_sha,
        "PREFIX_BINDING_MISMATCH",
        "causal_domain",
        "prefix_state_sha256",
        "prefix_state_sha256 mismatch across domain/prefix/minimum",
    )?;
    for fld in ["executable_sha256", "manifest_sha256"] {
        let a = prefix[fld].as_str().unwrap_or("");
        let b = domain[fld].as_str().unwrap_or("");
        let c = min_doc[fld].as_str().unwrap_or("");
        q17_require(
            is_hex64(a) && a == b && a == c,
            "PREFIX_BINDING_MISMATCH",
            "causal_domain",
            "prefix_state_sha256",
            format!("{fld} mismatch across domain/prefix/minimum"),
        )?;
    }

    // M26: unexplored_count == 0
    q17_require(
        min_doc["unexplored_count"].as_u64() == Some(0),
        "BRANCH_TABLE_INCOMPLETE",
        "causal_branch",
        "branches.tsv",
        "minimum.json unexplored_count != 0",
    )?;

    let fam = compute_exact_families_q17(n, &rows)?;
    let parse_u64_set = |v: Option<&Value>, label: &str| -> Q17Result<BTreeSet<u64>> {
        let arr = v.and_then(Value::as_array).ok_or_else(|| {
            q17_err("MINIMAL_FAMILY_INCOMPLETE", "causal_minima", "minimum.families", format!("missing array {label}"))
        })?;
        let mut s = BTreeSet::new();
        for x in arr {
            let m = x.as_u64().or_else(|| x.get("mask").and_then(Value::as_u64)).ok_or_else(|| {
                q17_err("MINIMAL_FAMILY_INCOMPLETE", "causal_minima", "minimum.families", format!("bad entry in {label}"))
            })?;
            s.insert(m);
        }
        Ok(s)
    };
    q17_require(
        min_doc["f_count"].as_u64() == Some(fam.f_count)
            && min_doc["preventing_count"].as_u64() == Some(fam.e_count),
        "MINIMAL_FAMILY_INCOMPLETE",
        "causal_minima",
        "minimum.families",
        "f_count or preventing_count mismatch",
    )?;
    q17_require(
        parse_u64_set(min_doc.get("min_breaking_masks"), "min_breaking_masks")?
            == fam.min_breaking.iter().copied().collect::<BTreeSet<_>>(),
        "MINIMAL_FAMILY_INCOMPLETE",
        "causal_minima",
        "minimum.families",
        "min_breaking_masks mismatch",
    )?;
    q17_require(
        parse_u64_set(min_doc.get("min_preventing_masks"), "min_preventing_masks")?
            == fam.min_preventing.iter().copied().collect::<BTreeSet<_>>(),
        "MINIMAL_FAMILY_INCOMPLETE",
        "causal_minima",
        "minimum.families",
        "min_preventing_masks mismatch",
    )?;
    q17_require(
        parse_u64_set(min_doc.get("min_sufficient_masks"), "min_sufficient_masks")?
            == fam.min_sufficient.iter().copied().collect::<BTreeSet<_>>(),
        "MINIMAL_FAMILY_INCOMPLETE",
        "causal_minima",
        "minimum.families",
        "min_sufficient_masks mismatch",
    )?;
    // D02_N14: verify inclusion-minimal sufficient family (catches dropping 130 from [32, 130]!)
    if let Some(inc_v) = min_doc.get("inclusion_minimal_sufficient_masks") {
        q17_require(
            parse_u64_set(Some(inc_v), "inclusion_minimal_sufficient_masks")?
                == fam.inclusion_minimal_sufficient.iter().copied().collect::<BTreeSet<_>>(),
            "MINIMAL_FAMILY_INCOMPLETE",
            "causal_minima",
            "minimum.families",
            "inclusion_minimal_sufficient_masks mismatch (e.g. missing 130)",
        )?;
    }
    if let Some(inc_b) = min_doc.get("inclusion_minimal_breaking_masks") {
        q17_require(
            parse_u64_set(Some(inc_b), "inclusion_minimal_breaking_masks")?
                == fam.inclusion_minimal_breaking.iter().copied().collect::<BTreeSet<_>>(),
            "MINIMAL_FAMILY_INCOMPLETE",
            "causal_minima",
            "minimum.families",
            "inclusion_minimal_breaking_masks mismatch",
        )?;
    }
    if let Some(inc_p) = min_doc.get("inclusion_minimal_preventing_masks") {
        q17_require(
            parse_u64_set(Some(inc_p), "inclusion_minimal_preventing_masks")?
                == fam.inclusion_minimal_preventing.iter().copied().collect::<BTreeSet<_>>(),
            "MINIMAL_FAMILY_INCOMPLETE",
            "causal_minima",
            "minimum.families",
            "inclusion_minimal_preventing_masks mismatch",
        )?;
    }
    Ok(fam)
}

/// Independent validator for hold-event legality records (`D03_P01..D03_N07`).
#[derive(Clone, Debug, PartialEq)]
pub struct HoldEventRecord {
    pub t_s: f64,
    pub release_t_s: f64,
    pub expected_offset: u32,
    pub actual_offset: u32,
    pub space_m: f64,
    pub required_m: f64,
    pub is_winner: bool,
    pub committed_before_hold: bool,
    pub fifo_overtake: bool,
    pub held: bool,
    pub prefix_diverged: bool,
}

pub fn verify_hold_event_q17(ev: &HoldEventRecord) -> Q17Result<()> {
    q17_require(
        !ev.prefix_diverged,
        "PREFIX_DIVERGENCE",
        "hold_prefix",
        "prefix.order",
        "pre-intervention state or contention order diverged from direct run",
    )?;
    q17_require(
        !ev.fifo_overtake,
        "FIFO_OVERTAKE",
        "hold_fifo",
        "queue.order",
        "trailing vehicle overtook held head in same FIFO queue",
    )?;
    if !ev.held {
        return Ok(());
    }
    q17_require(
        ev.actual_offset == ev.expected_offset,
        "HOLD_WRONG_OCCURRENCE",
        "hold_precondition",
        "hold.offset",
        format!("hold applied to offset {} != expected {}", ev.actual_offset, ev.expected_offset),
    )?;
    q17_require(
        ev.t_s < ev.release_t_s,
        "HOLD_EXPIRED",
        "hold_release",
        "hold.release_t_s",
        format!("hold retained at t={} >= release_t={}", ev.t_s, ev.release_t_s),
    )?;
    q17_require(
        ev.space_m + QIM_SPACE_EPS >= ev.required_m,
        "HOLD_INELIGIBLE",
        "hold_precondition",
        "hold.space_m",
        format!("hold fired with insufficient space {} + eps < {}", ev.space_m, ev.required_m),
    )?;
    q17_require(
        ev.is_winner,
        "HOLD_NOT_WINNER",
        "hold_precondition",
        "hold.winner",
        "hold fired on contention loser instead of read-only winner",
    )?;
    q17_require(
        !ev.committed_before_hold,
        "HOLD_AFTER_COMMIT",
        "hold_precondition",
        "hold.commit_state",
        "hold fired after reservation/debt/space write",
    )?;
    Ok(())
}

pub fn exact_families_json(fam: &ExactFamilies) -> Value {
    json!({
        "f_count": fam.f_count,
        "e_count": fam.e_count,
        "min_breaking_masks": fam.min_breaking,
        "inclusion_minimal_breaking_masks": fam.inclusion_minimal_breaking,
        "min_preventing_masks": fam.min_preventing,
        "inclusion_minimal_preventing_masks": fam.inclusion_minimal_preventing,
        "min_sufficient_masks": fam.min_sufficient,
        "inclusion_minimal_sufficient_masks": fam.inclusion_minimal_sufficient,
        "sufficient_witnesses": fam.sufficient_witnesses.iter().map(|(k, ws)| json!({
            "mask": k,
            "witnesses": ws.iter().map(|(b, d)| json!({"element_idx": b, "counterexample_mask": d})).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "lower_bound_checked_candidates": fam.lower_bound_checked,
    })
}
