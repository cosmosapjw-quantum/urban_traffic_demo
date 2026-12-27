//! C02 Certified Non-FIFO Ex-Post Time-Dependent Shortest-Path (TDSP) Engine.
//!
//! Implements the R01–R04 specification:
//! - Contiguous CSR forward & reverse graphs + dense delay tables for delayed cells
//! - Exact fixed-point closure wait over merged disjoint half-open windows (`>= 33` overlaps safe)
//! - Proven-FIFO fast path (single-label Dijkstra ONLY when all active cells are verified FIFO)
//! - Prefix-cost branch and bound; free-flow distances only guide candidate construction.
//! - Walk states merge only for identical cell and binary64 exit time.
//! - Sound anytime `[L, U]` brackets under step/frontier/time budgets (`Unresolved` never coerced to `Exact`)
//! - Destination-grouped `h_free` cache + Rayon thread-local reusable scratch + deterministic `trip_id` merge.

use crate::q10_theory::{bin_index_clamped, ExPostGraph, PathDomain, BIN_WIDTH_S, N_BINS};
use crate::{require, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolveStatus {
    /// Optimal cost certified (`L == U` within sound proof; path replayed & verified).
    Exact,
    /// Destination unreachable from start (`h_free[start] == inf`; never coerced to 0).
    Unreachable,
    /// Terminated by expansion budget; `[lower_s, upper_s]` is a sound bracket containing `b*`.
    UnresolvedExpansionLimit,
    /// Terminated by frontier-size budget; `[lower_s, upper_s]` is a sound bracket containing `b*`.
    UnresolvedFrontierLimit,
    /// Terminated by wall-time budget; `[lower_s, upper_s]` is a sound bracket containing `b*`.
    UnresolvedTimeLimit,
}

impl SolveStatus {
    pub fn is_exact(self) -> bool {
        self == SolveStatus::Exact
    }
    pub fn is_unresolved(self) -> bool {
        matches!(
            self,
            SolveStatus::UnresolvedExpansionLimit
                | SolveStatus::UnresolvedFrontierLimit
                | SolveStatus::UnresolvedTimeLimit
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SolveBudget {
    pub max_expansions: usize,
    pub max_frontier: usize,
    pub max_time_ms: u64,
}

impl Default for SolveBudget {
    fn default() -> Self {
        Self {
            max_expansions: 50_000,
            max_frontier: 100_000,
            max_time_ms: 2_000,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TripSolveResult {
    pub trip_id: usize,
    pub domain: PathDomain,
    pub status: SolveStatus,
    pub lower_s: f64,
    pub upper_s: f64,
    pub env_lower_s: f64,
    pub frontier_min_s: f64,
    pub incumbent_path: Vec<usize>,
    pub replay_cost_s: f64,
    pub expansions: usize,
    pub used_fifo_fast_path: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TripQuery {
    pub trip_id: usize,
    pub start: usize,
    pub target: usize,
    pub t0: f64,
}

/// Tagged disjoint wire representation for `f64` cost bounds (`R02`, `A02`).
/// Never emits JSON `null`; strictly separates finite IEEE-754 bits, unbounded upper,
/// unreachable, and arithmetic failure states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WireBound {
    Finite { bits: u64 },
    UnboundedUpper,
    Unreachable,
    ArithFailure,
}

impl WireBound {
    pub fn from_f64_bound(x: f64, is_unreachable: bool) -> Result<Self> {
        if is_unreachable {
            return Ok(WireBound::Unreachable);
        }
        if x.is_finite() {
            require(x >= 0.0, "negative bound not allowed in WireBound")?;
            let canon = if x == 0.0 { 0.0_f64 } else { x };
            return Ok(WireBound::Finite {
                bits: canon.to_bits(),
            });
        }
        if x == f64::INFINITY {
            return Ok(WireBound::UnboundedUpper);
        }
        Ok(WireBound::ArithFailure)
    }

    pub fn to_f64_nonneg(self, label: &str) -> Result<f64> {
        match self {
            WireBound::Finite { bits } => {
                let x = f64::from_bits(bits);
                require(
                    x.is_finite() && x >= 0.0 && (x != 0.0 || bits == 0),
                    &format!("{label}: non-canonical or invalid finite bits"),
                )?;
                Ok(x)
            }
            WireBound::UnboundedUpper => Ok(f64::INFINITY),
            WireBound::Unreachable => Err(format!("{label}: unexpected Unreachable wire bound")),
            WireBound::ArithFailure => Err(format!("{label}: ArithFailure wire bound")),
        }
    }
}

/// Restart one interrupted query from its original inputs. The search arena is
/// thread-local and recycled. Its indices and bounds are never valid on disk.
/// Serializes strictly under `metroflow.trip_restart.v3` with tagged `WireBound`
/// fields (zero JSON `null` emission) and supports read-only compatibility for
/// finite legacy `v2` tokens while rejecting ambiguous `null` fields.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "serde_json::Value")]
pub struct TripRestart {
    pub input_digest: String,
    graph_digest: String,
    pub previous_budget: SolveBudget,
    pub interrupted: TripSolveResult,
    start: usize,
    target: usize,
    offer_bits: u64,
    query_seal: String,
    seal_version: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TripSolveResultV3Wire {
    trip_id: usize,
    domain: PathDomain,
    status: SolveStatus,
    lower: WireBound,
    upper: WireBound,
    env_lower: WireBound,
    frontier_min: WireBound,
    incumbent_path: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replay_cost: Option<WireBound>,
    expansions: usize,
    used_fifo_fast_path: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TripRestartV3Wire {
    schema: String,
    input_digest: String,
    graph_digest: String,
    previous_budget: SolveBudget,
    interrupted: TripSolveResultV3Wire,
    start: usize,
    target: usize,
    offer_bits: u64,
    query_seal: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TripRestartV2Raw {
    input_digest: String,
    graph_digest: String,
    previous_budget: SolveBudget,
    interrupted: TripSolveResult,
    start: usize,
    target: usize,
    offer_bits: u64,
    query_seal: String,
}

const TRIP_RESTART_V3_SCHEMA: &str = "metroflow.trip_restart.v3";

impl TripRestart {
    fn compute_seal_v(
        version: u8,
        input_digest: &str,
        graph_digest: &str,
        previous_budget: &SolveBudget,
        interrupted: &TripSolveResult,
        start: usize,
        target: usize,
        offer_bits: u64,
    ) -> String {
        let mut h = Sha256::new();
        let tag: &[u8] = if version == 2 {
            b"metroflow.trip_restart.v2\0"
        } else {
            b"metroflow.trip_restart.v3\0"
        };
        h.update(tag);
        h.update((input_digest.len() as u64).to_le_bytes());
        h.update(input_digest.as_bytes());
        h.update((graph_digest.len() as u64).to_le_bytes());
        h.update(graph_digest.as_bytes());
        h.update((previous_budget.max_expansions as u64).to_le_bytes());
        h.update((previous_budget.max_frontier as u64).to_le_bytes());
        h.update(previous_budget.max_time_ms.to_le_bytes());
        h.update((interrupted.trip_id as u64).to_le_bytes());
        h.update([match interrupted.domain {
            PathDomain::SimpleCell => 0u8,
            PathDomain::Walk => 1u8,
        }]);
        h.update([match interrupted.status {
            SolveStatus::Exact => 0u8,
            SolveStatus::Unreachable => 1u8,
            SolveStatus::UnresolvedExpansionLimit => 2u8,
            SolveStatus::UnresolvedFrontierLimit => 3u8,
            SolveStatus::UnresolvedTimeLimit => 4u8,
        }]);
        h.update((start as u64).to_le_bytes());
        h.update((target as u64).to_le_bytes());
        h.update(offer_bits.to_le_bytes());
        format!("{:x}", h.finalize())
    }

    fn verify_seal(&self) -> Result<()> {
        let expected = Self::compute_seal_v(
            self.seal_version,
            &self.input_digest,
            &self.graph_digest,
            &self.previous_budget,
            &self.interrupted,
            self.start,
            self.target,
            self.offer_bits,
        );
        require(
            !self.input_digest.is_empty()
                && !self.graph_digest.is_empty()
                && self.interrupted.status.is_unresolved()
                && f64::from_bits(self.offer_bits).is_finite()
                && f64::from_bits(self.offer_bits) >= 0.0
                && self.query_seal == expected,
            "TripRestart query_seal mismatch (mutated original query or domain)",
        )
    }

    fn check_result_bounds_consistent(r: &TripSolveResult) -> Result<()> {
        require(r.status.is_unresolved(), "TripRestart requires unresolved status")?;
        if r.incumbent_path.is_empty() {
            require(
                r.upper_s == f64::INFINITY && r.replay_cost_s == f64::INFINITY,
                "TripRestart state contradiction: empty incumbent_path requires UnboundedUpper",
            )?;
        } else {
            require(
                r.upper_s.is_finite()
                    && r.upper_s >= 0.0
                    && r.replay_cost_s.is_finite()
                    && r.replay_cost_s.to_bits() == r.upper_s.to_bits(),
                "TripRestart state contradiction: non-empty incumbent_path requires finite upper==replay_cost",
            )?;
        }
        require(
            r.lower_s.is_finite() && r.lower_s >= 0.0 && r.env_lower_s.is_finite() && r.env_lower_s >= 0.0,
            "TripRestart requires finite nonnegative lower and env_lower",
        )?;
        require(
            (r.frontier_min_s.is_finite() && r.frontier_min_s >= 0.0) || r.frontier_min_s == f64::INFINITY,
            "TripRestart invalid frontier_min",
        )?;
        Ok(())
    }

    pub fn capture(
        graph: &CertifiedTdspGraph,
        input_digest: String,
        q: TripQuery,
        previous_budget: SolveBudget,
        interrupted: TripSolveResult,
    ) -> Result<Self> {
        require(
            !input_digest.is_empty()
                && interrupted.trip_id == q.trip_id
                && interrupted.status.is_unresolved()
                && q.start < graph.n_cells()
                && q.target < graph.n_cells()
                && q.t0.is_finite()
                && q.t0 >= 0.0,
            "invalid interrupted query",
        )?;
        Self::check_result_bounds_consistent(&interrupted)?;
        let graph_digest = graph.graph_digest().to_owned();
        let offer_bits = if q.t0 == 0.0 { 0.0_f64 } else { q.t0 }.to_bits();
        let query_seal = Self::compute_seal_v(
            3,
            &input_digest,
            &graph_digest,
            &previous_budget,
            &interrupted,
            q.start,
            q.target,
            offer_bits,
        );
        Ok(Self {
            input_digest,
            graph_digest,
            previous_budget,
            interrupted,
            start: q.start,
            target: q.target,
            offer_bits,
            query_seal,
            seal_version: 3,
        })
    }

    pub fn graph_digest(&self) -> &str {
        &self.graph_digest
    }

    pub fn restart(&self, graph: &CertifiedTdspGraph, digest: &str, budget: SolveBudget)
        -> Result<TripSolveResult>
    {
        self.verify_seal()?;
        require(self.input_digest == digest, "changed route inputs")?;
        require(
            self.graph_digest == graph.graph_digest(),
            "stale or cross-generation graph digest",
        )?;
        let q = TripQuery { trip_id: self.interrupted.trip_id, start: self.start,
            target: self.target, t0: f64::from_bits(self.offer_bits) };
        require(
            q.start < graph.n_cells() && q.target < graph.n_cells() && q.t0.is_finite() && q.t0 >= 0.0,
            "restart query out of bounds",
        )?;
        let mut rows = graph.solve_batch(&[q], self.interrupted.domain, budget)?;
        Ok(rows.remove(0))
    }
}

impl Serialize for TripRestart {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let r = &self.interrupted;
        Self::check_result_bounds_consistent(r).map_err(serde::ser::Error::custom)?;
        let lower = WireBound::from_f64_bound(r.lower_s, false).map_err(serde::ser::Error::custom)?;
        let upper = WireBound::from_f64_bound(r.upper_s, false).map_err(serde::ser::Error::custom)?;
        let env_lower = WireBound::from_f64_bound(r.env_lower_s, false).map_err(serde::ser::Error::custom)?;
        let frontier_min = WireBound::from_f64_bound(r.frontier_min_s, false).map_err(serde::ser::Error::custom)?;
        if matches!(lower, WireBound::ArithFailure | WireBound::UnboundedUpper)
            || matches!(env_lower, WireBound::ArithFailure | WireBound::UnboundedUpper)
            || matches!(upper, WireBound::ArithFailure)
            || matches!(frontier_min, WireBound::ArithFailure)
        {
            return Err(serde::ser::Error::custom("TripRestart cannot serialize invalid/ArithFailure bound"));
        }
        let replay_cost = if r.incumbent_path.is_empty() {
            None
        } else {
            Some(WireBound::from_f64_bound(r.replay_cost_s, false).map_err(serde::ser::Error::custom)?)
        };
        let v3_seal = if self.seal_version == 3 {
            self.query_seal.clone()
        } else {
            Self::compute_seal_v(
                3,
                &self.input_digest,
                &self.graph_digest,
                &self.previous_budget,
                &self.interrupted,
                self.start,
                self.target,
                self.offer_bits,
            )
        };
        let wire = TripRestartV3Wire {
            schema: TRIP_RESTART_V3_SCHEMA.to_owned(),
            input_digest: self.input_digest.clone(),
            graph_digest: self.graph_digest.clone(),
            previous_budget: self.previous_budget,
            interrupted: TripSolveResultV3Wire {
                trip_id: r.trip_id,
                domain: r.domain,
                status: r.status,
                lower,
                upper,
                env_lower,
                frontier_min,
                incumbent_path: r.incumbent_path.clone(),
                replay_cost,
                expansions: r.expansions,
                used_fifo_fast_path: r.used_fifo_fast_path,
            },
            start: self.start,
            target: self.target,
            offer_bits: self.offer_bits,
            query_seal: v3_seal,
        };
        wire.serialize(serializer)
    }
}

impl TryFrom<serde_json::Value> for TripRestart {
    type Error = String;
    fn try_from(val: serde_json::Value) -> Result<Self> {
        let obj = val
            .as_object()
            .ok_or("TripRestart JSON must be an object")?;
        if let Some(schema_val) = obj.get("schema") {
            let schema = schema_val
                .as_str()
                .ok_or("TripRestart schema must be string")?;
            require(
                schema == TRIP_RESTART_V3_SCHEMA,
                &format!("unsupported TripRestart schema: {schema}"),
            )?;
            if let Some(iw_obj) = obj.get("interrupted").and_then(|v| v.as_object()) {
                for (k, v) in iw_obj {
                    require(!v.is_null(), &format!("TripRestart v3 forbids null field: {k}"))?;
                }
            }
            let wire: TripRestartV3Wire =
                serde_json::from_value(val).map_err(|e| format!("TripRestart v3 parse: {e}"))?;
            let iw = wire.interrupted;
            require(
                !matches!(iw.lower, WireBound::UnboundedUpper | WireBound::Unreachable | WireBound::ArithFailure),
                "TripRestart v3 lower must be Finite",
            )?;
            require(
                !matches!(iw.env_lower, WireBound::UnboundedUpper | WireBound::Unreachable | WireBound::ArithFailure),
                "TripRestart v3 env_lower must be Finite",
            )?;
            let lower_s = iw.lower.to_f64_nonneg("lower")?;
            let upper_s = iw.upper.to_f64_nonneg("upper")?;
            let env_lower_s = iw.env_lower.to_f64_nonneg("env_lower")?;
            let frontier_min_s = iw.frontier_min.to_f64_nonneg("frontier_min")?;
            let replay_cost_s = match (iw.incumbent_path.is_empty(), iw.upper, iw.replay_cost) {
                (true, WireBound::UnboundedUpper, None) => f64::INFINITY,
                (false, WireBound::Finite { bits: ub }, Some(WireBound::Finite { bits: rb })) => {
                    require(ub == rb, "TripRestart v3 contradiction: upper != replay_cost")?;
                    f64::from_bits(rb)
                }
                _ => return Err("TripRestart v3 state contradiction between incumbent_path, upper, and replay_cost".into()),
            };
            let interrupted = TripSolveResult {
                trip_id: iw.trip_id,
                domain: iw.domain,
                status: iw.status,
                lower_s,
                upper_s,
                env_lower_s,
                frontier_min_s,
                incumbent_path: iw.incumbent_path,
                replay_cost_s,
                expansions: iw.expansions,
                used_fifo_fast_path: iw.used_fifo_fast_path,
            };
            Self::check_result_bounds_consistent(&interrupted)?;
            let tr = Self {
                input_digest: wire.input_digest,
                graph_digest: wire.graph_digest,
                previous_budget: wire.previous_budget,
                interrupted,
                start: wire.start,
                target: wire.target,
                offer_bits: wire.offer_bits,
                query_seal: wire.query_seal,
                seal_version: 3,
            };
            tr.verify_seal()?;
            return Ok(tr);
        }

        // Legacy v2 compatibility: strictly finite JSON numbers only (reject ambiguous null!).
        let raw: TripRestartV2Raw = serde_json::from_value(val).map_err(|e| {
            format!("TripRestart legacy v2 rejected (ambiguous null or malformed): {e}")
        })?;
        require(
            !raw.interrupted.incumbent_path.is_empty()
                && raw.interrupted.lower_s.is_finite()
                && raw.interrupted.upper_s.is_finite()
                && raw.interrupted.env_lower_s.is_finite()
                && raw.interrupted.frontier_min_s.is_finite()
                && raw.interrupted.replay_cost_s.is_finite(),
            "TripRestart legacy v2 requires strictly finite bounds and non-empty incumbent_path",
        )?;
        Self::check_result_bounds_consistent(&raw.interrupted)?;
        let tr = Self {
            input_digest: raw.input_digest,
            graph_digest: raw.graph_digest,
            previous_budget: raw.previous_budget,
            interrupted: raw.interrupted,
            start: raw.start,
            target: raw.target,
            offer_bits: raw.offer_bits,
            query_seal: raw.query_seal,
            seal_version: 2,
        };
        tr.verify_seal()?;
        Ok(tr)
    }
}

/// Reverse free-flow shortest-path remaining cost AFTER exiting cell `u` (`dist[target] = 0`)
/// together with next-hop pointer `next[u]` along the free-flow suffix to `target`.
/// Bound to the exact compiled graph digest and target cell.
#[derive(Clone, Debug)]
pub struct ReverseHFree {
    graph_digest: String,
    target: usize,
    dist: Vec<f64>,
    next: Vec<u32>,
}

impl ReverseHFree {
    pub fn graph_digest(&self) -> &str {
        &self.graph_digest
    }
    pub fn target(&self) -> usize {
        self.target
    }
    pub fn dist(&self) -> &[f64] {
        &self.dist
    }
    pub fn next(&self) -> &[u32] {
        &self.next
    }
}

#[derive(Clone, Copy, Debug)]
struct LabelNode {
    cell: u32,
    parent: u32,
    t_exit: f64,
}

/// Reusable per-thread scratch workspace (zero cross-trip heap reallocation on hot paths).
pub struct TdspScratch {
    dist: Vec<f64>,
    pred: Vec<u32>,
    seen: Vec<u32>,
    sid: u32,
    fheap: BinaryHeap<Reverse<(u64, u32)>>,
    aheap: BinaryHeap<Reverse<(u64, u64, u32)>>,
    arena: Vec<LabelNode>,
    latest: Vec<f64>,
    reverse: BinaryHeap<(u64, usize)>,
}

/// Binary search on the ordered encodings of finite nonnegative times.
/// The caller establishes that lo passes and the predicate is monotone.
fn last_true(lo: f64, hi: f64, probe: f64, passes: impl Fn(f64) -> bool) -> f64 {
    let mut a = lo.abs().to_bits();
    let mut b = hi.abs().to_bits();
    let p = probe.abs().to_bits();
    if passes(probe) {
        if p == b || !passes(f64::from_bits(p + 1)) {
            return probe.abs();
        }
        a = p + 1;
    } else {
        b = p - 1;
    }
    while a < b {
        let m = a + (b - a).div_ceil(2);
        if passes(f64::from_bits(m)) {
            a = m;
        } else {
            b = m - 1;
        }
    }
    f64::from_bits(a)
}

impl TdspScratch {
    pub fn new(n_cells: usize) -> Self {
        Self {
            dist: vec![0.0; n_cells],
            pred: vec![u32::MAX; n_cells],
            seen: vec![0; n_cells],
            sid: 0,
            fheap: BinaryHeap::new(),
            aheap: BinaryHeap::new(),
            arena: Vec::with_capacity(4096),
            latest: vec![f64::NEG_INFINITY; n_cells],
            reverse: BinaryHeap::new(),
        }
    }

    fn next_sid(&mut self) -> u32 {
        self.sid = self.sid.wrapping_add(1);
        if self.sid == 0 {
            self.seen.fill(0);
            self.sid = 1;
        }
        self.sid
    }
}

/// Merge overlapping/adjacent half-open closure intervals (`factor <= 0.0`) into sorted
/// disjoint `[a, b)` intervals for exact `O(log w)` fixed-point closure waiting.
fn merge_closure_intervals(raw: &[(f64, f64, f64)]) -> Vec<(f64, f64)> {
    let mut ivs: Vec<(f64, f64)> = raw
        .iter()
        .filter(|&&(a, b, f)| f <= 0.0 && a.is_finite() && b.is_finite() && a < b)
        .map(|&(a, b, _)| (a, b))
        .collect();
    if ivs.is_empty() {
        return ivs;
    }
    ivs.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(ivs.len());
    for (a, b) in ivs {
        if let Some(last) = out.last_mut() {
            if a <= last.1 {
                if b > last.1 {
                    last.1 = b;
                }
                continue;
            }
        }
        out.push((a, b));
    }
    out
}

#[inline]
fn next_down_pos(x: f64) -> f64 {
    if x.is_finite() && x > 0.0 {
        f64::from_bits(x.to_bits() - 1)
    } else {
        x
    }
}


/// Immutable compiled CSR + dense-delay + FIFO-envelope TDSP graph.
/// All internal and derived fields are private; updates go strictly through
/// `rebuild_from_expost`, which atomically replaces the whole generation on success.
pub struct CertifiedTdspGraph {
    n_cells: usize,
    fwd_offsets: Vec<u32>,
    fwd_edges: Vec<u32>,
    rev_offsets: Vec<u32>,
    rev_edges: Vec<u32>,
    car_free: Vec<f64>,
    min_free_s: f64,
    /// Merged disjoint half-open closures `[a, b)` per cell.
    closures: Vec<Vec<(f64, f64)>>,
    /// Index into `delay_rows` (or `u32::MAX` if cell has 0 delay across all 1440 bins).
    delay_row_idx: Vec<u32>,
    delay_rows: Vec<[f64; N_BINS]>,
    /// Index into `env_rows` (or `u32::MAX` if cell is verified FIFO across all 1440 bins).
    env_row_idx: Vec<u32>,
    env_rows: Vec<[f64; N_BINS]>,
    is_fifo_cell: Vec<bool>,
    all_fifo: bool,
    non_fifo_cell_count: usize,
    graph_digest: String,
    generation: u64,
}

impl CertifiedTdspGraph {
    pub fn from_expost(g: &ExPostGraph) -> Result<Self> {
        g.validate()?;
        let n = g.n_cells;
        let mut min_free_s = f64::INFINITY;
        for &f in &g.car_free {
            min_free_s = min_free_s.min(f);
        }

        // Build forward CSR.
        let mut fwd_offsets = Vec::with_capacity(n + 1);
        let mut fwd_edges = Vec::new();
        fwd_offsets.push(0);
        for row in &g.succ {
            fwd_edges.extend_from_slice(row);
            fwd_edges[fwd_offsets.last().copied().unwrap() as usize..].sort_unstable();
            fwd_offsets.push(fwd_edges.len() as u32);
        }

        // Build reverse CSR.
        let mut rev_deg = vec![0u32; n];
        for &v in &fwd_edges {
            rev_deg[v as usize] += 1;
        }
        let mut rev_offsets = Vec::with_capacity(n + 1);
        rev_offsets.push(0);
        for &d in &rev_deg {
            rev_offsets.push(rev_offsets.last().unwrap() + d);
        }
        let mut rev_edges = vec![0u32; fwd_edges.len()];
        let mut write_ptr = rev_offsets[..n].to_vec();
        for u in 0..n {
            let s = fwd_offsets[u] as usize;
            let e = fwd_offsets[u + 1] as usize;
            for &v in &fwd_edges[s..e] {
                let p = write_ptr[v as usize] as usize;
                rev_edges[p] = u as u32;
                write_ptr[v as usize] += 1;
            }
        }

        // Merge closure intervals per cell.
        let closures: Vec<Vec<(f64, f64)>> = g
            .windows
            .iter()
            .map(|ws| merge_closure_intervals(ws))
            .collect();

        // Build compact dense delay tables for cells with any positive delay.
        let mut has_delay = vec![false; n];
        for map in &g.bin_delays {
            for (&c, &d) in map {
                if d > 0.0 && (c as usize) < n {
                    has_delay[c as usize] = true;
                }
            }
        }
        let mut delay_row_idx = vec![u32::MAX; n];
        let mut delay_rows: Vec<[f64; N_BINS]> = Vec::new();
        for c in 0..n {
            if has_delay[c] {
                let idx = delay_rows.len() as u32;
                delay_row_idx[c] = idx;
                delay_rows.push([0.0; N_BINS]);
            }
        }
        for (b, map) in g.bin_delays.iter().enumerate() {
            for (&c, &d) in map {
                let ci = c as usize;
                if d > 0.0 && ci < n {
                    let ri = delay_row_idx[ci] as usize;
                    delay_rows[ri][b] = d;
                }
            }
        }

        // Identify exact non-FIFO cells and build pointwise FIFO lower envelope suffix tables.
        let mut is_fifo_cell = vec![true; n];
        let mut env_row_idx = vec![u32::MAX; n];
        let mut env_rows: Vec<[f64; N_BINS]> = Vec::new();
        let mut non_fifo_cell_count = 0usize;

        let mut tmp = Self {
            n_cells: n,
            fwd_offsets,
            fwd_edges,
            rev_offsets,
            rev_edges,
            car_free: g.car_free.clone(),
            min_free_s,
            closures,
            delay_row_idx,
            delay_rows,
            env_row_idx: Vec::new(),
            env_rows: Vec::new(),
            is_fifo_cell: Vec::new(),
            all_fifo: false,
            non_fifo_cell_count: 0,
            graph_digest: String::new(),
            generation: 1,
        };

        for c in 0..n {
            if tmp.delay_row_idx[c] == u32::MAX {
                let mut overflow_cell = false;
                for b in 0..N_BINS {
                    if !tmp.through_from_tin(c, (b as f64) * BIN_WIDTH_S).is_finite() {
                        overflow_cell = true;
                        break;
                    }
                }
                if !overflow_cell {
                    continue; // Zero delay + finite + monotone closures => guaranteed FIFO!
                }
                is_fifo_cell[c] = false;
                non_fifo_cell_count += 1;
                env_row_idx[c] = env_rows.len() as u32;
                env_rows.push([f64::INFINITY; N_BINS]);
                continue;
            }
            let ri = tmp.delay_row_idx[c] as usize;
            let row = &tmp.delay_rows[ri];
            let mut is_non_fifo = false;
            for b in 0..N_BINS {
                let tb = (b as f64) * BIN_WIDTH_S;
                if !tmp.through_from_tin(c, tb).is_finite() {
                    is_non_fifo = true;
                    break;
                }
                if b > 0 && row[b - 1] > row[b] {
                    let t_left = f64::from_bits(tb.to_bits() - 1);
                    let out_l = tmp.through_from_tin(c, t_left);
                    let out_r = tmp.through_from_tin(c, tb);
                    if !out_l.is_finite() || !out_r.is_finite() || out_l > out_r {
                        is_non_fifo = true;
                        break;
                    }
                }
            }
            if is_non_fifo {
                is_fifo_cell[c] = false;
                non_fifo_cell_count += 1;
                let mut suf = [f64::INFINITY; N_BINS];
                let mut run = f64::INFINITY;
                for b in (0..N_BINS).rev() {
                    let tb = (b as f64) * BIN_WIDTH_S;
                    let v = tmp.through_from_tin(c, tb);
                    if v < run {
                        run = v;
                    }
                    suf[b] = run;
                }
                let ei = env_rows.len() as u32;
                env_row_idx[c] = ei;
                env_rows.push(suf);
            }
        }
        tmp.env_row_idx = env_row_idx;
        tmp.env_rows = env_rows;
        tmp.is_fifo_cell = is_fifo_cell;
        tmp.non_fifo_cell_count = non_fifo_cell_count;
        tmp.all_fifo = non_fifo_cell_count == 0;
        tmp.graph_digest = tmp.compute_graph_digest();
        Ok(tmp)
    }

    fn compute_graph_digest(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"metroflow.tdsp.graph.v1\0");
        h.update((self.n_cells as u64).to_le_bytes());
        for arr in [
            &self.fwd_offsets,
            &self.fwd_edges,
            &self.rev_offsets,
            &self.rev_edges,
            &self.delay_row_idx,
            &self.env_row_idx,
        ] {
            h.update((arr.len() as u64).to_le_bytes());
            for &x in arr {
                h.update(x.to_le_bytes());
            }
        }
        for &f in &self.car_free {
            h.update(f.to_bits().to_le_bytes());
        }
        h.update(self.min_free_s.to_bits().to_le_bytes());
        for ivs in &self.closures {
            h.update((ivs.len() as u64).to_le_bytes());
            for &(a, b) in ivs {
                h.update(a.to_bits().to_le_bytes());
                h.update(b.to_bits().to_le_bytes());
            }
        }
        h.update((self.delay_rows.len() as u64).to_le_bytes());
        for row in &self.delay_rows {
            for &x in row {
                h.update(x.to_bits().to_le_bytes());
            }
        }
        h.update((self.env_rows.len() as u64).to_le_bytes());
        for row in &self.env_rows {
            for &x in row {
                h.update(x.to_bits().to_le_bytes());
            }
        }
        for &b in &self.is_fifo_cell {
            h.update([u8::from(b)]);
        }
        h.update([u8::from(self.all_fifo)]);
        h.update((self.non_fifo_cell_count as u64).to_le_bytes());
        format!("{:x}", h.finalize())
    }

    /// Atomically rebuild this compiled graph from a new `ExPostGraph`.
    /// On error, `self` (including all derived tables, digest, and generation) is preserved intact.
    pub fn rebuild_from_expost(&mut self, g: &ExPostGraph) -> Result<()> {
        let next_gen = self
            .generation
            .checked_add(1)
            .ok_or("graph generation overflow")?;
        let mut next = Self::from_expost(g)?;
        next.generation = next_gen;
        *self = next;
        Ok(())
    }

    pub fn n_cells(&self) -> usize {
        self.n_cells
    }
    pub fn all_fifo(&self) -> bool {
        self.all_fifo
    }
    pub fn non_fifo_cell_count(&self) -> usize {
        self.non_fifo_cell_count
    }
    pub fn is_fifo_cell(&self) -> &[bool] {
        &self.is_fifo_cell
    }
    pub fn car_free(&self) -> &[f64] {
        &self.car_free
    }
    pub fn min_free_s(&self) -> f64 {
        self.min_free_s
    }
    pub fn closures_for(&self, cell: usize) -> &[(f64, f64)] {
        &self.closures[cell]
    }
    pub fn fwd_offsets(&self) -> &[u32] {
        &self.fwd_offsets
    }
    pub fn fwd_edges(&self) -> &[u32] {
        &self.fwd_edges
    }
    pub fn rev_offsets(&self) -> &[u32] {
        &self.rev_offsets
    }
    pub fn rev_edges(&self) -> &[u32] {
        &self.rev_edges
    }
    pub fn graph_digest(&self) -> &str {
        &self.graph_digest
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }

    #[inline]
    pub fn fwd_neighbors(&self, u: usize) -> &[u32] {
        let s = self.fwd_offsets[u] as usize;
        let e = self.fwd_offsets[u + 1] as usize;
        &self.fwd_edges[s..e]
    }

    #[inline]
    pub fn rev_neighbors(&self, v: usize) -> &[u32] {
        let s = self.rev_offsets[v] as usize;
        let e = self.rev_offsets[v + 1] as usize;
        &self.rev_edges[s..e]
    }

    #[inline]
    pub fn open_exact(&self, c: usize, t: f64) -> f64 {
        if !t.is_finite() || t < 0.0 {
            return f64::NAN;
        }
        let ivs = &self.closures[c];
        if ivs.is_empty() {
            return t;
        }
        // Merged disjoint intervals: binary search for the unique interval with a <= t < b.
        let idx = ivs.partition_point(|&(a, _)| a <= t);
        if idx > 0 {
            let (_, b) = ivs[idx - 1];
            if t < b {
                return b;
            }
        }
        t
    }

    #[inline]
    pub fn delay_bin(&self, c: usize, b: usize) -> f64 {
        let ri = self.delay_row_idx[c];
        if ri == u32::MAX {
            0.0
        } else {
            self.delay_rows[ri as usize][b]
        }
    }

    /// Post-entry arrival map `F(t_in) = open(t_in + free + delay(bin(t_in)))`.
    /// Unconditionally monotone non-decreasing on every bin `t_in in [60*b, 60*(b+1))`
    /// even when the cell also has entry closures!
    #[inline]
    pub fn through_from_tin(&self, c: usize, t_in: f64) -> f64 {
        if !t_in.is_finite() || t_in < 0.0 {
            return f64::NAN;
        }
        let b = bin_index_clamped(t_in);
        let d = self.delay_bin(c, b);
        let a = t_in + self.car_free[c] + d;
        if !a.is_finite() {
            return f64::INFINITY;
        }
        self.open_exact(c, a)
    }

    #[inline]
    pub fn through(&self, c: usize, t: f64) -> f64 {
        if !t.is_finite() || t < 0.0 {
            return f64::NAN;
        }
        let t_in = self.open_exact(c, t);
        if !t_in.is_finite() {
            return t_in;
        }
        self.through_from_tin(c, t_in)
    }

    /// Sound monotone pointwise FIFO lower envelope `E_c(t) <= through(c, t)` factored
    /// through `t_in = open_exact(c, t)` and all subsequent bin starts.
    #[inline]
    pub fn through_env(&self, c: usize, t: f64) -> f64 {
        let t_in = self.open_exact(c, t);
        if !t_in.is_finite() {
            return t_in;
        }
        let cur = self.through_from_tin(c, t_in);
        let ei = self.env_row_idx[c];
        if ei == u32::MAX {
            return cur;
        }
        let suf = &self.env_rows[ei as usize];
        let b_lo = bin_index_clamped(t_in);
        if b_lo + 1 < N_BINS {
            cur.min(suf[b_lo + 1])
        } else {
            cur
        }
    }

    /// Last feasible post-wait entry. Ignoring whether an entry is open
    /// enlarges the preimage. Every actual request is <= its post-wait entry.
    pub fn backward_latest_entry(&self, w: usize, cap: f64, min: f64) -> f64 {
        if cap < min || !cap.is_finite() {
            return if cap < min { f64::NEG_INFINITY } else { cap };
        }
        let first = bin_index_clamped(min);
        let mut hi = cap;
        for bin in (first..=bin_index_clamped(cap)).rev() {
            let start = bin as f64 * BIN_WIDTH_S;
            let lo = min.max(start);
            let feasible = |t| self.through_from_tin(w, t) <= cap;
            if feasible(lo) {
                // A subtractive estimate is only a probe; both the point
                // and its successor must pass the exact boundary check.
                let guess = ((cap - self.delay_bin(w, bin)) - self.car_free[w]).clamp(lo, hi);
                return last_true(lo, hi, guess, feasible);
            }
            hi = start.next_down();
        }
        f64::NEG_INFINITY
    }

    /// A max-heap propagates latest exit times. Each inverse is nondecreasing
    /// in the cap and never increases it, so cycles cannot improve a settled
    /// label. This relaxes SimpleCell to walks and ignores entry closures.
    fn latest_exits(&self, q: TripQuery, upper: f64, scratch: &mut TdspScratch) {
        let cap = last_true(q.t0, f64::MAX, (q.t0 + upper).min(f64::MAX),
            |t| t - q.t0 <= upper);
        scratch.latest.fill(f64::NEG_INFINITY);
        scratch.latest[q.target] = cap;
        scratch.reverse.clear();
        scratch.reverse.push((cap.to_bits(), q.target));
        while let Some((bits, v)) = scratch.reverse.pop() {
            let limit = f64::from_bits(bits);
            if limit < scratch.latest[v] {
                continue;
            }
            let entry = self.backward_latest_entry(v, limit, q.t0);
            for &u in self.rev_neighbors(v) {
                let u = u as usize;
                if entry > scratch.latest[u] {
                    scratch.latest[u] = entry;
                    scratch.reverse.push((entry.to_bits(), u));
                }
            }
        }
    }


    pub fn replay_path(
        &self,
        path: &[usize],
        start: usize,
        target: usize,
        t0: f64,
        domain: PathDomain,
    ) -> Result<f64> {
        require(!path.is_empty(), "empty path")?;
        require(t0.is_finite() && t0 >= 0.0, "invalid offer time")?;
        require(start < self.n_cells && target < self.n_cells, "endpoint out of bounds")?;
        require(path.iter().all(|&c| c < self.n_cells), "cell out of bounds")?;
        require(path[0] == start, "path start mismatch")?;
        require(*path.last().unwrap() == target, "path target mismatch")?;
        if domain == PathDomain::SimpleCell {
            let mut seen = HashSet::with_capacity(path.len());
            for &c in path {
                require(seen.insert(c), "simple-cell path revisits cell")?;
            }
        }
        for w in path.windows(2) {
            require(
                self.fwd_neighbors(w[0]).binary_search(&(w[1] as u32)).is_ok(),
                "disallowed turn in path",
            )?;
        }
        let mut t = t0;
        for &c in path {
            t = self.through(c, t);
            require(t.is_finite(), "non-finite route time")?;
        }
        Ok((t - t0).max(0.0))
    }

    /// Reverse free-flow shortest-path remaining cost AFTER exiting cell `u` (`dist[target] = 0`)
    /// plus next-hop pointer `next[u]` along the free-flow shortest suffix to `target`.
    pub fn reverse_h_free_with_next(&self, target: usize) -> ReverseHFree {
        let mut h = vec![f64::INFINITY; self.n_cells];
        let mut next = vec![u32::MAX; self.n_cells];
        let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
        h[target] = 0.0;
        heap.push(Reverse((0.0_f64.to_bits(), target as u32)));
        while let Some(Reverse((bits, v))) = heap.pop() {
            let v = v as usize;
            let dv = f64::from_bits(bits);
            if dv > h[v] {
                continue;
            }
            let step = (self.car_free[v] + dv).min(f64::MAX); // infinity reserved for disconnected
            for &u_u32 in self.rev_neighbors(v) {
                let u = u_u32 as usize;
                if step < h[u] {
                    h[u] = step;
                    next[u] = v as u32;
                    heap.push(Reverse((step.to_bits(), u_u32)));
                }
            }
        }
        ReverseHFree {
            graph_digest: self.graph_digest.clone(),
            target,
            dist: h,
            next,
        }
    }

    /// Reverse free-flow shortest-path remaining cost AFTER exiting cell `u` (`h[target] = 0`).
    pub fn reverse_h_free(&self, target: usize) -> Vec<f64> {
        self.reverse_h_free_with_next(target).dist
    }

    /// Sound upper-bound tightening via 2-leg waypoints (`prefix(start->w) ++ free_suffix(w->target)`)
    /// strictly verified through `replay_path`. Finds legal scenic detours that arrive at a
    /// congested non-FIFO bottleneck right after its delay drop, without voluntary waiting.
    fn tighten_incumbent_via_waypoints(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h_free: &[f64],
        h_next: &[u32],
        env_lb: f64,
        best_u: &mut f64,
        best_path: &mut Vec<usize>,
        scratch: &mut TdspScratch,
    ) {
        let sid = scratch.next_sid();
        scratch.fheap.clear();
        let a0 = self.through(q.start, q.t0);
        if !a0.is_finite() {
            return;
        }
        scratch.dist[q.start] = a0;
        scratch.seen[q.start] = sid;
        scratch.pred[q.start] = u32::MAX;
        scratch.fheap.push(Reverse((a0.to_bits(), q.start as u32)));
        let cap_t = q.t0 + *best_u;
        while let Some(Reverse((bits, u_u32))) = scratch.fheap.pop() {
            let u = u_u32 as usize;
            let du = f64::from_bits(bits);
            if du > scratch.dist[u] || du >= cap_t {
                continue;
            }
            for &v_u32 in self.fwd_neighbors(u) {
                let v = v_u32 as usize;
                if !h_free[v].is_finite() {
                    continue;
                }
                let av = self.through(v, du);
                if !av.is_finite() || av >= cap_t {
                    continue;
                }
                if scratch.seen[v] != sid || av < scratch.dist[v] {
                    scratch.seen[v] = sid;
                    scratch.dist[v] = av;
                    scratch.pred[v] = u_u32;
                    scratch.fheap.push(Reverse((av.to_bits(), v_u32)));
                }
            }
        }

        // Collect candidate waypoints whose `dist[w] + h_free[w]` is near or above `t0 + env_lb`.
        let goal_t = q.t0 + env_lb;
        let mut cands: Vec<(f64, usize)> = Vec::new();
        for w in 0..self.n_cells {
            if scratch.seen[w] != sid || !h_free[w].is_finite() {
                continue;
            }
            let est = scratch.dist[w] + h_free[w];
            if est < q.t0 + *best_u {
                cands.push((est, w));
            }
        }
        if cands.is_empty() {
            return;
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        // Pick up to 64 candidates nearest to `goal_t` (both just below and just above `goal_t`)
        // plus 32 evenly spaced above `goal_t`, plus all direct predecessors of `target`.
        let pos = cands.partition_point(|&(est, _)| est < goal_t - 60.0);
        let mut pick: Vec<usize> = Vec::with_capacity(128);
        let lo = pos.saturating_sub(16);
        let hi = (pos + 64).min(cands.len());
        for &(_, w) in &cands[lo..hi] {
            pick.push(w);
        }
        if hi < cands.len() {
            let rem = cands.len() - hi;
            let stride = (rem / 32).max(1);
            for k in (hi..cands.len()).step_by(stride).take(32) {
                pick.push(cands[k].1);
            }
        }
        for &p in self.rev_neighbors(q.target) {
            if scratch.seen[p as usize] == sid {
                pick.push(p as usize);
            }
        }
        pick.sort_unstable();
        pick.dedup();

        let mut pref = Vec::new();
        let mut suf = Vec::new();
        for w in pick {
            // Reconstruct prefix start..=w
            pref.clear();
            let mut cur = w;
            let mut ok = true;
            while cur != q.start {
                pref.push(cur);
                let p = scratch.pred[cur] as usize;
                if p >= self.n_cells || pref.len() > self.n_cells {
                    ok = false;
                    break;
                }
                cur = p;
            }
            if !ok {
                continue;
            }
            pref.push(q.start);
            pref.reverse();

            // Reconstruct free-flow suffix w..=target (excluding w)
            suf.clear();
            cur = w;
            while cur != q.target {
                let nx = h_next[cur] as usize;
                if nx >= self.n_cells || suf.len() > self.n_cells {
                    ok = false;
                    break;
                }
                suf.push(nx);
                cur = nx;
            }
            if !ok {
                continue;
            }
            if domain == PathDomain::SimpleCell && pref.iter().any(|x| suf.contains(x)) {
                continue;
            }
            let mut t = scratch.dist[w];
            for &c in &suf {
                t = self.through(c, t);
                if !t.is_finite() {
                    break;
                }
            }
            if !t.is_finite() {
                continue;
            }
            let cost = (t - q.t0).max(0.0);
            if cost < *best_u {
                let mut full = Vec::with_capacity(pref.len() + suf.len());
                full.extend_from_slice(&pref);
                full.extend_from_slice(&suf);
                if let Ok(verified) = self.replay_path(&full, q.start, q.target, q.t0, domain) {
                    if verified < *best_u {
                        *best_u = verified;
                        *best_path = full;
                    }
                }
            }
        }
    }

    /// Single-label forward Dijkstra on a caller-supplied arrival function (`through` or `through_env`).
    fn forward_single_label(
        &self,
        start: usize,
        target: usize,
        t0: f64,
        h_free: &[f64],
        use_envelope: bool,
        scratch: &mut TdspScratch,
    ) -> Option<(f64, Vec<usize>)> {
        let sid = scratch.next_sid();
        scratch.fheap.clear();
        // Start cell is ALWAYS entered at fixed exact `t0` (never voluntary waiting before `start`),
        // so even the FIFO lower envelope MUST start from exact `a0 = self.through(start, t0)`!
        let a0 = self.through(start, t0);
        if !a0.is_finite() {
            return None;
        }
        scratch.dist[start] = a0;
        scratch.seen[start] = sid;
        scratch.pred[start] = u32::MAX;
        scratch.fheap.push(Reverse((a0.to_bits(), start as u32)));
        while let Some(Reverse((bits, u_u32))) = scratch.fheap.pop() {
            let u = u_u32 as usize;
            let du = f64::from_bits(bits);
            if du > scratch.dist[u] {
                continue;
            }
            if u == target {
                let mut path = vec![target];
                let mut cur = target;
                while cur != start {
                    let p = scratch.pred[cur] as usize;
                    if p >= self.n_cells || path.len() > self.n_cells {
                        return None;
                    }
                    path.push(p);
                    cur = p;
                }
                path.reverse();
                return Some(((du - t0).max(0.0), path));
            }
            for &v_u32 in self.fwd_neighbors(u) {
                let v = v_u32 as usize;
                if !h_free[v].is_finite() {
                    continue;
                }
                let av = if use_envelope {
                    self.through_env(v, du)
                } else {
                    self.through(v, du)
                };
                if !av.is_finite() {
                    continue;
                }
                if scratch.seen[v] != sid || av < scratch.dist[v] {
                    scratch.seen[v] = sid;
                    scratch.dist[v] = av;
                    scratch.pred[v] = u_u32;
                    scratch.fheap.push(Reverse((av.to_bits(), v_u32)));
                }
            }
        }
        None
    }

    fn reconstruct_arena_path(arena: &[LabelNode], mut idx: usize) -> Vec<usize> {
        let mut path = Vec::new();
        while idx != u32::MAX as usize {
            let node = arena[idx];
            path.push(node.cell as usize);
            idx = node.parent as usize;
        }
        path.reverse();
        path
    }

    fn path_contains_cell(arena: &[LabelNode], mut idx: usize, cell: u32) -> bool {
        while idx != u32::MAX as usize {
            let node = arena[idx];
            if node.cell == cell {
                return true;
            }
            idx = node.parent as usize;
        }
        false
    }

    /// Lower bounds to target ENTRY. Each tick is 2^-28 s. Below 2^20 s the
    /// rounding loss on an addition is at most 2^-33 s, so dropping a whole
    /// tick from each floored free time covers even a stalled addition.
    /// For later arrivals we clip the computed entry to 2^20 s. This is a
    /// bound on the calculation only, never a limit on legal travel time.
    fn entry_potential(&self, target: usize) -> Vec<f64> {
        const SCALE: f64 = (1u64 << 28) as f64;
        const CAP: u64 = 1 << 48;
        let mut ticks = vec![u64::MAX; self.n_cells];
        ticks[target] = 0;
        let mut queue = BinaryHeap::from([Reverse((0u64, target))]);
        while let Some(Reverse((d, v))) = queue.pop() {
            if d != ticks[v] {
                continue;
            }
            let cost = if v == target {
                0
            } else {
                ((self.car_free[v] * SCALE) as u64).saturating_sub(1).min(CAP)
            };
            let next = (d + cost).min(CAP);
            for &u in self.rev_neighbors(v) {
                let u = u as usize;
                if next < ticks[u] {
                    ticks[u] = next;
                    queue.push(Reverse((next, u)));
                }
            }
        }
        ticks.into_iter().map(|d| d.min(CAP) as f64 / SCALE).collect()
    }

    /// Reference search with prefix costs for non-FIFO graphs.
    pub fn solve_trip(
        &self,
        q: TripQuery,
        domain: PathDomain,
        _h_free: &[f64],
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        // A caller-provided table carries no graph or target identity. Only batch-local
        // tables may be reused for reachability across queries.
        require(q.target < self.n_cells, "invalid target")?;
        let h = self.reverse_h_free(q.target);
        self.solve_trip_inner(q, domain, &h, None, None, budget, scratch)
    }

    pub fn solve_trip_with_hfree(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h: &ReverseHFree,
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        require(q.target < self.n_cells, "invalid target")?;
        require(
            h.graph_digest == self.graph_digest,
            "stale or cross-generation ReverseHFree cache",
        )?;
        require(h.target == q.target, "ReverseHFree target mismatch")?;
        require(
            h.dist.len() == self.n_cells && h.next.len() == self.n_cells,
            "invalid ReverseHFree dimensions",
        )?;
        self.solve_trip_inner(q, domain, &h.dist, Some(&h.next), None, budget, scratch)
    }

    fn solve_trip_inner(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h_free: &[f64],
        h_next: Option<&[u32]>,
        potential: Option<&[f64]>,
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        require(q.start < self.n_cells && q.target < self.n_cells, "cell index out of range")?;
        require(scratch.dist.len() >= self.n_cells && h_free.len() == self.n_cells, "invalid scratch or distance dimensions")?;
        require(q.t0.is_finite() && q.t0 >= 0.0, "TripQuery t0 must be finite and >= 0")?;

        // 0. Trivial start == target: unique optimum under both SimpleCell and Walk (since time cannot decrease).
        if q.start == q.target {
            let cost = self.replay_path(&[q.start], q.start, q.target, q.t0, domain)?;
            return Ok(TripSolveResult {
                trip_id: q.trip_id,
                domain,
                status: SolveStatus::Exact,
                lower_s: cost,
                upper_s: cost,
                env_lower_s: cost,
                frontier_min_s: cost,
                incumbent_path: vec![q.start],
                replay_cost_s: cost,
                expansions: 1,
                used_fifo_fast_path: true,
            });
        }

        // 1. Static reachability check: unreachable NEVER coerced to 0!
        if !h_free[q.start].is_finite() {
            return Ok(TripSolveResult {
                trip_id: q.trip_id,
                domain,
                status: SolveStatus::Unreachable,
                lower_s: f64::INFINITY,
                upper_s: f64::INFINITY,
                env_lower_s: f64::INFINITY,
                frontier_min_s: f64::INFINITY,
                incumbent_path: Vec::new(),
                replay_cost_s: f64::INFINITY,
                expansions: 0,
                used_fifo_fast_path: false,
            });
        }

        // 2. Proven-FIFO global fast path: single-label Dijkstra is Exact.
        if self.all_fifo {
            let (_, path) = self
                .forward_single_label(q.start, q.target, q.t0, h_free, false, scratch)
                .ok_or("reachable trip overflowed finite f64 range (all_fifo)")?;
            let cost = self.replay_path(&path, q.start, q.target, q.t0, domain)?;
            return Ok(TripSolveResult {
                trip_id: q.trip_id,
                domain,
                status: SolveStatus::Exact,
                lower_s: cost,
                upper_s: cost,
                env_lower_s: cost,
                frontier_min_s: cost,
                incumbent_path: path,
                replay_cost_s: cost,
                expansions: 1,
                used_fifo_fast_path: true,
            });
        }

        // 3. Stage 2a: Start-cell lower bound + incumbent upper bound U.
        let a0 = self.through(q.start, q.t0);
        require(a0.is_finite(), "non-finite route time at start cell (overflow)")?;
        let (relaxed_cost, env_path) = self
            .forward_single_label(q.start, q.target, q.t0, h_free, true, scratch)
            .ok_or("reachable trip overflowed finite f64 range (envelope)")?;
        // Each relaxed cell is nondecreasing and never exits before entry.
        // Relaxed Dijkstra thus bounds every actual path by forward induction.
        let env_lb = if potential.is_some() && relaxed_cost.is_finite() {
            relaxed_cost
        } else {
            a0 - q.t0
        };
        let mut best_path: Vec<usize> = Vec::new();
        let mut best_u = f64::INFINITY;
        if let Ok(env_cost) = self.replay_path(&env_path, q.start, q.target, q.t0, domain) {
            if env_cost.is_finite() {
                best_u = env_cost;
                best_path = env_path;
            }
        }

        // Also seed incumbent from forward single-label Dijkstra on true `through`.
        if let Some((_, sl_path)) =
            self.forward_single_label(q.start, q.target, q.t0, h_free, false, scratch)
        {
            if let Ok(sl_cost) = self.replay_path(&sl_path, q.start, q.target, q.t0, domain) {
                if sl_cost < best_u {
                    best_u = sl_cost;
                    best_path = sl_path;
                }
            }
        }

        // Quick 1-hop splice polish on `base_path` using the single-label tree currently in `scratch`
        // (strictly verified by `replay_path`, tightens `U` before enumeration!).
        if !best_path.is_empty() {
            let cur_sid = scratch.sid;
            let base_path = best_path.clone();
            for j in 1..base_path.len() {
                let target_j = base_path[j];
                let prev_j = base_path[j - 1];
                for &i_u32 in self.rev_neighbors(target_j) {
                    let i = i_u32 as usize;
                    if i == prev_j || scratch.seen[i] != cur_sid || scratch.dist[i] >= q.t0 + best_u {
                        continue;
                    }
                    let mut cand_t = scratch.dist[i];
                    for &c in &base_path[j..] {
                        cand_t = self.through(c, cand_t);
                        if !cand_t.is_finite() {
                            break;
                        }
                    }
                    if !cand_t.is_finite() {
                        continue;
                    }
                    let cand_cost = (cand_t - q.t0).max(0.0);
                    if cand_cost < best_u {
                        // Reconstruct prefix ending at `i`.
                        let mut pref = vec![i];
                        let mut cur = i;
                        let mut ok = true;
                        while cur != q.start {
                            let p = scratch.pred[cur] as usize;
                            if p >= self.n_cells || pref.len() > self.n_cells {
                                ok = false;
                                break;
                            }
                            pref.push(p);
                            cur = p;
                        }
                        if !ok {
                            continue;
                        }
                        pref.reverse();
                        if domain == PathDomain::SimpleCell
                            && pref.iter().any(|x| base_path[j..].contains(x))
                        {
                            continue;
                        }
                        pref.extend_from_slice(&base_path[j..]);
                        if let Ok(verified) = self.replay_path(&pref, q.start, q.target, q.t0, domain) {
                            if verified < best_u {
                                best_u = verified;
                                best_path = pref;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // If a large non-FIFO gap remains (`best_u > env_lb + 1.0`) and free-flow next-hops are
        // available, tighten the legal upper bound `U` via 2-leg scenic detours verified by `replay_path`.
        if best_u > env_lb + 1.0 {
            if let Some(hn) = h_next {
                self.tighten_incumbent_via_waypoints(
                    q,
                    domain,
                    h_free,
                    hn,
                    env_lb,
                    &mut best_u,
                    &mut best_path,
                    scratch,
                );
            }
        }

        // Every legal extension has nondecreasing exit times, including rounded
        // zero-progress steps. Subtract the same offer in the same precision.
        let a0 = self.through(q.start, q.t0);
        let admissible_f = |u: usize, t: f64| {
            let prefix = t - q.t0;
            let Some(p) = potential else { return prefix };
            if u == q.target || t >= 1_048_576.0 {
                return prefix;
            }
            // Directed final addition of the exact dyadic lower distance.
            let entry = next_down_pos(t + p[u]).min(1_048_576.0).max(t);
            prefix.max(self.through_env(q.target, entry) - q.t0)
        };
        let started = Instant::now();
        scratch.arena.clear();
        scratch.aheap.clear();
        let mut walk_seen: HashSet<(u32, u64)> = HashSet::new();

        let reverse = potential.is_some() && best_u.is_finite() && env_lb < best_u;
        if reverse {
            self.latest_exits(q, best_u, scratch);
        }
        let f0 = admissible_f(q.start, a0).max(env_lb);
        let mut stop_reason = None;
        if f0 < best_u && budget.max_frontier == 0 {
            stop_reason = Some((SolveStatus::UnresolvedFrontierLimit, f0));
        }
        else if f0 < best_u && (!reverse || a0 <= scratch.latest[q.start]) {
            scratch.arena.push(LabelNode {
                cell: q.start as u32,
                parent: u32::MAX,
                t_exit: a0,
            });
            scratch.aheap.push(Reverse((f0.to_bits(), a0.to_bits(), 0)));
            if domain == PathDomain::Walk {
                walk_seen.insert((q.start as u32, a0.to_bits()));
            }
        }

        let mut expansions = 0usize;

        while let Some(Reverse((f_bits, _g_bits, node_idx))) = scratch.aheap.pop() {
            let f_val = f64::from_bits(f_bits);
            // Because min-heap pops smallest admissible bound, once f_val >= best_u,
            // NO remaining branch in the frontier can strictly improve `best_u`!
            if f_val >= best_u {
                scratch.aheap.clear();
                break;
            }
            if expansions >= budget.max_expansions {
                stop_reason = Some((SolveStatus::UnresolvedExpansionLimit, f_val));
                break;
            }
            if expansions & 1023 == 0
                && budget.max_time_ms > 0
                && started.elapsed().as_millis() as u64 >= budget.max_time_ms
            {
                stop_reason = Some((SolveStatus::UnresolvedTimeLimit, f_val));
                break;
            }
            expansions += 1;

            let node = scratch.arena[node_idx as usize];
            let u = node.cell as usize;
            let t_u = node.t_exit;

            if u == q.target {
                let path = Self::reconstruct_arena_path(&scratch.arena, node_idx as usize);
                let verified = self.replay_path(&path, q.start, q.target, q.t0, domain)?;
                if verified < best_u {
                    best_u = verified;
                    best_path = path;
                }
                continue;
            }


            for &v_u32 in self.fwd_neighbors(u) {
                let v = v_u32 as usize;
                if domain == PathDomain::SimpleCell
                    && Self::path_contains_cell(&scratch.arena, node_idx as usize, v_u32) {
                    continue;
                }
                let tv = self.through(v, t_u);
                if !tv.is_finite() || (reverse && tv > scratch.latest[v]) {
                    continue;
                }
                let fv = admissible_f(v, tv);
                if fv >= best_u {
                    continue;
                }
                if domain == PathDomain::Walk && !walk_seen.insert((v_u32, tv.to_bits())) {
                    continue;
                }
                if scratch.aheap.len() >= budget.max_frontier || scratch.arena.len() >= u32::MAX as usize {
                    // Soundness: this unpushed child has admissible lower bound `fv`, and any
                    // remaining heap top has `top_f`, so `min(f_val, fv, top_f)` covers ALL unexplored branches!
                    let top_f = scratch
                        .aheap
                        .peek()
                        .map(|r| f64::from_bits(r.0 .0))
                        .unwrap_or(best_u);
                    let safe_f = f_val.min(fv).min(top_f);
                    stop_reason = Some((SolveStatus::UnresolvedFrontierLimit, safe_f));
                    break;
                }
                let child_idx = scratch.arena.len() as u32;
                scratch.arena.push(LabelNode {
                    cell: v_u32,
                    parent: node_idx,
                    t_exit: tv,
                });
                scratch.aheap.push(Reverse((fv.to_bits(), tv.to_bits(), child_idx)));
            }
            if stop_reason.is_some() {
                break;
            }
        }

        // Verify final incumbent replay unconditionally when a candidate path was found.
        if best_path.is_empty() {
            return match stop_reason {
                None => Err("reachable trip overflowed finite f64 range (no finite path)".into()),
                Some((st, frontier_f)) => {
                    let safe_l = next_down_pos(env_lb.max(frontier_f));
                    Ok(TripSolveResult {
                        trip_id: q.trip_id,
                        domain,
                        status: st,
                        lower_s: safe_l,
                        upper_s: f64::INFINITY,
                        env_lower_s: env_lb,
                        frontier_min_s: frontier_f,
                        incumbent_path: Vec::new(),
                        replay_cost_s: f64::INFINITY,
                        expansions,
                        used_fifo_fast_path: false,
                    })
                }
            };
        }
        let final_replay = self.replay_path(&best_path, q.start, q.target, q.t0, domain)?;
        best_u = final_replay;

        match stop_reason {
            None => Ok(TripSolveResult {
                trip_id: q.trip_id,
                domain,
                status: SolveStatus::Exact,
                lower_s: best_u,
                upper_s: best_u,
                env_lower_s: env_lb.min(best_u),
                frontier_min_s: best_u,
                incumbent_path: best_path,
                replay_cost_s: best_u,
                expansions,
                used_fifo_fast_path: false,
            }),
            Some((st, frontier_f)) => {
                // Sound lower bound: max(L_env, min(U, frontier_f)), stepped down 1 ULP.
                let safe_l = next_down_pos(env_lb.max(frontier_f.min(best_u)).min(best_u));
                Ok(TripSolveResult {
                    trip_id: q.trip_id,
                    domain,
                    status: st,
                    lower_s: safe_l,
                    upper_s: best_u,
                    env_lower_s: env_lb.min(best_u),
                    frontier_min_s: frontier_f.min(best_u),
                    incumbent_path: best_path,
                    replay_cost_s: best_u,
                    expansions,
                    used_fifo_fast_path: false,
                })
            }
        }
    }

    /// Parallel destination-grouped batch solver with per-thread reusable scratch and
    /// deterministic `trip_id`-sorted merge.
    pub fn solve_batch(
        &self,
        queries: &[TripQuery],
        domain: PathDomain,
        budget: SolveBudget,
    ) -> Result<Vec<TripSolveResult>> {
        let mut by_target: HashMap<usize, Vec<TripQuery>> = HashMap::new();
        let mut ids = HashSet::with_capacity(queries.len());
        for &q in queries {
            require(q.target < self.n_cells && q.start < self.n_cells, "invalid batch endpoint")?;
            require(ids.insert(q.trip_id), "duplicate trip ID")?;
            by_target.entry(q.target).or_default().push(q);
        }
        let mut groups: Vec<(usize, Vec<TripQuery>)> = by_target.into_iter().collect();
        groups.sort_unstable_by_key(|(t, _)| *t);

        let n_cells = self.n_cells;
        let nested: Result<Vec<Vec<TripSolveResult>>> = groups
            .par_iter()
            .map_init(
                || TdspScratch::new(n_cells),
                |scratch, (target, qs)| {
                    let h = self.reverse_h_free_with_next(*target);
                    let potential = self.entry_potential(*target);
                    let mut out = Vec::with_capacity(qs.len());
                    for &q in qs {
                        out.push(self.solve_trip_inner(
                            q, domain, &h.dist, Some(&h.next), Some(&potential), budget, scratch,
                        )?);
                    }
                    Ok(out)
                },
            )
            .collect();

        let mut flat: Vec<TripSolveResult> = nested?.into_iter().flatten().collect();
        flat.sort_unstable_by_key(|r| r.trip_id);
        Ok(flat)
    }
}
