//! Causal active-cycle integer pigeonhole clearance guard (`CycleGuard::Causal`).
//!
//! Uses a static topological SCC filter (`TopoSCC`) cached once per `(road, routes, ext)`
//! and a step-local, lazily built resident-in-`TopoSCC` active-turn graph on `CgScratch`:
//! - Acyclic cells exit in O(1) without touching queues or allocations.
//! - Vehicles sitting outside a cyclic `TopoSCC` `T` (e.g., on upstream feeders) NEVER
//!   register future turns inside `T`, preventing phantom reservation holds on empty rings.
//! - Because SCCs are convex under path progression, walking a resident's remaining turns
//!   stops as soon as a path leaves `T`.
//! - Candidate admissions/moves into `j in T` are evaluated in `G_avoid = ActiveTurns'(T) \ {avoid}`
//!   (where `avoid = from` if `from in T`), so internal moves along any simple cycle exit
//!   immediately and preserve `E_int[i] + E_int[j]`.
//! - Holds (reason 6) fire only when some directed cycle `C` in `S_avoid = SCC_{G_avoid}(j)`
//!   has `sum_{w in C} (E'_int[w] - (Fmax(S_avoid) - 1)) <= 0`, detected exactly via
//!   integer Frontier Bellman-Ford with edge weight `W(u -> v) = (|S_avoid| + 1) * delta[v] - 1`.

use super::*;

#[inline]
pub(super) fn cg_storage_int(road: &V1Road, scale: f64, law: QimLaw, cell: usize) -> i64 {
    if law == QimLaw::PointQueue {
        return i64::MAX / 4;
    }
    ((road.groups[cell][4] * scale) + QIM_SPACE_EPS).floor() as i64
}

#[inline]
pub(super) fn cg_fp_int(road: &V1Road, ext: &[(Vec<usize>, usize)], a: &QimAtom) -> (usize, i64) {
    let k = road.qim_class(ext, a);
    let fp = (a.mass * road.classes[k][12]).round() as i64;
    (k.min(2), fp.max(0))
}

#[inline]
pub(super) fn cg_class_fp_int(road: &V1Road, k: usize) -> i64 {
    road.classes[k][12].round() as i64
}

#[inline]
pub(super) fn note_hold(s: &mut QimRoadState, from: Option<usize>, j: usize, now: f64) {
    if let Some(i) = from {
        s.cg_holds[0] += 1;
        if s.cells[i].cg_road_held_since.is_nan() {
            s.cells[i].cg_road_held_since = now;
        }
    } else {
        s.cg_holds[1] += 1;
        if s.cells[j].cg_src_held_since.is_nan() {
            s.cells[j].cg_src_held_since = now;
        }
    }
}

#[inline]
fn adj_add(
    adj_out: &mut [Vec<(u32, [u32; 3])>],
    adj_in: &mut [Vec<(u32, u32)>],
    u: usize,
    v: u32,
    k: usize,
) {
    let out = &mut adj_out[u];
    match out.binary_search_by_key(&v, |x| x.0) {
        Ok(idx) => out[idx].1[k] += 1,
        Err(idx) => {
            let mut cnt = [0u32; 3];
            cnt[k] = 1;
            out.insert(idx, (v, cnt));
        }
    }
    let inc = &mut adj_in[v as usize];
    let uu = u as u32;
    match inc.binary_search_by_key(&uu, |x| x.0) {
        Ok(idx) => inc[idx].1 += 1,
        Err(idx) => inc.insert(idx, (uu, 1)),
    }
}

#[inline]
fn adj_sub(
    adj_out: &mut [Vec<(u32, [u32; 3])>],
    adj_in: &mut [Vec<(u32, u32)>],
    u: usize,
    v: u32,
    k: usize,
) {
    let out = &mut adj_out[u];
    if let Ok(idx) = out.binary_search_by_key(&v, |x| x.0) {
        debug_assert!(out[idx].1[k] > 0);
        out[idx].1[k] -= 1;
        if out[idx].1 == [0, 0, 0] {
            out.remove(idx);
        }
    }
    let inc = &mut adj_in[v as usize];
    let uu = u as u32;
    if let Ok(idx) = inc.binary_search_by_key(&uu, |x| x.0) {
        debug_assert!(inc[idx].1 > 0);
        inc[idx].1 -= 1;
        if inc[idx].1 == 0 {
            inc.remove(idx);
        }
    }
}

#[inline]
fn update_tight(
    scc_tight_cnt: &mut [u32],
    topo_scc: &[u32],
    stor: i64,
    global_fmax: i64,
    old_occ: i64,
    new_occ: i64,
    cell: usize,
) {
    let was_tight = stor - old_occ < global_fmax;
    let now_tight = stor - new_occ < global_fmax;
    if was_tight != now_tight {
        let tid = topo_scc[cell] as usize;
        if now_tight {
            scc_tight_cnt[tid] += 1;
        } else {
            scc_tight_cnt[tid] = scc_tight_cnt[tid].saturating_sub(1);
        }
    }
}

const CG_MEMO_LEN: usize = 4096;

#[derive(Clone, Copy, Default)]
struct CgMemoSlot {
    epoch: u64,
    tj: u32,
    from_plus1: u32,
    j: u32,
    tag: u32,
    offset: u32,
    fp_int: i32,
    res: bool,
}

#[inline]
fn cg_memo_index(tj: u32, from_plus1: u32, j: u32, tag: u32, offset: u32, fp_int: i32) -> usize {
    let mut h = (tj as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= (from_plus1 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = h.rotate_left(17) ^ (j as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h = h.rotate_left(13) ^ ((tag as u64) << 32 | offset as u64);
    h ^= (fp_int as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    h ^= h >> 32;
    (h as usize) & (CG_MEMO_LEN - 1)
}

#[inline]
fn ext_sig(ext: &[(Vec<usize>, usize)], idx: usize) -> (usize, usize, usize) {
    let (path, cls) = &ext[idx];
    (path.len(), path.first().copied().unwrap_or(usize::MAX), *cls)
}

#[inline]
fn insert_topo_edge(graph: &mut [Vec<u32>], self_loop: &mut [bool], u: usize, v: usize) -> bool {
    let vu = v as u32;
    if u == v {
        self_loop[u] = true;
    }
    let adj = &mut graph[u];
    match adj.binary_search(&vu) {
        Ok(_) => false,
        Err(pos) => {
            adj.insert(pos, vu);
            true
        }
    }
}

/// Reusable scratch buffers for static `TopoSCC` filtering, persistent incremental
/// resident-turn graph, and exact integer Frontier Bellman-Ford.
#[derive(Default)]
pub(crate) struct CgScratch {
    // Incremental TopoSCC cache keyed by `(road_ptr, cells_len, routes_len)` plus append-only `ext`.
    topo_base_key: (usize, usize, usize),
    topo_ext_scanned: usize,
    topo_first_ext_sig: (usize, usize, usize),
    topo_last_ext_sig: (usize, usize, usize),
    topo_graph: Vec<Vec<u32>>,
    topo_self_loop: Vec<bool>,
    topo_scc: Vec<u32>,
    topo_scc_cyclic: Vec<bool>,
    num_sccs: usize,
    global_fmax: i64,
    class_fps: [i64; 3],

    // Persistent two-stage lazy resident-in-TopoSCC state synchronized via `QimRoadState::cg_seq`.
    seq_counter: u64,
    cached_seq: u64,
    occ_built: bool,
    turns_built: bool,
    stor_ready: bool,
    step_scale_bits: u64,
    step_law: u8,
    occ_int: Vec<i64>,
    veh_cnt: Vec<u32>,
    stor_int: Vec<i64>,
    adj_out: Vec<Vec<(u32, [u32; 3])>>,
    adj_in: Vec<Vec<(u32, u32)>>,
    imm_out: Vec<Vec<(u32, [u32; 3])>>,
    imm_in: Vec<Vec<(u32, u32)>>,
    scc_tight_cnt: Vec<u32>,
    scc_epoch: Vec<u64>,
    memo: Vec<CgMemoSlot>,
    dirty_cells: Vec<u32>,
    dirty_cell_flag: Vec<u8>,
    dirty_sccs: Vec<u32>,
    dirty_scc_flag: Vec<u8>,

    // Per-query scratch for bidirectional reachability, local `S_avoid`, and Frontier Bellman-Ford.
    fwd_seen: Vec<u32>,
    bwd_seen: Vec<u32>,
    stamp: u32,
    queue: Vec<u32>,
    scc_nodes: Vec<u32>,
    scc_pos: Vec<u32>,
    scc_out: Vec<Vec<u32>>,
    has_in: Vec<bool>,
    in_next: Vec<u32>,
    bf_stamp: u32,
    frontier_curr: Vec<u32>,
    frontier_next: Vec<u32>,
    delta: Vec<i64>,
    dist: Vec<i64>,
    extra_edges: Vec<(u32, u32)>,
    extra_out: Vec<(u32, u32)>,
    extra_in: Vec<(u32, u32)>,
}

impl CgScratch {
    #[inline]
    pub(super) fn begin_step(&mut self, incoming_seq: u64, scale_bits: u64, law_code: u8) {
        let keep = incoming_seq != 0
            && incoming_seq == self.cached_seq
            && scale_bits == self.step_scale_bits
            && law_code == self.step_law;
        if !keep {
            self.occ_built = false;
            self.turns_built = false;
        }
        // Clear cached_seq until `finish_step` confirms a clean step completion.
        self.cached_seq = 0;
    }

    #[inline]
    pub(super) fn finish_step(&mut self, state_seq: &mut u64) {
        if self.occ_built {
            self.seq_counter = self.seq_counter.wrapping_add(1).max(1);
            *state_seq = self.seq_counter;
            self.cached_seq = self.seq_counter;
        } else {
            *state_seq = 0;
            self.cached_seq = 0;
        }
    }

    #[inline]
    fn bump_scc_epoch(&mut self, tid: usize) {
        if tid >= self.scc_epoch.len() {
            return;
        }
        let next = self.scc_epoch[tid].wrapping_add(1);
        if next == 0 {
            self.scc_epoch.fill(1);
            self.memo.fill(CgMemoSlot::default());
        } else {
            self.scc_epoch[tid] = next;
        }
    }

    #[inline]
    fn bump_all_scc_epochs(&mut self) {
        let mut wrapped = false;
        for e in &mut self.scc_epoch {
            let next = e.wrapping_add(1);
            if next == 0 {
                wrapped = true;
                break;
            }
            *e = next;
        }
        if wrapped {
            self.scc_epoch.fill(1);
            self.memo.fill(CgMemoSlot::default());
        }
    }

    #[inline]
    fn mark_dirty_cell(&mut self, cell: usize) {
        if self.dirty_cell_flag[cell] == 0 {
            self.dirty_cell_flag[cell] = 1;
            self.dirty_cells.push(cell as u32);
        }
    }

    #[inline]
    fn mark_dirty_scc(&mut self, sid: u32) {
        let si = sid as usize;
        if self.dirty_scc_flag[si] == 0 {
            self.dirty_scc_flag[si] = 1;
            self.dirty_sccs.push(sid);
        }
    }

    fn run_tarjan(&mut self, n: usize) {
        // Iterative Tarjan SCC algorithm (no recursion depth limit).
        let mut index = vec![u32::MAX; n];
        let mut lowlink = vec![0u32; n];
        let mut on_stack = vec![false; n];
        let mut tarjan_stack: Vec<u32> = Vec::new();
        let mut call_stack: Vec<(u32, usize)> = Vec::new();
        let mut next_idx = 0u32;

        self.topo_scc.clear();
        self.topo_scc.resize(n, u32::MAX);
        self.topo_scc_cyclic.clear();

        for root in 0..n {
            if index[root] != u32::MAX {
                continue;
            }
            let r = root as u32;
            index[root] = next_idx;
            lowlink[root] = next_idx;
            next_idx += 1;
            tarjan_stack.push(r);
            on_stack[root] = true;
            call_stack.push((r, 0));

            while let Some((u, edge_i)) = call_stack.last_mut() {
                let uu = *u as usize;
                if *edge_i < self.topo_graph[uu].len() {
                    let v = self.topo_graph[uu][*edge_i];
                    let vv = v as usize;
                    *edge_i += 1;
                    if index[vv] == u32::MAX {
                        index[vv] = next_idx;
                        lowlink[vv] = next_idx;
                        next_idx += 1;
                        tarjan_stack.push(v);
                        on_stack[vv] = true;
                        call_stack.push((v, 0));
                    } else if on_stack[vv] && index[vv] < lowlink[uu] {
                        lowlink[uu] = index[vv];
                    }
                } else {
                    let finished = *u;
                    call_stack.pop();
                    if let Some(&(parent, _)) = call_stack.last() {
                        let pp = parent as usize;
                        if lowlink[uu] < lowlink[pp] {
                            lowlink[pp] = lowlink[uu];
                        }
                    }
                    if lowlink[uu] == index[uu] {
                        let scc_id = self.topo_scc_cyclic.len() as u32;
                        let mut size = 0usize;
                        let mut has_self = false;
                        while let Some(w) = tarjan_stack.pop() {
                            let ww = w as usize;
                            on_stack[ww] = false;
                            self.topo_scc[ww] = scc_id;
                            size += 1;
                            if self.topo_self_loop[ww] {
                                has_self = true;
                            }
                            if w == finished {
                                break;
                            }
                        }
                        self.topo_scc_cyclic.push(size >= 2 || has_self);
                    }
                }
            }
        }
        self.num_sccs = self.topo_scc_cyclic.len();

        // Reuse backing allocations while clearing live contents.
        self.occ_int.clear();
        self.occ_int.resize(n, 0);
        self.veh_cnt.clear();
        self.veh_cnt.resize(n, 0);
        self.stor_int.clear();
        self.stor_int.resize(n, 0);
        self.stor_ready = false;
        self.adj_out.resize_with(n, Vec::new);
        self.adj_in.resize_with(n, Vec::new);
        self.imm_out.resize_with(n, Vec::new);
        self.imm_in.resize_with(n, Vec::new);
        for ci in 0..n {
            self.adj_out[ci].clear();
            self.adj_in[ci].clear();
            self.imm_out[ci].clear();
            self.imm_in[ci].clear();
        }
        self.adj_out.truncate(n);
        self.adj_in.truncate(n);
        self.imm_out.truncate(n);
        self.imm_in.truncate(n);
        self.scc_tight_cnt.clear();
        self.scc_tight_cnt.resize(self.num_sccs, 0);
        self.scc_epoch.resize(self.num_sccs, 1);
        self.bump_all_scc_epochs();
        self.dirty_cells.clear();
        self.dirty_cell_flag.clear();
        self.dirty_cell_flag.resize(n, 0);
        self.dirty_sccs.clear();
        self.dirty_scc_flag.clear();
        self.dirty_scc_flag.resize(self.num_sccs, 0);
        self.fwd_seen.clear();
        self.fwd_seen.resize(n, 0);
        self.bwd_seen.clear();
        self.bwd_seen.resize(n, 0);
        self.scc_pos.clear();
        self.scc_pos.resize(n, u32::MAX);
        self.stamp = 0;
        self.occ_built = false;
        self.turns_built = false;
        self.cached_seq = 0;
    }

    fn ensure_topo(&mut self, road: &V1Road, ext: &[(Vec<usize>, usize)], n: usize) {
        let base_key = (road as *const V1Road as usize, n, road.routes.len());
        let ext_len = ext.len();
        if self.topo_base_key == base_key && self.topo_scc.len() == n {
            let prefix_ok = if self.topo_ext_scanned == 0 {
                true
            } else {
                ext_len >= self.topo_ext_scanned
                    && ext_sig(ext, 0) == self.topo_first_ext_sig
                    && ext_sig(ext, self.topo_ext_scanned - 1) == self.topo_last_ext_sig
            };
            if prefix_ok {
                if ext_len == self.topo_ext_scanned {
                    return;
                }
                // Incremental append-only scan of newly interned dynamic routes.
                let mut scc_might_change = false;
                for (path, _) in &ext[self.topo_ext_scanned..] {
                    for w in path.windows(2) {
                        let (u, v) = (w[0], w[1]);
                        if u < n && v < n && insert_topo_edge(&mut self.topo_graph, &mut self.topo_self_loop, u, v) {
                            let su = self.topo_scc[u];
                            let sv = self.topo_scc[v];
                            if su != sv || (u == v && !self.topo_scc_cyclic[su as usize]) {
                                scc_might_change = true;
                            }
                        }
                    }
                }
                self.topo_ext_scanned = ext_len;
                if ext_len > 0 {
                    self.topo_first_ext_sig = ext_sig(ext, 0);
                    self.topo_last_ext_sig = ext_sig(ext, ext_len - 1);
                }
                if !scc_might_change {
                    return;
                }
                self.run_tarjan(n);
                return;
            }
        }

        // Full static + ext rebuild (first call, changed road/routes, or non-append ext edit).
        self.topo_base_key = base_key;
        self.class_fps = [
            if !road.classes.is_empty() { cg_class_fp_int(road, 0) } else { 0 },
            if road.classes.len() > 1 { cg_class_fp_int(road, 1) } else { 0 },
            if road.classes.len() > 2 { cg_class_fp_int(road, 2) } else { 0 },
        ];
        self.global_fmax = self.class_fps[0].max(self.class_fps[1]).max(self.class_fps[2]);

        self.topo_graph.resize_with(n, Vec::new);
        for adj in &mut self.topo_graph[..n] {
            adj.clear();
        }
        self.topo_graph.truncate(n);
        self.topo_self_loop.clear();
        self.topo_self_loop.resize(n, false);

        let mut seen_paths = vec![false; road.paths.len()];
        for &(pid, _) in &road.routes {
            if pid < seen_paths.len() && !seen_paths[pid] {
                seen_paths[pid] = true;
                for w in road.paths[pid].windows(2) {
                    let (u, v) = (w[0], w[1]);
                    if u < n && v < n {
                        if u == v {
                            self.topo_self_loop[u] = true;
                        }
                        self.topo_graph[u].push(v as u32);
                    }
                }
            }
        }
        for (path, _) in ext {
            for w in path.windows(2) {
                let (u, v) = (w[0], w[1]);
                if u < n && v < n {
                    if u == v {
                        self.topo_self_loop[u] = true;
                    }
                    self.topo_graph[u].push(v as u32);
                }
            }
        }
        for adj in &mut self.topo_graph {
            adj.sort_unstable();
            adj.dedup();
        }
        self.topo_ext_scanned = ext_len;
        if ext_len > 0 {
            self.topo_first_ext_sig = ext_sig(ext, 0);
            self.topo_last_ext_sig = ext_sig(ext, ext_len - 1);
        }
        self.run_tarjan(n);
    }

    fn build_occ(
        &mut self,
        road: &V1Road,
        s: &QimRoadState,
        ext: &[(Vec<usize>, usize)],
        position: &[usize],
        incoming: &[Vec<(QimAtom, (f64, f64))>],
    ) {
        let n = s.cells.len();
        for &c in &self.dirty_cells {
            let ci = c as usize;
            self.occ_int[ci] = 0;
            self.veh_cnt[ci] = 0;
            self.adj_out[ci].clear();
            self.adj_in[ci].clear();
            self.imm_out[ci].clear();
            self.imm_in[ci].clear();
            self.dirty_cell_flag[ci] = 0;
        }
        self.dirty_cells.clear();
        for &sid in &self.dirty_sccs {
            let si = sid as usize;
            self.scc_tight_cnt[si] = 0;
            self.dirty_scc_flag[si] = 0;
        }
        self.dirty_sccs.clear();

        let scale_bits = s.scale.to_bits();
        let law_code = s.law.code();
        if !self.stor_ready || self.step_scale_bits != scale_bits || self.step_law != law_code {
            for ci in 0..n {
                self.stor_int[ci] = cg_storage_int(road, s.scale, s.law, ci);
            }
            self.step_scale_bits = scale_bits;
            self.step_law = law_code;
            self.stor_ready = true;
        }

        for ci in 0..n {
            let tc = self.topo_scc[ci];
            if !self.topo_scc_cyclic[tc as usize] {
                continue;
            }
            let pos = position.get(ci).copied().unwrap_or(0);
            let q = &s.cells[ci].queue;
            let inc = incoming.get(ci).map_or(&[][..], Vec::as_slice);
            if pos >= q.len() && inc.is_empty() {
                continue;
            }
            let mut occ_ci = 0i64;
            let mut cnt_ci = 0u32;
            for a in q.iter().skip(pos).copied().chain(inc.iter().map(|(x, _)| *x)) {
                let (_k, fp) = cg_fp_int(road, ext, &a);
                occ_ci += fp;
                cnt_ci += 1;
            }
            if cnt_ci > 0 {
                self.mark_dirty_cell(ci);
                self.occ_int[ci] = occ_ci;
                self.veh_cnt[ci] = cnt_ci;
                if self.stor_int[ci] - occ_ci < self.global_fmax {
                    self.mark_dirty_scc(tc);
                    self.scc_tight_cnt[tc as usize] += 1;
                }
            }
        }
        self.bump_all_scc_epochs();
        self.occ_built = true;
        self.turns_built = false;
    }

    fn build_turns(
        &mut self,
        road: &V1Road,
        s: &QimRoadState,
        ext: &[(Vec<usize>, usize)],
        position: &[usize],
        incoming: &[Vec<(QimAtom, (f64, f64))>],
    ) {
        let n = s.cells.len();
        for ci in 0..n {
            let tc = self.topo_scc[ci];
            if !self.topo_scc_cyclic[tc as usize] || self.veh_cnt[ci] == 0 {
                continue;
            }
            let pos = position.get(ci).copied().unwrap_or(0);
            let q = &s.cells[ci].queue;
            let inc = incoming.get(ci).map_or(&[][..], Vec::as_slice);
            for a in q.iter().skip(pos).copied().chain(inc.iter().map(|(x, _)| *x)) {
                let (k, _fp) = cg_fp_int(road, ext, &a);
                let path = road.qim_path_ext(ext, a.tag);
                let off = a.offset as usize;
                if off < path.len() {
                    for (step_i, w) in path[off..].windows(2).enumerate() {
                        let (u, v) = (w[0], w[1]);
                        if self.topo_scc[v] != tc {
                            // SCC convexity: once a path leaves `tc`, it can never re-enter `tc`.
                            break;
                        }
                        self.mark_dirty_cell(u);
                        self.mark_dirty_cell(v);
                        adj_add(&mut self.adj_out, &mut self.adj_in, u, v as u32, k);
                        if step_i == 0 {
                            adj_add(&mut self.imm_out, &mut self.imm_in, u, v as u32, k);
                        }
                    }
                }
            }
        }
        self.bump_all_scc_epochs();
        self.turns_built = true;
    }

    #[inline]
    fn ensure_memo(&mut self) {
        if self.memo.is_empty() {
            self.memo.resize(CG_MEMO_LEN, CgMemoSlot::default());
        }
    }

    fn prepare_query(&mut self) {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.fwd_seen.fill(0);
            self.bwd_seen.fill(0);
            self.stamp = 1;
        }
        self.queue.clear();
        self.frontier_curr.clear();
        self.scc_nodes.clear();
        self.delta.clear();
        self.extra_edges.clear();
        self.extra_out.clear();
        self.extra_in.clear();
    }

    /// Bidirectional BFS deciding whether `j` reaches `i` in `adj_out`.
    fn reaches_in_adj(&mut self, j: usize, i: usize) -> bool {
        if self.adj_out[j].is_empty() || self.adj_in[i].is_empty() {
            return false;
        }
        let stamp = self.stamp;
        let ju = j as u32;
        let iu = i as u32;
        self.fwd_seen[j] = stamp;
        self.bwd_seen[i] = stamp;
        self.queue.push(ju);
        self.frontier_curr.push(iu);
        let mut f_head = 0usize;
        let mut b_head = 0usize;
        while f_head < self.queue.len() && b_head < self.frontier_curr.len() {
            let f_rem = self.queue.len() - f_head;
            let b_rem = self.frontier_curr.len() - b_head;
            if f_rem <= b_rem {
                let u = self.queue[f_head];
                f_head += 1;
                for &(v, _) in &self.adj_out[u as usize] {
                    if self.bwd_seen[v as usize] == stamp {
                        return true;
                    }
                    if self.fwd_seen[v as usize] != stamp {
                        self.fwd_seen[v as usize] = stamp;
                        self.queue.push(v);
                    }
                }
            } else {
                let v = self.frontier_curr[b_head];
                b_head += 1;
                for &(u, _) in &self.adj_in[v as usize] {
                    if self.fwd_seen[u as usize] == stamp {
                        return true;
                    }
                    if self.bwd_seen[u as usize] != stamp {
                        self.bwd_seen[u as usize] = stamp;
                        self.frontier_curr.push(u);
                    }
                }
            }
        }
        false
    }
}

#[inline]
pub(super) fn on_source_admit(
    road: &V1Road,
    s: &mut QimRoadState,
    ext: &[(Vec<usize>, usize)],
    j: usize,
    a: &QimAtom,
    now: f64,
    sc: &mut CgScratch,
) {
    if !s.cycle_guard_causal {
        return;
    }
    if !s.cells[j].cg_src_held_since.is_nan() {
        let dur = (now - s.cells[j].cg_src_held_since).max(0.0);
        s.cells[j].cg_src_held_since = f64::NAN;
        s.cg_holds[2] += 1;
        if dur > s.cg_max_hold_s {
            s.cg_max_hold_s = dur;
        }
    }
    if !sc.occ_built {
        return;
    }
    let tj = sc.topo_scc[j];
    if !sc.topo_scc_cyclic[tj as usize] {
        return;
    }
    let (k, fp) = cg_fp_int(road, ext, a);
    let old_occ = sc.occ_int[j];
    let new_occ = old_occ + fp;
    sc.mark_dirty_cell(j);
    sc.occ_int[j] = new_occ;
    sc.veh_cnt[j] += 1;
    let was_zero = sc.scc_tight_cnt[tj as usize] == 0;
    update_tight(&mut sc.scc_tight_cnt, &sc.topo_scc, sc.stor_int[j], sc.global_fmax, old_occ, new_occ, j);
    if was_zero && sc.scc_tight_cnt[tj as usize] > 0 {
        sc.mark_dirty_scc(tj);
    }
    sc.bump_scc_epoch(tj as usize);
    if !sc.turns_built {
        return;
    }
    let path = road.qim_path_ext(ext, a.tag);
    for (step_i, w) in path.windows(2).enumerate() {
        let (u, v) = (w[0], w[1]);
        if sc.topo_scc[v] != tj {
            break;
        }
        sc.mark_dirty_cell(u);
        sc.mark_dirty_cell(v);
        adj_add(&mut sc.adj_out, &mut sc.adj_in, u, v as u32, k);
        if step_i == 0 {
            adj_add(&mut sc.imm_out, &mut sc.imm_in, u, v as u32, k);
        }
    }
}

#[inline]
pub(super) fn on_road_move(
    road: &V1Road,
    s: &mut QimRoadState,
    ext: &[(Vec<usize>, usize)],
    i: usize,
    opt_j: Option<usize>,
    a: &QimAtom,
    now: f64,
    sc: &mut CgScratch,
) {
    if !s.cycle_guard_causal {
        return;
    }
    if !s.cells[i].cg_road_held_since.is_nan() {
        let dur = (now - s.cells[i].cg_road_held_since).max(0.0);
        s.cells[i].cg_road_held_since = f64::NAN;
        s.cg_holds[2] += 1;
        if dur > s.cg_max_hold_s {
            s.cg_max_hold_s = dur;
        }
    }
    if !sc.occ_built {
        return;
    }
    let ti = {
        let t = sc.topo_scc[i];
        sc.topo_scc_cyclic[t as usize].then_some(t)
    };
    let tj = opt_j.and_then(|j| {
        let t = sc.topo_scc[j];
        sc.topo_scc_cyclic[t as usize].then_some(t)
    });
    if ti.is_none() && tj.is_none() {
        return;
    }
    let (k, fp) = cg_fp_int(road, ext, a);
    if let Some(ti_id) = ti {
        let old_occ = sc.occ_int[i];
        let new_occ = old_occ - fp;
        sc.occ_int[i] = new_occ;
        sc.veh_cnt[i] = sc.veh_cnt[i].saturating_sub(1);
        update_tight(&mut sc.scc_tight_cnt, &sc.topo_scc, sc.stor_int[i], sc.global_fmax, old_occ, new_occ, i);
        sc.bump_scc_epoch(ti_id as usize);
    }
    if let (Some(j), Some(tj_id)) = (opt_j, tj) {
        let old_occ = sc.occ_int[j];
        let new_occ = old_occ + fp;
        sc.mark_dirty_cell(j);
        sc.occ_int[j] = new_occ;
        sc.veh_cnt[j] += 1;
        let was_zero = sc.scc_tight_cnt[tj_id as usize] == 0;
        update_tight(&mut sc.scc_tight_cnt, &sc.topo_scc, sc.stor_int[j], sc.global_fmax, old_occ, new_occ, j);
        if was_zero && sc.scc_tight_cnt[tj_id as usize] > 0 {
            sc.mark_dirty_scc(tj_id);
        }
        if ti != tj {
            sc.bump_scc_epoch(tj_id as usize);
        }
    }
    if !sc.turns_built {
        return;
    }
    if ti == tj {
        // Internal move within the same cyclic TopoSCC: remove the single traversed edge `(i -> j)`.
        if let Some(j) = opt_j {
            adj_sub(&mut sc.adj_out, &mut sc.adj_in, i, j as u32, k);
            adj_sub(&mut sc.imm_out, &mut sc.imm_in, i, j as u32, k);
            let path = road.qim_path_ext(ext, a.tag);
            let new_off = a.offset as usize + 1;
            if let Some(tj_id) = tj {
                if new_off + 1 < path.len() && sc.topo_scc[path[new_off + 1]] == tj_id {
                    let v = path[new_off + 1];
                    sc.mark_dirty_cell(j);
                    sc.mark_dirty_cell(v);
                    adj_add(&mut sc.imm_out, &mut sc.imm_in, j, v as u32, k);
                }
            }
        }
    } else if let (Some(j), Some(tj_id)) = (opt_j, tj) {
        // Entered a cyclic TopoSCC `tj_id` from outside (acyclic link or another TopoSCC).
        // Old TopoSCC `ti` has no remaining edges for `a` by SCC convexity.
        let path = road.qim_path_ext(ext, a.tag);
        let start_off = a.offset as usize + 1;
        if start_off < path.len() {
            for (step_i, w) in path[start_off..].windows(2).enumerate() {
                let (u, v) = (w[0], w[1]);
                if sc.topo_scc[v] != tj_id {
                    break;
                }
                sc.mark_dirty_cell(u);
                sc.mark_dirty_cell(v);
                adj_add(&mut sc.adj_out, &mut sc.adj_in, u, v as u32, k);
                if step_i == 0 {
                    adj_add(&mut sc.imm_out, &mut sc.imm_in, j, v as u32, k);
                }
            }
        }
    }
}

/// Returns `true` iff admitting atom `a` into `j` (from road `Some(i)` or source `None`)
/// creates a non-positive cycle `sum_{w in C} (E'_int[w] - (Fmax(S_avoid) - 1)) <= 0`
/// in `S_avoid = SCC_{G_avoid}(j)`, where `G_avoid = ActiveTurns'(TopoSCC(j)) \ {avoid}`.
#[allow(clippy::too_many_arguments)]
pub(super) fn would_violate(
    road: &V1Road,
    s: &QimRoadState,
    ext: &[(Vec<usize>, usize)],
    from: Option<usize>,
    j: usize,
    a: &QimAtom,
    position: &[usize],
    incoming: &[Vec<(QimAtom, (f64, f64))>],
    sc: &mut CgScratch,
) -> bool {
    if !s.cycle_guard_causal || s.law == QimLaw::PointQueue {
        return false;
    }
    let n = s.cells.len();
    sc.ensure_topo(road, ext, n);
    let tj = sc.topo_scc[j];
    if !sc.topo_scc_cyclic[tj as usize] {
        return false;
    }
    if from == Some(j) {
        return false;
    }
    if !sc.occ_built {
        sc.build_occ(road, s, ext, position, incoming);
    }

    let (_k_a, fp_int) = cg_fp_int(road, ext, a);
    let avoid = from.filter(|&i| sc.topo_scc[i] == tj);

    // Fast sound tight-cell bypass BEFORE constructing active turn graphs:
    // if NO cell in `tj` drops below `global_fmax`, every `delta[w] >= +1` everywhere in `tj`.
    let mut tight_after = sc.scc_tight_cnt[tj as usize] as i64;
    let stor_j = sc.stor_int[j];
    let occ_j = sc.occ_int[j];
    let j_was_tight = stor_j - occ_j < sc.global_fmax;
    let j_now_tight = stor_j - (occ_j + fp_int) < sc.global_fmax;
    if !j_was_tight && j_now_tight {
        tight_after += 1;
    } else if j_was_tight && !j_now_tight {
        tight_after -= 1;
    }
    if let Some(i) = avoid {
        let stor_i = sc.stor_int[i];
        let occ_i = sc.occ_int[i];
        if stor_i - occ_i < sc.global_fmax && stor_i - (occ_i - fp_int) >= sc.global_fmax {
            tight_after -= 1;
        }
    }
    if tight_after <= 0 {
        return false;
    }

    // 4096-slot direct-mapped per-TopoSCC-epoch query memo table.
    let from_plus1 = from.map_or(0u32, |i| (i as u32).saturating_add(1));
    let memo_fp = i32::try_from(fp_int).ok();
    let memo_epoch = sc.scc_epoch[tj as usize];
    let memo_idx = memo_fp.map(|fp32| {
        sc.ensure_memo();
        cg_memo_index(tj, from_plus1, j as u32, a.tag, a.offset, fp32)
    });
    if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
        let slot = sc.memo[idx];
        if slot.epoch == memo_epoch
            && slot.tj == tj
            && slot.from_plus1 == from_plus1
            && slot.j == j as u32
            && slot.tag == a.tag
            && slot.offset == a.offset
            && slot.fp_int == fp32
        {
            return slot.res;
        }
    }
    let store_memo = |sc: &mut CgScratch, res: bool| -> bool {
        if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
            sc.memo[idx] = CgMemoSlot {
                epoch: sc.scc_epoch[tj as usize],
                tj,
                from_plus1,
                j: j as u32,
                tag: a.tag,
                offset: a.offset,
                fp_int: fp32,
                res,
            };
        }
        res
    };

    if !sc.turns_built {
        sc.build_turns(road, s, ext, position, incoming);
    }

    // Fast O(1) degree pre-check for internal moves: `a` at `i in tj` already has its remaining
    // turns inside `adj_out`, and `G_imm \ {i} <= G_multi \ {i}`.
    let mut use_imm = false;
    if let Some(i) = avoid {
        if !sc.adj_out[j].iter().any(|&(v, _)| v as usize != i)
            || !sc.adj_in[j].iter().any(|&(u, _)| u as usize != i)
        {
            return store_memo(sc, false);
        }
        if !sc.adj_in[i].is_empty() {
            sc.prepare_query();
            use_imm = sc.reaches_in_adj(j, i);
        }
    }

    sc.prepare_query();

    let (g_out, g_in) = if use_imm {
        (&sc.imm_out, &sc.imm_in)
    } else {
        (&sc.adj_out, &sc.adj_in)
    };

    if use_imm {
        // Internal move: `a` arriving at `j` contributes at most its single immediate next turn.
        let path = road.qim_path_ext(ext, a.tag);
        let new_off = a.offset as usize + 1;
        if new_off + 1 < path.len() {
            let v_next = path[new_off + 1];
            if sc.topo_scc[v_next] == tj && Some(v_next) != avoid {
                let uu = j as u32;
                let vv = v_next as u32;
                if g_out[j].binary_search_by_key(&vv, |x| x.0).is_err() {
                    sc.extra_edges.push((uu, vv));
                    sc.extra_out.push((uu, vv));
                    sc.extra_in.push((vv, uu));
                }
            }
        }
    } else if avoid.is_none() {
        // External entry from outside `tj`: collect remaining turns of `a` inside `tj`.
        let path = road.qim_path_ext(ext, a.tag);
        let start_off = if from.is_some() { a.offset as usize + 1 } else { 0 };
        if start_off < path.len() {
            for w in path[start_off..].windows(2) {
                let (u, v) = (w[0], w[1]);
                if sc.topo_scc[v] != tj {
                    break;
                }
                let uu = u as u32;
                let vv = v as u32;
                if g_out[u].binary_search_by_key(&vv, |x| x.0).is_err()
                    && !sc.extra_edges.contains(&(uu, vv))
                {
                    sc.extra_edges.push((uu, vv));
                    sc.extra_out.push((uu, vv));
                    sc.extra_in.push((vv, uu));
                }
            }
        }
    }

    // Fast O(1) degree bypass in selected graph `G \ {avoid}`.
    let has_out_j = g_out[j].iter().any(|&(v, _)| Some(v as usize) != avoid)
        || sc.extra_out.iter().any(|&(u, _)| u == j as u32);
    if !has_out_j {
        return store_memo(sc, false);
    }
    let has_in_j = g_in[j].iter().any(|&(u, _)| Some(u as usize) != avoid)
        || sc.extra_in.iter().any(|&(v, _)| v == j as u32);
    if !has_in_j {
        return store_memo(sc, false);
    }

    let stamp = sc.stamp;
    let ju = j as u32;

    // Forward BFS from `j` over selected graph (skipping `avoid`).
    sc.fwd_seen[j] = stamp;
    sc.queue.push(ju);
    let mut head = 0usize;
    while head < sc.queue.len() {
        let u = sc.queue[head];
        head += 1;
        for &(v, _) in &g_out[u as usize] {
            if Some(v as usize) == avoid {
                continue;
            }
            if sc.fwd_seen[v as usize] != stamp {
                sc.fwd_seen[v as usize] = stamp;
                sc.queue.push(v);
            }
        }
        if !sc.extra_out.is_empty() {
            for &(eu, v) in &sc.extra_out {
                if eu == u && sc.fwd_seen[v as usize] != stamp {
                    sc.fwd_seen[v as usize] = stamp;
                    sc.queue.push(v);
                }
            }
        }
    }

    // Backward BFS from `j` over selected graph restricted to `fwd_seen == stamp`,
    // tracking whether ANY cell in `S_avoid` is tight against `global_fmax`.
    let mut has_tight_in_s = j_now_tight;
    sc.queue.clear();
    sc.bwd_seen[j] = stamp;
    sc.queue.push(ju);
    sc.scc_nodes.push(ju);
    head = 0;
    while head < sc.queue.len() {
        let v = sc.queue[head];
        head += 1;
        for &(u, _) in &g_in[v as usize] {
            let ui = u as usize;
            if sc.fwd_seen[ui] == stamp && sc.bwd_seen[ui] != stamp {
                sc.bwd_seen[ui] = stamp;
                sc.queue.push(u);
                sc.scc_nodes.push(u);
                if !has_tight_in_s && sc.stor_int[ui] - sc.occ_int[ui] < sc.global_fmax {
                    has_tight_in_s = true;
                }
            }
        }
        if !sc.extra_in.is_empty() {
            for &(ev, u) in &sc.extra_in {
                let ui = u as usize;
                if ev == v && sc.fwd_seen[ui] == stamp && sc.bwd_seen[ui] != stamp {
                    sc.bwd_seen[ui] = stamp;
                    sc.queue.push(u);
                    sc.scc_nodes.push(u);
                    if !has_tight_in_s && sc.stor_int[ui] - sc.occ_int[ui] < sc.global_fmax {
                        has_tight_in_s = true;
                    }
                }
            }
        }
    }

    let m = sc.scc_nodes.len();
    if m <= 1 || !has_tight_in_s {
        return store_memo(sc, false);
    }

    // Count live vehicles inside `S_avoid` (plus candidate `a` entering `j`).
    let mut veh_in_s = 1u32;
    for &u in &sc.scc_nodes {
        veh_in_s = veh_in_s.saturating_add(sc.veh_cnt[u as usize]);
    }
    if veh_in_s <= 1 && stor_j >= fp_int {
        return store_memo(sc, false);
    }

    // Assign local indices `0..m` directly (cycle existence is vertex-order invariant).
    for (idx, &u) in sc.scc_nodes.iter().enumerate() {
        sc.scc_pos[u as usize] = idx as u32;
    }

    // Ensure local Bellman-Ford buffers have capacity for `m`.
    if sc.scc_out.len() < m {
        sc.scc_out.resize_with(m, Vec::new);
        sc.has_in.resize(m, false);
        sc.in_next.resize(m, 0);
        sc.dist.resize(m, 0);
    }
    for v in &mut sc.scc_out[..m] {
        v.clear();
    }
    sc.has_in[..m].fill(false);

    // Gather `S_avoid`-internal edges and active maximum footprint `fmax`.
    // Bug A fix: always seed `fmax` with `fp_int` since candidate `a` resides in `j in S_avoid`.
    let mut fmax = fp_int;
    for idx in 0..m {
        let u = sc.scc_nodes[idx];
        let lu = idx as u32;
        for &(v, cnt) in &g_out[u as usize] {
            let lv = sc.scc_pos[v as usize];
            if lv == u32::MAX {
                continue;
            }
            for ck in 0..3 {
                if cnt[ck] > 0 && sc.class_fps[ck] > fmax {
                    fmax = sc.class_fps[ck];
                }
            }
            sc.scc_out[idx].push(lv);
            sc.has_in[lv as usize] = true;
        }
        if !sc.extra_out.is_empty() {
            for &(eu, v) in &sc.extra_out {
                if eu == u {
                    let lv = sc.scc_pos[v as usize];
                    if lv != u32::MAX {
                        sc.scc_out[idx].push(lv);
                        sc.has_in[lv as usize] = true;
                    }
                }
            }
        }
        let _ = lu;
    }
    if fmax <= 0 {
        for &u in &sc.scc_nodes {
            sc.scc_pos[u as usize] = u32::MAX;
        }
        return store_memo(sc, false);
    }

    // Compute hypothetical post-hole-maturity integer clearances `delta[idx] = E'_int - (fmax - 1)`.
    let mut empty_stor_sum = 0i64;
    let mut all_stor_ge_fmax = true;
    let mut all_delta_pos = true;
    sc.delta.reserve(m);
    for &u in &sc.scc_nodes {
        let ui = u as usize;
        let stor = sc.stor_int[ui];
        if stor < fmax {
            all_stor_ge_fmax = false;
        }
        empty_stor_sum = empty_stor_sum.saturating_add(stor);
        let occ = sc.occ_int[ui] + if ui == j { fp_int } else { 0 };
        let d = (stor - occ) - (fmax - 1);
        if d <= 0 {
            all_delta_pos = false;
        }
        sc.delta.push(d);
    }

    if all_delta_pos {
        for &u in &sc.scc_nodes {
            sc.scc_pos[u as usize] = u32::MAX;
        }
        return store_memo(sc, false);
    }

    if !all_stor_ge_fmax || empty_stor_sum < (m as i64).saturating_mul(fmax - 1).saturating_add(1) {
        // Degenerate sub-threshold synthetic component: allow iff some cell retains >= fmax.
        let has_room = sc.delta.iter().any(|&d| d >= 1);
        for &u in &sc.scc_nodes {
            sc.scc_pos[u as usize] = u32::MAX;
        }
        return store_memo(sc, !has_room);
    }

    // Exact integer Frontier Bellman-Ford for any directed cycle `C` in `S_avoid` with
    // `sum_{w in C} delta[w] <= 0`, using `W(u -> v) = (m + 1) * delta[v] - 1`.
    let scale_w = (m as i64) + 1;
    sc.dist[..m].fill(0);
    sc.frontier_curr.clear();
    sc.frontier_next.clear();
    sc.bf_stamp = sc.bf_stamp.wrapping_add(1);
    if sc.bf_stamp == 0 {
        sc.in_next.fill(0);
        sc.bf_stamp = 1;
    }
    let bfs = sc.bf_stamp;
    // Pass 0 (all initial distances are 0): only vertices with `W(u -> lv) < 0` relax.
    for lv in 0..m {
        if sc.has_in[lv] {
            let w = scale_w.saturating_mul(sc.delta[lv]).saturating_sub(1);
            if w < 0 {
                sc.dist[lv] = w;
                sc.frontier_curr.push(lv as u32);
            }
        }
    }
    let mut violated = false;
    for iter in 1..m {
        if sc.frontier_curr.is_empty() {
            break;
        }
        let next_stamp = bfs.wrapping_add(iter as u32);
        if next_stamp == 0 {
            sc.in_next[..m].fill(0);
        }
        let mark = next_stamp.max(1);
        for &lu in &sc.frontier_curr {
            let du = sc.dist[lu as usize];
            for &lv in &sc.scc_out[lu as usize] {
                let lvi = lv as usize;
                let w = scale_w.saturating_mul(sc.delta[lvi]).saturating_sub(1);
                let cand = du.saturating_add(w);
                if cand < sc.dist[lvi] {
                    if iter + 1 == m {
                        violated = true;
                        break;
                    }
                    sc.dist[lvi] = cand;
                    if sc.in_next[lvi] != mark {
                        sc.in_next[lvi] = mark;
                        sc.frontier_next.push(lv);
                    }
                }
            }
            if violated {
                break;
            }
        }
        if violated {
            break;
        }
        std::mem::swap(&mut sc.frontier_curr, &mut sc.frontier_next);
        sc.frontier_next.clear();
    }
    // Reset `in_next` stamp safety if `iter` wrapped near `u32::MAX`.
    if sc.bf_stamp > u32::MAX - (m as u32 + 16) {
        sc.in_next.fill(0);
        sc.bf_stamp = 0;
    } else {
        sc.bf_stamp = sc.bf_stamp.wrapping_add(m as u32);
    }

    for &u in &sc.scc_nodes {
        sc.scc_pos[u as usize] = u32::MAX;
    }
    store_memo(sc, violated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Vec<f64> {
        vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]
    }
    fn bus() -> Vec<f64> {
        vec![8.0, 2.0, 1.0, 3.0, 2.0, 1.0, 12.0, 1.0, 0.2, 0.3, 10.0, 0.0, 12.0]
    }

    fn make_ring(r: usize, storages: &[f64], permuted: bool) -> (V1Road, usize) {
        let n = 3 * r;
        let mp = |l: usize| if permuted { (l * 5 + 7) % n } else { l };
        let mut groups = vec![vec![]; n];
        for l in 0..n {
            let st = if l < r { storages[l % storages.len()] } else { 1e6 };
            groups[mp(l)] = vec![30.0, 10.0, 2.0, 2.0, st, 1.0];
        }
        let paths: Vec<Vec<usize>> = (0..r)
            .map(|k| {
                let mut p = vec![mp(r + k)];
                for h in 0..r {
                    p.push(mp((k + h) % r));
                }
                p.push(mp(2 * r + k));
                p
            })
            .collect();
        let classes = vec![car(), bus()];
        let routes: Vec<(usize, usize)> = (0..r).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let mut incoming = Vec::new();
        for k in 0..r {
            incoming.push(vec![mp((k + r - 1) % r), mp(r + k)]);
        }
        for k in 0..r {
            incoming.push(vec![mp(2 * r + k)]);
        }
        let nroutes = routes.len();
        let road = V1Road::new_shared_routes(
            "cg-ring".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming,
            vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();
        (road, nroutes)
    }

    fn run_offers(road: &V1Road, guard: bool, offers: &[(usize, u32)], steps: usize) -> (usize, usize, serde_json::Value) {
        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.cycle_guard_causal = guard;
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut id = 0u32;
        let mut exited = 0usize;
        let mut sc = QimStepScratch::default();
        for step in 0..steps {
            let t = q.t;
            let os: Vec<QimAtom> = offers
                .iter()
                .filter(|o| o.0 == step)
                .map(|o| {
                    id += 1;
                    QimAtom { id, tag: o.1, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                })
                .collect();
            road.qim_step_with_scratch(&mut q, 1.25, os, &mut sc, &mut |e| {
                if e.to.is_none() {
                    exited += 1;
                }
            }).unwrap();
            road.qim_check(&q).unwrap();
        }
        let rem: usize = q.cells.iter().map(|c| c.queue.len() + c.pending.len()).sum();
        (exited, rem, road.qim_stuck_census(&q))
    }

    #[test]
    fn mixed_rings_and_permutations_drain_under_causal_guard() {
        for (r, perm) in [(3, false), (3, true), (4, false), (7, true)] {
            let (road, nroutes) = make_ring(r, &[24.0], perm);
            let mut offers = Vec::new();
            for step in 0..24 {
                for tag in 0..nroutes as u32 {
                    offers.push((step, tag));
                }
            }
            let (ex_on, rem_on, cen_on) = run_offers(&road, true, &offers, 4000);
            assert_eq!(ex_on + rem_on, offers.len(), "conservation r={r} perm={perm}");
            assert_eq!(rem_on, 0, "causal guard must drain r={r} perm={perm}: {cen_on}");
            assert_eq!(cen_on["physical_gridlock_cycles"].as_u64(), Some(0));
            assert_eq!(cen_on["heads_waiting_reservation"].as_u64(), Some(0));
        }

        // Control: unguarded 3-cell mixed ring reaches permanent physical gridlock.
        let (road3, nroutes3) = make_ring(3, &[24.0], false);
        let mut offers3 = Vec::new();
        for step in 0..16 {
            for tag in 0..nroutes3 as u32 {
                offers3.push((step, tag));
            }
        }
        let (ex_off, rem_off, cen_off) = run_offers(&road3, false, &offers3, 1200);
        assert_eq!(ex_off + rem_off, offers3.len());
        assert!(
            rem_off > 0 && cen_off["physical_gridlock_cycles"].as_u64().unwrap_or(0) > 0,
            "control without guard should demonstrate physical gridlock: rem={rem_off} {cen_off}"
        );
    }

    #[test]
    fn seed2_mixed_hop_ring_drains_without_fmax_undercount() {
        // Regression test for g0_ring_search seed 2 (r=3, d in 1..=3, storage=14.5 m, len=80 m).
        let r = 3usize;
        let n = 3 * r;
        let groups: Vec<Vec<f64>> = (0..n)
            .map(|i| vec![80.0, 14.0, 1.1, 1.1, if i < r { 14.5 } else { 1e6 }, 1.0])
            .collect();
        let mut paths = Vec::new();
        for k in 0..r {
            for d in 1..=r {
                let mut p = vec![r + k];
                for h in 0..d {
                    p.push((k + h) % r);
                }
                p.push(2 * r + (k + d) % r);
                paths.push(p);
            }
        }
        let classes = vec![car(), bus()];
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let mut incoming = Vec::new();
        for k in 0..r {
            incoming.push(vec![(k + r - 1) % r, r + k]);
        }
        for k in 0..r {
            incoming.push(vec![2 * r + k]);
        }
        let nroutes = routes.len();
        let road = V1Road::new_shared_routes(
            "cg-seed2".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming,
            vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();
        let mut st = 0x2545_f491_4f6c_dd1du64 ^ 2u64.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let lcg = |s: &mut u64, m: u64| -> u64 {
            *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (*s >> 33) % m
        };
        for _ in 0..6 { lcg(&mut st, 100); }
        let on = 3 + lcg(&mut st, 30) as usize;
        let rate = 1 + lcg(&mut st, 4);
        let mut offers = Vec::new();
        for step in 0..on {
            for _ in 0..lcg(&mut st, rate + 1) {
                offers.push((step, lcg(&mut st, nroutes as u64) as u32));
            }
        }
        let (ex, rem, cen) = run_offers(&road, true, &offers, 4000);
        assert_eq!(ex + rem, offers.len());
        assert_eq!(rem, 0, "seed2 mixed-hop ring must drain: {cen}");
        assert_eq!(cen["physical_gridlock_cycles"].as_u64(), Some(0));
    }

    #[test]
    fn asymmetric_high_clearance_ring_and_empty_ring_never_phantom_block() {
        // [26, 14, 14]: total empty storage 54 >= 3*11+1 = 34; bus enters empty ring immediately.
        let (road, nroutes) = make_ring(3, &[26.0, 14.0, 14.0], false);
        let mut offers = Vec::new();
        for step in 0..20 {
            for tag in 0..nroutes as u32 {
                offers.push((step, tag));
            }
        }
        let (ex, rem, cen) = run_offers(&road, true, &offers, 3000);
        assert_eq!(ex + rem, offers.len());
        assert_eq!(rem, 0, "asymmetric ring must drain: {cen}");

        // 2-cell minimal ring [14.5, 14.5] with buses waiting on both feeders.
        let (road2, nroutes2) = make_ring(2, &[14.5, 14.5], false);
        let offers2: Vec<(usize, u32)> = (0..6).flat_map(|s| (0..nroutes2 as u32).map(move |t| (s, t))).collect();
        let (ex2, rem2, cen2) = run_offers(&road2, true, &offers2, 1200);
        assert_eq!(ex2 + rem2, offers2.len());
        assert_eq!(rem2, 0, "empty 2-cell ring must admit without phantom feeder hold: {cen2}");
    }

    #[test]
    fn figure8_two_cycle_scc_drains_without_deadlock() {
        let groups: Vec<Vec<f64>> = (0..11)
            .map(|i| vec![30.0, 10.0, 2.0, 2.0, if i < 5 { 25.0 } else { 1e6 }, 1.0])
            .collect();
        let paths = vec![
            vec![5, 0, 1, 2, 0, 10],
            vec![6, 1, 2, 0, 1, 8],
            vec![7, 3, 4, 0, 3, 9],
            vec![5, 0, 3, 4, 0, 10],
        ];
        let routes: Vec<(usize, usize)> = (0..4).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let incoming = vec![vec![2, 4, 5], vec![0, 6, 7], vec![1], vec![3], vec![8], vec![9], vec![10]];
        let road = V1Road::new_shared_routes(
            "cg-fig8".into(), 10.0, groups, vec![None; 11], paths, routes, vec![car(), bus()],
            incoming, vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();
        let offers: Vec<(usize, u32)> = (0..18).flat_map(|s| (0..8u32).map(move |t| (s, t))).collect();
        let (ex, rem, cen) = run_offers(&road, true, &offers, 1500);
        assert_eq!(ex + rem, offers.len());
        assert_eq!(rem, 0, "figure-8 SCC must drain completely: {cen}");
        assert_eq!(cen["physical_gridlock_cycles"].as_u64(), Some(0));
    }

    #[test]
    fn incremental_scratch_matches_fresh_rebuild_after_moves() {
        let (road, nroutes) = make_ring(4, &[24.0], true);
        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.cycle_guard_causal = true;
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut sc = QimStepScratch::default();
        let mut id = 0u32;
        for step in 0..80 {
            let t = q.t;
            let os: Vec<QimAtom> = if step < 20 {
                (0..nroutes as u32)
                    .map(|tag| {
                        id += 1;
                        QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            road.qim_step_with_scratch(&mut q, 1.25, os, &mut sc, &mut |_| {}).unwrap();
            if sc.cg_scratch.occ_built {
                let mut fresh = CgScratch::default();
                let pos = vec![0usize; q.cells.len()];
                let inc: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q.cells.len()];
                fresh.ensure_topo(&road, &q.extra_routes, q.cells.len());
                fresh.build_occ(&road, &q, &q.extra_routes, &pos, &inc);
                assert_eq!(sc.cg_scratch.occ_int, fresh.occ_int, "step {step} occ_int drift");
                assert_eq!(sc.cg_scratch.veh_cnt, fresh.veh_cnt, "step {step} veh_cnt drift");
                assert_eq!(sc.cg_scratch.scc_tight_cnt, fresh.scc_tight_cnt, "step {step} tight_cnt drift");
                if sc.cg_scratch.turns_built {
                    fresh.build_turns(&road, &q, &q.extra_routes, &pos, &inc);
                    assert_eq!(sc.cg_scratch.adj_out, fresh.adj_out, "step {step} adj_out drift");
                    assert_eq!(sc.cg_scratch.adj_in, fresh.adj_in, "step {step} adj_in drift");
                    assert_eq!(sc.cg_scratch.imm_out, fresh.imm_out, "step {step} imm_out drift");
                    assert_eq!(sc.cg_scratch.imm_in, fresh.imm_in, "step {step} imm_in drift");
                }
            }
        }
    }

    #[test]
    fn persistent_cg_seq_and_incremental_ext_match_fresh_scratch() {
        let (road, nroutes) = make_ring(4, &[24.0], true);
        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.admission = QimAdmission::WholeFootprint;
        cfg.source_event = true;
        cfg.source_causal = true;
        cfg.holes_event = true;
        cfg.clock_events = true;
        cfg.clock_anchors = true;
        cfg.cycle_guard_causal = true;
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut q_fresh = q.clone();
        let mut sc = QimStepScratch::default();
        let mut id = 0u32;
        for step in 0..80 {
            let t = q.t;
            // Inject dynamic extra_routes mid-run (both within existing SCC and merging nothing new).
            if step == 15 {
                let mut ext = (*q.extra_routes).clone();
                ext.push((vec![road.paths[0][0], road.paths[0][1], road.paths[0][2]], 1));
                q.extra_routes = std::sync::Arc::new(ext.clone());
                q_fresh.extra_routes = std::sync::Arc::new(ext);
            }
            if step == 30 {
                // Force rollback-style state copy with stale cg_seq and verify clean invalidation.
                let mut snap = q.clone();
                snap.cg_seq = 0;
                q = snap;
            }
            let os: Vec<QimAtom> = if step < 25 {
                (0..nroutes as u32)
                    .map(|tag| {
                        id += 1;
                        QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            road.qim_step_with_scratch(&mut q, 1.25, os.clone(), &mut sc, &mut |_| {}).unwrap();
            let mut fresh_step = QimStepScratch::default();
            road.qim_step_with_scratch(&mut q_fresh, 1.25, os, &mut fresh_step, &mut |_| {}).unwrap();
            assert_eq!(q.cg_holds, q_fresh.cg_holds, "step {step} cg_holds drift");
            assert_eq!(q.totals.map(f64::to_bits), q_fresh.totals.map(f64::to_bits), "step {step} totals drift");
            assert_eq!(
                q.cells.iter().map(|c| c.queue.len()).collect::<Vec<_>>(),
                q_fresh.cells.iter().map(|c| c.queue.len()).collect::<Vec<_>>(),
                "step {step} queue len drift"
            );
            if sc.cg_scratch.occ_built {
                let mut ref_cg = CgScratch::default();
                let pos = vec![0usize; q.cells.len()];
                let inc: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q.cells.len()];
                ref_cg.ensure_topo(&road, &q.extra_routes, q.cells.len());
                ref_cg.build_occ(&road, &q, &q.extra_routes, &pos, &inc);
                assert_eq!(sc.cg_scratch.occ_int, ref_cg.occ_int, "step {step} persistent occ_int drift");
                assert_eq!(sc.cg_scratch.veh_cnt, ref_cg.veh_cnt, "step {step} persistent veh_cnt drift");
                assert_eq!(sc.cg_scratch.scc_tight_cnt, ref_cg.scc_tight_cnt, "step {step} persistent tight_cnt drift");
                if sc.cg_scratch.turns_built {
                    ref_cg.build_turns(&road, &q, &q.extra_routes, &pos, &inc);
                    assert_eq!(sc.cg_scratch.adj_out, ref_cg.adj_out, "step {step} persistent adj_out drift");
                    assert_eq!(sc.cg_scratch.adj_in, ref_cg.adj_in, "step {step} persistent adj_in drift");
                    assert_eq!(sc.cg_scratch.imm_out, ref_cg.imm_out, "step {step} persistent imm_out drift");
                    assert_eq!(sc.cg_scratch.imm_in, ref_cg.imm_in, "step {step} persistent imm_in drift");
                }
            }
        }
    }
}
