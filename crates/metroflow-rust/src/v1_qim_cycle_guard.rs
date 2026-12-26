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
) -> bool {
    let out = &mut adj_out[u];
    let struct_changed = match out.binary_search_by_key(&v, |x| x.0) {
        Ok(idx) => {
            let prev = out[idx].1[k];
            out[idx].1[k] = prev + 1;
            prev == 0
        }
        Err(idx) => {
            let mut cnt = [0u32; 3];
            cnt[k] = 1;
            out.insert(idx, (v, cnt));
            true
        }
    };
    let inc = &mut adj_in[v as usize];
    let uu = u as u32;
    match inc.binary_search_by_key(&uu, |x| x.0) {
        Ok(idx) => inc[idx].1 += 1,
        Err(idx) => inc.insert(idx, (uu, 1)),
    }
    struct_changed
}

#[inline]
fn adj_sub(
    adj_out: &mut [Vec<(u32, [u32; 3])>],
    adj_in: &mut [Vec<(u32, u32)>],
    u: usize,
    v: u32,
    k: usize,
) -> bool {
    let mut struct_changed = false;
    let out = &mut adj_out[u];
    if let Ok(idx) = out.binary_search_by_key(&v, |x| x.0) {
        debug_assert!(out[idx].1[k] > 0);
        let prev = out[idx].1[k];
        out[idx].1[k] = prev - 1;
        if prev == 1 {
            struct_changed = true;
        }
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
    struct_changed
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

const CG_MEMO_LEN: usize = 16384;

#[derive(Clone, Copy, Default)]
struct CgMemoSlot {
    epoch: u64,
    e0: u64,
    tj: u32,
    from_plus1: u32,
    j: u32,
    fp_int: i32,
    flags: u8, // bit 0: use_imm, bits 1..3: kind (0=no extra, 1=1 extra, 2=multi/tag+off, 3=act_scc)
    res: bool,
}

#[inline]
fn cg_memo_index(tj: u32, from_plus1: u32, j: u32, fp_int: i32, flags: u8, e0: u64) -> usize {
    let mut h = (tj as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= (from_plus1 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = h.rotate_left(17) ^ (j as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h = h.rotate_left(13) ^ e0.wrapping_mul(0x2545_f491_4f6c_dd1d);
    h ^= ((fp_int as u64) ^ ((flags as u64) << 40)).wrapping_mul(0x517c_c1b7_2722_0a95);
    h ^= h >> 32;
    (h as usize) & (CG_MEMO_LEN - 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum CertKind {
    #[default]
    Empty,
    Degenerate { room_cnt: u32, sole_room_cell: u32 },
    AllBasePos,
    BaseViolated,
    PotentialReady,
    Fallback,
}

#[derive(Clone, Copy, Default)]
struct ActFmaxCert {
    epoch: u64,
    fmax: i64,
    kind: CertKind,
}

#[derive(Clone, Copy, Default)]
struct ActSccMeta {
    node_off: u32,
    node_len: u32,
    edge_fmax: i64,
    tight_cnt: u32,
    veh_sum: u32,
    occ_epoch: u64,
    next_cert_slot: u8,
    certs: [ActFmaxCert; 3],
}

#[derive(Clone, Copy, Default)]
struct ImmSccMeta {
    node_len: u32,
    tight_cnt: u32,
    occ_epoch: u64,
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

const CG_WITNESS_LEN: usize = 1024;
const CG_WITNESS_MAX_NODES: usize = 128;

#[derive(Clone, Default)]
struct CgLocalWitness {
    gen: u64,
    e0: u64,
    tj: u32,
    from_plus1: u32,
    j: u32,
    fp_int: i32,
    flags: u8,
    res: bool,
    nodes: Vec<(u32, u64)>,
}

#[derive(Clone, Default)]
struct CgPosCert {
    topo_run_gen: u64,
    j: u32,
    use_imm: bool,
    f_cert: i64,
    fmax_from_cand: bool,
    fmax_edge: (u32, u32, u8),
    cycle: Vec<u32>,
    verts: Vec<u32>,
    edges: Vec<(u32, u32)>,
}

#[derive(Clone, Copy)]
enum CgUndoOp {
    Occ { cell: u32, old_occ: i64, old_veh: u32 },
    AdjAdded { u: u32, v: u32, k: u8 },
    AdjRemoved { u: u32, v: u32, k: u8 },
    ImmAdded { u: u32, v: u32, k: u8 },
    ImmRemoved { u: u32, v: u32, k: u8 },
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
    rebuild_gen: u64,
    undo_active: bool,
    undo_saved_seq: u64,
    undo_saved_rebuild_gen: u64,
    undo_was_occ_built: bool,
    undo_act_rebuilt: bool,
    undo_imm_rebuilt: bool,
    undo_log: Vec<CgUndoOp>,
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

    // Flat zero-allocation ActiveSCC(adj_out) CSR + Johnson-Potential + Cutoff-Dijkstra cache.
    act_scc_valid: bool,
    act_epoch_seq: u64,
    act_scc: Vec<u32>,
    act_local_idx: Vec<u32>,
    act_cells: Vec<u32>,
    act_tj_idx: Vec<u32>,
    act_tj_low: Vec<u32>,
    act_tj_on: Vec<u8>,
    act_tj_stack: Vec<u32>,
    act_tj_call: Vec<(u32, usize)>,
    act_nodes_flat: Vec<u32>,
    act_edge_head: Vec<u32>,
    act_edge_dst: Vec<u32>,
    act_first_in_flat: Vec<u32>,
    act_meta: Vec<ActSccMeta>,
    act_pi_flat: Vec<i64>,
    act_w_flat: Vec<i64>,
    all_cyclic_stor_ge_global_fmax: bool,
    viol_cached_sids: Vec<u32>,
    viol_reach_mask: Vec<u8>,
    viol_touched: Vec<u32>,
    viol_bfs_q: Vec<u32>,
    local_epoch_seq: u64,
    witness_gen: u64,
    cell_adj_epoch: Vec<u64>,
    cell_imm_epoch: Vec<u64>,
    witnesses: Vec<CgLocalWitness>,
    witness_cand: Vec<u32>,
    occ_f64_road_ptr: usize,
    occ_f64_valid: Vec<u8>,
    occ_f64_val: Vec<f64>,
    occ_f64_sig: Vec<(u32, u32, u32, u32)>,
    imm_scc_valid: bool,
    imm_scc: Vec<u32>,
    imm_cells: Vec<u32>,
    imm_meta: Vec<ImmSccMeta>,
    dijk_seen: Vec<u32>,
    dijk_stamp: u32,
    dijk_dist: Vec<i64>,
    dijk_heap: std::collections::BinaryHeap<std::cmp::Reverse<(i64, u32)>>,

    // Per-query scratch for bidirectional reachability, local `S_avoid`, and Tarjan/BFCT cycle detection.
    topo_run_gen: u64,
    fwd_seen: Vec<u32>,
    bwd_seen: Vec<u32>,
    fwd_parent: Vec<u32>,
    bwd_parent: Vec<u32>,
    stamp: u32,
    queue: Vec<u32>,
    scc_nodes: Vec<u32>,
    scc_pos: Vec<u32>,
    scc_out: Vec<Vec<u32>>,
    frontier_curr: Vec<u32>,
    first_in: Vec<u32>,
    w_vec: Vec<i64>,
    bf_parent: Vec<u32>,
    bf_last_edge: Vec<u32>,
    bf_hit_edge: (u32, u32),
    bf_deg: Vec<u32>,
    bf_prev: Vec<u32>,
    bf_next: Vec<u32>,
    bf_in_q: Vec<bool>,
    bf_queue: Vec<u32>,
    delta: Vec<i64>,
    dist: Vec<i64>,
    extra_edges: Vec<(u32, u32)>,
    extra_out: Vec<(u32, u32)>,
    extra_in: Vec<(u32, u32)>,
    pos_certs: Vec<CgPosCert>,
    pos_cert_hand: Vec<u8>,
    #[cfg(test)]
    pos_cert_hits: u64,
    #[cfg(test)]
    pos_cert_stores: u64,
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
            self.clear_all_occ_f64();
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

    #[inline]
    pub(crate) fn begin_preview_undo(&mut self, saved_seq: u64) {
        self.undo_active = saved_seq != 0 && saved_seq == self.cached_seq && self.occ_built;
        self.undo_saved_seq = saved_seq;
        self.undo_saved_rebuild_gen = self.rebuild_gen;
        self.undo_was_occ_built = self.occ_built;
        self.undo_act_rebuilt = false;
        self.undo_imm_rebuilt = false;
        self.undo_log.clear();
    }

    #[inline]
    pub(crate) fn commit_preview_undo(&mut self) {
        self.undo_active = false;
        self.undo_log.clear();
    }

    #[inline]
    fn next_local_epoch(&mut self) -> u64 {
        let next = if self.local_epoch_seq < 2 {
            2
        } else {
            self.local_epoch_seq.wrapping_add(1)
        };
        if next < 2 {
            self.local_epoch_seq = 2;
            self.cell_adj_epoch.fill(1);
            self.cell_imm_epoch.fill(1);
            self.bump_witness_gen();
            2
        } else {
            self.local_epoch_seq = next;
            next
        }
    }

    #[inline]
    fn bump_witness_gen(&mut self) {
        let next = self.witness_gen.wrapping_add(1);
        if next == 0 {
            self.witness_gen = 1;
            self.witnesses.clear();
        } else {
            self.witness_gen = next;
        }
    }

    #[inline]
    pub(crate) fn clear_all_occ_f64(&mut self) {
        self.occ_f64_valid.fill(0);
    }

    #[inline]
    pub(crate) fn invalidate_occ_f64(&mut self, cell: usize) {
        if cell < self.occ_f64_valid.len() {
            self.occ_f64_valid[cell] = 0;
        }
    }

    #[inline]
    pub(crate) fn prepare_occ_f64_step(&mut self, road_ptr: usize, n: usize) {
        if self.occ_f64_road_ptr != road_ptr || self.occ_f64_valid.len() != n {
            self.occ_f64_road_ptr = road_ptr;
            self.occ_f64_valid.clear();
            self.occ_f64_valid.resize(n, 0);
            self.occ_f64_val.resize(n, 0.0);
            self.occ_f64_sig.resize(n, (0, 0, 0, 0));
        }
    }

    #[inline]
    pub(crate) fn get_or_compute_occ_f64(
        &mut self,
        cell: usize,
        q: &std::collections::VecDeque<QimAtom>,
        compute: impl FnOnce(&std::collections::VecDeque<QimAtom>) -> f64,
    ) -> f64 {
        if q.is_empty() {
            return 0.0;
        }
        let front = q.front().unwrap();
        let back = q.back().unwrap();
        let sig = (
            q.len() as u32,
            front.id,
            back.id,
            front.tag ^ back.tag.rotate_left(16),
        );
        if self.occ_f64_valid[cell] != 0 && self.occ_f64_sig[cell] == sig {
            return self.occ_f64_val[cell];
        }
        let val = compute(q);
        self.occ_f64_sig[cell] = sig;
        self.occ_f64_val[cell] = val;
        self.occ_f64_valid[cell] = 1;
        val
    }

    #[inline]
    fn note_cell_occ_mut(&mut self, c: usize) {
        let ep = self.next_local_epoch();
        if c < self.cell_adj_epoch.len() {
            self.cell_adj_epoch[c] = ep;
            self.cell_imm_epoch[c] = ep;
        }
        self.invalidate_occ_f64(c);
    }

    #[inline]
    fn note_cell_adj_out_mut(&mut self, u: usize) {
        let ep = self.next_local_epoch();
        if u < self.cell_adj_epoch.len() {
            self.cell_adj_epoch[u] = ep;
        }
    }

    #[inline]
    fn note_cell_imm_out_mut(&mut self, u: usize) {
        let ep = self.next_local_epoch();
        if u < self.cell_imm_epoch.len() {
            self.cell_imm_epoch[u] = ep;
        }
    }

    #[inline]
    fn clear_viol_cache(&mut self) {
        for &c in &self.viol_touched {
            if let Some(slot) = self.viol_reach_mask.get_mut(c as usize) {
                *slot = 0;
            }
        }
        self.viol_touched.clear();
        self.viol_cached_sids.clear();
    }

    #[inline]
    fn on_structural_adj_add(&mut self, u: usize, v: usize) {
        self.clear_viol_cache();
        if !self.act_scc_valid {
            return;
        }
        let su = self.act_scc[u];
        let sv = self.act_scc[v];
        if !(su != u32::MAX && sv != u32::MAX && su > sv) {
            self.act_scc_valid = false;
        }
    }

    #[inline]
    fn on_structural_adj_sub(&mut self, u: usize, v: usize) {
        self.clear_viol_cache();
        if !self.act_scc_valid {
            return;
        }
        let su = self.act_scc[u];
        let sv = self.act_scc[v];
        if su != u32::MAX && sv != u32::MAX && su != sv {
            if self.adj_out[u].is_empty() && self.adj_in[u].is_empty() {
                self.act_scc[u] = u32::MAX;
            }
            if self.adj_out[v].is_empty() && self.adj_in[v].is_empty() {
                self.act_scc[v] = u32::MAX;
            }
        } else {
            self.act_scc_valid = false;
        }
    }

    #[inline]
    fn on_structural_imm_add(&mut self, u: usize, v: usize) {
        if !self.imm_scc_valid {
            return;
        }
        let su = self.imm_scc[u];
        let sv = self.imm_scc[v];
        if !(su != u32::MAX && sv != u32::MAX && su > sv) {
            self.imm_scc_valid = false;
        }
    }

    #[inline]
    fn on_structural_imm_sub(&mut self, u: usize, v: usize) {
        if !self.imm_scc_valid {
            return;
        }
        let su = self.imm_scc[u];
        let sv = self.imm_scc[v];
        if su != u32::MAX && sv != u32::MAX && su != sv {
            if self.imm_out[u].is_empty() && self.imm_in[u].is_empty() {
                self.imm_scc[u] = u32::MAX;
            }
            if self.imm_out[v].is_empty() && self.imm_in[v].is_empty() {
                self.imm_scc[v] = u32::MAX;
            }
        } else {
            self.imm_scc_valid = false;
        }
    }

    #[inline]
    pub(crate) fn abort_preview_undo(&mut self) {
        self.undo_active = false;
        self.undo_log.clear();
        self.occ_built = false;
        self.turns_built = false;
        self.act_scc_valid = false;
        self.imm_scc_valid = false;
        self.cached_seq = 0;
        self.bump_witness_gen();
        self.clear_all_occ_f64();
    }

    pub(crate) fn rollback_preview_undo(&mut self) {
        let can_undo = self.undo_active
            && self.undo_was_occ_built
            && self.occ_built
            && self.rebuild_gen == self.undo_saved_rebuild_gen
            && self.undo_saved_seq != 0;
        self.undo_active = false;
        if !can_undo {
            self.abort_preview_undo();
            return;
        }
        while let Some(op) = self.undo_log.pop() {
            match op {
                CgUndoOp::Occ { cell, old_occ, old_veh } => {
                    let c = cell as usize;
                    let cur_occ = self.occ_int[c];
                    let cur_veh = self.veh_cnt[c];
                    let stor = self.stor_int[c];
                    self.occ_int[c] = old_occ;
                    self.veh_cnt[c] = old_veh;
                    self.note_cell_occ_mut(c);
                    self.note_act_occ_change(c, stor, cur_occ, old_occ, cur_veh, old_veh);
                    self.note_imm_occ_change(c, stor, cur_occ, old_occ);
                    let tc = self.topo_scc[c];
                    let was_zero = self.scc_tight_cnt[tc as usize] == 0;
                    update_tight(
                        &mut self.scc_tight_cnt,
                        &self.topo_scc,
                        stor,
                        self.global_fmax,
                        cur_occ,
                        old_occ,
                        c,
                    );
                    if was_zero && self.scc_tight_cnt[tc as usize] > 0 {
                        self.mark_dirty_scc(tc);
                    }
                    self.bump_scc_epoch(tc as usize);
                }
                CgUndoOp::AdjAdded { u, v, k } => {
                    self.note_cell_adj_out_mut(u as usize);
                    if adj_sub(&mut self.adj_out, &mut self.adj_in, u as usize, v, k as usize) {
                        self.on_structural_adj_sub(u as usize, v as usize);
                    }
                }
                CgUndoOp::AdjRemoved { u, v, k } => {
                    self.note_cell_adj_out_mut(u as usize);
                    if adj_add(&mut self.adj_out, &mut self.adj_in, u as usize, v, k as usize) {
                        self.on_structural_adj_add(u as usize, v as usize);
                    }
                }
                CgUndoOp::ImmAdded { u, v, k } => {
                    self.note_cell_imm_out_mut(u as usize);
                    if adj_sub(&mut self.imm_out, &mut self.imm_in, u as usize, v, k as usize) {
                        self.on_structural_imm_sub(u as usize, v as usize);
                    }
                }
                CgUndoOp::ImmRemoved { u, v, k } => {
                    self.note_cell_imm_out_mut(u as usize);
                    if adj_add(&mut self.imm_out, &mut self.imm_in, u as usize, v, k as usize) {
                        self.on_structural_imm_add(u as usize, v as usize);
                    }
                }
            }
        }
        if self.undo_act_rebuilt {
            self.act_scc_valid = false;
        }
        if self.undo_imm_rebuilt {
            self.imm_scc_valid = false;
        }
        if self.undo_imm_rebuilt || self.undo_act_rebuilt {
            self.bump_witness_gen();
        }
        self.cached_seq = self.undo_saved_seq;
    }

    fn run_tarjan(&mut self, n: usize) {
        self.rebuild_gen = self.rebuild_gen.wrapping_add(1);
        let next_tg = self.topo_run_gen.wrapping_add(1);
        if next_tg == 0 {
            self.topo_run_gen = 1;
            self.pos_certs.clear();
        } else {
            self.topo_run_gen = next_tg;
        }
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
        self.fwd_parent.clear();
        self.fwd_parent.resize(n, u32::MAX);
        self.bwd_parent.clear();
        self.bwd_parent.resize(n, u32::MAX);
        self.scc_pos.clear();
        self.scc_pos.resize(n, u32::MAX);
        self.pos_certs.resize_with(4 * n, CgPosCert::default);
        self.pos_certs.truncate(4 * n);
        self.pos_cert_hand.clear();
        self.pos_cert_hand.resize(2 * n, 0);
        self.stamp = 0;
        self.occ_built = false;
        self.turns_built = false;
        self.act_scc_valid = false;
        self.imm_scc_valid = false;
        self.cached_seq = 0;
        self.bump_witness_gen();
        self.clear_all_occ_f64();
        self.cell_adj_epoch.clear();
        self.cell_adj_epoch.resize(n, 1);
        self.cell_imm_epoch.clear();
        self.cell_imm_epoch.resize(n, 1);
        if self.viol_reach_mask.len() != n {
            self.viol_reach_mask.clear();
            self.viol_reach_mask.resize(n, 0);
            self.viol_touched.clear();
            self.viol_cached_sids.clear();
        } else {
            self.clear_viol_cache();
        }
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
                            // Tarjan assigns SCC IDs in reverse topological order (src >= dst).
                            // Forward edges (su > sv) cannot merge SCCs or create new cycles.
                            if su < sv || (u == v && !self.topo_scc_cyclic[su as usize]) {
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
        self.rebuild_gen = self.rebuild_gen.wrapping_add(1);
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
            let mut all_ge = true;
            for ci in 0..n {
                let st = cg_storage_int(road, s.scale, s.law, ci);
                self.stor_int[ci] = st;
                let tc = self.topo_scc[ci] as usize;
                if self.topo_scc_cyclic[tc] && st < self.global_fmax {
                    all_ge = false;
                }
            }
            self.all_cyclic_stor_ge_global_fmax = all_ge;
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
                if self.stor_int[ci] < self.global_fmax {
                    self.mark_dirty_scc(tc);
                    self.scc_tight_cnt[tc as usize] += 1;
                }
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
        self.bump_witness_gen();
        self.clear_all_occ_f64();
        if self.cell_adj_epoch.len() != n {
            self.cell_adj_epoch.resize(n, 1);
            self.cell_imm_epoch.resize(n, 1);
        }
        self.occ_built = true;
        self.turns_built = false;
        self.act_scc_valid = false;
        self.imm_scc_valid = false;
    }

    fn build_turns(
        &mut self,
        road: &V1Road,
        s: &QimRoadState,
        ext: &[(Vec<usize>, usize)],
        position: &[usize],
        incoming: &[Vec<(QimAtom, (f64, f64))>],
    ) {
        self.rebuild_gen = self.rebuild_gen.wrapping_add(1);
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
                        let _ = adj_add(&mut self.adj_out, &mut self.adj_in, u, v as u32, k);
                        if step_i == 0 {
                            let _ = adj_add(&mut self.imm_out, &mut self.imm_in, u, v as u32, k);
                        }
                    }
                }
            }
        }
        self.bump_all_scc_epochs();
        self.bump_witness_gen();
        self.turns_built = true;
        self.act_scc_valid = false;
        self.imm_scc_valid = false;
    }

    #[inline]
    fn ensure_active_sccs(&mut self, n: usize) {
        if !self.act_scc_valid {
            self.rebuild_active_sccs(n);
        }
    }

    #[inline]
    fn ensure_imm_sccs(&mut self, n: usize) {
        if !self.imm_scc_valid {
            self.rebuild_imm_sccs(n);
        }
    }

    #[inline]
    fn next_act_epoch(&mut self) -> u64 {
        let next = self.act_epoch_seq.wrapping_add(1);
        if next == 0 {
            self.act_epoch_seq = 1;
            self.memo.fill(CgMemoSlot::default());
            for meta in &mut self.act_meta {
                meta.certs = [ActFmaxCert::default(); 3];
                meta.occ_epoch = 1;
            }
            for im in &mut self.imm_meta {
                im.occ_epoch = 1;
            }
            1
        } else {
            self.act_epoch_seq = next;
            next
        }
    }

    #[inline]
    fn note_imm_occ_change(&mut self, cell: usize, stor: i64, old_occ: i64, new_occ: i64) {
        if !self.imm_scc_valid {
            return;
        }
        let isid = self.imm_scc[cell];
        if isid == u32::MAX || self.imm_meta[isid as usize].node_len < 2 {
            return;
        }
        let new_epoch = self.next_act_epoch();
        let meta = &mut self.imm_meta[isid as usize];
        let was_tight = stor - old_occ < self.global_fmax;
        let now_tight = stor - new_occ < self.global_fmax;
        if was_tight != now_tight {
            if now_tight {
                meta.tight_cnt += 1;
            } else {
                meta.tight_cnt = meta.tight_cnt.saturating_sub(1);
            }
        }
        meta.occ_epoch = new_epoch;
    }

    fn rebuild_imm_sccs(&mut self, n: usize) {
        if self.undo_active {
            self.undo_imm_rebuilt = true;
        }
        if self.imm_scc.len() != n {
            self.imm_scc.clear();
            self.imm_scc.resize(n, u32::MAX);
        } else {
            for &c in &self.imm_cells {
                self.imm_scc[c as usize] = u32::MAX;
            }
        }
        self.imm_cells.clear();
        for &c in &self.dirty_cells {
            let ci = c as usize;
            if !self.imm_out[ci].is_empty() || !self.imm_in[ci].is_empty() {
                self.imm_cells.push(c);
                self.imm_scc[ci] = u32::MAX;
                self.act_tj_idx[ci] = u32::MAX;
                self.act_tj_on[ci] = 0;
            }
        }
        self.imm_meta.clear();
        self.act_tj_stack.clear();
        self.act_tj_call.clear();

        let mut next_idx = 0u32;
        for ic_i in 0..self.imm_cells.len() {
            let root = self.imm_cells[ic_i];
            let ri = root as usize;
            if self.act_tj_idx[ri] != u32::MAX {
                continue;
            }
            self.act_tj_idx[ri] = next_idx;
            self.act_tj_low[ri] = next_idx;
            next_idx += 1;
            self.act_tj_stack.push(root);
            self.act_tj_on[ri] = 1;
            self.act_tj_call.push((root, 0));

            while let Some((u, edge_i)) = self.act_tj_call.last_mut() {
                let uu = *u as usize;
                if *edge_i < self.imm_out[uu].len() {
                    let v = self.imm_out[uu][*edge_i].0;
                    let vv = v as usize;
                    *edge_i += 1;
                    if self.act_tj_idx[vv] == u32::MAX {
                        self.act_tj_idx[vv] = next_idx;
                        self.act_tj_low[vv] = next_idx;
                        next_idx += 1;
                        self.act_tj_stack.push(v);
                        self.act_tj_on[vv] = 1;
                        self.act_tj_call.push((v, 0));
                    } else if self.act_tj_on[vv] != 0 && self.act_tj_idx[vv] < self.act_tj_low[uu] {
                        self.act_tj_low[uu] = self.act_tj_idx[vv];
                    }
                } else {
                    let finished = *u;
                    self.act_tj_call.pop();
                    if let Some(&(parent, _)) = self.act_tj_call.last() {
                        let pp = parent as usize;
                        if self.act_tj_low[uu] < self.act_tj_low[pp] {
                            self.act_tj_low[pp] = self.act_tj_low[uu];
                        }
                    }
                    if self.act_tj_low[uu] == self.act_tj_idx[uu] {
                        let isid = self.imm_meta.len() as u32;
                        let start_len = self.act_tj_stack.len();
                        let mut pop_count = 0usize;
                        while let Some(&w) = self.act_tj_stack.get(start_len - 1 - pop_count) {
                            pop_count += 1;
                            if w == finished {
                                break;
                            }
                        }
                        let base_stack = start_len - pop_count;
                        if pop_count == 1 {
                            let w = self.act_tj_stack.pop().unwrap();
                            self.act_tj_on[w as usize] = 0;
                            self.imm_scc[w as usize] = isid;
                            self.imm_meta.push(ImmSccMeta {
                                node_len: 1,
                                ..ImmSccMeta::default()
                            });
                        } else {
                            let mut tight_cnt = 0u32;
                            for local_i in 0..pop_count {
                                let w = self.act_tj_stack[base_stack + local_i];
                                let wi = w as usize;
                                self.act_tj_on[wi] = 0;
                                self.imm_scc[wi] = isid;
                                if self.stor_int[wi] - self.occ_int[wi] < self.global_fmax {
                                    tight_cnt += 1;
                                }
                            }
                            self.act_tj_stack.truncate(base_stack);
                            let ep = self.next_act_epoch();
                            self.imm_meta.push(ImmSccMeta {
                                node_len: pop_count as u32,
                                tight_cnt,
                                occ_epoch: ep,
                            });
                        }
                    }
                }
            }
        }
        for &c in &self.imm_cells {
            let ci = c as usize;
            self.act_tj_idx[ci] = u32::MAX;
            self.act_tj_on[ci] = 0;
        }
        self.bump_witness_gen();
        self.imm_scc_valid = true;
    }

    #[inline]
    fn note_act_occ_change(
        &mut self,
        cell: usize,
        stor: i64,
        old_occ: i64,
        new_occ: i64,
        old_veh: u32,
        new_veh: u32,
    ) {
        if !self.act_scc_valid {
            return;
        }
        let sid = self.act_scc[cell];
        if sid == u32::MAX {
            return;
        }
        if self.act_meta[sid as usize].node_len < 2 {
            return;
        }
        let new_epoch = self.next_act_epoch();
        let meta = &mut self.act_meta[sid as usize];
        let was_tight = stor - old_occ < self.global_fmax;
        let now_tight = stor - new_occ < self.global_fmax;
        if was_tight != now_tight {
            if now_tight {
                meta.tight_cnt += 1;
            } else {
                meta.tight_cnt = meta.tight_cnt.saturating_sub(1);
            }
        }
        if new_veh >= old_veh {
            meta.veh_sum = meta.veh_sum.saturating_add(new_veh - old_veh);
        } else {
            meta.veh_sum = meta.veh_sum.saturating_sub(old_veh - new_veh);
        }
        meta.occ_epoch = new_epoch;
    }

    fn rebuild_active_sccs(&mut self, n: usize) {
        if self.undo_active {
            self.undo_act_rebuilt = true;
        }
        if self.act_scc.len() != n {
            self.act_scc.clear();
            self.act_scc.resize(n, u32::MAX);
            self.act_local_idx.clear();
            self.act_local_idx.resize(n, u32::MAX);
            self.act_tj_idx.clear();
            self.act_tj_idx.resize(n, u32::MAX);
            self.act_tj_low.clear();
            self.act_tj_low.resize(n, 0);
            self.act_tj_on.clear();
            self.act_tj_on.resize(n, 0);
            self.viol_reach_mask.clear();
            self.viol_reach_mask.resize(n, 0);
            self.viol_touched.clear();
            self.viol_cached_sids.clear();
        } else {
            for &c in &self.act_cells {
                let ci = c as usize;
                self.act_scc[ci] = u32::MAX;
                self.act_tj_idx[ci] = u32::MAX;
                self.act_tj_on[ci] = 0;
            }
            self.clear_viol_cache();
        }
        self.act_cells.clear();
        for &c in &self.dirty_cells {
            let ci = c as usize;
            if !self.adj_out[ci].is_empty() || !self.adj_in[ci].is_empty() {
                self.act_cells.push(c);
                self.act_scc[ci] = u32::MAX;
                self.act_tj_idx[ci] = u32::MAX;
                self.act_tj_on[ci] = 0;
            }
        }
        self.act_nodes_flat.clear();
        self.act_meta.clear();
        self.act_tj_stack.clear();
        self.act_tj_call.clear();

        // Iterative Tarjan over `act_cells` on `self.adj_out` (reverse-topological IDs: src >= dst).
        let mut next_idx = 0u32;
        for ac_i in 0..self.act_cells.len() {
            let root = self.act_cells[ac_i];
            let ri = root as usize;
            if self.act_tj_idx[ri] != u32::MAX {
                continue;
            }
            self.act_tj_idx[ri] = next_idx;
            self.act_tj_low[ri] = next_idx;
            next_idx += 1;
            self.act_tj_stack.push(root);
            self.act_tj_on[ri] = 1;
            self.act_tj_call.push((root, 0));

            while let Some((u, edge_i)) = self.act_tj_call.last_mut() {
                let uu = *u as usize;
                if *edge_i < self.adj_out[uu].len() {
                    let v = self.adj_out[uu][*edge_i].0;
                    let vv = v as usize;
                    *edge_i += 1;
                    if self.act_tj_idx[vv] == u32::MAX {
                        self.act_tj_idx[vv] = next_idx;
                        self.act_tj_low[vv] = next_idx;
                        next_idx += 1;
                        self.act_tj_stack.push(v);
                        self.act_tj_on[vv] = 1;
                        self.act_tj_call.push((v, 0));
                    } else if self.act_tj_on[vv] != 0 && self.act_tj_idx[vv] < self.act_tj_low[uu] {
                        self.act_tj_low[uu] = self.act_tj_idx[vv];
                    }
                } else {
                    let finished = *u;
                    self.act_tj_call.pop();
                    if let Some(&(parent, _)) = self.act_tj_call.last() {
                        let pp = parent as usize;
                        if self.act_tj_low[uu] < self.act_tj_low[pp] {
                            self.act_tj_low[pp] = self.act_tj_low[uu];
                        }
                    }
                    if self.act_tj_low[uu] == self.act_tj_idx[uu] {
                        let sid = self.act_meta.len() as u32;
                        let start_len = self.act_tj_stack.len();
                        let mut pop_count = 0usize;
                        while let Some(&w) = self.act_tj_stack.get(start_len - 1 - pop_count) {
                            pop_count += 1;
                            if w == finished {
                                break;
                            }
                        }
                        let base_stack = start_len - pop_count;
                        if pop_count == 1 {
                            let w = self.act_tj_stack.pop().unwrap();
                            self.act_tj_on[w as usize] = 0;
                            self.act_scc[w as usize] = sid;
                            self.act_meta.push(ActSccMeta {
                                node_len: 1,
                                ..ActSccMeta::default()
                            });
                        } else {
                            let node_off = self.act_nodes_flat.len() as u32;
                            for local_i in 0..pop_count {
                                let w = self.act_tj_stack[base_stack + local_i];
                                let wi = w as usize;
                                self.act_tj_on[wi] = 0;
                                self.act_scc[wi] = sid;
                                self.act_local_idx[wi] = local_i as u32;
                                self.act_nodes_flat.push(w);
                            }
                            self.act_tj_stack.truncate(base_stack);
                            let ep = self.next_act_epoch();
                            self.act_meta.push(ActSccMeta {
                                node_off,
                                node_len: pop_count as u32,
                                occ_epoch: ep,
                                ..ActSccMeta::default()
                            });
                        }
                    }
                }
            }
        }

        // Pack flat CSR edges + per-SCC metadata for all `m >= 2` active SCCs.
        let total_nodes = self.act_nodes_flat.len();
        self.act_edge_head.clear();
        self.act_edge_head.reserve(total_nodes + 1);
        self.act_edge_dst.clear();
        self.act_first_in_flat.clear();
        self.act_first_in_flat.resize(total_nodes, u32::MAX);
        for sid in 0..self.act_meta.len() {
            let m = self.act_meta[sid].node_len as usize;
            if m < 2 {
                continue;
            }
            let node_off = self.act_meta[sid].node_off as usize;
            let sid_u32 = sid as u32;
            let mut edge_fmax = 0i64;
            let mut tight_cnt = 0u32;
            let mut veh_sum = 0u32;
            for local_u in 0..m {
                self.act_edge_head.push(self.act_edge_dst.len() as u32);
                let u = self.act_nodes_flat[node_off + local_u] as usize;
                if self.stor_int[u] - self.occ_int[u] < self.global_fmax {
                    tight_cnt += 1;
                }
                veh_sum = veh_sum.saturating_add(self.veh_cnt[u]);
                for &(v, cnt) in &self.adj_out[u] {
                    if self.act_scc[v as usize] != sid_u32 {
                        continue;
                    }
                    let lv = self.act_local_idx[v as usize];
                    self.act_edge_dst.push(lv);
                    if self.act_first_in_flat[node_off + lv as usize] == u32::MAX {
                        self.act_first_in_flat[node_off + lv as usize] = local_u as u32;
                    }
                    for ck in 0..3 {
                        if cnt[ck] > 0 && self.class_fps[ck] > edge_fmax {
                            edge_fmax = self.class_fps[ck];
                        }
                    }
                }
            }
            self.act_meta[sid].edge_fmax = edge_fmax;
            self.act_meta[sid].tight_cnt = tight_cnt;
            self.act_meta[sid].veh_sum = veh_sum;
        }
        self.act_edge_head.push(self.act_edge_dst.len() as u32);
        let need_flat = total_nodes * 3;
        if self.act_pi_flat.len() < need_flat {
            self.act_pi_flat.resize(need_flat, 0);
            self.act_w_flat.resize(need_flat, 0);
        }
        self.act_scc_valid = true;
    }

    fn has_nonpos_cycle_bfct_csr(&mut self, node_off: usize, m: usize) -> bool {
        if m == 0 {
            return false;
        }
        let nodes_plus1 = m + 1;
        let root = m as u32;
        if self.bf_parent.len() < nodes_plus1 {
            self.bf_parent.resize(nodes_plus1, u32::MAX);
        }
        if self.bf_deg.len() < nodes_plus1 {
            self.bf_deg.resize(nodes_plus1, 0);
        }
        if self.bf_prev.len() < nodes_plus1 {
            self.bf_prev.resize(nodes_plus1, 0);
        }
        if self.bf_next.len() < nodes_plus1 {
            self.bf_next.resize(nodes_plus1, 0);
        }
        if self.w_vec.len() < m {
            self.w_vec.resize(m, 0);
        }
        if self.bf_in_q.len() < m {
            self.bf_in_q.resize(m, false);
        }
        if self.dist.len() < m {
            self.dist.resize(m, 0);
        }
        let scale_w = (m as i64) + 1;
        for i in 0..m {
            self.bf_parent[i] = root;
            self.bf_deg[i] = 0;
            self.bf_prev[i] = if i == 0 { root } else { (i - 1) as u32 };
            self.bf_next[i] = if i + 1 == m { root } else { (i + 1) as u32 };
            self.dist[i] = 0;
            self.bf_in_q[i] = false;
            self.w_vec[i] = scale_w.saturating_mul(self.delta[i]).saturating_sub(1);
        }
        self.bf_parent[m] = u32::MAX;
        self.bf_deg[m] = m as u32;
        self.bf_prev[m] = (m - 1) as u32;
        self.bf_next[m] = 0;
        self.bf_queue.clear();

        #[inline]
        fn relax_edge_csr(sc: &mut CgScratch, lu: u32, lv: u32) -> bool {
            let cand = sc.dist[lu as usize].saturating_add(sc.w_vec[lv as usize]);
            if cand >= sc.dist[lv as usize] {
                return false;
            }
            if lu == lv {
                return true;
            }
            let d = sc.bf_deg[lv as usize] as usize;
            if d > 0 {
                let mut cur = sc.bf_next[lv as usize];
                for _ in 0..d {
                    if cur == lu {
                        return true;
                    }
                    let nxt = sc.bf_next[cur as usize];
                    sc.bf_parent[cur as usize] = u32::MAX;
                    sc.bf_in_q[cur as usize] = false;
                    sc.bf_deg[cur as usize] = 0;
                    cur = nxt;
                }
                sc.bf_next[lv as usize] = cur;
                sc.bf_prev[cur as usize] = lv;
                sc.bf_deg[lv as usize] = 0;
            }
            let old_p = sc.bf_parent[lv as usize];
            if old_p != u32::MAX {
                let sub = (d as u32) + 1;
                let mut anc = old_p;
                while anc != u32::MAX {
                    sc.bf_deg[anc as usize] -= sub;
                    anc = sc.bf_parent[anc as usize];
                }
                let p_node = sc.bf_prev[lv as usize];
                let n_node = sc.bf_next[lv as usize];
                sc.bf_next[p_node as usize] = n_node;
                sc.bf_prev[n_node as usize] = p_node;
            }
            sc.dist[lv as usize] = cand;
            sc.bf_parent[lv as usize] = lu;
            sc.bf_deg[lv as usize] = 0;
            let after_lu = sc.bf_next[lu as usize];
            sc.bf_next[lu as usize] = lv;
            sc.bf_prev[lv as usize] = lu;
            sc.bf_next[lv as usize] = after_lu;
            sc.bf_prev[after_lu as usize] = lv;
            let mut anc = lu;
            while anc != u32::MAX {
                sc.bf_deg[anc as usize] += 1;
                anc = sc.bf_parent[anc as usize];
            }
            if !sc.bf_in_q[lv as usize] {
                sc.bf_in_q[lv as usize] = true;
                sc.bf_queue.push(lv);
            }
            false
        }

        for lv in 0..m {
            if self.w_vec[lv] < 0 {
                let lu = self.act_first_in_flat[node_off + lv];
                if lu != u32::MAX && self.bf_parent[lu as usize] != u32::MAX {
                    if relax_edge_csr(self, lu, lv as u32) {
                        return true;
                    }
                }
            }
        }
        let mut q_head = 0usize;
        while q_head < self.bf_queue.len() {
            let lu = self.bf_queue[q_head];
            q_head += 1;
            if !self.bf_in_q[lu as usize] {
                continue;
            }
            self.bf_in_q[lu as usize] = false;
            let e_start = self.act_edge_head[node_off + lu as usize] as usize;
            let e_end = self.act_edge_head[node_off + lu as usize + 1] as usize;
            for ei in e_start..e_end {
                let lv = self.act_edge_dst[ei];
                if relax_edge_csr(self, lu, lv) {
                    return true;
                }
            }
        }
        false
    }

    fn cutoff_dijkstra_csr(
        &mut self,
        node_off: usize,
        m: usize,
        cert_base: usize,
        j_loc: u32,
        delta_j: i64,
    ) -> bool {
        if self.dijk_seen.len() < m {
            self.dijk_seen.resize(m, 0);
        }
        if self.dijk_dist.len() < m {
            self.dijk_dist.resize(m, 0);
        }
        self.dijk_stamp = self.dijk_stamp.wrapping_add(1);
        if self.dijk_stamp == 0 {
            self.dijk_seen.fill(0);
            self.dijk_stamp = 1;
        }
        let stamp = self.dijk_stamp;
        self.dijk_heap.clear();
        let pi = &self.act_pi_flat[cert_base..cert_base + m];
        let wb = &self.act_w_flat[cert_base..cert_base + m];
        let jl = j_loc as usize;
        let pi_j = pi[jl];
        let es = self.act_edge_head[node_off + jl] as usize;
        let ee = self.act_edge_head[node_off + jl + 1] as usize;
        for &lv in &self.act_edge_dst[es..ee] {
            let lvi = lv as usize;
            let rw = pi_j + wb[lvi] - pi[lvi];
            if rw < delta_j {
                if lv == j_loc {
                    return true;
                }
                if self.dijk_seen[lvi] != stamp || rw < self.dijk_dist[lvi] {
                    self.dijk_seen[lvi] = stamp;
                    self.dijk_dist[lvi] = rw;
                    self.dijk_heap.push(std::cmp::Reverse((rw, lv)));
                }
            }
        }
        while let Some(std::cmp::Reverse((d, u))) = self.dijk_heap.pop() {
            if d >= delta_j {
                return false;
            }
            if u == j_loc {
                return true;
            }
            let ui = u as usize;
            if d > self.dijk_dist[ui] {
                continue;
            }
            let pi_u = pi[ui];
            let es = self.act_edge_head[node_off + ui] as usize;
            let ee = self.act_edge_head[node_off + ui + 1] as usize;
            for &lv in &self.act_edge_dst[es..ee] {
                let lvi = lv as usize;
                let rw = pi_u + wb[lvi] - pi[lvi];
                let Some(nd) = d.checked_add(rw) else { continue };
                if nd < delta_j {
                    if lv == j_loc {
                        return true;
                    }
                    if self.dijk_seen[lvi] != stamp || nd < self.dijk_dist[lvi] {
                        self.dijk_seen[lvi] = stamp;
                        self.dijk_dist[lvi] = nd;
                        self.dijk_heap.push(std::cmp::Reverse((nd, lv)));
                    }
                }
            }
        }
        false
    }

    fn ensure_act_fmax_cert(&mut self, sid: u32, fmax: i64) -> (usize, CertKind) {
        let si = sid as usize;
        let (node_off, m, occ_epoch) = {
            let meta = &self.act_meta[si];
            (meta.node_off as usize, meta.node_len as usize, meta.occ_epoch)
        };
        let stride = self.act_nodes_flat.len();
        if let Some((k, c)) = self.act_meta[si].certs.iter().enumerate().find(|(_, c)| {
            c.epoch == occ_epoch && c.fmax == fmax && c.kind != CertKind::Empty
        }) {
            return (k, c.kind);
        }
        let pick = {
            let meta = &mut self.act_meta[si];
            if let Some(k) = meta
                .certs
                .iter()
                .position(|c| c.epoch != occ_epoch || c.kind == CertKind::Empty)
            {
                k
            } else {
                let k = (meta.next_cert_slot as usize) % 3;
                meta.next_cert_slot = meta.next_cert_slot.wrapping_add(1);
                k
            }
        };
        let cert_base = pick * stride + node_off;
        self.delta.clear();
        self.delta.reserve(m);
        let mut empty_stor_sum = 0i64;
        let mut all_stor_ge_fmax = true;
        let mut all_delta_base_pos = true;
        let mut room_cnt = 0u32;
        let mut sole_room_cell = u32::MAX;
        for local_i in 0..m {
            let u = self.act_nodes_flat[node_off + local_i];
            let ui = u as usize;
            let stor = self.stor_int[ui];
            if stor < fmax {
                all_stor_ge_fmax = false;
            }
            empty_stor_sum = empty_stor_sum.saturating_add(stor);
            let d = (stor - self.occ_int[ui]) - (fmax - 1);
            if d <= 0 {
                all_delta_base_pos = false;
            } else {
                room_cnt += 1;
                sole_room_cell = u;
            }
            self.delta.push(d);
        }
        let built = if !all_stor_ge_fmax
            || empty_stor_sum < (m as i64).saturating_mul(fmax - 1).saturating_add(1)
        {
            CertKind::Degenerate {
                room_cnt,
                sole_room_cell,
            }
        } else if all_delta_base_pos {
            let scale_w = (m as i64) + 1;
            let mut ok = true;
            for local_i in 0..m {
                if let Some(wb) = scale_w
                    .checked_mul(self.delta[local_i])
                    .and_then(|x| x.checked_sub(1))
                {
                    self.act_pi_flat[cert_base + local_i] = 0;
                    self.act_w_flat[cert_base + local_i] = wb;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                CertKind::AllBasePos
            } else {
                CertKind::Fallback
            }
        } else if self.has_nonpos_cycle_bfct_csr(node_off, m) {
            CertKind::BaseViolated
        } else {
            // Self-verify Johnson potentials on every CSR edge before certifying.
            let mut ok = true;
            let scale_w = (m as i64) + 1;
            for local_u in 0..m {
                if scale_w
                    .checked_mul(self.delta[local_u])
                    .and_then(|x| x.checked_sub(1))
                    .is_none()
                {
                    ok = false;
                    break;
                }
                let pi_u = self.dist[local_u];
                let es = self.act_edge_head[node_off + local_u] as usize;
                let ee = self.act_edge_head[node_off + local_u + 1] as usize;
                for &lv in &self.act_edge_dst[es..ee] {
                    let lvi = lv as usize;
                    match pi_u
                        .checked_add(self.w_vec[lvi])
                        .and_then(|x| x.checked_sub(self.dist[lvi]))
                    {
                        Some(rw) if rw >= 0 => {}
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    break;
                }
            }
            if ok {
                self.act_pi_flat[cert_base..cert_base + m].copy_from_slice(&self.dist[..m]);
                self.act_w_flat[cert_base..cert_base + m].copy_from_slice(&self.w_vec[..m]);
                CertKind::PotentialReady
            } else {
                CertKind::Fallback
            }
        };
        self.act_meta[si].certs[pick] = ActFmaxCert {
            epoch: occ_epoch,
            fmax,
            kind: built,
        };
        (pick, built)
    }

    fn is_act_scc_base_violated(&mut self, sid: u32, fp_int: i64) -> bool {
        let meta = self.act_meta[sid as usize];
        if meta.node_len < 2 || meta.tight_cnt == 0 {
            return false;
        }
        let f_sub = fp_int.max(meta.edge_fmax);
        if f_sub <= 0 {
            return false;
        }
        self.ensure_act_fmax_cert(sid, f_sub).1 == CertKind::BaseViolated
    }

    fn act_scc_reaches_cell_in_adj(&mut self, sid_k: u32, target: usize) -> bool {
        if self.adj_in[target].is_empty() {
            return false;
        }
        if self.adj_in[target]
            .iter()
            .any(|&(u, _)| self.act_scc[u as usize] == sid_k)
        {
            return true;
        }
        if let Some(pos) = self.viol_cached_sids.iter().position(|&s| s == sid_k) {
            let bit = 1u8 << pos;
            return (self.viol_reach_mask[target] & bit) != 0;
        }
        if self.viol_cached_sids.len() < 8 {
            let bit = 1u8 << self.viol_cached_sids.len();
            self.viol_cached_sids.push(sid_k);
            let meta = self.act_meta[sid_k as usize];
            let node_off = meta.node_off as usize;
            let m = meta.node_len as usize;
            self.viol_bfs_q.clear();
            for local_i in 0..m {
                let u = self.act_nodes_flat[node_off + local_i];
                let ui = u as usize;
                if (self.viol_reach_mask[ui] & bit) == 0 {
                    if self.viol_reach_mask[ui] == 0 {
                        self.viol_touched.push(u);
                    }
                    self.viol_reach_mask[ui] |= bit;
                    self.viol_bfs_q.push(u);
                }
            }
            let mut head = 0usize;
            while head < self.viol_bfs_q.len() {
                let u = self.viol_bfs_q[head] as usize;
                head += 1;
                for &(v, _) in &self.adj_out[u] {
                    let vi = v as usize;
                    if (self.viol_reach_mask[vi] & bit) == 0 {
                        if self.viol_reach_mask[vi] == 0 {
                            self.viol_touched.push(v);
                        }
                        self.viol_reach_mask[vi] |= bit;
                        self.viol_bfs_q.push(v);
                    }
                }
            }
            return (self.viol_reach_mask[target] & bit) != 0;
        }
        // Fallback if >8 distinct BaseViolated SCCs exist in one step (does not clobber extra_edges).
        let start = self.act_nodes_flat[self.act_meta[sid_k as usize].node_off as usize] as usize;
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.fwd_seen.fill(0);
            self.bwd_seen.fill(0);
            self.stamp = 1;
        }
        self.queue.clear();
        self.frontier_curr.clear();
        let reached = self.reaches_in_adj(start, target);
        self.queue.clear();
        self.frontier_curr.clear();
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.fwd_seen.fill(0);
            self.bwd_seen.fill(0);
            self.stamp = 1;
        }
        reached
    }

    fn eval_act_scc_fast(
        &mut self,
        sid: u32,
        j: usize,
        fp_int: i64,
        j_was_tight: bool,
        j_now_tight: bool,
    ) -> Option<bool> {
        let si = sid as usize;
        let (node_off, m, edge_fmax, tight_cnt, veh_sum, occ_epoch) = {
            let meta = &self.act_meta[si];
            (
                meta.node_off as usize,
                meta.node_len as usize,
                meta.edge_fmax,
                meta.tight_cnt,
                meta.veh_sum,
                meta.occ_epoch,
            )
        };
        if m <= 1 {
            return Some(false);
        }
        let has_tight = j_now_tight || (tight_cnt.saturating_sub(j_was_tight as u32) > 0);
        if !has_tight {
            return Some(false);
        }
        let stor_j = self.stor_int[j];
        let occ_j = self.occ_int[j];
        if 1u32.saturating_add(veh_sum) <= 1 && stor_j >= fp_int {
            return Some(false);
        }
        let fmax = fp_int.max(edge_fmax);
        if fmax <= 0 {
            return Some(false);
        }
        let stride = self.act_nodes_flat.len();
        let (slot, cert_kind) = self.ensure_act_fmax_cert(sid, fmax);
        let cert_base = slot * stride + node_off;
        match cert_kind {
            CertKind::BaseViolated => Some(true),
            CertKind::Degenerate {
                room_cnt,
                sole_room_cell,
            } => {
                let d_j = (stor_j - (occ_j + fp_int)) - (fmax - 1);
                let has_room =
                    room_cnt >= 2 || (room_cnt == 1 && sole_room_cell != j as u32) || d_j >= 1;
                Some(!has_room)
            }
            CertKind::AllBasePos | CertKind::PotentialReady => {
                if cert_kind == CertKind::AllBasePos {
                    if (stor_j - (occ_j + fp_int)) - (fmax - 1) >= 1 {
                        return Some(false);
                    }
                } else if fp_int == 0 {
                    return Some(false);
                }
                let Some(delta_j) = ((m as i64) + 1)
                    .checked_mul(fp_int)
                    .filter(|&d| d < i64::MAX)
                else {
                    return None;
                };
                let memo_fp = i32::try_from(fp_int).ok();
                let flags = 3u8 << 1;
                let e0 = fmax as u64;
                let memo_idx = memo_fp.map(|fp32| {
                    self.ensure_memo();
                    cg_memo_index(sid, 0, j as u32, fp32, flags, e0)
                });
                if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
                    let s_slot = self.memo[idx];
                    if s_slot.epoch == occ_epoch
                        && s_slot.tj == sid
                        && s_slot.from_plus1 == 0
                        && s_slot.j == j as u32
                        && s_slot.fp_int == fp32
                        && s_slot.flags == flags
                        && s_slot.e0 == e0
                    {
                        return Some(s_slot.res);
                    }
                }
                let j_loc = self.act_local_idx[j];
                let res = self.cutoff_dijkstra_csr(node_off, m, cert_base, j_loc, delta_j);
                if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
                    self.memo[idx] = CgMemoSlot {
                        epoch: occ_epoch,
                        e0,
                        tj: sid,
                        from_plus1: 0,
                        j: j as u32,
                        fp_int: fp32,
                        flags,
                        res,
                    };
                }
                Some(res)
            }
            CertKind::Fallback | CertKind::Empty => None,
        }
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

    /// Updates cached active-turn edges in O(hops) when a resident atom sitting at `j`
    /// switches route tag in-place without changing occupancy, footprint, or class.
    /// Falls back cleanly by setting `s.cg_seq = 0` whenever state is unsynced, Tarjan
    /// rebuilds `TopoSCC`, or class/footprint/offset invariants do not hold.
    pub(crate) fn on_in_place_tag_switch(
        &mut self,
        road: &V1Road,
        s: &mut QimRoadState,
        j: usize,
        old_atom: &QimAtom,
        new_tag: u32,
    ) {
        if old_atom.tag == new_tag {
            return;
        }
        self.invalidate_occ_f64(j);
        self.rebuild_gen = self.rebuild_gen.wrapping_add(1);
        if !s.cycle_guard_causal
            || s.cg_seq == 0
            || s.cg_seq != self.cached_seq
            || !self.occ_built
            || s.scale.to_bits() != self.step_scale_bits
            || s.law.code() != self.step_law
        {
            s.cg_seq = 0;
            return;
        }
        let n = s.cells.len();
        if j >= n {
            s.cg_seq = 0;
            return;
        }
        self.ensure_topo(road, &s.extra_routes, n);
        if !self.occ_built || self.cached_seq != s.cg_seq {
            s.cg_seq = 0;
            return;
        }
        let tj = self.topo_scc[j];
        if !self.topo_scc_cyclic[tj as usize] {
            return;
        }
        let (old_k, old_fp) = cg_fp_int(road, &s.extra_routes, old_atom);
        let mut new_atom = *old_atom;
        new_atom.tag = new_tag;
        let (new_k, new_fp) = cg_fp_int(road, &s.extra_routes, &new_atom);
        if old_k != new_k || old_fp != new_fp {
            s.cg_seq = 0;
            return;
        }
        if !self.turns_built {
            self.bump_scc_epoch(tj as usize);
            return;
        }
        let off = old_atom.offset as usize;
        let old_path = road.qim_path_ext(&s.extra_routes, old_atom.tag);
        let new_path = road.qim_path_ext(&s.extra_routes, new_tag);
        if off >= old_path.len() || off >= new_path.len() || old_path[off] != j || new_path[off] != j {
            s.cg_seq = 0;
            return;
        }
        for (step_i, w) in old_path[off..].windows(2).enumerate() {
            let (u, v) = (w[0], w[1]);
            if self.topo_scc[v] != tj {
                break;
            }
            self.note_cell_adj_out_mut(u);
            if adj_sub(&mut self.adj_out, &mut self.adj_in, u, v as u32, old_k) {
                self.on_structural_adj_sub(u, v);
            }
            if step_i == 0 {
                self.note_cell_imm_out_mut(u);
                if adj_sub(&mut self.imm_out, &mut self.imm_in, u, v as u32, old_k) {
                    self.on_structural_imm_sub(u, v);
                }
            }
        }
        for (step_i, w) in new_path[off..].windows(2).enumerate() {
            let (u, v) = (w[0], w[1]);
            if self.topo_scc[v] != tj {
                break;
            }
            self.mark_dirty_cell(u);
            self.mark_dirty_cell(v);
            self.note_cell_adj_out_mut(u);
            if adj_add(&mut self.adj_out, &mut self.adj_in, u, v as u32, new_k) {
                self.on_structural_adj_add(u, v);
            }
            if step_i == 0 {
                self.note_cell_imm_out_mut(u);
                if adj_add(&mut self.imm_out, &mut self.imm_in, u, v as u32, new_k) {
                    self.on_structural_imm_add(u, v);
                }
            }
        }
        self.bump_scc_epoch(tj as usize);
    }

    /// Exact Cherkassky–Goldberg / Tarjan subtree-disassembly FIFO Bellman-Ford (`BFCT`)
    /// specialized to vertex-entry weights `W(u -> v) = (m + 1) * delta[v] - 1`.
    /// Returns `true` iff `scc_out[..m]` contains a directed cycle with `sum delta <= 0`.
    fn has_nonpos_cycle_bfct(&mut self, m: usize) -> bool {
        if m == 0 {
            return false;
        }
        let nodes_plus1 = m + 1;
        let root = m as u32;
        if self.bf_parent.len() < nodes_plus1 {
            self.bf_parent.resize(nodes_plus1, u32::MAX);
        }
        if self.bf_last_edge.len() < nodes_plus1 {
            self.bf_last_edge.resize(nodes_plus1, u32::MAX);
        }
        if self.bf_deg.len() < nodes_plus1 {
            self.bf_deg.resize(nodes_plus1, 0);
        }
        if self.bf_prev.len() < nodes_plus1 {
            self.bf_prev.resize(nodes_plus1, 0);
        }
        if self.bf_next.len() < nodes_plus1 {
            self.bf_next.resize(nodes_plus1, 0);
        }
        if self.w_vec.len() < m {
            self.w_vec.resize(m, 0);
        }
        if self.bf_in_q.len() < m {
            self.bf_in_q.resize(m, false);
        }
        if self.dist.len() < m {
            self.dist.resize(m, 0);
        }
        let scale_w = (m as i64) + 1;
        for i in 0..m {
            self.bf_parent[i] = root;
            self.bf_last_edge[i] = root;
            self.bf_deg[i] = 0;
            self.bf_prev[i] = if i == 0 { root } else { (i - 1) as u32 };
            self.bf_next[i] = if i + 1 == m { root } else { (i + 1) as u32 };
            self.dist[i] = 0;
            self.bf_in_q[i] = false;
            self.w_vec[i] = scale_w.saturating_mul(self.delta[i]).saturating_sub(1);
        }
        self.bf_parent[m] = u32::MAX;
        self.bf_last_edge[m] = u32::MAX;
        self.bf_hit_edge = (u32::MAX, u32::MAX);
        self.bf_deg[m] = m as u32;
        self.bf_prev[m] = (m - 1) as u32;
        self.bf_next[m] = 0;
        self.bf_queue.clear();

        #[inline]
        fn relax_edge(sc: &mut CgScratch, lu: u32, lv: u32) -> bool {
            let cand = sc.dist[lu as usize].saturating_add(sc.w_vec[lv as usize]);
            if cand >= sc.dist[lv as usize] {
                return false;
            }
            if lu == lv {
                sc.bf_hit_edge = (lu, lv);
                return true;
            }
            let d = sc.bf_deg[lv as usize] as usize;
            if d > 0 {
                let mut cur = sc.bf_next[lv as usize];
                for _ in 0..d {
                    if cur == lu {
                        sc.bf_hit_edge = (lu, lv);
                        return true;
                    }
                    let nxt = sc.bf_next[cur as usize];
                    sc.bf_parent[cur as usize] = u32::MAX;
                    sc.bf_in_q[cur as usize] = false;
                    sc.bf_deg[cur as usize] = 0;
                    cur = nxt;
                }
                sc.bf_next[lv as usize] = cur;
                sc.bf_prev[cur as usize] = lv;
                sc.bf_deg[lv as usize] = 0;
            }
            let old_p = sc.bf_parent[lv as usize];
            if old_p != u32::MAX {
                let sub = (d as u32) + 1;
                let mut anc = old_p;
                while anc != u32::MAX {
                    sc.bf_deg[anc as usize] -= sub;
                    anc = sc.bf_parent[anc as usize];
                }
                let p_node = sc.bf_prev[lv as usize];
                let n_node = sc.bf_next[lv as usize];
                sc.bf_next[p_node as usize] = n_node;
                sc.bf_prev[n_node as usize] = p_node;
            }
            sc.dist[lv as usize] = cand;
            sc.bf_parent[lv as usize] = lu;
            sc.bf_last_edge[lv as usize] = lu;
            sc.bf_deg[lv as usize] = 0;
            let after_lu = sc.bf_next[lu as usize];
            sc.bf_next[lu as usize] = lv;
            sc.bf_prev[lv as usize] = lu;
            sc.bf_next[lv as usize] = after_lu;
            sc.bf_prev[after_lu as usize] = lv;
            let mut anc = lu;
            while anc != u32::MAX {
                sc.bf_deg[anc as usize] += 1;
                anc = sc.bf_parent[anc as usize];
            }
            if !sc.bf_in_q[lv as usize] {
                sc.bf_in_q[lv as usize] = true;
                sc.bf_queue.push(lv);
            }
            false
        }

        // Pass 0: seed every vertex with W < 0 using its first incoming neighbor.
        for lv in 0..m {
            if self.w_vec[lv] < 0 {
                let lu = self.first_in[lv];
                if lu != u32::MAX && self.bf_parent[lu as usize] != u32::MAX {
                    if relax_edge(self, lu, lv as u32) {
                        return true;
                    }
                }
            }
        }
        let mut q_head = 0usize;
        while q_head < self.bf_queue.len() {
            let lu = self.bf_queue[q_head];
            q_head += 1;
            if !self.bf_in_q[lu as usize] {
                continue;
            }
            self.bf_in_q[lu as usize] = false;
            for ei in 0..self.scc_out[lu as usize].len() {
                let lv = self.scc_out[lu as usize][ei];
                if relax_edge(self, lu, lv) {
                    return true;
                }
            }
        }
        false
    }

    #[inline]
    fn has_active_edge(adj: &[Vec<(u32, [u32; 3])>], extra: &[(u32, u32)], u: u32, v: u32) -> bool {
        let row = &adj[u as usize];
        let in_adj = if row.len() <= 8 {
            row.iter().any(|&(x, _)| x == v)
        } else {
            row.binary_search_by_key(&v, |x| x.0).is_ok()
        };
        in_adj || (!extra.is_empty() && extra.contains(&(u, v)))
    }

    fn try_pos_cert(&mut self, j: usize, avoid: Option<usize>, fp_int: i64, use_imm: bool) -> bool {
        if !self.all_cyclic_stor_ge_global_fmax
            || self.topo_run_gen == 0
            || 4 * j + 3 >= self.pos_certs.len()
        {
            return false;
        }
        let g_out = if use_imm { &self.imm_out } else { &self.adj_out };
        let base = 4 * j + if use_imm { 2 } else { 0 };
        let ju = j as u32;
        for slot_i in base..base + 2 {
            let cert = &self.pos_certs[slot_i];
            if cert.topo_run_gen != self.topo_run_gen
                || cert.j != ju
                || cert.use_imm != use_imm
                || cert.cycle.len() < 2
            {
                continue;
            }
            if cert.fmax_from_cand && fp_int < cert.f_cert {
                continue;
            }
            let f_minus1 = (cert.f_cert as i128) - 1;
            let mut any_veh = false;
            let mut sum_delta = 0i128;
            for &w in &cert.cycle {
                let wi = w as usize;
                if self.veh_cnt[wi] > 0 {
                    any_veh = true;
                }
                let occ = self.occ_int[wi] + if wi == j { fp_int } else { 0 };
                sum_delta += ((self.stor_int[wi] - occ) as i128) - f_minus1;
            }
            if !any_veh || sum_delta > 0 {
                continue;
            }
            if let Some(av) = avoid {
                if cert.verts.binary_search(&(av as u32)).is_ok() {
                    continue;
                }
            }
            if !cert.fmax_from_cand {
                let (uf, vf, ck) = cert.fmax_edge;
                let cki = ck as usize;
                if cki >= 3 || self.class_fps[cki] < cert.f_cert {
                    continue;
                }
                let row = &g_out[uf as usize];
                let ok_f = if row.len() <= 8 {
                    row.iter().any(|&(x, cnt)| x == vf && cnt[cki] > 0)
                } else {
                    row.binary_search_by_key(&vf, |x| x.0)
                        .is_ok_and(|pos| row[pos].1[cki] > 0)
                };
                if !ok_f {
                    continue;
                }
            }
            if cert
                .edges
                .iter()
                .all(|&(u, v)| Self::has_active_edge(g_out, &self.extra_edges, u, v))
            {
                #[cfg(test)]
                {
                    self.pos_cert_hits += 1;
                }
                return true;
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn store_pos_cert(
        &mut self,
        tj: u32,
        avoid: Option<usize>,
        j: usize,
        m: usize,
        fp_int: i64,
        fmax: i64,
        fmax_witness_edge: Option<(u32, u32, u8)>,
        use_imm: bool,
    ) {
        if !self.all_cyclic_stor_ge_global_fmax
            || self.topo_run_gen == 0
            || 4 * j + 3 >= self.pos_certs.len()
        {
            return;
        }
        let (lu, lv) = self.bf_hit_edge;
        if lu as usize >= m || lv as usize >= m || lu == lv {
            return;
        }
        let mut cycle = Vec::new();
        let mut cur = lu;
        let mut steps = 0usize;
        while cur != lv {
            if cur as usize >= m || steps >= m {
                return;
            }
            cycle.push(self.scc_nodes[cur as usize]);
            cur = self.bf_last_edge[cur as usize];
            steps += 1;
        }
        cycle.push(self.scc_nodes[lv as usize]);
        cycle.reverse();
        if cycle.len() < 2 || cycle.len() > 256 {
            return;
        }
        let mut uniq = cycle.clone();
        uniq.sort_unstable();
        if uniq.windows(2).any(|w| w[0] == w[1]) {
            return;
        }
        if let Some(av) = avoid {
            if uniq.binary_search(&(av as u32)).is_ok() {
                return;
            }
        }
        if !cycle.iter().any(|&w| self.veh_cnt[w as usize] > 0) {
            return;
        }
        let sum_with = |f: i64| -> i128 {
            let fm1 = (f as i128) - 1;
            cycle
                .iter()
                .map(|&w| {
                    let wi = w as usize;
                    let occ = self.occ_int[wi] + if wi == j { fp_int } else { 0 };
                    ((self.stor_int[wi] - occ) as i128) - fm1
                })
                .sum()
        };
        let (f_cert, fmax_from_cand, fmax_edge) = if fp_int >= 1 && sum_with(fp_int) <= 0 {
            (fp_int, true, (0u32, 0u32, 0u8))
        } else if let Some((uf, vf, ck)) = fmax_witness_edge {
            if (ck as usize) < 3 && self.class_fps[ck as usize] == fmax && sum_with(fmax) <= 0 {
                (fmax, false, (uf, vf, ck))
            } else {
                return;
            }
        } else {
            return;
        };

        let n = self.topo_scc.len();
        let ju = j as u32;
        let hand_idx = 2 * j + (use_imm as usize);
        let hand = (self.pos_cert_hand[hand_idx] & 1) as usize;
        let slot_i = 4 * j + if use_imm { 2 } else { 0 } + hand;
        let g_out = if use_imm { &self.imm_out } else { &self.adj_out };

        let mut verts = Vec::with_capacity(cycle.len() + 8);
        let mut edges = Vec::with_capacity(cycle.len() + 8);
        verts.push(ju);
        verts.extend_from_slice(&cycle);
        for r in 0..cycle.len() {
            edges.push((cycle[r], cycle[(r + 1) % cycle.len()]));
        }

        let trace_fwd = |start: u32, verts: &mut Vec<u32>, edges: &mut Vec<(u32, u32)>| -> bool {
            let mut c = start;
            let mut st = 0usize;
            while c != ju {
                if st >= n {
                    return false;
                }
                let p = self.fwd_parent[c as usize];
                if p == u32::MAX {
                    return false;
                }
                edges.push((p, c));
                verts.push(p);
                c = p;
                st += 1;
            }
            true
        };
        let trace_bwd = |start: u32, verts: &mut Vec<u32>, edges: &mut Vec<(u32, u32)>| -> bool {
            let mut c = start;
            let mut st = 0usize;
            while c != ju {
                if st >= n {
                    return false;
                }
                let nx = self.bwd_parent[c as usize];
                if nx == u32::MAX {
                    return false;
                }
                edges.push((c, nx));
                verts.push(nx);
                c = nx;
                st += 1;
            }
            true
        };

        let c0 = cycle[0];
        if !trace_fwd(c0, &mut verts, &mut edges) || !trace_bwd(c0, &mut verts, &mut edges) {
            return;
        }
        if !fmax_from_cand {
            let (uf, vf, _) = fmax_edge;
            edges.push((uf, vf));
            verts.push(uf);
            verts.push(vf);
            if !trace_fwd(uf, &mut verts, &mut edges) || !trace_bwd(vf, &mut verts, &mut edges) {
                return;
            }
        }
        verts.sort_unstable();
        verts.dedup();
        edges.sort_unstable();
        edges.dedup();

        if !verts.iter().all(|&v| self.topo_scc[v as usize] == tj && Some(v as usize) != avoid) {
            return;
        }
        if !edges.iter().all(|&(u, v)| Self::has_active_edge(g_out, &self.extra_edges, u, v)) {
            return;
        }

        let slot = &mut self.pos_certs[slot_i];
        slot.topo_run_gen = self.topo_run_gen;
        slot.j = ju;
        slot.use_imm = use_imm;
        slot.f_cert = f_cert;
        slot.fmax_from_cand = fmax_from_cand;
        slot.fmax_edge = fmax_edge;
        slot.cycle.clear();
        slot.cycle.extend_from_slice(&cycle);
        slot.verts.clear();
        slot.verts.extend_from_slice(&verts);
        slot.edges.clear();
        slot.edges.extend_from_slice(&edges);
        self.pos_cert_hand[hand_idx] ^= 1;
        #[cfg(test)]
        {
            self.pos_cert_stores += 1;
        }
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
        s.cg_diag_resolved[1] += 1;
        s.cg_diag_dur_sum_s[1] += dur;
        if dur > s.cg_diag_dur_max_s[1] {
            s.cg_diag_dur_max_s[1] = dur;
        }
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
    let old_veh = sc.veh_cnt[j];
    let new_veh = old_veh + 1;
    if sc.undo_active {
        sc.undo_log.push(CgUndoOp::Occ { cell: j as u32, old_occ, old_veh });
    }
    sc.mark_dirty_cell(j);
    sc.occ_int[j] = new_occ;
    sc.veh_cnt[j] = new_veh;
    sc.note_cell_occ_mut(j);
    sc.note_act_occ_change(j, sc.stor_int[j], old_occ, new_occ, old_veh, new_veh);
    sc.note_imm_occ_change(j, sc.stor_int[j], old_occ, new_occ);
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
        if sc.undo_active {
            sc.undo_log.push(CgUndoOp::AdjAdded { u: u as u32, v: v as u32, k: k as u8 });
        }
        sc.note_cell_adj_out_mut(u);
        if adj_add(&mut sc.adj_out, &mut sc.adj_in, u, v as u32, k) {
            sc.on_structural_adj_add(u, v);
        }
        if step_i == 0 {
            if sc.undo_active {
                sc.undo_log.push(CgUndoOp::ImmAdded { u: u as u32, v: v as u32, k: k as u8 });
            }
            sc.note_cell_imm_out_mut(u);
            if adj_add(&mut sc.imm_out, &mut sc.imm_in, u, v as u32, k) {
                sc.on_structural_imm_add(u, v);
            }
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
        s.cg_diag_resolved[0] += 1;
        s.cg_diag_dur_sum_s[0] += dur;
        if dur > s.cg_diag_dur_max_s[0] {
            s.cg_diag_dur_max_s[0] = dur;
        }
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
        let old_veh = sc.veh_cnt[i];
        let new_veh = old_veh.saturating_sub(1);
        if sc.undo_active {
            sc.undo_log.push(CgUndoOp::Occ { cell: i as u32, old_occ, old_veh });
        }
        sc.occ_int[i] = new_occ;
        sc.veh_cnt[i] = new_veh;
        sc.note_cell_occ_mut(i);
        sc.note_act_occ_change(i, sc.stor_int[i], old_occ, new_occ, old_veh, new_veh);
        sc.note_imm_occ_change(i, sc.stor_int[i], old_occ, new_occ);
        update_tight(&mut sc.scc_tight_cnt, &sc.topo_scc, sc.stor_int[i], sc.global_fmax, old_occ, new_occ, i);
        sc.bump_scc_epoch(ti_id as usize);
    }
    if let (Some(j), Some(tj_id)) = (opt_j, tj) {
        let old_occ = sc.occ_int[j];
        let new_occ = old_occ + fp;
        let old_veh = sc.veh_cnt[j];
        let new_veh = old_veh + 1;
        if sc.undo_active {
            sc.undo_log.push(CgUndoOp::Occ { cell: j as u32, old_occ, old_veh });
        }
        sc.mark_dirty_cell(j);
        sc.occ_int[j] = new_occ;
        sc.veh_cnt[j] = new_veh;
        sc.note_cell_occ_mut(j);
        sc.note_act_occ_change(j, sc.stor_int[j], old_occ, new_occ, old_veh, new_veh);
        sc.note_imm_occ_change(j, sc.stor_int[j], old_occ, new_occ);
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
            if sc.undo_active {
                sc.undo_log.push(CgUndoOp::AdjRemoved { u: i as u32, v: j as u32, k: k as u8 });
                sc.undo_log.push(CgUndoOp::ImmRemoved { u: i as u32, v: j as u32, k: k as u8 });
            }
            sc.note_cell_adj_out_mut(i);
            if adj_sub(&mut sc.adj_out, &mut sc.adj_in, i, j as u32, k) {
                sc.on_structural_adj_sub(i, j);
            }
            sc.note_cell_imm_out_mut(i);
            if adj_sub(&mut sc.imm_out, &mut sc.imm_in, i, j as u32, k) {
                sc.on_structural_imm_sub(i, j);
            }
            let path = road.qim_path_ext(ext, a.tag);
            let new_off = a.offset as usize + 1;
            if let Some(tj_id) = tj {
                if new_off + 1 < path.len() && sc.topo_scc[path[new_off + 1]] == tj_id {
                    let v = path[new_off + 1];
                    sc.mark_dirty_cell(j);
                    sc.mark_dirty_cell(v);
                    if sc.undo_active {
                        sc.undo_log.push(CgUndoOp::ImmAdded { u: j as u32, v: v as u32, k: k as u8 });
                    }
                    sc.note_cell_imm_out_mut(j);
                    if adj_add(&mut sc.imm_out, &mut sc.imm_in, j, v as u32, k) {
                        sc.on_structural_imm_add(j, v);
                    }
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
                if sc.undo_active {
                    sc.undo_log.push(CgUndoOp::AdjAdded { u: u as u32, v: v as u32, k: k as u8 });
                }
                sc.note_cell_adj_out_mut(u);
                if adj_add(&mut sc.adj_out, &mut sc.adj_in, u, v as u32, k) {
                    sc.on_structural_adj_add(u, v);
                }
                if step_i == 0 {
                    if sc.undo_active {
                        sc.undo_log.push(CgUndoOp::ImmAdded { u: j as u32, v: v as u32, k: k as u8 });
                    }
                    sc.note_cell_imm_out_mut(j);
                    if adj_add(&mut sc.imm_out, &mut sc.imm_in, j, v as u32, k) {
                        sc.on_structural_imm_add(j, v);
                    }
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
    if !j_now_tight && tight_after <= 0 {
        return false;
    }

    if !sc.turns_built {
        sc.build_turns(road, s, ext, position, incoming);
    }
    sc.ensure_active_sccs(n);

    // Fast O(1) degree & ActiveSCC pre-check for internal moves: `a` at `i in tj` already has its
    // remaining turns inside `adj_out`, and `G_imm \ {i} <= G_multi \ {i}`.
    let mut use_imm = false;
    if let Some(i) = avoid {
        if !sc.adj_out[j].iter().any(|&(v, _)| v as usize != i)
            || !sc.adj_in[j].iter().any(|&(u, _)| u as usize != i)
        {
            return false;
        }
        let sj = sc.act_scc[j];
        let si = sc.act_scc[i];
        if sj != u32::MAX && sj == si {
            use_imm = true;
        } else if sc.adj_out[i].binary_search_by_key(&(j as u32), |x| x.0).is_ok() {
            use_imm = false;
        } else if !sc.adj_in[i].is_empty() {
            sc.prepare_query();
            use_imm = sc.reaches_in_adj(j, i);
        }
    }

    sc.prepare_query();

    if use_imm {
        // Internal move: `a` arriving at `j` contributes at most its single immediate next turn.
        let path = road.qim_path_ext(ext, a.tag);
        let new_off = a.offset as usize + 1;
        if new_off + 1 < path.len() {
            let v_next = path[new_off + 1];
            if sc.topo_scc[v_next] == tj && Some(v_next) != avoid {
                let uu = j as u32;
                let vv = v_next as u32;
                if sc.imm_out[j].binary_search_by_key(&vv, |x| x.0).is_err() {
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
                if sc.adj_out[u].binary_search_by_key(&vv, |x| x.0).is_err()
                    && !sc.extra_edges.contains(&(uu, vv))
                {
                    sc.extra_edges.push((uu, vv));
                    sc.extra_out.push((uu, vv));
                    sc.extra_in.push((vv, uu));
                }
            }
        }
    }

    // Exact ActiveSCC + Base BFCT/Johnson-Potential + Cutoff-Dijkstra fast path (`!use_imm`).
    if !use_imm {
        let sid = sc.act_scc[j];
        if sid != u32::MAX
            && avoid.is_none_or(|i| sc.act_scc[i] != sid)
            && sc.extra_edges.iter().all(|&(eu, ev)| {
                let sv = sc.act_scc[ev as usize];
                sv == u32::MAX || sv < sid || {
                    let su = sc.act_scc[eu as usize];
                    su != u32::MAX && su > sv
                }
            })
        {
            if let Some(res) = sc.eval_act_scc_fast(sid, j, fp_int, j_was_tight, j_now_tight) {
                return res;
            }
        }
        // Fix A: bridged source (`avoid == None`) whose route enters a BaseViolated ActiveSCC
        // that reaches back to `j` in `adj_out` proves `S_avoid >= ActiveSCC(sid_k)` is violated.
        if avoid.is_none()
            && sc.all_cyclic_stor_ge_global_fmax
            && !sc.extra_edges.is_empty()
            && road
                .qim_path_ext(ext, a.tag)
                .get(if from.is_some() { a.offset as usize + 1 } else { 0 })
                == Some(&j)
        {
            for ei in 0..sc.extra_edges.len() {
                let ev = sc.extra_edges[ei].1 as usize;
                let sid_k = sc.act_scc[ev];
                if sid_k != u32::MAX
                    && sc.is_act_scc_base_violated(sid_k, fp_int)
                    && sc.act_scc_reaches_cell_in_adj(sid_k, j)
                {
                    return true;
                }
            }
        }
    }

    if sc.try_pos_cert(j, avoid, fp_int, use_imm) {
        return true;
    }

    // Fix B: ImmSCC(imm_out) O(1) acyclic exit, clamped local BFS, and local epoch memo for `use_imm`.
    let mut clamp_imm_sid: Option<u32> = None;
    let mut imm_memo_override: Option<(u64, u32, u32, u8, u64)> = None;
    if use_imm {
        sc.ensure_imm_sccs(n);
        let isid = sc.imm_scc[j];
        if isid == u32::MAX {
            return false;
        }
        let imm_clamped = sc.extra_edges.iter().all(|&(eu, ev)| {
            let sv = sc.imm_scc[ev as usize];
            sv == u32::MAX || sv < isid || {
                let su = sc.imm_scc[eu as usize];
                su != u32::MAX && su > sv
            }
        });
        if imm_clamped {
            let imeta = sc.imm_meta[isid as usize];
            if imeta.node_len <= 1 {
                return false;
            }
            let avoid_i = avoid.unwrap();
            let i_in_isid = sc.imm_scc[avoid_i] == isid;
            let i_was_tight =
                i_in_isid && (sc.stor_int[avoid_i] - sc.occ_int[avoid_i] < sc.global_fmax);
            let other_tight = imeta
                .tight_cnt
                .saturating_sub(j_was_tight as u32)
                .saturating_sub(i_was_tight as u32);
            if !j_now_tight && other_tight == 0 {
                return false;
            }
            sc.extra_edges.clear();
            sc.extra_out.clear();
            sc.extra_in.clear();
            clamp_imm_sid = Some(isid);
            let fp1 = if i_in_isid {
                (avoid_i as u32).saturating_add(1)
            } else {
                0
            };
            imm_memo_override = Some((imeta.occ_epoch, isid, fp1, (4u8 << 1) | 1u8, 0));
        }
    }

    // Tag-independent memo table (16384 slots) for `use_imm` and general fallback path.
    let memo_fp = i32::try_from(fp_int).ok();
    let (memo_epoch, memo_tj, from_plus1, flags, e0) = if let Some(ov) = imm_memo_override {
        ov
    } else {
        let fp1 = from.map_or(0u32, |i| (i as u32).saturating_add(1));
        let (kind, e0_val) = match sc.extra_edges.len() {
            0 => (0u8, 0u64),
            1 => (
                1u8,
                ((sc.extra_edges[0].0 as u64) << 32) | (sc.extra_edges[0].1 as u64),
            ),
            _ => (2u8, ((a.tag as u64) << 32) | (a.offset as u64)),
        };
        (sc.scc_epoch[tj as usize], tj, fp1, (use_imm as u8) | (kind << 1), e0_val)
    };
    let memo_idx = memo_fp.map(|fp32| {
        sc.ensure_memo();
        cg_memo_index(memo_tj, from_plus1, j as u32, fp32, flags, e0)
    });
    if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
        let slot = sc.memo[idx];
        if slot.epoch == memo_epoch
            && slot.tj == memo_tj
            && slot.from_plus1 == from_plus1
            && slot.j == j as u32
            && slot.fp_int == fp32
            && slot.flags == flags
            && slot.e0 == e0
        {
            return slot.res;
        }
    }
    let witness_eligible = sc.witness_gen != 0
        && (clamp_imm_sid.is_some()
            || sc.extra_edges.len() <= 1
            || road
                .qim_path_ext(ext, a.tag)
                .get(if from.is_some() { a.offset as usize + 1 } else { 0 })
                == Some(&j));
    if witness_eligible {
        if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
            if sc.witnesses.len() != CG_WITNESS_LEN {
                sc.witnesses.resize_with(CG_WITNESS_LEN, CgLocalWitness::default);
            }
            let ep_arr = if use_imm {
                &sc.cell_imm_epoch
            } else {
                &sc.cell_adj_epoch
            };
            let w = &sc.witnesses[idx & (CG_WITNESS_LEN - 1)];
            if w.gen == sc.witness_gen
                && w.tj == memo_tj
                && w.from_plus1 == from_plus1
                && w.j == j as u32
                && w.fp_int == fp32
                && w.flags == flags
                && w.e0 == e0
                && !w.nodes.is_empty()
                && w.nodes.iter().all(|&(u, ep)| ep_arr.get(u as usize).copied() == Some(ep))
            {
                let hit_res = w.res;
                sc.memo[idx] = CgMemoSlot {
                    epoch: memo_epoch,
                    e0,
                    tj: memo_tj,
                    from_plus1,
                    j: j as u32,
                    fp_int: fp32,
                    flags,
                    res: hit_res,
                };
                return hit_res;
            }
        }
    }
    sc.witness_cand.clear();
    let store_memo = |sc: &mut CgScratch, res: bool| -> bool {
        if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
            sc.memo[idx] = CgMemoSlot {
                epoch: memo_epoch,
                e0,
                tj: memo_tj,
                from_plus1,
                j: j as u32,
                fp_int: fp32,
                flags,
                res,
            };
        }
        res
    };
    let store_memo_w = |sc: &mut CgScratch, res: bool| -> bool {
        if let (Some(idx), Some(fp32)) = (memo_idx, memo_fp) {
            sc.memo[idx] = CgMemoSlot {
                epoch: memo_epoch,
                e0,
                tj: memo_tj,
                from_plus1,
                j: j as u32,
                fp_int: fp32,
                flags,
                res,
            };
            if witness_eligible && !sc.witness_cand.is_empty() {
                if sc.witnesses.len() != CG_WITNESS_LEN {
                    sc.witnesses.resize_with(CG_WITNESS_LEN, CgLocalWitness::default);
                }
                let ep_arr = if use_imm {
                    &sc.cell_imm_epoch
                } else {
                    &sc.cell_adj_epoch
                };
                let w = &mut sc.witnesses[idx & (CG_WITNESS_LEN - 1)];
                w.gen = sc.witness_gen;
                w.e0 = e0;
                w.tj = memo_tj;
                w.from_plus1 = from_plus1;
                w.j = j as u32;
                w.fp_int = fp32;
                w.flags = flags;
                w.res = res;
                w.nodes.clear();
                for &u in &sc.witness_cand {
                    if let Some(&ep) = ep_arr.get(u as usize) {
                        w.nodes.push((u, ep));
                    }
                }
            }
        }
        res
    };

    let (g_out, g_in) = if use_imm {
        (&sc.imm_out, &sc.imm_in)
    } else {
        (&sc.adj_out, &sc.adj_in)
    };

    // Fast O(1) degree bypass in selected graph `G \ {avoid}` (clamped to `clamp_imm_sid` when set).
    let has_out_j = g_out[j].iter().any(|&(v, _)| {
        Some(v as usize) != avoid && clamp_imm_sid.is_none_or(|c| sc.imm_scc[v as usize] == c)
    }) || sc.extra_out.iter().any(|&(u, _)| u == j as u32);
    if !has_out_j {
        return store_memo(sc, false);
    }
    let has_in_j = g_in[j].iter().any(|&(u, _)| {
        Some(u as usize) != avoid && clamp_imm_sid.is_none_or(|c| sc.imm_scc[u as usize] == c)
    }) || sc.extra_in.iter().any(|&(v, _)| v == j as u32);
    if !has_in_j {
        return store_memo(sc, false);
    }

    let stamp = sc.stamp;
    let ju = j as u32;

    // Forward BFS from `j` over selected graph (skipping `avoid`, clamped to `clamp_imm_sid` when set).
    sc.fwd_seen[j] = stamp;
    sc.fwd_parent[j] = u32::MAX;
    sc.queue.push(ju);
    let mut head = 0usize;
    while head < sc.queue.len() {
        let u = sc.queue[head];
        head += 1;
        for &(v, _) in &g_out[u as usize] {
            if Some(v as usize) == avoid
                || clamp_imm_sid.is_some_and(|c| sc.imm_scc[v as usize] != c)
            {
                continue;
            }
            if sc.fwd_seen[v as usize] != stamp {
                sc.fwd_seen[v as usize] = stamp;
                sc.fwd_parent[v as usize] = u;
                sc.queue.push(v);
            }
        }
        if !sc.extra_out.is_empty() {
            for &(eu, v) in &sc.extra_out {
                if eu == u && Some(v as usize) != avoid && sc.fwd_seen[v as usize] != stamp {
                    sc.fwd_seen[v as usize] = stamp;
                    sc.fwd_parent[v as usize] = u;
                    sc.queue.push(v);
                }
            }
        }
    }

    sc.witness_cand.clear();
    if witness_eligible && sc.queue.len() <= CG_WITNESS_MAX_NODES {
        sc.witness_cand.extend_from_slice(&sc.queue);
    }

    // Backward BFS from `j` over selected graph restricted to `fwd_seen == stamp`,
    // tracking whether ANY cell in `S_avoid` is tight against `global_fmax`.
    let mut has_tight_in_s = j_now_tight;
    sc.queue.clear();
    sc.bwd_seen[j] = stamp;
    sc.bwd_parent[j] = u32::MAX;
    sc.queue.push(ju);
    sc.scc_nodes.push(ju);
    head = 0;
    while head < sc.queue.len() {
        let v = sc.queue[head];
        head += 1;
        for &(u, _) in &g_in[v as usize] {
            let ui = u as usize;
            if clamp_imm_sid.is_some_and(|c| sc.imm_scc[ui] != c) {
                continue;
            }
            if sc.fwd_seen[ui] == stamp && sc.bwd_seen[ui] != stamp {
                sc.bwd_seen[ui] = stamp;
                sc.bwd_parent[ui] = v;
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
                    sc.bwd_parent[ui] = v;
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
        return store_memo_w(sc, false);
    }

    // Count live vehicles inside `S_avoid` (plus candidate `a` entering `j`).
    let mut veh_in_s = 1u32;
    for &u in &sc.scc_nodes {
        veh_in_s = veh_in_s.saturating_add(sc.veh_cnt[u as usize]);
    }
    if veh_in_s <= 1 && stor_j >= fp_int {
        return store_memo_w(sc, false);
    }

    // Assign local indices `0..m` directly (cycle existence is vertex-order invariant).
    for (idx, &u) in sc.scc_nodes.iter().enumerate() {
        sc.scc_pos[u as usize] = idx as u32;
    }

    // Ensure local BFCT buffers have capacity for `m`.
    if sc.scc_out.len() < m {
        sc.scc_out.resize_with(m, Vec::new);
        sc.first_in.resize(m, u32::MAX);
        sc.dist.resize(m, 0);
    }
    for v in &mut sc.scc_out[..m] {
        v.clear();
    }
    sc.first_in[..m].fill(u32::MAX);

    // Gather `S_avoid`-internal edges and active maximum footprint `fmax`.
    // Bug A fix: always seed `fmax` with `fp_int` since candidate `a` resides in `j in S_avoid`.
    let mut fmax = fp_int;
    let mut fmax_witness_edge: Option<(u32, u32, u8)> = None;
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
                    fmax_witness_edge = Some((u, v, ck as u8));
                }
            }
            sc.scc_out[idx].push(lv);
            if sc.first_in[lv as usize] == u32::MAX {
                sc.first_in[lv as usize] = lu;
            }
        }
        if !sc.extra_out.is_empty() {
            for &(eu, v) in &sc.extra_out {
                if eu == u {
                    let lv = sc.scc_pos[v as usize];
                    if lv != u32::MAX {
                        sc.scc_out[idx].push(lv);
                        if sc.first_in[lv as usize] == u32::MAX {
                            sc.first_in[lv as usize] = lu;
                        }
                    }
                }
            }
        }
    }
    if fmax <= 0 {
        for &u in &sc.scc_nodes {
            sc.scc_pos[u as usize] = u32::MAX;
        }
        return store_memo_w(sc, false);
    }

    // Compute hypothetical post-hole-maturity integer clearances `delta[idx] = E'_int - (fmax - 1)`.
    let mut empty_stor_sum = 0i64;
    let mut all_stor_ge_fmax = true;
    let mut all_delta_pos = true;
    sc.delta.clear();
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
        return store_memo_w(sc, false);
    }

    if !all_stor_ge_fmax || empty_stor_sum < (m as i64).saturating_mul(fmax - 1).saturating_add(1) {
        // Degenerate sub-threshold synthetic component: allow iff some cell retains >= fmax.
        let has_room = sc.delta.iter().any(|&d| d >= 1);
        for &u in &sc.scc_nodes {
            sc.scc_pos[u as usize] = u32::MAX;
        }
        return store_memo_w(sc, !has_room);
    }

    // Exact BFCT detection for any directed cycle `C` in `S_avoid` with
    // `sum_{w in C} delta[w] <= 0`, using `W(u -> v) = (m + 1) * delta[v] - 1`.
    let violated = sc.has_nonpos_cycle_bfct(m);
    if violated && sc.all_cyclic_stor_ge_global_fmax {
        sc.store_pos_cert(tj, avoid, j, m, fp_int, fmax, fmax_witness_edge, use_imm);
    }

    for &u in &sc.scc_nodes {
        sc.scc_pos[u as usize] = u32::MAX;
    }
    store_memo_w(sc, violated)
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

    #[test]
    fn in_place_tag_switch_and_tarjan_order_match_fresh_rebuild() {
        let (road, nroutes) = make_ring(4, &[24.0], false);
        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.admission = QimAdmission::WholeFootprint;
        cfg.source_event = true;
        cfg.source_causal = true;
        cfg.holes_event = true;
        cfg.clock_events = true;
        cfg.clock_anchors = true;
        cfg.cycle_guard_causal = true;
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut sc = QimStepScratch::default();
        let mut id = 0u32;
        // Build traffic inside the 4-cell ring (cells 0..4) so occ_built & turns_built trigger.
        for step in 0..40 {
            let t = q.t;
            let os: Vec<QimAtom> = if step < 12 {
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
        }
        // Force turns_built if lazy fast-path skipped it so we test both branches.
        let pos0 = vec![0usize; q.cells.len()];
        let inc0: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q.cells.len()];
        if !sc.cg_scratch.occ_built {
            sc.cg_scratch.ensure_topo(&road, &q.extra_routes, q.cells.len());
            sc.cg_scratch.build_occ(&road, &q, &q.extra_routes, &pos0, &inc0);
            sc.cg_scratch.finish_step(&mut q.cg_seq);
        }
        if !sc.cg_scratch.turns_built {
            sc.cg_scratch.build_turns(&road, &q, &q.extra_routes, &pos0, &inc0);
        }
        assert!(sc.cg_scratch.occ_built && sc.cg_scratch.turns_built);
        let saved_seq = q.cg_seq;
        let scc_before = sc.cg_scratch.topo_scc.clone();
        assert_ne!(saved_seq, 0);

        // (1) Forward condensation edge (feeder -> ring, or ring -> exit) must NOT trigger run_tarjan.
        let mut ext = (*q.extra_routes).clone();
        let feeder_cell = 4usize; // r=4 -> feeders 4..8, exits 8..12
        let exit_cell = 8usize;
        assert!(scc_before[feeder_cell] > scc_before[exit_cell], "expected Tarjan reverse-topo order");
        ext.push((vec![feeder_cell, exit_cell], 0));
        // (2) In-place tag switch of a resident atom inside the ring (same class, alternate exit).
        let (switch_cell, slot_idx, old_atom) = q.cells.iter().enumerate()
            .find_map(|(ci, c)| {
                let tc = scc_before[ci];
                if !sc.cg_scratch.topo_scc_cyclic[tc as usize] {
                    return None;
                }
                c.queue.iter().enumerate().find_map(|(si, a)| Some((ci, si, *a)))
            })
            .expect("expected a resident atom in the cyclic ring");
        let old_path = road.qim_path_ext(&ext, old_atom.tag).to_vec();
        let old_cls = road.qim_class_ext(&ext, old_atom.tag);
        let off = old_atom.offset as usize;
        let mut alt_path = old_path[..=off].to_vec();
        let next_in_ring = (switch_cell + 1) % 4;
        alt_path.push(next_in_ring);
        alt_path.push((switch_cell + 2) % 4);
        alt_path.push(8 + ((switch_cell + 2) % 4));
        let new_tag = (road.routes.len() + ext.len()) as u32;
        ext.push((alt_path, old_cls));
        q.extra_routes = std::sync::Arc::new(ext);
        q.cells[switch_cell].queue[slot_idx].tag = new_tag;

        sc.cg_scratch.on_in_place_tag_switch(&road, &mut q, switch_cell, &old_atom, new_tag);
        assert_eq!(q.cg_seq, saved_seq, "forward edge + in-place switch must preserve cg_seq");
        assert_eq!(sc.cg_scratch.topo_scc, scc_before, "forward edge must not rebuild TopoSCC");

        let mut fresh = CgScratch::default();
        fresh.ensure_topo(&road, &q.extra_routes, q.cells.len());
        fresh.build_occ(&road, &q, &q.extra_routes, &pos0, &inc0);
        fresh.build_turns(&road, &q, &q.extra_routes, &pos0, &inc0);
        assert_eq!(sc.cg_scratch.occ_int, fresh.occ_int);
        assert_eq!(sc.cg_scratch.veh_cnt, fresh.veh_cnt);
        assert_eq!(sc.cg_scratch.adj_out, fresh.adj_out);
        assert_eq!(sc.cg_scratch.adj_in, fresh.adj_in);
        assert_eq!(sc.cg_scratch.imm_out, fresh.imm_out);
        assert_eq!(sc.cg_scratch.imm_in, fresh.imm_in);

        // (3) Backward edge (exit -> feeder, su < sv) MUST trigger run_tarjan and invalidate cg_seq.
        let mut ext2 = (*q.extra_routes).clone();
        let back_tag = (road.routes.len() + ext2.len()) as u32;
        ext2.push((vec![exit_cell, feeder_cell], 0));
        q.extra_routes = std::sync::Arc::new(ext2);
        let dummy_old = q.cells[switch_cell].queue[slot_idx];
        sc.cg_scratch.on_in_place_tag_switch(&road, &mut q, switch_cell, &dummy_old, back_tag);
        assert_eq!(q.cg_seq, 0, "backward condensation edge must trigger Tarjan and reset cg_seq");
        assert_eq!(sc.cg_scratch.topo_scc[exit_cell], sc.cg_scratch.topo_scc[feeder_cell], "merged SCC");
        assert!(sc.cg_scratch.topo_scc_cyclic[sc.cg_scratch.topo_scc[exit_cell] as usize]);
    }

    #[test]
    fn bfct_matches_reference_bellman_ford_across_1000_random_sccs() {
        fn ref_bf(scc_out: &[Vec<u32>], delta: &[i64], m: usize) -> bool {
            let scale_w = (m as i64) + 1;
            let mut dist = vec![0i64; m];
            for iter in 0..m {
                let mut changed = false;
                for u in 0..m {
                    let du = dist[u];
                    for &lv in &scc_out[u] {
                        let v = lv as usize;
                        let w = scale_w.saturating_mul(delta[v]).saturating_sub(1);
                        let cand = du.saturating_add(w);
                        if cand < dist[v] {
                            dist[v] = cand;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    return false;
                }
                if iter + 1 == m {
                    return true;
                }
            }
            false
        }

        let mut sc = CgScratch::default();
        for seed in 0u64..1000 {
            let mut rng = 0x9e37_79b9_7f4a_7c15u64 ^ seed.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let mut next_u64 = || {
                rng ^= rng >> 12;
                rng ^= rng << 25;
                rng ^= rng >> 27;
                rng.wrapping_mul(0x2545_f491_4f6c_dd1d)
            };
            let m = match seed % 10 {
                0 => 2,
                1 => 60,
                _ => 2 + (next_u64() % 59) as usize,
            };
            let mut out = vec![Vec::<u32>::new(); m];
            // Ensure strong connectivity via forward or reverse Hamiltonian cycle.
            if seed % 2 == 0 {
                for i in 0..m {
                    out[i].push(((i + 1) % m) as u32);
                }
            } else {
                for i in 0..m {
                    out[i].push(((i + m - 1) % m) as u32);
                }
            }
            // Add random chords, occasional self-loops, and embedded small 2..5-cycles.
            let extra = (next_u64() % ((m * 2 + 3) as u64)) as usize;
            for _ in 0..extra {
                let u = (next_u64() % (m as u64)) as usize;
                let v = (next_u64() % (m as u64)) as usize;
                out[u].push(v as u32);
            }
            let mut delta = vec![0i64; m];
            match seed % 8 {
                0 if m >= 6 => {
                    // Embed a tight small cycle with exact sum delta == 0 inside a large SCC.
                    let cyc_len = 2 + (next_u64() % 4) as usize;
                    let start = (next_u64() % ((m - cyc_len) as u64)) as usize;
                    delta.fill(3);
                    for k in 0..cyc_len {
                        let u = start + k;
                        let v = start + ((k + 1) % cyc_len);
                        out[u].push(v as u32);
                        delta[u] = if k == 0 { -(cyc_len as i64 - 1) } else { 1 };
                    }
                }
                1 if m >= 6 => {
                    // Boundary sum delta == 1 on embedded small cycle.
                    let cyc_len = 2 + (next_u64() % 4) as usize;
                    let start = (next_u64() % ((m - cyc_len) as u64)) as usize;
                    delta.fill(5);
                    for k in 0..cyc_len {
                        let u = start + k;
                        let v = start + ((k + 1) % cyc_len);
                        out[u].push(v as u32);
                        delta[u] = if k == 0 { -(cyc_len as i64 - 2) } else { 1 };
                    }
                }
                2 => {
                    // Self-loop boundary case.
                    let u = (next_u64() % (m as u64)) as usize;
                    out[u].push(u as u32);
                    delta.fill(4);
                    delta[u] = if seed % 16 == 2 { 0 } else { 1 };
                }
                _ => {
                    for d in &mut delta {
                        let r = (next_u64() % 11) as i64;
                        *d = r - 3; // [-3, 7]
                    }
                }
            }
            let mut first_in = vec![u32::MAX; m];
            for (u, adj) in out.iter().enumerate() {
                for &lv in adj {
                    if first_in[lv as usize] == u32::MAX {
                        first_in[lv as usize] = u as u32;
                    }
                }
            }
            sc.scc_out = out.clone();
            sc.first_in = first_in;
            sc.delta = delta.clone();
            let got = sc.has_nonpos_cycle_bfct(m);
            let want = ref_bf(&out, &delta, m);
            assert_eq!(got, want, "BFCT mismatch on seed={seed} m={m} delta={delta:?}");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn would_violate_naive_ref(
            road: &V1Road,
            s: &QimRoadState,
            ext: &[(Vec<usize>, usize)],
            from: Option<usize>,
            j: usize,
            a: &QimAtom,
            position: &[usize],
            incoming: &[Vec<(QimAtom, (f64, f64))>],
        ) -> bool {
            if !s.cycle_guard_causal || s.law == QimLaw::PointQueue {
                return false;
            }
            let n = s.cells.len();
            let mut sc = CgScratch::default();
            sc.ensure_topo(road, ext, n);
            let tj = sc.topo_scc[j];
            if !sc.topo_scc_cyclic[tj as usize] || from == Some(j) {
                return false;
            }
            sc.build_occ(road, s, ext, position, incoming);
            sc.build_turns(road, s, ext, position, incoming);
            let (_k_a, fp_int) = cg_fp_int(road, ext, a);
            let avoid = from.filter(|&i| sc.topo_scc[i] == tj);
            let mut use_imm = false;
            if let Some(i) = avoid {
                if !sc.adj_out[j].iter().any(|&(v, _)| v as usize != i)
                    || !sc.adj_in[j].iter().any(|&(u, _)| u as usize != i)
                {
                    return false;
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
            let mut extra_out = Vec::<(u32, u32)>::new();
            let mut extra_in = Vec::<(u32, u32)>::new();
            if use_imm {
                let path = road.qim_path_ext(ext, a.tag);
                let new_off = a.offset as usize + 1;
                if new_off + 1 < path.len() {
                    let vn = path[new_off + 1];
                    if sc.topo_scc[vn] == tj && Some(vn) != avoid
                        && g_out[j].binary_search_by_key(&(vn as u32), |x| x.0).is_err()
                    {
                        extra_out.push((j as u32, vn as u32));
                        extra_in.push((vn as u32, j as u32));
                    }
                }
            } else if avoid.is_none() {
                let path = road.qim_path_ext(ext, a.tag);
                let start_off = if from.is_some() { a.offset as usize + 1 } else { 0 };
                if start_off < path.len() {
                    for w in path[start_off..].windows(2) {
                        let (u, v) = (w[0], w[1]);
                        if sc.topo_scc[v] != tj {
                            break;
                        }
                        if g_out[u].binary_search_by_key(&(v as u32), |x| x.0).is_err()
                            && !extra_out.contains(&(u as u32, v as u32))
                        {
                            extra_out.push((u as u32, v as u32));
                            extra_in.push((v as u32, u as u32));
                        }
                    }
                }
            }
            let mut fwd = vec![false; n];
            let mut q = vec![j as u32];
            fwd[j] = true;
            let mut h = 0;
            while h < q.len() {
                let u = q[h] as usize;
                h += 1;
                for &(v, _) in &g_out[u] {
                    if Some(v as usize) != avoid && !fwd[v as usize] {
                        fwd[v as usize] = true;
                        q.push(v);
                    }
                }
                for &(eu, v) in &extra_out {
                    if eu as usize == u && !fwd[v as usize] {
                        fwd[v as usize] = true;
                        q.push(v);
                    }
                }
            }
            let mut bwd = vec![false; n];
            let mut scc_nodes = vec![j as u32];
            bwd[j] = true;
            q.clear();
            q.push(j as u32);
            h = 0;
            while h < q.len() {
                let v = q[h] as usize;
                h += 1;
                for &(u, _) in &g_in[v] {
                    if fwd[u as usize] && !bwd[u as usize] {
                        bwd[u as usize] = true;
                        q.push(u);
                        scc_nodes.push(u);
                    }
                }
                for &(ev, u) in &extra_in {
                    if ev as usize == v && fwd[u as usize] && !bwd[u as usize] {
                        bwd[u as usize] = true;
                        q.push(u);
                        scc_nodes.push(u);
                    }
                }
            }
            let m = scc_nodes.len();
            if m <= 1 {
                return false;
            }
            let mut pos_map = vec![u32::MAX; n];
            for (idx, &u) in scc_nodes.iter().enumerate() {
                pos_map[u as usize] = idx as u32;
            }
            let mut out = vec![Vec::<u32>::new(); m];
            let mut fmax = fp_int;
            for (idx, &u) in scc_nodes.iter().enumerate() {
                for &(v, cnt) in &g_out[u as usize] {
                    let lv = pos_map[v as usize];
                    if lv == u32::MAX {
                        continue;
                    }
                    for ck in 0..3 {
                        if cnt[ck] > 0 && sc.class_fps[ck] > fmax {
                            fmax = sc.class_fps[ck];
                        }
                    }
                    out[idx].push(lv);
                }
                for &(eu, v) in &extra_out {
                    if eu == u {
                        let lv = pos_map[v as usize];
                        if lv != u32::MAX {
                            out[idx].push(lv);
                        }
                    }
                }
            }
            if fmax <= 0 {
                return false;
            }
            let mut veh_in_s = 1u32;
            let mut empty_stor_sum = 0i64;
            let mut all_stor_ge_fmax = true;
            let mut delta = Vec::with_capacity(m);
            for &u in &scc_nodes {
                let ui = u as usize;
                veh_in_s = veh_in_s.saturating_add(sc.veh_cnt[ui]);
                let stor = sc.stor_int[ui];
                if stor < fmax {
                    all_stor_ge_fmax = false;
                }
                empty_stor_sum = empty_stor_sum.saturating_add(stor);
                let occ = sc.occ_int[ui] + if ui == j { fp_int } else { 0 };
                delta.push((stor - occ) - (fmax - 1));
            }
            if veh_in_s <= 1 && sc.stor_int[j] >= fp_int {
                return false;
            }
            if delta.iter().all(|&d| d > 0) {
                return false;
            }
            if !all_stor_ge_fmax
                || empty_stor_sum < (m as i64).saturating_mul(fmax - 1).saturating_add(1)
            {
                return !delta.iter().any(|&d| d >= 1);
            }
            let scale_w = (m as i64) + 1;
            let mut dist = vec![0i64; m];
            for iter in 0..m {
                let mut changed = false;
                for u in 0..m {
                    let du = dist[u];
                    for &lv in &out[u] {
                        let v = lv as usize;
                        let w = scale_w.saturating_mul(delta[v]).saturating_sub(1);
                        let cand = du.saturating_add(w);
                        if cand < dist[v] {
                            dist[v] = cand;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    return false;
                }
                if iter + 1 == m {
                    return true;
                }
            }
            false
        }

    #[test]
    fn active_scc_johnson_dijkstra_matches_naive_would_violate_reference() {
        // Build a 2-component figure-8 + feeder/exit network covering all certificate kinds.
        let groups: Vec<Vec<f64>> = (0..11)
            .map(|i| vec![30.0, 10.0, 2.0, 2.0, if i < 5 { 24.0 } else { 1e6 }, 1.0])
            .collect();
        let paths = vec![
            vec![5, 0, 1, 2, 0, 10],
            vec![6, 1, 2, 0, 1, 8],
            vec![7, 3, 4, 0, 3, 9],
            vec![5, 0, 3, 4, 0, 10],
            vec![6, 1, 2, 0, 3, 4, 0, 1, 8],
            vec![5, 0, 1, 2, 0, 3, 9],
        ];
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let incoming = vec![vec![2, 4, 5], vec![0, 6, 7], vec![1], vec![3], vec![8], vec![9], vec![10]];
        let road = V1Road::new_shared_routes(
            "cg-act-scc".into(), 10.0, groups, vec![None; 11], paths, routes.clone(),
            vec![car(), bus()], incoming, vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();

        let mut total_queries = 0usize;
        let mut saw_true = 0usize;
        let mut saw_false = 0usize;
        let mut saw_base_viol = false;
        let mut saw_all_pos = false;
        let mut saw_pot_ready = false;
        let mut saw_degen = false;

        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.cycle_guard_causal = true;
        for scenario in 0..3usize {
            let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
            let mut sc = QimStepScratch::default();
            if scenario == 2 {
                // Append dynamic forward edge and in-place switch mid-run.
                let mut ext = (*q.extra_routes).clone();
                ext.push((vec![5, 10], 0));
                ext.push((vec![5, 0, 3, 4, 0, 10], 1));
                q.extra_routes = std::sync::Arc::new(ext);
            }
            let pos0 = vec![0usize; q.cells.len()];
            let inc0: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q.cells.len()];
            let mut id = 0u32;
            let mut rng = 0x517c_c1b7_2722_0a95u64 ^ (scenario as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut next_u64 = || {
                rng ^= rng >> 12;
                rng ^= rng << 25;
                rng ^= rng >> 27;
                rng.wrapping_mul(0x2545_f491_4f6c_dd1d)
            };
            let steps = if scenario == 0 { 60 } else { 30 };
            for step in 0..steps {
                let t = q.t;
                let os: Vec<QimAtom> = if step < 25 {
                    (0..routes.len() as u32)
                        .filter(|_| next_u64() % 2 == 0)
                        .map(|tag| {
                            id += 1;
                            QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                road.qim_step_with_scratch(&mut q, 1.25, os, &mut sc, &mut |_| {}).unwrap();
                // Trigger an occasional in-place tag switch inside cell 0 if occupied.
                if scenario == 2 && step == 10 {
                    if let Some(a0) = q.cells[0].queue.front().copied() {
                        let old_cls = road.qim_class_ext(&q.extra_routes, a0.tag);
                        let new_tag = if old_cls == 0 { 0u32 } else { 1u32 };
                        let p = road.qim_path_ext(&q.extra_routes, new_tag);
                        if (a0.offset as usize) < p.len() && p[a0.offset as usize] == 0 {
                            q.cells[0].queue[0].tag = new_tag;
                            sc.cg_scratch.on_in_place_tag_switch(&road, &mut q, 0, &a0, new_tag);
                        }
                    }
                }
                // Cross-check ~25 random queries per step against naive reference.
                let mut sc_deg = (scenario == 1).then(CgScratch::default);
                let q_deg = if scenario == 1 {
                    let mut c = q.clone();
                    c.scale = 0.4;
                    c.cg_seq = 0;
                    Some(c)
                } else {
                    None
                };
                for _ in 0..25 {
                    let j = (next_u64() % 5) as usize;
                    let from = match next_u64() % 3 {
                        0 => None,
                        1 => Some(5 + (next_u64() % 3) as usize), // external feeder
                        _ => Some((next_u64() % 5) as usize),     // internal
                    };
                    let tag = (next_u64() % (routes.len() + q.extra_routes.len()) as u64) as u32;
                    let p = road.qim_path_ext(&q.extra_routes, tag);
                    let off = p.iter().position(|&c| c == j).unwrap_or(0) as u32;
                    let qa = QimAtom { id: 999_999, tag, offset: off, mass: 1.0, birth: t, target: 0., enter: 0. };
                    let (q_ref, cg_ref) = if let (Some(qd), Some(sd)) = (q_deg.as_ref(), sc_deg.as_mut()) {
                        (qd, sd)
                    } else {
                        (&q, &mut sc.cg_scratch)
                    };
                    let got = would_violate(&road, q_ref, &q_ref.extra_routes, from, j, &qa, &pos0, &inc0, cg_ref);
                    let want = would_violate_naive_ref(&road, q_ref, &q_ref.extra_routes, from, j, &qa, &pos0, &inc0);
                    assert_eq!(got, want, "scenario={scenario} step={step} from={from:?} j={j} tag={tag} off={off}");
                    total_queries += 1;
                    if got { saw_true += 1; } else { saw_false += 1; }
                    for meta in &cg_ref.act_meta {
                        for cert in &meta.certs {
                            match cert.kind {
                                CertKind::BaseViolated => saw_base_viol = true,
                                CertKind::AllBasePos => saw_all_pos = true,
                                CertKind::PotentialReady => saw_pot_ready = true,
                                CertKind::Degenerate { .. } => saw_degen = true,
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        assert!(total_queries >= 2000, "total_queries={total_queries}");
        assert!(saw_true > 0 && saw_false > 0, "expected both true and false verdicts: {saw_true}/{saw_false}");
        assert!(saw_base_viol || saw_pot_ready || saw_all_pos, "expected active SCC certs exercised");
        assert!(saw_degen, "expected Degenerate cert exercised in scenario 1");

        // Condition (*) check: keep cells 3 and 4 empty (`act_scc == u32::MAX`) while cells 0..3 form an active SCC.
        let mut q4 = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut sc4 = QimStepScratch::default();
        let mut ext4 = (*q4.extra_routes).clone();
        let exit_empty_tag = (routes.len() + ext4.len()) as u32;
        ext4.push((vec![5, 0, 3, 4, 10], 1)); // exits sid into empty cells (Condition (*) MUST fire)
        let loop_empty_tag = (routes.len() + ext4.len()) as u32;
        ext4.push((vec![5, 0, 3, 0, 10], 1)); // loops empty cell -> sid (Condition (*) MUST fall back)
        q4.extra_routes = std::sync::Arc::new(ext4);
        let mut id4 = 0u32;
        for step in 0..20 {
            let t = q4.t;
            let os: Vec<QimAtom> = if step < 12 {
                [0u32, 1, 2, 3]
                    .into_iter()
                    .map(|tag| {
                        id4 += 1;
                        QimAtom { id: id4, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            road.qim_step_with_scratch(&mut q4, 1.25, os, &mut sc4, &mut |_| {}).unwrap();
        }
        let pos4 = vec![0usize; q4.cells.len()];
        let inc4: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q4.cells.len()];
        for tag in [exit_empty_tag, loop_empty_tag] {
            let qa = QimAtom { id: 888_888, tag, offset: 1, mass: 1.0, birth: q4.t, target: 0., enter: 0. };
            let got = would_violate(&road, &q4, &q4.extra_routes, None, 0, &qa, &pos4, &inc4, &mut sc4.cg_scratch);
            let want = would_violate_naive_ref(&road, &q4, &q4.extra_routes, None, 0, &qa, &pos4, &inc4);
            assert_eq!(got, want, "Condition (*) mismatch tag={tag}");
        }
        assert_eq!(sc4.cg_scratch.act_scc[3], u32::MAX, "expected cell 3 empty -> u32::MAX");
        assert_eq!(sc4.cg_scratch.act_scc[4], u32::MAX, "expected cell 4 empty -> u32::MAX");

        // Fix A + Fix B test:
        // - Fix A: empty side-street cell `3` (reached from cell 0 in a saturated SCC, `veh_cnt[3]==0`,
        //   `adj_out[3]` empty) with a source route `3 -> 0 -> 1 -> 2 -> 0 -> 10` bridging into `sid`.
        // - Fix B: `use_imm == true` queries across acyclic & cyclic `imm_out` states.
        let groups_ab: Vec<Vec<f64>> = (0..11)
            .map(|i| vec![30.0, 10.0, 2.0, 2.0, if i < 5 { 22.0 } else { 1e6 }, 1.0])
            .collect();
        let paths_ab = vec![
            vec![5, 0, 1, 2, 0, 10],
            vec![6, 1, 2, 0, 1, 8],
            vec![7, 0, 1, 2, 3, 9], // gives `adj_in[3]` non-empty while cell 3 has empty `adj_out`
            vec![3, 0, 1, 2, 0, 10], // source route bridging from empty side-street `3` into `[0,1,2]`
        ];
        let routes_ab: Vec<(usize, usize)> = (0..paths_ab.len()).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let incoming_ab = vec![vec![2, 4, 5], vec![0, 6, 7], vec![1], vec![3], vec![8], vec![9], vec![10]];
        let road_ab = V1Road::new_shared_routes(
            "cg-fix-ab".into(), 10.0, groups_ab, vec![None; 11], paths_ab, routes_ab.clone(),
            vec![car(), bus()], incoming_ab, vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();
        let mut qab = road_ab.qim_blank_config(0.0, &cfg).unwrap();
        let mut scab = QimStepScratch::default();
        // Saturate cells 0, 1, 2 with buses (22 m storage, 12 m bus -> tight BaseViolated SCC)
        // and leave cell 3 empty with a future turn `2 -> 3` in `adj_out`.
        for (idx, cell) in [0usize, 1, 2].into_iter().enumerate() {
            qab.cells[cell].queue.push_back(QimAtom {
                id: (idx + 1) as u32,
                tag: if cell == 0 { 1 } else if cell == 1 { 3 } else { 5 }, // bus tags
                offset: 1,
                mass: 1.0,
                birth: 0.0,
                target: 0.0,
                enter: 0.0,
            });
        }
        // Add a second bus at cell 2 destined for 3 (so `adj_out[2]` -> 3, `adj_in[3]` non-empty, `veh_cnt[3]==0`).
        qab.cells[2].queue.push_back(QimAtom {
            id: 4,
            tag: 5, // [7, 0, 1, 2, 3, 9], offset=3 -> cell 2 -> 3
            offset: 3,
            mass: 1.0,
            birth: 0.0,
            target: 0.0,
            enter: 0.0,
        });
        let pos_ab = vec![0usize; qab.cells.len()];
        let inc_ab: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); qab.cells.len()];
        // Test Fix A: source entry into empty cell 3 bridging into BaseViolated SCC `[0,1,2]`.
        let qa_bridge = QimAtom { id: 777, tag: 7, offset: 0, mass: 1.0, birth: 0.0, target: 0.0, enter: 0.0 };
        let got_a = would_violate(&road_ab, &qab, &qab.extra_routes, None, 3, &qa_bridge, &pos_ab, &inc_ab, &mut scab.cg_scratch);
        let want_a = would_violate_naive_ref(&road_ab, &qab, &qab.extra_routes, None, 3, &qa_bridge, &pos_ab, &inc_ab);
        assert_eq!(got_a, want_a, "Fix A bridged source mismatch");
        // Test Fix B: internal `use_imm` moves across `[0,1,2]` (both acyclic and cyclic `imm_out`).
        for &(from_c, j_c, tag_c, off_c) in &[
            (0usize, 1usize, 1u32, 1u32),
            (1, 2, 3, 1),
            (2, 0, 1, 3),
            (0, 1, 0, 1),
            (1, 2, 2, 1),
        ] {
            let qa_b = QimAtom { id: 778, tag: tag_c, offset: off_c, mass: 1.0, birth: 0.0, target: 0.0, enter: 0.0 };
            let got_b = would_violate(&road_ab, &qab, &qab.extra_routes, Some(from_c), j_c, &qa_b, &pos_ab, &inc_ab, &mut scab.cg_scratch);
            let want_b = would_violate_naive_ref(&road_ab, &qab, &qab.extra_routes, Some(from_c), j_c, &qa_b, &pos_ab, &inc_ab);
            assert_eq!(got_b, want_b, "Fix B use_imm mismatch from={from_c} j={j_c} tag={tag_c}");
        }
    }

    #[test]
    fn preview_rollback_matches_fresh_rebuild_across_random_steps() {
        let groups: Vec<Vec<f64>> = (0..11)
            .map(|i| vec![30.0, 10.0, 2.0, 2.0, if i < 5 { 22.0 } else { 1e6 }, 1.0])
            .collect();
        let paths = vec![
            vec![5, 0, 1, 2, 0, 10],
            vec![6, 1, 2, 0, 1, 8],
            vec![7, 3, 4, 0, 3, 9],
            vec![5, 0, 3, 4, 0, 10],
        ];
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let incoming = vec![vec![2, 4, 5], vec![0, 6, 7], vec![1], vec![3], vec![8], vec![9], vec![10]];
        let road = V1Road::new_shared_routes(
            "cg-preview-undo".into(), 10.0, groups, vec![None; 11], paths, routes.clone(),
            vec![car(), bus()], incoming, vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap();
        let cfg = QimConfig {
            law: QimLaw::KinematicWave,
            admission: QimAdmission::WholeFootprint,
            wave_speed: 5.0,
            scale: 1.0,
            extra_routes: std::sync::Arc::new(vec![
                (vec![5, 0, 1, 2, 0, 3, 4, 0, 10], 0),
                (vec![6, 1, 2, 0, 3, 4, 0, 1, 8], 1),
            ]),
            holes_event: true,
            source_event: true,
            fair_merge: true,
            admit_offer: true,
            wait_from_offer: true,
            source_weighted: false,
            source_causal: true,
            clock_events: false,
            clock_anchors: false,
            cycle_guard_causal: true,
        };
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut sc = QimStepScratch::default();
        let pos0 = vec![0usize; q.cells.len()];
        let inc0: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); q.cells.len()];
        let total_tags = (routes.len() + q.extra_routes.len()) as u32;
        let mut rng = 0x51a7_c0de_1234_5678u64;
        let mut next_u64 = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rng
        };
        let mut id = 0u32;
        for step in 0..60 {
            let t = q.t;
            let offers: Vec<QimAtom> = if step % 2 == 0 {
                (0..2)
                    .map(|_| {
                        id += 1;
                        let tag = (next_u64() % total_tags as u64) as u32;
                        QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: t, enter: 0. }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut preview = q.clone();
            sc.cg_scratch.begin_preview_undo(q.cg_seq);
            road.qim_step_with_scratch(&mut preview, 1.25, offers.clone(), &mut sc, &mut |_| {}).unwrap();
            if step % 2 == 0 {
                sc.cg_scratch.rollback_preview_undo();
                road.qim_step_with_scratch(&mut q, 0.5, offers, &mut sc, &mut |_| {}).unwrap();
            } else {
                sc.cg_scratch.commit_preview_undo();
                q = preview;
            }
            if sc.cg_scratch.occ_built {
                let mut fresh = CgScratch::default();
                fresh.ensure_topo(&road, &q.extra_routes, q.cells.len());
                fresh.build_occ(&road, &q, &q.extra_routes, &pos0, &inc0);
                assert_eq!(sc.cg_scratch.occ_int, fresh.occ_int, "step {step} occ_int drift");
                assert_eq!(sc.cg_scratch.veh_cnt, fresh.veh_cnt, "step {step} veh_cnt drift");
                assert_eq!(sc.cg_scratch.scc_tight_cnt, fresh.scc_tight_cnt, "step {step} scc_tight_cnt drift");
                if sc.cg_scratch.turns_built {
                    fresh.build_turns(&road, &q, &q.extra_routes, &pos0, &inc0);
                    assert_eq!(sc.cg_scratch.adj_out, fresh.adj_out, "step {step} adj_out drift");
                    assert_eq!(sc.cg_scratch.adj_in, fresh.adj_in, "step {step} adj_in drift");
                    assert_eq!(sc.cg_scratch.imm_out, fresh.imm_out, "step {step} imm_out drift");
                    assert_eq!(sc.cg_scratch.imm_in, fresh.imm_in, "step {step} imm_in drift");
                }
                for _ in 0..8 {
                    let tag = (next_u64() % total_tags as u64) as u32;
                    let p = road.qim_path_ext(&q.extra_routes, tag);
                    let off = (next_u64() % p.len() as u64) as u32;
                    let from = if (next_u64() & 1) == 0 { None } else { Some((next_u64() % 5) as usize) };
                    let j = (next_u64() % 5) as usize;
                    let qa = QimAtom { id: 900_000, tag, offset: off, mass: 1.0, birth: q.t, target: 0., enter: 0. };
                    let got = would_violate(&road, &q, &q.extra_routes, from, j, &qa, &pos0, &inc0, &mut sc.cg_scratch);
                    let want = would_violate_naive_ref(&road, &q, &q.extra_routes, from, j, &qa, &pos0, &inc0);
                    assert_eq!(got, want, "step {step} would_violate mismatch from={from:?} j={j} tag={tag} off={off}");
                }
            }
        }
    }

    #[test]
    fn positive_cycle_cert_matches_naive_would_violate_reference() {
        // Coupled two-ring figure-8 (5 ring cells 0..5, 6 feeders/sinks) with mixed car (5m) and bus (12m),
        // exercising source entries, internal moves, preview rollbacks, and CgPosCert store/hit parity.
        let n = 11;
        let groups: Vec<Vec<f64>> = (0..n)
            .map(|c| {
                let st = if c < 5 {
                    [12.0, 13.0, 16.0, 12.0, 20.0][c]
                } else {
                    1e6
                };
                vec![30.0, 10.0, 2.0, 2.0, st, 1.0]
            })
            .collect();
        let paths = vec![
            vec![5, 0, 1, 2, 0, 10],
            vec![6, 1, 2, 0, 1, 8],
            vec![7, 3, 4, 0, 3, 9],
            vec![5, 0, 3, 4, 0, 10],
        ];
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| [(p, 0), (p, 1)]).collect();
        let incoming = vec![vec![2, 4, 5], vec![0, 6, 7], vec![1], vec![3], vec![8], vec![9], vec![10]];
        let road = V1Road::new_shared_routes(
            "cg-pos-cert".into(),
            10.0,
            groups,
            vec![None; n],
            paths,
            routes.clone(),
            vec![car(), bus()],
            incoming,
            vec![],
            10_000_000,
            Some(10_000_000),
            true,
        )
        .unwrap();
        let mut cfg = QimConfig::new(QimLaw::KinematicWave);
        cfg.cycle_guard_causal = true;
        let mut q = road.qim_blank_config(0.0, &cfg).unwrap();
        let mut sc = QimStepScratch::default();
        let pos0 = vec![0usize; n];
        let inc0: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); n];
        let total_tags = routes.len() as u32;
        let mut rng = 0xc063_ce27_f00d_cafeu64;
        let next_u64 = |r: &mut u64| -> u64 {
            *r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *r
        };
        let mut id = 0u32;
        let mut true_cnt = 0u64;
        for step in 0..80 {
            let t = q.t;
            let offers: Vec<QimAtom> = if step % 2 == 0 {
                (0..3)
                    .map(|_| {
                        id += 1;
                        let tag = (next_u64(&mut rng) % total_tags as u64) as u32;
                        QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: t, enter: 0. }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut preview = q.clone();
            sc.cg_scratch.begin_preview_undo(q.cg_seq);
            road.qim_step_with_scratch(&mut preview, 1.0, offers.clone(), &mut sc, &mut |_| {}).unwrap();
            if step % 3 == 0 {
                sc.cg_scratch.rollback_preview_undo();
                road.qim_step_with_scratch(&mut q, 0.5, offers, &mut sc, &mut |_| {}).unwrap();
            } else {
                sc.cg_scratch.commit_preview_undo();
                q = preview;
            }
            // Query twice in sequence (clearing memo before pass 1) to exercise both store and hit of CgPosCert.
            let seed_save = rng;
            for pass in 0..2 {
                if pass == 1 {
                    rng = seed_save;
                    sc.cg_scratch.memo.fill(CgMemoSlot::default());
                }
                for _ in 0..16 {
                    let tag = (next_u64(&mut rng) % total_tags as u64) as u32;
                    let p = road.qim_path_ext(&q.extra_routes, tag);
                    let off = (next_u64(&mut rng) % p.len() as u64) as u32;
                    let from = if (next_u64(&mut rng) & 1) == 0 { None } else { Some((next_u64(&mut rng) % 5) as usize) };
                    let j = (next_u64(&mut rng) % 5) as usize;
                    let qa = QimAtom { id: 950_000, tag, offset: off, mass: 1.0, birth: q.t, target: 0., enter: 0. };
                    let got = would_violate(&road, &q, &q.extra_routes, from, j, &qa, &pos0, &inc0, &mut sc.cg_scratch);
                    let want = would_violate_naive_ref(&road, &q, &q.extra_routes, from, j, &qa, &pos0, &inc0);
                    assert_eq!(got, want, "step {step} pass {pass} pos_cert mismatch from={from:?} j={j} tag={tag} off={off}");
                    if want {
                        true_cnt += 1;
                    }
                }
            }
        }
        assert!(true_cnt > 0, "expected positive violations in test");
        assert!(sc.cg_scratch.pos_cert_stores > 0, "expected CgPosCert stores > 0");
        assert!(sc.cg_scratch.pos_cert_hits > 0, "expected CgPosCert hits > 0");
    }
}
