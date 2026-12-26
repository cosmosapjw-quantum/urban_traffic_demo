//! Execution-only road-preview storage. The derived Clone implementation remains the control.
//! Refresh copies all semantic fields; capacity, addresses and deque ring splits are private.
//! The retention cap bounds private backing buffers between uses, not total RSS or active growth.
use super::{bad, CoreResult};
use crate::v1_road::v1_qim_road::{QimAtom, QimCell, QimRoadState, QimRouteExt};
use rayon::prelude::*;
use std::mem::size_of;
use std::sync::OnceLock;

pub(super) const RETENTION_CAP_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PreviewStorage {
    Clone,
    Reuse,
    Parallel,
}

impl PreviewStorage {
    pub(super) fn parse(value: &str) -> CoreResult<Self> {
        match value {
            "clone" => Ok(Self::Clone),
            "reuse" => Ok(Self::Reuse),
            "parallel" => Ok(Self::Parallel),
            _ => Err(bad("METROFLOW_QIM_PREVIEW_STORAGE must be clone, reuse or parallel")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Clone => "clone",
            Self::Reuse => "reuse",
            Self::Parallel => "parallel",
        }
    }
}

fn cell_dynamic_bytes(cell: &QimCell) -> u64 {
    (cell.queue.len() as u64)
        .saturating_mul(size_of::<QimAtom>() as u64)
        .saturating_add((cell.pending.len() as u64).saturating_mul(size_of::<QimAtom>() as u64))
        .saturating_add((cell.holes.len() as u64).saturating_mul(size_of::<(f64, f64)>() as u64))
}

fn state_fixed_copy_bytes(source: &QimRoadState) -> u64 {
    let adaptive = source.adaptive_free.as_ref().map_or(0u64, |m| {
        (m.len() as u64).saturating_mul((size_of::<u32>() + size_of::<[f64; 3]>()) as u64)
    });
    (size_of::<QimRoadState>() as u64)
        .saturating_add((source.up_node.len() as u64).saturating_mul(size_of::<usize>() as u64))
        .saturating_add((source.ledger.len() as u64).saturating_mul(size_of::<[f64; 5]>() as u64))
        .saturating_add((source.cells.len() as u64).saturating_mul(size_of::<QimCell>() as u64))
        .saturating_add(adaptive)
}

/// Semantic payload bytes copied by one road-state snapshot.
pub(super) fn semantic_copy_bytes(source: &QimRoadState) -> u64 {
    let mut bytes = state_fixed_copy_bytes(source);
    for cell in &source.cells {
        bytes = bytes.saturating_add(cell_dynamic_bytes(cell));
    }
    bytes
}

/// Use an exhaustive pattern so adding a field to QimCell requires updating this copy.
fn refresh_cell(target: &mut QimCell, source: &QimCell) -> u64 {
    let QimCell {
        x, speed, latent, counters, queue, credit, head_start, pending, pending_credit,
        head_claim, pending_claim, holes, debt, debt_epoch, debt_to, src_share,
        src_debt, src_debt_epoch, share,
        cg_road_held_since, cg_src_held_since,
    } = source;
    target.x = *x;
    target.speed = *speed;
    target.latent = *latent;
    target.counters = *counters;
    if queue.is_empty() {
        target.queue.clear();
    } else {
        target.queue.clone_from(queue);
    }
    target.credit = *credit;
    target.head_start = *head_start;
    if pending.is_empty() {
        target.pending.clear();
    } else {
        target.pending.clone_from(pending);
    }
    target.pending_credit = *pending_credit;
    target.head_claim = *head_claim;
    target.pending_claim = *pending_claim;
    if holes.is_empty() {
        target.holes.clear();
    } else {
        target.holes.clone_from(holes);
    }
    target.debt = *debt;
    target.debt_epoch = *debt_epoch;
    target.debt_to = *debt_to;
    target.src_share = *src_share;
    target.src_debt = *src_debt;
    target.src_debt_epoch = *src_debt_epoch;
    target.share = *share;
    target.cg_road_held_since = *cg_road_held_since;
    target.cg_src_held_since = *cg_src_held_since;
    cell_dynamic_bytes(source)
}

/// Each parallel operation reads one immutable cell and writes one distinct target cell.
pub(super) fn refresh_state(target: &mut QimRoadState, source: &QimRoadState, parallel: bool) -> u64 {
    let QimRoadState {
        law, admission, wave_speed, scale, extra_routes, holes_event, source_event,
        fair_merge, admit_offer, wait_from_offer, source_weighted, source_causal,
        adaptive_free, adaptive_entries: _, adaptive_passages: _, clock_events, clock_anchors,
        cycle_guard_causal, cg_holds, cg_max_hold_s, cg_diag_resolved, cg_diag_dur_sum_s, cg_diag_dur_max_s, cg_seq,
        up_node, up_routes, t, cells, totals, ledger,
    } = source;
    target.adaptive_free.clone_from(adaptive_free);
    target.adaptive_entries.clear();
    target.adaptive_passages.clear();
    target.law = *law;
    target.admission = *admission;
    target.wave_speed = *wave_speed;
    target.scale = *scale;
    target.extra_routes.clone_from(extra_routes);
    target.holes_event = *holes_event;
    target.source_event = *source_event;
    target.fair_merge = *fair_merge;
    target.admit_offer = *admit_offer;
    target.wait_from_offer = *wait_from_offer;
    target.source_weighted = *source_weighted;
    target.source_causal = *source_causal;
    target.clock_events = *clock_events;
    target.clock_anchors = *clock_anchors;
    target.cycle_guard_causal = *cycle_guard_causal;
    target.cg_holds = *cg_holds;
    target.cg_max_hold_s = *cg_max_hold_s;
    target.cg_diag_resolved = *cg_diag_resolved;
    target.cg_diag_dur_sum_s = *cg_diag_dur_sum_s;
    target.cg_diag_dur_max_s = *cg_diag_dur_max_s;
    target.cg_seq = *cg_seq;
    target.up_node.clone_from(up_node);
    target.up_routes = *up_routes;
    target.t = *t;
    target.totals = *totals;
    target.ledger.clone_from(ledger);

    let common = target.cells.len().min(cells.len());
    let mut dyn_bytes = if parallel {
        target.cells[..common]
            .par_iter_mut()
            .zip_eq(cells[..common].par_iter())
            .map(|(to, from)| refresh_cell(to, from))
            .reduce(|| 0u64, u64::saturating_add)
    } else {
        target.cells[..common]
            .iter_mut()
            .zip(&cells[..common])
            .fold(0u64, |acc, (to, from)| acc.saturating_add(refresh_cell(to, from)))
    };
    target.cells.truncate(cells.len());
    // Existing cells retain their nested buffers; only genuinely appended cells are cloned.
    for cell in &cells[common..] {
        dyn_bytes = dyn_bytes.saturating_add(cell_dynamic_bytes(cell));
    }
    target.cells.extend(cells[common..].iter().cloned());
    state_fixed_copy_bytes(source).saturating_add(dyn_bytes)
}

fn add_capacity(bytes: usize, capacity: usize, width: usize) -> usize {
    bytes.saturating_add(capacity.saturating_mul(width))
}

// Retained buffers must not keep a route Arc: later Arc::make_mut on committed routes
// could otherwise leave the workspace owning an unaccounted historical route payload.
// One process-wide empty singleton has no Vec backing allocation and is never mutated.
fn empty_retained_routes() -> &'static QimRouteExt {
    static EMPTY_ROUTES: OnceLock<QimRouteExt> = OnceLock::new();
    EMPTY_ROUTES.get_or_init(|| std::sync::Arc::new(Vec::new()))
}

/// Reusable backing capacity, excluding route payloads. For the retained-space bound,
/// recycle first detaches routes to the fixed process-wide empty singleton above.
/// Its constant Arc allocation is excluded, as are allocator metadata and fragmentation.
/// usize::MAX is the overflow sentinel and always causes eviction.
pub(super) fn owned_capacity_bytes(state: &QimRoadState) -> usize {
    let mut bytes = add_capacity(0, state.cells.capacity(), size_of::<QimCell>());
    bytes = add_capacity(bytes, state.up_node.capacity(), size_of::<usize>());
    bytes = add_capacity(bytes, state.ledger.capacity(), size_of::<[f64; 5]>());
    for cell in &state.cells {
        bytes = add_capacity(bytes, cell.queue.capacity(), size_of::<QimAtom>());
        bytes = add_capacity(bytes, cell.pending.capacity(), size_of::<QimAtom>());
        bytes = add_capacity(bytes, cell.holes.capacity(), size_of::<(f64, f64)>());
    }
    bytes
}

pub(super) struct PreviewWorkspace {
    mode: PreviewStorage,
    retained: Option<QimRoadState>,
    cap_bytes: usize,
    snapshots: u64,
    deep_clones: u64,
    refreshes: u64,
    accepted: u64,
    rejected: u64,
    evictions: u64,
    copied_bytes: u64,
    max_candidate_backing_bytes: usize,
    max_retained_backing_bytes: usize,
}

impl PreviewWorkspace {
    pub(super) fn new(mode: PreviewStorage) -> Self {
        Self {
            mode, retained: None, cap_bytes: RETENTION_CAP_BYTES,
            snapshots: 0, deep_clones: 0, refreshes: 0, accepted: 0, rejected: 0,
            evictions: 0, copied_bytes: 0, max_candidate_backing_bytes: 0, max_retained_backing_bytes: 0,
        }
    }

    pub(super) fn snapshots(&self) -> u64 {
        self.snapshots
    }

    pub(super) fn from_env() -> CoreResult<Self> {
        let mode = match std::env::var("METROFLOW_QIM_PREVIEW_STORAGE") {
            Ok(value) => PreviewStorage::parse(&value)?,
            Err(std::env::VarError::NotPresent) => PreviewStorage::Reuse,
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err(bad("METROFLOW_QIM_PREVIEW_STORAGE must be UTF-8"));
            }
        };
        Ok(Self::new(mode))
    }

    pub(super) fn snapshot(&mut self, source: &QimRoadState) -> QimRoadState {
        self.snapshots = self.snapshots.saturating_add(1);
        if self.mode != PreviewStorage::Clone {
            if let Some(mut state) = self.retained.take() {
                let copied = refresh_state(&mut state, source, self.mode == PreviewStorage::Parallel);
                self.copied_bytes = self.copied_bytes.saturating_add(copied);
                self.refreshes = self.refreshes.saturating_add(1);
                return state;
            }
        }
        self.copied_bytes = self.copied_bytes.saturating_add(semantic_copy_bytes(source));
        self.deep_clones = self.deep_clones.saturating_add(1);
        source.clone()
    }

    /// The caller passes only the uncommitted buffer: rejected preview or old state after swap.
    pub(super) fn recycle(&mut self, mut state: QimRoadState, accepted: bool) {
        if accepted {
            self.accepted = self.accepted.saturating_add(1);
        } else {
            self.rejected = self.rejected.saturating_add(1);
        }
        debug_assert!(self.retained.is_none());
        if self.mode == PreviewStorage::Clone {
            return;
        }
        // This private buffer is not a semantic state until snapshot fully refreshes it.
        // Detach before cap admission, including when this is the old Arc's sole owner.
        state.adaptive_free = None;
        state.adaptive_entries = Vec::new();
        state.adaptive_passages.clear();
        state.cg_seq = 0;
        state.extra_routes.clone_from(empty_retained_routes());
        let bytes = owned_capacity_bytes(&state);
        self.max_candidate_backing_bytes = self.max_candidate_backing_bytes.max(bytes);
        if bytes == usize::MAX || bytes > self.cap_bytes {
            self.evictions = self.evictions.saturating_add(1);
            return;
        }
        self.max_retained_backing_bytes = self.max_retained_backing_bytes.max(bytes);
        self.retained = Some(state);
    }

    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "scope": "execution since engine construction; private workspace excluded from checkpoint and model identity",
            "storage": self.mode.name(),
            "retention_cap_bytes": self.cap_bytes,
            "state_header_bytes": size_of::<QimRoadState>(),
            "retained_backing_bytes": self.retained.as_ref().map(owned_capacity_bytes).unwrap_or(0),
            "max_retained_backing_bytes": self.max_retained_backing_bytes,
            "max_candidate_backing_bytes": self.max_candidate_backing_bytes,
            "snapshots": self.snapshots, "deep_clones": self.deep_clones,
            "refreshes": self.refreshes, "accepted": self.accepted, "rejected": self.rejected,
            "evictions": self.evictions, "copied_bytes": self.copied_bytes,
            "copied_bytes_accounting": "cumulative semantic payload bytes copied across all snapshots (QimRoadState header, up_node, ledger, QimCell array, and live queue/pending/holes/adaptive_free elements; excludes shared extra_routes Arc refcount, unused VecDeque ring capacity, and allocator metadata)",
            "accounting": "owned backing capacities after route detachment; excludes one fixed process-wide empty route singleton, allocator metadata, fragmentation and active temporaries",
        })
    }
}

// This allocator exists only in test binaries, never in production. budget_trace owns
// the allocator when enabled, so the two definitions cannot coexist. Process-wide counts
// are used only by the explicitly isolated ignored benchmark, including its Rayon workers.
#[cfg(all(test, not(feature = "budget_trace")))]
mod allocation_probe {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static ALLOC: AtomicU64 = AtomicU64::new(0);
    static ZEROED: AtomicU64 = AtomicU64::new(0);
    static REALLOC: AtomicU64 = AtomicU64::new(0);
    static DEALLOC: AtomicU64 = AtomicU64::new(0);
    static REQUESTED: AtomicU64 = AtomicU64::new(0);
    static REALLOC_REQUESTED: AtomicU64 = AtomicU64::new(0);
    static DEALLOC_BYTES: AtomicU64 = AtomicU64::new(0);

    struct CountedSystem;
    unsafe impl GlobalAlloc for CountedSystem {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if ACTIVE.load(Ordering::Relaxed) {
                ALLOC.fetch_add(1, Ordering::Relaxed);
                REQUESTED.fetch_add(layout.size() as u64, Ordering::Relaxed);
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            if ACTIVE.load(Ordering::Relaxed) {
                ZEROED.fetch_add(1, Ordering::Relaxed);
                REQUESTED.fetch_add(layout.size() as u64, Ordering::Relaxed);
            }
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if ACTIVE.load(Ordering::Relaxed) {
                REALLOC.fetch_add(1, Ordering::Relaxed);
                REALLOC_REQUESTED.fetch_add(new_size as u64, Ordering::Relaxed);
            }
            unsafe { System.realloc(ptr, layout, new_size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if ACTIVE.load(Ordering::Relaxed) {
                DEALLOC.fetch_add(1, Ordering::Relaxed);
                DEALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            }
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountedSystem = CountedSystem;

    struct StopOnDrop;
    impl Drop for StopOnDrop {
        fn drop(&mut self) { ACTIVE.store(false, Ordering::SeqCst); }
    }

    pub(super) fn measure(f: impl FnOnce()) -> serde_json::Value {
        assert!(!ACTIVE.load(Ordering::SeqCst), "nested allocator measurements are not supported");
        for counter in [&ALLOC, &ZEROED, &REALLOC, &DEALLOC, &REQUESTED, &REALLOC_REQUESTED, &DEALLOC_BYTES] {
            counter.store(0, Ordering::Relaxed);
        }
        ACTIVE.store(true, Ordering::SeqCst);
        let stop = StopOnDrop;
        f();
        drop(stop);
        // JSON construction happens after counting is disabled.
        serde_json::json!({
            "status": "MEASURED", "scope": "isolated test process; all threads; warmed snapshot/recycle calls",
            "alloc_calls": ALLOC.load(Ordering::Relaxed),
            "alloc_zeroed_calls": ZEROED.load(Ordering::Relaxed),
            "realloc_calls": REALLOC.load(Ordering::Relaxed),
            "dealloc_calls": DEALLOC.load(Ordering::Relaxed),
            "requested_alloc_bytes": REQUESTED.load(Ordering::Relaxed),
            "requested_realloc_new_bytes": REALLOC_REQUESTED.load(Ordering::Relaxed),
            "deallocated_layout_bytes": DEALLOC_BYTES.load(Ordering::Relaxed),
            "interpretation": "allocator call traffic and requested sizes; not live heap, peak heap or RSS",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1_road::v1_qim_road::{QimAdmission, QimLaw, QimServiceEpoch};
    use std::collections::VecDeque;
    use std::sync::Arc;

    fn atom(i: usize, seed: f64) -> QimAtom {
        QimAtom { id: i as u32, tag: (i % 2) as u32, offset: (i % 3) as u32,
            mass: 1. + seed, birth: seed + 2., target: seed + i as f64, enter: seed + 4. }
    }

    fn wrapped<T: Clone>(items: &[T]) -> VecDeque<T> {
        let mut out = VecDeque::with_capacity(items.len().max(1) * 2);
        if items.is_empty() { return out; }
        // Move the ring start near the allocation end, then cross it with the logical sequence.
        let shift = out.capacity() - items.len() / 2;
        for _ in 0..shift { out.push_back(items[0].clone()); }
        for _ in 0..shift { out.pop_front(); }
        out.extend(items.iter().cloned());
        out
    }

    fn cell(seed: f64, atoms: usize) -> QimCell {
        let queue = (0..atoms).map(|i| atom(i, seed)).collect::<Vec<_>>();
        let pending = (0..atoms / 2).map(|i| atom(i + 100, seed)).collect::<Vec<_>>();
        let holes = (0..atoms / 3).map(|i| (seed + i as f64, seed + 5.)).collect::<Vec<_>>();
        QimCell {
            x: seed, speed: seed + 0.25, latent: [Some(-0.), None, Some(seed + 3.)],
            counters: [seed + 1., seed + 2., seed + 3., seed + 4., seed + 5.],
            queue: wrapped(&queue), credit: seed + 0.5, head_start: Some(seed + 6.),
            pending: wrapped(&pending), pending_credit: seed + 0.75,
            head_claim: seed > 0., pending_claim: seed > 2., holes: wrapped(&holes),
            debt: seed + 0.125,
            debt_epoch: Some(QimServiceEpoch { start: seed, debt: 0.5, rate: 3., deadline: seed + 0.5 / 3. }),
            debt_to: seed as usize, src_share: seed + 0.25, src_debt: seed + 0.375,
            src_debt_epoch: Some(QimServiceEpoch { start: seed, debt: 0.75, rate: 0., deadline: seed }),
            share: seed + 0.625,
            cg_road_held_since: f64::NAN,
            cg_src_held_since: seed,
        }
    }

    fn state(cells: usize, atoms: usize, seed: f64) -> QimRoadState {
        QimRoadState {
            adaptive_free: None, adaptive_entries: Vec::new(), adaptive_passages: std::collections::BTreeMap::new(),
            law: if seed > 1. { QimLaw::KinematicWave } else { QimLaw::PointQueue },
            admission: if seed > 1. { QimAdmission::WholeFootprint } else { QimAdmission::FractionalV2 },
            wave_speed: seed + 5., scale: seed + 1.,
            extra_routes: Arc::new(vec![(vec![0, 1], seed as usize)]),
            holes_event: seed > 1., source_event: seed > 1., fair_merge: seed > 1.,
            admit_offer: seed > 1., wait_from_offer: seed > 1., source_weighted: seed > 1.,
            source_causal: seed > 1., clock_events: seed > 1., clock_anchors: seed > 1.,
            cycle_guard_causal: seed > 1.,
            cg_holds: [seed as u64, seed as u64 + 1, seed as u64 + 2], cg_max_hold_s: seed + 0.5,
            cg_diag_resolved: [seed as u64 + 4, seed as u64 + 5],
            cg_diag_dur_sum_s: [seed + 1.0, seed + 2.0],
            cg_diag_dur_max_s: [seed + 0.25, seed + 0.5],
            cg_seq: seed as u64 + 3,
            up_node: (0..cells).map(|i| i + seed as usize).collect(), up_routes: seed as usize,
            t: seed + 10., cells: (0..cells).map(|i| cell(seed + i as f64, atoms)).collect(),
            totals: [seed; 7], ledger: vec![[seed; 5]; seed as usize % 3 + 1],
        }
    }

    /// Bit-exact logical contents, independent of ring start/capacity and Arc addresses.
    fn words(s: &QimRoadState) -> Vec<u64> {
        let mut out = vec![s.law as u64, s.admission as u64, s.wave_speed.to_bits(), s.scale.to_bits(),
            s.holes_event as u64, s.source_event as u64, s.fair_merge as u64, s.admit_offer as u64,
            s.wait_from_offer as u64, s.source_weighted as u64, s.source_causal as u64,
            s.clock_events as u64, s.clock_anchors as u64,
            s.cycle_guard_causal as u64,
            s.cg_holds[0], s.cg_holds[1], s.cg_holds[2], s.cg_max_hold_s.to_bits(),
            s.cg_diag_resolved[0], s.cg_diag_resolved[1],
            s.cg_diag_dur_sum_s[0].to_bits(), s.cg_diag_dur_sum_s[1].to_bits(),
            s.cg_diag_dur_max_s[0].to_bits(), s.cg_diag_dur_max_s[1].to_bits(),
            s.cg_seq,
            s.up_routes as u64, s.t.to_bits()];
        out.push(s.up_node.len() as u64);
        out.extend(s.up_node.iter().map(|&x| x as u64));
        out.push(s.extra_routes.len() as u64);
        for (route, class) in s.extra_routes.iter() {
            out.extend([route.len() as u64, *class as u64]);
            out.extend(route.iter().map(|&x| x as u64));
        }
        out.push(s.cells.len() as u64);
        for c in &s.cells {
            out.extend([c.x, c.speed, c.credit, c.pending_credit, c.debt, c.src_share, c.src_debt, c.share].map(f64::to_bits));
            out.extend([c.cg_road_held_since.to_bits(), c.cg_src_held_since.to_bits()]);
            out.extend(c.counters.map(f64::to_bits));
            for x in c.latent.iter().chain(std::iter::once(&c.head_start)) {
                out.extend([x.is_some() as u64, x.unwrap_or(0.).to_bits()]);
            }
            out.extend([c.head_claim as u64, c.pending_claim as u64, c.debt_to as u64]);
            for e in [c.debt_epoch, c.src_debt_epoch] {
                out.push(e.is_some() as u64);
                if let Some(e) = e { out.extend([e.start,e.debt,e.rate,e.deadline].map(f64::to_bits)); }
            }
            for q in [&c.queue, &c.pending] {
                out.push(q.len() as u64);
                for a in q {
                    out.extend([a.id as u64, a.tag as u64, a.offset as u64]);
                    out.extend([a.mass,a.birth,a.target,a.enter].map(f64::to_bits));
                }
            }
            out.push(c.holes.len() as u64);
            for &(a,b) in &c.holes { out.extend([a.to_bits(),b.to_bits()]); }
        }
        out.extend(s.totals.map(f64::to_bits));
        out.push(s.ledger.len() as u64);
        for row in &s.ledger { out.extend(row.map(f64::to_bits)); }
        out
    }

    #[test]
    fn qim_snapshot_refresh_replaces_poison_wrapped_queues_and_all_fields() {
        let mut source = state(7, 15, 4.);
        source.cells[0].x = -0.;
        source.cells[1].speed = f64::from_bits(0x7ff8_0000_0000_0042);
        source.cells[2].debt_epoch = None;
        source.cells[3].src_debt_epoch = None;
        assert!(!source.cells[0].queue.as_slices().1.is_empty(), "fixture must exercise wrap");
        for parallel in [false, true] {
            let mut target = state(9, 19, 1.);
            refresh_state(&mut target, &source, parallel);
            assert_eq!(words(&target), words(&source));
            assert!(Arc::ptr_eq(&target.extra_routes, &source.extra_routes));
        }
    }

    #[test]
    fn qim_snapshot_refresh_grow_shrink_empty_and_route_replacement() {
        for parallel in [false, true] {
            let mut target = state(4, 12, 1.);
            for (n,m,seed) in [(9,25,6.),(2,4,2.),(0,0,3.),(5,9,8.),(5,0,9.)] {
                let source = state(n,m,seed);
                refresh_state(&mut target, &source, parallel);
                assert_eq!(words(&target), words(&source));
                assert!(Arc::ptr_eq(&target.extra_routes, &source.extra_routes));
            }
        }
    }

    #[test]
    fn qim_snapshot_warm_refresh_preserves_existing_buffer_capacity_and_pointers() {
        let source = state(3, 12, 4.);
        let mut target = state(3, 24, 8.);
        refresh_state(&mut target, &source, false);
        let pointers = |s: &QimRoadState| {
            let mut p = vec![s.cells.as_ptr() as usize, s.up_node.as_ptr() as usize, s.ledger.as_ptr() as usize];
            for c in &s.cells {
                p.extend([c.queue.as_slices().0.as_ptr() as usize, c.pending.as_slices().0.as_ptr() as usize,
                    c.holes.as_slices().0.as_ptr() as usize]);
            }
            p
        };
        let before = pointers(&target);
        let bytes = owned_capacity_bytes(&target);
        for _ in 0..16 {
            refresh_state(&mut target, &source, false);
            assert_eq!(pointers(&target), before);
            assert_eq!(owned_capacity_bytes(&target), bytes);
            assert_eq!(words(&target), words(&source));
        }
        // This is capacity/pointer evidence, not an allocator-call measurement.
    }

    #[test]
    fn qim_snapshot_retention_cap_and_saturation_only_evict_private_storage() {
        let source = state(3, 12, 4.);
        let bytes = owned_capacity_bytes(&source);
        let mut w = PreviewWorkspace::new(PreviewStorage::Reuse);
        w.cap_bytes = bytes;
        let copy = w.snapshot(&source);
        w.recycle(copy, false);
        assert!(w.retained.is_some());
        let copy = w.snapshot(&source);
        assert_eq!(words(&copy), words(&source));
        w.cap_bytes = 0;
        w.recycle(copy, true);
        assert!(w.retained.is_none());
        assert_eq!(w.evictions, 1);
        assert_eq!(w.refreshes, 1);
        assert_eq!(w.deep_clones, 1);
        assert_eq!(words(&w.snapshot(&source)), words(&source));
        assert_eq!(w.deep_clones, 2);
        assert_eq!(add_capacity(usize::MAX - 1, 1, 8), usize::MAX);
        assert_eq!(add_capacity(0, usize::MAX, 8), usize::MAX);
        assert_eq!(words(&source), words(&state(3,12,4.)));
    }

    #[test]
    fn qim_snapshot_recycle_detaches_routes_without_forcing_committed_cow() {
        for mode in [PreviewStorage::Reuse, PreviewStorage::Parallel] {
            for accepted in [false, true] {
                let mut committed = state(2, 3, 2.);
                committed.extra_routes = Arc::new(vec![(vec![7; 65_536], 2)]);
                let mut workspace = PreviewWorkspace::new(mode);
                workspace.cap_bytes = owned_capacity_bytes(&committed);
                assert!(committed.extra_routes[0].0.capacity() * size_of::<usize>() > workspace.cap_bytes);
                let route_arc = Arc::as_ptr(&committed.extra_routes);
                let route_path = committed.extra_routes[0].0.as_ptr();
                let mut preview = workspace.snapshot(&committed);
                assert_eq!(Arc::strong_count(&committed.extra_routes), 2);
                if accepted {
                    std::mem::swap(&mut committed, &mut preview);
                }
                workspace.recycle(preview, accepted);
                let retained = workspace.retained.as_ref().expect("small cell buffers fit cap");
                assert!(Arc::ptr_eq(&retained.extra_routes, empty_retained_routes()));
                assert!(retained.extra_routes.is_empty());
                assert_eq!(retained.extra_routes.capacity(), 0);
                assert_eq!(Arc::strong_count(&committed.extra_routes), 1);
                assert!(owned_capacity_bytes(retained) <= workspace.cap_bytes);

                // No Weak exists yet: the workspace must not force either Arc COW or
                // cloning the nested path when committed route interning calls make_mut.
                Arc::make_mut(&mut committed.extra_routes)[0].1 = 9;
                assert_eq!(Arc::as_ptr(&committed.extra_routes), route_arc);
                assert_eq!(committed.extra_routes[0].0.as_ptr(), route_path);
                let old_routes = Arc::downgrade(&committed.extra_routes);
                committed.extra_routes = Arc::new(vec![(vec![3, 4, 5], 6)]);
                assert!(old_routes.upgrade().is_none(), "workspace must not retain the large old payload");
                let refreshed = workspace.snapshot(&committed);
                assert!(Arc::ptr_eq(&refreshed.extra_routes, &committed.extra_routes));
                assert_eq!(words(&refreshed), words(&committed));
                assert_eq!(workspace.refreshes, 1);
            }
        }
    }

    #[test]
    fn qim_snapshot_recycle_releases_sole_owned_large_route_payload() {
        for mode in [PreviewStorage::Reuse, PreviewStorage::Parallel] {
            let mut committed = state(2, 3, 2.);
            committed.extra_routes = Arc::new(vec![(vec![7; 65_536], 2)]);
            let old_routes = Arc::downgrade(&committed.extra_routes);
            let mut workspace = PreviewWorkspace::new(mode);
            workspace.cap_bytes = owned_capacity_bytes(&committed);
            let preview = workspace.snapshot(&committed);
            assert!(preview.extra_routes[0].0.capacity() * size_of::<usize>() > workspace.cap_bytes);
            committed.extra_routes = Arc::new(vec![(vec![8, 9], 3)]);
            assert_eq!(Arc::strong_count(&preview.extra_routes), 1);
            workspace.recycle(preview, false);
            assert!(old_routes.upgrade().is_none(), "sole-owned historical routes must be dropped before retention");
            let retained = workspace.retained.as_ref().expect("small cell buffers fit cap");
            assert!(Arc::ptr_eq(&retained.extra_routes, empty_retained_routes()));
            assert_eq!(retained.extra_routes.capacity(), 0);
            assert!(owned_capacity_bytes(retained) <= workspace.cap_bytes);
            let refreshed = workspace.snapshot(&committed);
            assert!(Arc::ptr_eq(&refreshed.extra_routes, &committed.extra_routes));
            assert_eq!(words(&refreshed), words(&committed));
        }
    }

    #[test]
    fn qim_snapshot_clone_control_never_retains_and_modes_are_explicit() {
        let source = state(2, 12, 4.);
        let mut w = PreviewWorkspace::new(PreviewStorage::Clone);
        for accepted in [true, false] {
            let copy = w.snapshot(&source);
            assert_eq!(words(&copy), words(&source));
            w.recycle(copy, accepted);
            assert!(w.retained.is_none());
        }
        assert_eq!(w.deep_clones, 2);
        assert_eq!(w.refreshes, 0);
        assert_eq!(PreviewStorage::parse("reuse").unwrap(), PreviewStorage::Reuse);
        assert_eq!(PreviewStorage::parse("parallel").unwrap(), PreviewStorage::Parallel);
        for token in ["", "auto", "REUSE", "reuse "] { assert!(PreviewStorage::parse(token).is_err()); }
    }

    #[test]
    fn copied_bytes_matches_semantic_payload_across_modes_and_sessions() {
        let s1 = state(5, 11, 4.);
        let s2 = state(8, 7, 2.);
        let expected_each = semantic_copy_bytes(&s1) + semantic_copy_bytes(&s2);
        assert!(expected_each > 0);
        for mode in [PreviewStorage::Clone, PreviewStorage::Reuse, PreviewStorage::Parallel] {
            let mut w = PreviewWorkspace::new(mode);
            assert_eq!(w.report()["copied_bytes"], 0);
            let c1 = w.snapshot(&s1);
            w.recycle(c1, true);
            let c2 = w.snapshot(&s2);
            w.recycle(c2, false);
            assert_eq!(w.report()["copied_bytes"].as_u64().unwrap(), expected_each);
        }
        let mut a = PreviewWorkspace::new(PreviewStorage::Reuse);
        let mut b = PreviewWorkspace::new(PreviewStorage::Reuse);
        let ca = a.snapshot(&s1);
        a.recycle(ca, true);
        let cb = b.snapshot(&s2);
        b.recycle(cb, false);
        assert_eq!(
            a.report()["copied_bytes"].as_u64().unwrap()
                + b.report()["copied_bytes"].as_u64().unwrap(),
            expected_each
        );
    }

    #[test]
    #[ignore = "isolated matched copy benchmark; --ignored --nocapture --test-threads=1"]
    fn qim_snapshot_matched_copy_benchmark() {
        use std::hint::black_box;
        use std::time::Instant;
        let args = std::env::args().collect::<Vec<_>>();
        assert!(args.iter().any(|a| a == "--test-threads=1")
            || args.windows(2).any(|a| a[0] == "--test-threads" && a[1] == "1"),
            "process-wide allocation measurement requires --test-threads=1 and this exact ignored-test filter");
        let source = state(1586, 16, 4.);
        let expected = words(&source);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let repeats = 400;
        let allocation_repeats = 16;
        for mode in [PreviewStorage::Clone, PreviewStorage::Reuse, PreviewStorage::Parallel] {
            let mut workspace = PreviewWorkspace::new(mode);
            let mut run = |n: usize| {
                let mut copies = || {
                    for _ in 0..n {
                        let copy = workspace.snapshot(black_box(&source));
                        black_box(&copy);
                        workspace.recycle(copy, false);
                    }
                };
                if mode == PreviewStorage::Parallel { pool.install(copies); } else { copies(); }
            };
            run(2); // Establish capacities and warm the chosen scheduler before either pass.
            let started = Instant::now();
            run(repeats);
            let elapsed = started.elapsed().as_secs_f64();
            #[cfg(not(feature = "budget_trace"))]
            let allocations = allocation_probe::measure(|| run(allocation_repeats));
            #[cfg(feature = "budget_trace")]
            let allocations = serde_json::json!({"status": "NOT_RUN", "reason": "budget_trace owns the allocator"});
            let copy = workspace.snapshot(&source);
            assert_eq!(words(&copy), expected);
            workspace.recycle(copy, false);
            eprintln!("QIM_SNAPSHOT_BENCH {}", serde_json::json!({
                "mode": mode.name(), "cells": source.cells.len(), "atoms_per_cell": 16,
                "repeats": repeats, "copy_threads": if mode == PreviewStorage::Parallel { 4 } else { 1 },
                "elapsed_s": elapsed, "ns_per_snapshot": elapsed * 1e9 / repeats as f64,
                "timing_scope": "matched synthetic test; counting disabled in timing pass; test allocator wrapper installed",
                "allocation_repeats": allocation_repeats, "allocation_traffic": allocations,
                "workspace": workspace.report(),
            }));
        }
    }
}
