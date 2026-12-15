//! C02 Certified Non-FIFO Ex-Post Time-Dependent Shortest-Path (TDSP) Engine.
//!
//! Implements the R01–R04 specification:
//! - Contiguous CSR forward & reverse graphs + dense delay tables for delayed cells
//! - Exact fixed-point closure wait over merged disjoint half-open windows (`>= 33` overlaps safe)
//! - Proven-FIFO fast path (single-label Dijkstra ONLY when all active cells are verified FIFO)
//! - Sound global lower bound via pointwise FIFO lower envelope (`+-1 ULP` boundary guard)
//! - Lossless backward supremum pruning `psi_w(T)`
//! - Exact multi-label A* branch-and-bound for both `SimpleCell` and `Walk` domains
//! - Sound anytime `[L, U]` brackets under step/frontier/time budgets (`Unresolved` never coerced to `Exact`)
//! - Destination-grouped `h_free` cache + Rayon thread-local reusable scratch + deterministic `trip_id` merge.

use crate::q10_theory::{bin_index_clamped, ExPostGraph, PathDomain, BIN_WIDTH_S, N_BINS};
use crate::{require, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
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

#[derive(Clone, Copy, Debug)]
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

/// Reverse free-flow shortest-path remaining cost AFTER exiting cell `u` (`dist[target] = 0`)
/// together with next-hop pointer `next[u]` along the free-flow suffix to `target`.
#[derive(Clone, Debug)]
pub struct ReverseHFree {
    pub dist: Vec<f64>,
    pub next: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct LabelNode {
    cell: u32,
    parent: u32,
    t_exit: f64,
    depth: u32,
}

/// Reusable per-thread scratch workspace (zero cross-trip heap reallocation on hot paths).
pub struct TdspScratch {
    dist: Vec<f64>,
    pred: Vec<u32>,
    seen: Vec<u32>,
    sid: u32,
    latest: Vec<f64>,
    latest_seen: Vec<u32>,
    lsid: u32,
    bheap: BinaryHeap<(u64, u32)>,
    fheap: BinaryHeap<Reverse<(u64, u32)>>,
    aheap: BinaryHeap<Reverse<(u64, u64, u32)>>,
    arena: Vec<LabelNode>,
}

impl TdspScratch {
    pub fn new(n_cells: usize) -> Self {
        Self {
            dist: vec![0.0; n_cells],
            pred: vec![u32::MAX; n_cells],
            seen: vec![0; n_cells],
            sid: 0,
            latest: vec![0.0; n_cells],
            latest_seen: vec![0; n_cells],
            lsid: 0,
            bheap: BinaryHeap::new(),
            fheap: BinaryHeap::new(),
            aheap: BinaryHeap::new(),
            arena: Vec::with_capacity(4096),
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

    fn next_lsid(&mut self) -> u32 {
        self.lsid = self.lsid.wrapping_add(1);
        if self.lsid == 0 {
            self.latest_seen.fill(0);
            self.lsid = 1;
        }
        self.lsid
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

#[inline]
fn next_up_nonneg(x: f64) -> f64 {
    if x.is_finite() && x >= 0.0 {
        f64::from_bits(x.to_bits() + 1)
    } else {
        x
    }
}

/// Compiled CSR + dense-delay + FIFO-envelope TDSP graph.
pub struct CertifiedTdspGraph {
    pub n_cells: usize,
    pub fwd_offsets: Vec<u32>,
    pub fwd_edges: Vec<u32>,
    pub rev_offsets: Vec<u32>,
    pub rev_edges: Vec<u32>,
    pub car_free: Vec<f64>,
    pub min_free_s: f64,
    /// Merged disjoint half-open closures `[a, b)` per cell.
    pub closures: Vec<Vec<(f64, f64)>>,
    /// Index into `delay_rows` (or `u32::MAX` if cell has 0 delay across all 1440 bins).
    delay_row_idx: Vec<u32>,
    delay_rows: Vec<[f64; N_BINS]>,
    /// Index into `env_rows` (or `u32::MAX` if cell is verified FIFO across all 1440 bins).
    env_row_idx: Vec<u32>,
    env_rows: Vec<[f64; N_BINS]>,
    pub is_fifo_cell: Vec<bool>,
    pub all_fifo: bool,
    pub non_fifo_cell_count: usize,
}

impl CertifiedTdspGraph {
    pub fn from_expost(g: &ExPostGraph) -> Result<Self> {
        let n = g.n_cells;
        require(n > 0, "empty graph")?;
        let mut min_free_s = f64::INFINITY;
        for &f in &g.car_free {
            require(f.is_finite() && f > 0.0, "all cells must have finite positive free time")?;
            min_free_s = min_free_s.min(f);
        }

        // Build forward CSR.
        let mut fwd_offsets = Vec::with_capacity(n + 1);
        let mut fwd_edges = Vec::new();
        fwd_offsets.push(0);
        for row in &g.succ {
            fwd_edges.extend_from_slice(row);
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
        };

        for c in 0..n {
            if tmp.delay_row_idx[c] == u32::MAX {
                continue; // Zero delay + monotone closures => guaranteed FIFO!
            }
            let ri = tmp.delay_row_idx[c] as usize;
            let row = &tmp.delay_rows[ri];
            let mut is_non_fifo = false;
            for b in 1..N_BINS {
                if row[b - 1] > row[b] {
                    let tb = (b as f64) * BIN_WIDTH_S;
                    let t_left = f64::from_bits(tb.to_bits() - 1);
                    if tmp.through_from_tin(c, t_left) > tmp.through_from_tin(c, tb) {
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
        Ok(tmp)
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
        let ivs = &self.closures[c];
        if ivs.is_empty() || !t.is_finite() {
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
        let b = bin_index_clamped(t_in);
        let d = self.delay_bin(c, b);
        let a = t_in + self.car_free[c] + d;
        self.open_exact(c, a)
    }

    #[inline]
    pub fn through(&self, c: usize, t: f64) -> f64 {
        let t_in = self.open_exact(c, t);
        self.through_from_tin(c, t_in)
    }

    /// Sound monotone pointwise FIFO lower envelope `E_c(t) <= through(c, t)` factored
    /// through `t_in = open_exact(c, t)` with `+-1 ULP` boundary guard across `60*k`.
    #[inline]
    pub fn through_env(&self, c: usize, t: f64) -> f64 {
        let t_in = self.open_exact(c, t);
        let cur = self.through_from_tin(c, t_in);
        let ei = self.env_row_idx[c];
        if ei == u32::MAX {
            return cur;
        }
        let suf = &self.env_rows[ei as usize];
        let b_lo = bin_index_clamped(t_in);
        let t_hi = next_up_nonneg(t_in);
        let b_hi = bin_index_clamped(t_hi);
        let mut lb = cur;
        if b_lo + 1 < N_BINS {
            lb = lb.min(suf[b_lo + 1]);
        }
        if b_hi < N_BINS && b_hi > b_lo {
            lb = lb.min(suf[b_hi]);
        }
        next_down_pos(lb)
    }

    /// Conservative sound upper bound on `psi_w(T) = sup { tau : through(w, tau) <= T }`,
    /// factored through `t_in = open_exact(w, tau) >= tau` so entry closures crossing
    /// bin boundaries never cause unsound pruning.
    #[inline]
    pub fn backward_latest_entry(&self, w: usize, t_cap: f64, t_min: f64) -> f64 {
        if !t_cap.is_finite() {
            return f64::INFINITY;
        }
        let free = self.car_free[w];
        let max_possible = t_cap - free;
        let t_in_min = self.open_exact(w, t_min);
        if max_possible < t_in_min {
            return f64::NEG_INFINITY;
        }
        let b_top = bin_index_clamped(max_possible);
        let b_min = bin_index_clamped(t_in_min);
        if self.delay_row_idx[w] == u32::MAX {
            if self.through_from_tin(w, t_in_min) > t_cap {
                return f64::NEG_INFINITY;
            }
            return next_up_nonneg(next_up_nonneg(max_possible));
        }
        // `through_from_tin(w, u)` is unconditionally monotone on every bin `[60*b, 60*(b+1))`.
        let mut b = b_top;
        loop {
            let b_start = (b as f64) * BIN_WIDTH_S;
            let probe = b_start.max(t_in_min);
            if self.through_from_tin(w, probe) <= t_cap {
                let d = self.delay_bin(w, b);
                let raw_hi = t_cap - free - d;
                let bin_upper = if b + 1 < N_BINS {
                    ((b + 1) as f64) * BIN_WIDTH_S
                } else {
                    f64::INFINITY
                };
                let hi = raw_hi.min(bin_upper);
                if hi >= t_in_min {
                    return next_up_nonneg(next_up_nonneg(hi));
                }
            }
            if b == b_min {
                break;
            }
            b -= 1;
        }
        f64::NEG_INFINITY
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
            require(c < self.n_cells, "cell out of bounds")?;
            t = self.through(c, t);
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
            let step = self.car_free[v] + dv;
            for &u_u32 in self.rev_neighbors(v) {
                let u = u_u32 as usize;
                if step < h[u] {
                    h[u] = step;
                    next[u] = v as u32;
                    heap.push(Reverse((step.to_bits(), u_u32)));
                }
            }
        }
        ReverseHFree { dist: h, next }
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
                if av >= cap_t {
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
            }
            let cost = (t - q.t0).max(0.0);
            if cost + 1e-12 < *best_u {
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

    /// Computes lossless backward latest-exit table `latest[u]` for arrival cap `t_cap = next_up(t0 + U)`.
    /// Also returns whether EVERY cell in the pruned active subgraph is verified FIFO.
    fn backward_prune(
        &self,
        target: usize,
        t_cap: f64,
        t_min: f64,
        h_free: &[f64],
        scratch: &mut TdspScratch,
    ) -> (u32, bool) {
        let lsid = scratch.next_lsid();
        scratch.bheap.clear();
        let cap_hi = next_up_nonneg(next_up_nonneg(t_cap));
        let lat_tgt = self.backward_latest_entry(target, cap_hi, t_min);
        if !lat_tgt.is_finite() || lat_tgt < t_min {
            return (lsid, false);
        }
        // `latest[v]` stores the latest EXIT time from `v` that can still reach `target` at <= `cap_hi`.
        // For `target` itself, exit is `<= cap_hi`; for predecessors `u -> v`, `exit(u) <= latest_entry(v)`.
        scratch.latest[target] = cap_hi;
        scratch.latest_seen[target] = lsid;
        scratch.bheap.push((cap_hi.to_bits(), target as u32));
        let mut active_all_fifo = self.is_fifo_cell[target];

        while let Some((bits, v_u32)) = scratch.bheap.pop() {
            let v = v_u32 as usize;
            let lv = f64::from_bits(bits);
            if lv < scratch.latest[v] {
                continue;
            }
            if !self.is_fifo_cell[v] {
                active_all_fifo = false;
            }
            let entry_v = self.backward_latest_entry(v, lv, t_min);
            if !entry_v.is_finite() || entry_v < t_min {
                continue;
            }
            for &u_u32 in self.rev_neighbors(v) {
                let u = u_u32 as usize;
                if !h_free[u].is_finite() {
                    continue;
                }
                if scratch.latest_seen[u] != lsid || entry_v > scratch.latest[u] {
                    scratch.latest_seen[u] = lsid;
                    scratch.latest[u] = entry_v;
                    scratch.bheap.push((entry_v.to_bits(), u_u32));
                }
            }
        }
        (lsid, active_all_fifo)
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

    /// Certified non-FIFO solver for one trip under `domain` (`SimpleCell` or `Walk`).
    pub fn solve_trip(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h_free: &[f64],
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        self.solve_trip_inner(q, domain, h_free, None, budget, scratch)
    }

    pub fn solve_trip_with_hfree(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h: &ReverseHFree,
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        self.solve_trip_inner(q, domain, &h.dist, Some(&h.next), budget, scratch)
    }

    fn solve_trip_inner(
        &self,
        q: TripQuery,
        domain: PathDomain,
        h_free: &[f64],
        h_next: Option<&[u32]>,
        budget: SolveBudget,
        scratch: &mut TdspScratch,
    ) -> Result<TripSolveResult> {
        require(q.start < self.n_cells && q.target < self.n_cells, "cell index out of range")?;
        require(q.t0.is_finite() && q.t0 >= 0.0, "TripQuery t0 must be finite and >= 0")?;

        // 0. Trivial start == target: unique optimum under both SimpleCell and Walk (since delta > 0).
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
                .ok_or("reachable trip failed FIFO Dijkstra")?;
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

        // 3. Stage 2a: Sound global lower bound via FIFO lower envelope + incumbent upper bound U.
        let (env_lb_raw, env_path) = self
            .forward_single_label(q.start, q.target, q.t0, h_free, true, scratch)
            .ok_or("reachable trip failed envelope Dijkstra")?;
        let env_lb = next_down_pos(env_lb_raw.max(0.0));
        let mut best_path = env_path;
        let mut best_u = self.replay_path(&best_path, q.start, q.target, q.t0, domain)?;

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
        // (strictly verified by `replay_path`, tightens `U` before backward pruning!).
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
                }
                let cand_cost = (cand_t - q.t0).max(0.0);
                if cand_cost + 1e-12 < best_u {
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

        // 4. Stage 2b: Lossless backward supremum pruning for arrival cap `q.t0 + best_u`.
        let a0 = self.through(q.start, q.t0);
        let (lsid, active_all_fifo) =
            self.backward_prune(q.target, q.t0 + best_u, q.t0, h_free, scratch);

        // If every cell in the pruned active corridor is verified FIFO, single-label Dijkstra
        // restricted to the corridor is 100% proven Exact!
        if active_all_fifo {
            let sid = scratch.next_sid();
            scratch.fheap.clear();
            scratch.dist[q.start] = a0;
            scratch.seen[q.start] = sid;
            scratch.pred[q.start] = u32::MAX;
            scratch.fheap.push(Reverse((a0.to_bits(), q.start as u32)));
            while let Some(Reverse((bits, u_u32))) = scratch.fheap.pop() {
                let u = u_u32 as usize;
                let du = f64::from_bits(bits);
                if du > scratch.dist[u] {
                    continue;
                }
                if u == q.target {
                    let mut p = vec![q.target];
                    let mut cur = q.target;
                    while cur != q.start {
                        let pr = scratch.pred[cur] as usize;
                        p.push(pr);
                        cur = pr;
                    }
                    p.reverse();
                    if let Ok(c) = self.replay_path(&p, q.start, q.target, q.t0, domain) {
                        if c <= best_u {
                            best_u = c;
                            best_path = p;
                        }
                    }
                    break;
                }
                for &v_u32 in self.fwd_neighbors(u) {
                    let v = v_u32 as usize;
                    if scratch.latest_seen[v] != lsid {
                        continue;
                    }
                    let av = self.through(v, du);
                    if av > scratch.latest[v] {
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
            return Ok(TripSolveResult {
                trip_id: q.trip_id,
                domain,
                status: SolveStatus::Exact,
                lower_s: best_u,
                upper_s: best_u,
                env_lower_s: env_lb.min(best_u),
                frontier_min_s: best_u,
                incumbent_path: best_path,
                replay_cost_s: best_u,
                expansions: 1,
                used_fifo_fast_path: true,
            });
        }

        // 5. Stage 2c: Exact Multi-Label A* Branch-and-Bound with Sound Anytime Bounds.
        // Admissible O(1) target-envelope heuristic: any path exiting `u != target` at `t_u`
        // enters `target` at >= `t_u + (h_free[u] - car_free[target])`, and therefore exits `target`
        // at >= `through_env(target, t_in_lb)` because `through_env` is monotone and <= `through`.
        let tgt_free = self.car_free[q.target];
        let admissible_f = |u: usize, t_u: f64| -> f64 {
            let g = (t_u - q.t0).max(0.0);
            let f_free = next_down_pos(g + h_free[u]);
            if u == q.target {
                return g;
            }
            let pre_tgt = (h_free[u] - tgt_free).max(0.0);
            let t_in_lb = next_down_pos(t_u + pre_tgt);
            let exit_lb = self.through_env(q.target, t_in_lb);
            let f_tgt = next_down_pos((exit_lb - q.t0).max(0.0));
            f_free.max(f_tgt)
        };

        let started = Instant::now();
        scratch.arena.clear();
        scratch.aheap.clear();
        let mut walk_seen: HashSet<(u32, u64)> = HashSet::new();

        let f0 = admissible_f(q.start, a0);
        if f0 < best_u && scratch.latest_seen[q.start] == lsid && a0 <= scratch.latest[q.start] {
            scratch.arena.push(LabelNode {
                cell: q.start as u32,
                parent: u32::MAX,
                t_exit: a0,
                depth: 1,
            });
            scratch.aheap.push(Reverse((f0.to_bits(), a0.to_bits(), 0)));
            if domain == PathDomain::Walk {
                walk_seen.insert((q.start as u32, a0.to_bits()));
            }
        }

        let mut expansions = 0usize;
        let mut stop_reason: Option<(SolveStatus, f64)> = None;

        while let Some(Reverse((f_bits, _g_bits, node_idx))) = scratch.aheap.pop() {
            let f_val = f64::from_bits(f_bits);
            // Because min-heap pops smallest admissible f = g + h_free, once f_val >= best_u,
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
            if scratch.latest_seen[u] != lsid || t_u > scratch.latest[u] {
                continue;
            }

            if u == q.target {
                let path = Self::reconstruct_arena_path(&scratch.arena, node_idx as usize);
                let verified = self.replay_path(&path, q.start, q.target, q.t0, domain)?;
                if verified < best_u {
                    best_u = verified;
                    best_path = path;
                }
                continue;
            }

            let walk_depth_cap = ((best_u / self.min_free_s).floor() as u32).saturating_add(1);

            for &v_u32 in self.fwd_neighbors(u) {
                let v = v_u32 as usize;
                if scratch.latest_seen[v] != lsid {
                    continue;
                }
                match domain {
                    PathDomain::SimpleCell => {
                        if Self::path_contains_cell(&scratch.arena, node_idx as usize, v_u32) {
                            continue;
                        }
                    }
                    PathDomain::Walk => {
                        if node.depth >= walk_depth_cap {
                            continue;
                        }
                    }
                }
                let tv = self.through(v, t_u);
                if tv > scratch.latest[v] {
                    continue;
                }
                let fv = admissible_f(v, tv);
                if fv >= best_u {
                    continue;
                }
                if domain == PathDomain::Walk && !walk_seen.insert((v_u32, tv.to_bits())) {
                    continue;
                }
                if scratch.aheap.len() >= budget.max_frontier {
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
                    depth: node.depth + 1,
                });
                scratch.aheap.push(Reverse((fv.to_bits(), tv.to_bits(), child_idx)));
            }
            if stop_reason.is_some() {
                break;
            }
        }

        // Verify final incumbent replay unconditionally.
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
        for &q in queries {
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
                    let mut out = Vec::with_capacity(qs.len());
                    for &q in qs {
                        out.push(self.solve_trip_with_hfree(q, domain, &h, budget, scratch)?);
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
