//! QIM road law, research identity `qim-road-v3`.
//! v1: spatial-queue entry at the service-completion instant instead of the step end.
//! v2: stop-line wait judged against the absolute ready time; bulk marks sampled inside the step.
//! v3 (follow-up G0/G5/G7): whole-footprint storage claims for node heads and source
//!     admissions (the v2 fractional reservation is kept only as the labelled legacy mode
//!     `FractionalV2`); link-law family behind one interface (spatial queue, point queue,
//!     kinematic wave with backward-travelling holes, the v03 bulk control); a QIM route
//!     extension table (freight tours); a replica scale for capacity and storage; and a
//!     stuck-state census that separates physical gridlock from reservation deadlock.
//!     With the whole-footprint rule the stop line follows the passage convention of the
//!     Vickrey point queue and the link transmission model: a head crosses when its approach
//!     is free and its next cell has room, and the approach is then busy for one vehicle of
//!     service, so an isolated vehicle passes without the 1/mu service delay of the v0-v2
//!     server convention (found by the G5 corridor reference).
//! Results of v0, v1 and v2 are kept as evidence.
//!
//! Quantized-identity mesoscopic transport on the original V03 network. This is a
//! child module of `v1_road`, so it reuses the original private kinematics and node
//! allocation code paths verbatim:
//!   * cell motion closure (`motion` arithmetic, copied line for line below with the
//!     class counts taken from atoms instead of packet parts),
//!   * finite-response `characteristic` and `Motion::passage`,
//!   * progressive-filling node allocation `V1Road::rates`,
//!   * send/receive/storage, signal and closure factors.
//!
//! What changes is the state representation of the FIFO queue. The original law keeps
//! infinitely divisible packets whose partition is refined by every upstream service
//! sub-step (T04 `preserve_entry_intervals`). Here every queued object is an
//! indivisible atom (one vehicle, mass 1.0) that carries exactly one route tag, one
//! birth time and one owner. A head is not split: its service credit accumulates at
//! the allocated rate and the atom crosses the stop line at the completion instant.
//! The FIFO composition function on every link is therefore piecewise constant with at
//! most one piece per vehicle; node events are bounded by physical crossings.
//!
//! Nothing in the original `V1Road` state, checkpoint or acceptance lane is changed.
use super::*;
use std::collections::VecDeque;
#[path = "v1_capacity.rs"]
mod capacity;
#[path = "v1_qim_traversal_cache.rs"]
mod traversal_cache;
#[path = "v1_queue_lock.rs"]
pub(crate) mod queue_lock;
#[path = "v1_qim_adaptive_passage.rs"]
pub(crate) mod adaptive_passage;
#[path = "v1_qim_cycle_guard.rs"]
mod cycle_guard;
#[path = "v1_q16_causal.rs"]
pub(crate) mod q16_causal;

pub(crate) const QIM_ROAD_ID: &str = "qim-road-v4";
/// Default backward wave speed of the kinematic-wave law (m/s): jam spacing 5 m (the
/// car footprint of the registry) over the class headway 1 s (Newell 2002: w = delta/tau).
pub(crate) const QIM_DEFAULT_WAVE_SPEED: f64 = 5.0;
/// Tolerance (m) of the whole-footprint storage test.
const QIM_SPACE_EPS: f64 = 1e-9;
/// Static route extension of the QIM road: (path of cells, class index). Tags at and
/// above the original route count index this table.
pub(crate) type QimRouteExt = std::sync::Arc<Vec<(Vec<usize>, usize)>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QimAtom {
    /// Vehicle-trip identity in the QIM journey registry.
    pub id: u32,
    /// Original road route tag index (path, class).
    pub tag: u32,
    /// Index of the current cell on the route path.
    pub offset: u32,
    /// Vehicle mass (1.0 for every v0 atom).
    pub mass: f64,
    /// Release time of the trip (s).
    pub birth: f64,
    /// Cell position coordinate at which the atom reaches the downstream end.
    pub target: f64,
    /// Instant the atom entered its current cell (s). Since qim-road-v1 it is also the
    /// origin of the spatial-queue ready time (`enter + free traversal`).
    pub enter: f64,
}

/// One outstanding passage under a fixed represented service rate.
/// Reporting cuts may update the cached debt but never this epoch. A new passage
/// always creates a new epoch, even if its rate equals the previous passage's rate.
/// Outcome of one unified strict no-sink elision evaluation on `[s.t, s.t + dt)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QimStrictDecision {
    pub candidate: bool,
    pub eligible: bool,
    pub basic_holds: bool,
    pub strict_holds: bool,
    pub extra_elision: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QimServiceEpoch {
    pub start: f64,
    pub debt: f64,
    pub rate: f64,
    /// Absolute completion time; start is the canonical placeholder while paused.
    pub deadline: f64,
}
impl QimServiceEpoch {
    pub(crate) fn new(start: f64, debt: f64, rate: f64) -> CoreResult<Self> {
        if !(start.is_finite() && start >= 0. && debt.is_finite() && debt > 0.
            && rate.is_finite() && rate >= 0.) {
            return Err(arithmetic("QIM service epoch has invalid start, debt or rate"));
        }
        let deadline = if rate == 0. { start } else { start + debt / rate };
        if !(deadline.is_finite() && deadline >= start) {
            return Err(arithmetic("QIM service epoch deadline is not finite and forward"));
        }
        Ok(Self { start, debt, rate, deadline })
    }
    fn due(&self, now: f64) -> bool { self.rate > 0. && self.deadline <= now }
    fn remaining(&self, now: f64) -> f64 {
        if self.rate == 0. { self.debt } else { (self.debt - self.rate * (now - self.start)).max(0.) }
    }
    fn with_rate(self, now: f64, rate: f64) -> CoreResult<Self> {
        if !(now.is_finite() && now >= self.start && rate.is_finite() && rate >= 0.) {
            return Err(arithmetic("QIM service epoch rate change is not finite and forward"));
        }
        if self.rate.to_bits() == rate.to_bits() { return Ok(self); }
        if self.due(now) {
            return Err(arithmetic("QIM service epoch must settle before a rate change"));
        }
        let remaining = self.remaining(now);
        // No epsilon can turn an unsettled deadline into an early completion.
        // A genuine rate change with an inconsistent rounded residual fails explicitly.
        if !(remaining > 0.) {
            return Err(arithmetic("QIM service epoch residual vanished before its deadline"));
        }
        Self::new(now, remaining, rate)
    }
    fn valid_at(&self, now: f64, cached: f64) -> bool {
        if !(self.start.is_finite() && self.start >= 0. && self.start <= now
            && self.debt.is_finite() && self.debt > 0. && self.debt < 1. + 1e-9
            && self.rate.is_finite() && self.rate >= 0. && self.deadline.is_finite()) {
            return false;
        }
        let deadline = if self.rate == 0. { self.start } else { self.start + self.debt / self.rate };
        self.deadline.to_bits() == deadline.to_bits()
            && (self.rate == 0. || self.deadline > now)
            && cached.to_bits() == self.remaining(now).to_bits()
    }
}
fn qim_anchor_settle(epoch: &mut Option<QimServiceEpoch>, cached: &mut f64, now: f64) -> bool {
    match *epoch {
        Some(e) if e.due(now) => { *epoch = None; *cached = 0.; true }
        Some(e) => { *cached = e.remaining(now); false }
        None => { *cached = 0.; false }
    }
}
fn qim_anchor_rate(epoch: &mut Option<QimServiceEpoch>, cached: &mut f64, now: f64, rate: f64) -> CoreResult<()> {
    if let Some(e) = *epoch {
        let e = e.with_rate(now, rate)?;
        *cached = e.remaining(now);
        *epoch = Some(e);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(crate) struct QimCell {
    pub x: f64,
    pub speed: f64,
    pub latent: [Option<f64>; 3],
    /// Original cell counters v[2] entered mass, v[3] exited mass, v[4] entry-time
    /// moment, v[5] exit-time moment, v[6] distance moment.
    pub counters: [f64; 5],
    pub queue: VecDeque<QimAtom>,
    /// Service credit (veh) accumulated by the current head atom.
    pub credit: f64,
    /// Absolute time at which the current head first received positive service.
    pub head_start: Option<f64>,
    pub pending: VecDeque<QimAtom>,
    pub pending_credit: f64,
    /// v3: the head holds a whole-footprint claim on its next cell (service started).
    pub head_claim: bool,
    /// v3: the first pending atom holds a whole-footprint claim on this cell.
    pub pending_claim: bool,
    /// v3 kinematic wave: space released by departed atoms, travelling upstream at the
    /// backward wave speed; (arrival time at the upstream end, footprint m), FIFO in time.
    pub holes: VecDeque<(f64, f64)>,
    /// v3 passage convention: service still owed (veh) for the last vehicle that crossed
    /// the stop line; the approach is busy while it is positive.
    pub debt: f64,
    /// Persistent clock=anchors road obligation; None means inactive.
    pub debt_epoch: Option<QimServiceEpoch>,
    /// Next cell of the vehicle that created `debt` (cell count = sink; usize::MAX = none).
    pub debt_to: usize,
    /// Weighted sources: storage entitlement of this cell's source in contested apportionment.
    pub src_share: f64,
    /// v4 event-time sources: service still owed (veh) for the last source atom admitted into
    /// this cell; the source approach is busy while it is positive.
    pub src_debt: f64,
    /// Persistent clock=anchors source obligation; None means inactive.
    pub src_debt_epoch: Option<QimServiceEpoch>,
    /// v4 contested storage: entitlement (veh) of this approach in the sequential
    /// apportionment of contested receiving storage by the node model's weights.
    pub share: f64,
    /// CycleGuard::Causal hold timers (never alter physics; read-only telemetry).
    pub cg_road_held_since: f64,
    pub cg_src_held_since: f64,
}
impl QimCell {
    fn road_busy(&self, anchors: bool) -> bool {
        if anchors { self.debt_epoch.is_some() } else { self.debt > 0. }
    }
    fn source_busy(&self, anchors: bool) -> bool {
        if anchors { self.src_debt_epoch.is_some() } else { self.src_debt > 0. }
    }
    #[inline]
    fn is_idle(&self, anchors: bool) -> bool {
        self.queue.is_empty()
            && self.pending.is_empty()
            && self.holes.is_empty()
            && !self.road_busy(anchors)
            && !self.source_busy(anchors)
            && self.debt == 0.0
            && self.src_debt == 0.0
            && !self.head_claim
            && !self.pending_claim
    }
    fn settle_anchors(&mut self, now: f64) {
        if qim_anchor_settle(&mut self.debt_epoch, &mut self.debt, now) {
            self.debt_to = usize::MAX;
        }
        qim_anchor_settle(&mut self.src_debt_epoch, &mut self.src_debt, now);
    }
    fn blank() -> Self {
        Self {
            x: 0.,
            speed: 0.,
            latent: [None; 3],
            counters: [0.; 5],
            queue: VecDeque::new(),
            credit: 0.,
            head_start: None,
            pending: VecDeque::new(),
            pending_credit: 0.,
            head_claim: false,
            pending_claim: false,
            holes: VecDeque::new(),
            debt: 0.,
            debt_epoch: None,
            debt_to: usize::MAX,
            src_debt: 0.,
            src_debt_epoch: None,
            share: 0.,
            src_share: 0.,
            cg_road_held_since: f64::NAN,
            cg_src_held_since: f64::NAN,
        }
    }
}

/// Link law used by the QIM road.
/// * `V03Bulk`: the original V03 common-bulk cell kinematics (`motion`), unchanged.
/// * `SpatialQueue`: per-atom free traversal under the same finite-response
///   characteristic (entry speed -> free speed, original accel/brake/tau), then a FIFO
///   stop-line queue; congestion enters only through node capacity and storage
///   spillback. Removes the bulk-coordinate absorbing jam of `V03Bulk`.
/// * `PointQueue` (v3): the spatial queue without storage (vertical queues; Vickrey);
///   no spillback. Lower bound of the queue laws.
/// * `KinematicWave` (v3): the spatial queue whose released storage reaches the upstream
///   end only after the backward wave travel time L/w (backward-travelling holes;
///   Charypar 2008, Agarwal, Laemmel and Nagel 2018). With FIFO exits after the free
///   traversal and the original node model this is the link transmission model of
///   Yperman (2007) on a trapezoidal fundamental diagram (free speed, capacity, w),
///   sampled at integer vehicle numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QimLaw {
    V03Bulk,
    SpatialQueue,
    PointQueue,
    KinematicWave,
}
impl QimLaw {
    pub(crate) fn id(self) -> &'static str {
        match self {
            QimLaw::V03Bulk => "v03-bulk",
            QimLaw::SpatialQueue => "spatial-queue-finite-response",
            QimLaw::PointQueue => "point-queue-finite-response",
            QimLaw::KinematicWave => "kinematic-wave-holes-finite-response",
        }
    }
    pub(crate) fn code(self) -> u8 {
        match self {
            QimLaw::V03Bulk => 0,
            QimLaw::SpatialQueue => 1,
            QimLaw::PointQueue => 2,
            QimLaw::KinematicWave => 3,
        }
    }
}

/// Storage admission rule at nodes and sources.
/// * `WholeFootprint` (v3 default): a head (or a pending source atom) starts service only
///   when the residual storage of its next cell holds its whole footprint, and claims it at
///   once; claims are released when the atom enters. No storage is ever held by a partly
///   served vehicle, so a claimed vehicle needs only flow capacity to finish.
/// * `FractionalV2` (legacy, evidence only): the v2 rule, which reserves credit x footprint
///   of a partly served head; can deadlock (G0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QimAdmission {
    WholeFootprint,
    FractionalV2,
}
impl QimAdmission {
    pub(crate) fn id(self) -> &'static str {
        match self {
            QimAdmission::WholeFootprint => "whole-footprint",
            QimAdmission::FractionalV2 => "fractional-v2-legacy",
        }
    }
}

/// Read-only rejection record for bounded movement/rejection trace auditing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct QimRejectEvent {
    pub t: f64,
    pub from: u32,
    pub to: u32,
    pub vehicle: u32,
    pub ready_s: f64,
    pub reason: u8,
    pub required_m: f64,
    pub space_m: f64,
    pub holes_m: f64,
    pub next_hole_s: f64,
    pub dest_storage_m: f64,
    pub dest_occ_m: f64,
    pub green: bool,
    pub dest_road_busy: bool,
    pub dest_debt: f64,
    pub dest_deadline_s: f64,
}

#[allow(clippy::too_many_arguments)]
fn record_reject(
    rejs: &mut Vec<QimRejectEvent>,
    road: &V1Road,
    s: &QimRoadState,
    start_holes: &[usize],
    mat_ptr: &[usize],
    anchors: bool,
    t: f64,
    eval_t: f64,
    from: Option<usize>,
    to: Option<usize>,
    vehicle: u32,
    ready_s: f64,
    reason: u8,
    required_m: f64,
    space_m: f64,
) {
    let green = from.map_or(true, |i| road.green(i, eval_t));
    let (dest_storage_m, holes_m, next_hole_s, dest_occ_m, dest_road_busy, dest_debt, dest_deadline_s) =
        if let Some(j) = to {
            let stor = road.qim_storage(s, j);
            let h_end = start_holes[j];
            let h_start = mat_ptr[j].min(h_end);
            let hm: f64 = s.cells[j].holes.iter().skip(h_start).take(h_end - h_start).map(|h| h.1).sum();
            let nh = if h_start < h_end { s.cells[j].holes[h_start].0 } else { f64::INFINITY };
            let occ = if space_m.is_finite() { (stor - space_m - hm).max(0.) } else { f64::NAN };
            let c = &s.cells[j];
            (
                stor,
                hm,
                nh,
                occ,
                c.road_busy(anchors),
                c.debt,
                c.debt_epoch.map_or(f64::NAN, |ep| ep.deadline),
            )
        } else {
            (f64::NAN, 0., f64::INFINITY, f64::NAN, false, 0., f64::NAN)
        };
    rejs.push(QimRejectEvent {
        t,
        from: from.map_or(u32::MAX, |i| i as u32),
        to: to.map_or(u32::MAX, |j| j as u32),
        vehicle,
        ready_s,
        reason,
        required_m,
        space_m,
        holes_m,
        next_hole_s,
        dest_storage_m,
        dest_occ_m,
        green,
        dest_road_busy,
        dest_debt,
        dest_deadline_s,
    });
}

/// Theorem R05.1–R05.2: Private per-step SoA scratch buffers and monotone signal-edge cache.
/// Never encoded into `QIMSTAT4`/`QIMSTAT5` or model identity; every buffer is overwritten
/// or cleared before read inside `qim_step_with_scratch`.
#[derive(Default)]
pub(crate) struct QimStepScratch {
    factor: Vec<f64>,
    receive: Vec<f64>,
    free: Vec<f64>,
    start_holes: Vec<usize>,
    mat_ptr: Vec<usize>,
    reserved: Vec<f64>,
    space: Vec<f64>,
    space_start: Vec<f64>,
    position: Vec<usize>,
    ready: Vec<Vec<f64>>,
    cross_in: Vec<Vec<(f64, f64)>>,
    use_ev: Vec<Vec<(f64, f64, f64)>>,
    incoming: Vec<Vec<(QimAtom, (f64, f64))>>,
    node_srcs: Vec<Vec<usize>>,
    cands: Vec<(f64, usize)>,
    el: Vec<(f64, usize, usize, f64)>,
    fair_out: Vec<(f64, usize)>,
    future: Vec<f64>,
    sig_cache_valid: bool,
    sig_cache_road_ptr: usize,
    sig_cache_clock: bool,
    sig_cache_t: f64,
    sig_cache_min_edge: f64,
    causal_road_ptr: usize,
    causal_min_len: f64,
    causal_max_v: f64,
    causal_down_road_ptr: usize,
    causal_down: Vec<usize>,
    win_cache_valid: bool,
    win_road_ptr: usize,
    win_scale_bits: u64,
    win_lo: f64,
    win_hi: f64,
    down_road_ptr: usize,
    down_node: Vec<usize>,
    dirty_ready: Vec<usize>,
    dirty_cross_in: Vec<usize>,
    dirty_use_ev: Vec<usize>,
    dirty_incoming: Vec<usize>,
    dirty_node_srcs: Vec<usize>,
    active_cells: Vec<usize>,
    active_sources: Vec<usize>,
    active_nodes: Vec<usize>,
    node_seen: Vec<u32>,
    node_stamp: u32,
    cell_seen: Vec<u32>,
    cell_stamp: u32,
    sparse_ready: bool,
    ablate_inner: bool,
    pub(crate) rej_capture: Option<Vec<QimRejectEvent>>,
    pub(crate) cg_scratch: cycle_guard::CgScratch,
    pub(crate) q16_step_capture: Option<q16_causal::Q16StepCapture>,
    pub(crate) q16_hold_rules: Option<std::sync::Arc<[q16_causal::HoldRule]>>,
    pub(crate) q16_hold_mode: q16_causal::HoldMode,
    pub(crate) q16_rule_latched: Vec<bool>,
}

/// Static configuration of a QIM road run.
#[derive(Clone, Debug)]
pub(crate) struct QimConfig {
    pub law: QimLaw,
    pub admission: QimAdmission,
    /// Backward wave speed (m/s) of `KinematicWave`.
    pub wave_speed: f64,
    /// Replica factor: capacities and storage multiplied by `scale` (atoms of 1/scale
    /// vehicle); 1.0 is the physical network.
    pub scale: f64,
    pub extra_routes: QimRouteExt,
    /// v4 (default): a kinematic-wave hole releases storage at its own arrival time inside the
    /// step; false = v3 (released at the step start when it arrives by the step end).
    pub holes_event: bool,
    /// v4 (default): sources are admitted at event times inside the step on the residual
    /// receiving rate; false = v3 step-end admission.
    pub source_event: bool,
    /// v4 (default): contested receiving storage is shared by the node model's weights;
    /// false = v3 readiness-then-index order.
    pub fair_merge: bool,
    /// qim-offer-v1 (spec admit=offer): a source atom is admitted no earlier than its vehicle
    /// offer instant, carried in `target` while the atom waits at the source; the birth (person
    /// release) stays the ledger's birth moment. false = admission eligibility from the birth.
    pub admit_offer: bool,
    pub wait_from_offer: bool,
    /// qim-source-weighted-v1 (spec source=weighted): a source fed by approaches competes in its
    /// node's event loop with the node-model weights (requires event-time sources).
    pub source_weighted: bool,
    /// source=causal: current road priority, source service on instantaneous residual receive.
    pub source_causal: bool,
    /// Explicit event clock: represented absolute deadlines and half-open boundaries.
    pub clock_events: bool,
    /// Persistent rate epochs; requires the strict event clock and causal sources.
    pub clock_anchors: bool,
    /// Causal active-cycle integer pigeonhole clearance guard (default true for WholeFootprint).
    pub cycle_guard_causal: bool,
}
impl QimConfig {
    pub(crate) fn new(law: QimLaw) -> Self {
        Self { law, admission: QimAdmission::WholeFootprint, wave_speed: QIM_DEFAULT_WAVE_SPEED, scale: 1.0,
            extra_routes: std::sync::Arc::new(Vec::new()), holes_event: true, source_event: true, fair_merge: true, admit_offer: false, wait_from_offer: false, source_weighted: false, source_causal: false, clock_events: false, clock_anchors: false, cycle_guard_causal: true }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct QimRoadState {
    /// Adaptive model only. Resident trip -> [entry speed, free elapsed, free exit speed].
    pub adaptive_free: Option<BTreeMap<u32,[f64;3]>>,
    /// Accepted source admissions of the most recent step; consumed before checkpoint.
    pub adaptive_entries: Vec<(u32,u32,f64)>,
    /// Free times of committed crossing events during this CFL-bounded step.
    pub adaptive_passages: BTreeMap<u32,f64>,
    pub law: QimLaw,
    pub admission: QimAdmission,
    pub wave_speed: f64,
    pub scale: f64,
    pub extra_routes: QimRouteExt,
    pub holes_event: bool,
    pub source_event: bool,
    pub fair_merge: bool,
    pub admit_offer: bool,
    pub wait_from_offer: bool,
    pub source_weighted: bool,
    /// source=causal: current road priority, source service on instantaneous residual receive.
    pub source_causal: bool,
    /// Explicit event clock: represented absolute deadlines and half-open boundaries.
    pub clock_events: bool,
    /// Persistent rate epochs; requires the strict event clock and causal sources.
    pub clock_anchors: bool,
    /// Causal active-cycle integer pigeonhole clearance guard.
    pub cycle_guard_causal: bool,
    /// [road_holds, source_holds, resolved_holds].
    pub cg_holds: [u64; 3],
    pub cg_max_hold_s: f64,
    /// Read-only hold-resolution breakdown [road, source] (never serialized on wire).
    pub cg_diag_resolved: [u64; 2],
    pub cg_diag_dur_sum_s: [f64; 2],
    pub cg_diag_dur_max_s: [f64; 2],
    /// Ephemeral execution nonce matching `CgScratch::cached_seq` (never serialized).
    pub cg_seq: u64,
    /// Weighted sources: node (index into the incoming lists) whose approaches feed each cell,
    /// usize::MAX when none; derived from the route registry (not state), and the route count seen.
    pub up_node: Vec<usize>,
    pub up_routes: usize,
    pub t: f64,
    pub cells: Vec<QimCell>,
    /// Same meaning as the original RoadState totals:
    /// [born, sink, birth moment in, exit moment, source wait, hold, inherited].
    pub totals: [f64; 7],
    /// Per class [born, sink, source wait, node delay, hold].
    pub ledger: Vec<[f64; 5]>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct QimEvent {
    pub atom: QimAtom,
    pub from: u32,
    /// Next cell, or None for the route sink.
    pub to: Option<u32>,
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct QimTickStats {
    pub repeat_blocked: bool,
    pub atoms_on_road: usize,
    pub atoms_pending: usize,
    pub transfers: usize,
    pub sinks: usize,
    pub admissions: usize,
    pub node_iterations: u64,
    pub node_iteration_max: u64,
    pub readiness_evaluations: u64,
}

/// Match the existing progressive allocator's numerical saturation convention.
/// A rounded saturated sum must not authorize an indivisible source passage.
/// Exact-model comparison assumes positive residuals exceed this numerical margin.
fn qim_causal_residual(supply: f64, used: f64) -> f64 {
    let left = (supply - used).max(0.);
    if left <= 1e-12 * supply.max(1.) { 0. } else { left }
}

impl V1Road {
    pub(crate) fn qim_blank(&self, t: f64) -> QimRoadState {
        self.qim_blank_law(t, QimLaw::V03Bulk)
    }
    pub(crate) fn qim_blank_law(&self, t: f64, law: QimLaw) -> QimRoadState {
        self.qim_blank_config(t, &QimConfig::new(law)).expect("default QIM configuration is valid")
    }
    pub(crate) fn qim_blank_config(&self, t: f64, cfg: &QimConfig) -> CoreResult<QimRoadState> {
        if !(cfg.wave_speed.is_finite() && cfg.wave_speed > 0.) || !(cfg.scale.is_finite() && cfg.scale > 0.) {
            return Err(val("QIM wave speed and replica scale must be positive and finite"));
        }
        if cfg.source_causal && (cfg.admission != QimAdmission::WholeFootprint || !cfg.source_event
            || cfg.source_weighted || !matches!(cfg.law, QimLaw::KinematicWave | QimLaw::PointQueue)
            || (cfg.law == QimLaw::KinematicWave && !cfg.holes_event)) {
            return Err(val("causal source requires whole event-source KW(event holes) or point-queue"));
        }
        if cfg.clock_anchors && (!cfg.clock_events || !cfg.source_causal) {
            return Err(val("anchor clock requires strict event clock and causal sources"));
        }
        for (p, k) in cfg.extra_routes.iter() {
            if p.is_empty() || p.iter().any(|&c| c >= self.groups.len()) || *k >= self.classes.len() {
                return Err(val("QIM route extension outside the registry"));
            }
        }
        let cells = (0..self.groups.len()).map(|_| QimCell::blank()).collect();
        Ok(QimRoadState {
            adaptive_free: None, adaptive_entries: Vec::new(), adaptive_passages: BTreeMap::new(),
            law: cfg.law,
            admission: cfg.admission,
            wave_speed: cfg.wave_speed,
            scale: cfg.scale,
            extra_routes: cfg.extra_routes.clone(),
            holes_event: cfg.holes_event,
            source_event: cfg.source_event,
            fair_merge: cfg.fair_merge,
            admit_offer: cfg.admit_offer,
            wait_from_offer: cfg.wait_from_offer,
            source_weighted: cfg.source_weighted,
            source_causal: cfg.source_causal,
            clock_events: cfg.clock_events,
            clock_anchors: cfg.clock_anchors,
            cycle_guard_causal: cfg.admission == QimAdmission::WholeFootprint && cfg.cycle_guard_causal,
            cg_holds: [0; 3],
            cg_max_hold_s: 0.,
            cg_diag_resolved: [0; 2],
            cg_diag_dur_sum_s: [0.; 2],
            cg_diag_dur_max_s: [0.; 2],
            cg_seq: 0,
            up_node: Vec::new(),
            up_routes: 0,
            t,
            cells,
            totals: [0.; 7],
            ledger: vec![[0.; 5]; self.classes.len()],
        })
    }
    /// Method-of-steps guard and derived upstream-owner cache. Check before inserting offers.
    /// SpatialQueue has immediate storage release and is outside this delayed-coupling model.
    fn qim_prepare_causal(&self, s: &mut QimRoadState, dt: f64) -> CoreResult<()> {
        let mut scratch = QimStepScratch::default();
        self.qim_prepare_causal_cached(s, dt, &mut scratch)
    }
    fn qim_prepare_causal_cached(
        &self,
        s: &mut QimRoadState,
        dt: f64,
        scratch: &mut QimStepScratch,
    ) -> CoreResult<()> {
        if s.admission != QimAdmission::WholeFootprint || !s.source_event || s.source_weighted
            || !matches!(s.law, QimLaw::KinematicWave | QimLaw::PointQueue)
            || (s.law == QimLaw::KinematicWave && !s.holes_event) {
            return Err(val("incompatible causal source state"));
        }
        // Incoming speed is a class free speed or zero; source speed is classes[k][11].
        // Finite-response motion stays between its initial and target speeds.
        let road_ptr = self as *const Self as usize;
        if scratch.causal_road_ptr != road_ptr {
            let vmax = self.classes.iter().map(|c| c[0].max(c[11])).fold(0.0f64, f64::max);
            let mut min_len = f64::INFINITY;
            for g in &self.groups {
                if !g[0].is_finite() || !(g[0] > 0.0) {
                    min_len = f64::NAN;
                    break;
                }
                if g[0] < min_len {
                    min_len = g[0];
                }
            }
            scratch.causal_road_ptr = road_ptr;
            scratch.causal_max_v = vmax;
            scratch.causal_min_len = min_len;
        }
        let vmax = scratch.causal_max_v;
        let min_len = scratch.causal_min_len;
        if !(dt * vmax < min_len)
            || (s.law == QimLaw::KinematicWave && !(dt * s.wave_speed < min_len))
        {
            return Err(val("causal source interval must be shorter than traversal and hole delays"));
        }
        let n = self.groups.len();
        let total = self.routes.len() + s.extra_routes.len();
        if s.up_node.len() == n && s.up_routes == total {
            return Ok(());
        }
        if scratch.causal_down_road_ptr != road_ptr || scratch.causal_down.len() != n {
            let mut down = vec![usize::MAX; n];
            for (ni, inc) in self.incoming.iter().enumerate() {
                for &i in inc {
                    if down[i] != usize::MAX && down[i] != ni {
                        return Err(val("causal source ambiguous outgoing node"));
                    }
                    down[i] = ni;
                }
            }
            scratch.causal_down = down;
            scratch.causal_down_road_ptr = road_ptr;
        }
        let incremental = s.up_node.len() == n && s.up_routes <= total;
        let start_tag = if incremental { s.up_routes } else { 0 };
        let mut up = if incremental {
            std::mem::take(&mut s.up_node)
        } else {
            vec![usize::MAX; n]
        };
        let down = &scratch.causal_down;
        let mut rollback: Vec<usize> = Vec::new();
        for tag in start_tag..total {
            for w in self.qim_path_ext(&s.extra_routes, tag as u32).windows(2) {
                let owner = down[w[0]];
                if owner == usize::MAX || (up[w[1]] != usize::MAX && up[w[1]] != owner) {
                    if incremental {
                        for cell in rollback {
                            up[cell] = usize::MAX;
                        }
                        s.up_node = up;
                    }
                    return Err(val("causal source ambiguous receiving-node ownership"));
                }
                if incremental && up[w[1]] == usize::MAX {
                    rollback.push(w[1]);
                }
                up[w[1]] = owner;
            }
        }
        s.up_node = up;
        s.up_routes = total;
        Ok(())
    }
    /// Original road progressive allocation, excluding source debt.
    fn qim_causal_road_rates(
        &self, cells: &[QimCell], inc: &[usize], receive: &[f64], free: &[f64],
        send_of: &impl Fn(usize) -> f64, anchors: bool,
    ) -> CoreResult<BTreeMap<usize, f64>> {
        let n = cells.len();
        let beta: BTreeMap<usize, BTreeMap<usize, f64>> = inc.iter().copied()
            .filter(|&i| cells[i].road_busy(anchors))
            .map(|i| (i, BTreeMap::from([(cells[i].debt_to, 1.)]))).collect();
        if beta.is_empty() { return Ok(BTreeMap::new()); }
        let send = beta.keys().map(|&i| (i, send_of(i))).collect();
        let rec = beta.values().flat_map(|b| b.keys().filter(|&&j| j < n)
            .map(|&j| (j, if free[j] > 1e-13 { receive[j] } else { 0. }))).collect();
        Ok(self.rates(&beta, &send, &rec)?.into_iter().filter(|(_, r)| *r > 0.).collect())
    }
    /// Path of a QIM route tag: original registry routes first, then the extension.
    pub(crate) fn qim_path_ext<'b>(&'b self, ext: &'b [(Vec<usize>, usize)], tag: u32) -> &'b [usize] {
        let r = tag as usize;
        if r < self.routes.len() { self.path(r) } else { &ext[r - self.routes.len()].0 }
    }
    pub(crate) fn qim_class_ext(&self, ext: &[(Vec<usize>, usize)], tag: u32) -> usize {
        let r = tag as usize;
        if r < self.routes.len() { self.routes[r].1 } else { ext[r - self.routes.len()].1 }
    }
    /// Storage of cell i (m) under the law and replica scale.
    pub(crate) fn qim_storage(&self, s: &QimRoadState, i: usize) -> f64 {
        if s.law == QimLaw::PointQueue { f64::INFINITY } else { self.groups[i][4] * s.scale }
    }
    /// Free speed of class k on cell i under the original parameters.
    fn qim_free_speed(&self, i: usize, k: usize) -> f64 {
        self.classes[k][0].min(self.groups[i][1])
    }
    /// Finite-response free traversal time of cell i for class k entering at `v0`,
    /// using the original `characteristic`/`passage` with the class tau/accel/brake.
    fn qim_traversal(&self, i: usize, k: usize, v0: f64) -> CoreResult<f64> {
        let c0 = &self.classes[k];
        let m = Motion {
            dx: 0.,
            speed: 0.,
            v0: v0.max(0.),
            target: self.qim_free_speed(i, k),
            tau: c0[1],
            accel: c0[2],
            brake: c0[3],
            latent: BTreeMap::new(),
            initial: BTreeMap::new(),
            hazards: BTreeMap::new(),
        };
        let distance = self.groups[i][0];
        // Motion::passage and characteristic read exactly these six inputs.
        // The cache stores original solver bits, outside all modeled state.
        traversal_cache::exact(
            [distance, m.v0, m.target, m.tau, m.accel, m.brake],
            || m.passage(distance),
        )
    }
    pub(crate) fn qim_entry_speed(&self, k: usize) -> f64 {
        self.classes[k][11]
    }
    pub(crate) fn qim_boundary_speed(&self, k: usize, exit_speed: f64, wait_s: f64) -> f64 {
        adaptive_passage::boundary_speed(exit_speed, self.classes[k][3], wait_s)
    }
    pub(crate) fn qim_free_passage(&self, i: usize, k: usize, speed: f64) -> CoreResult<adaptive_passage::Passage> {
        let class = self.classes.get(k).ok_or_else(|| val("invalid free passage class"))?;
        let group = self.groups.get(i).ok_or_else(|| val("invalid free passage group"))?;
        adaptive_passage::free_passage(group[0], speed, class[0].min(group[1]), class[1], class[2], class[3])?
            .ok_or_else(|| val("no finite free passage"))
    }
    pub(crate) fn qim_cell_count(&self) -> usize {
        self.groups.len()
    }
    pub(crate) fn qim_route_count(&self) -> usize {
        self.routes.len()
    }
    pub(crate) fn qim_route_class(&self, tag: usize) -> usize {
        self.routes[tag].1
    }
    pub(crate) fn qim_route_path(&self, tag: usize) -> &[usize] {
        self.path(tag)
    }
    pub(crate) fn qim_dt(&self) -> f64 {
        self.dt
    }
    pub(crate) fn qim_class_count(&self) -> usize {
        self.classes.len()
    }
    pub(crate) fn qim_cell_length(&self, i: usize) -> f64 {
        self.groups[i][0]
    }
    /// Maximum physical characteristic speed across all vehicle classes (free or entry)
    /// and the backward kinematic wave speed `w` (used for dyadic CFL sub-step selection).
    pub(crate) fn qim_max_characteristic_speed(&self, wave_speed: f64) -> f64 {
        let mut v = wave_speed.max(0.0);
        for c in &self.classes {
            if let Some(&vf) = c.first() {
                if vf.is_finite() {
                    v = v.max(vf);
                }
            }
            if let Some(&ve) = c.get(11) {
                if ve.is_finite() {
                    v = v.max(ve);
                }
            }
        }
        v
    }
    /// Exact physical occupied storage in meters on cell `i` at the current road state
    /// (resident queue footprints plus in-transit backward-wave holes).
    pub(crate) fn qim_cell_used_storage_m(&self, s: &QimRoadState, i: usize) -> f64 {
        let ext = &s.extra_routes;
        let cell = &s.cells[i];
        let mut used = 0.0_f64;
        for a in &cell.queue {
            let k = self.qim_class_ext(ext, a.tag);
            used += self.classes[k][12] * a.mass;
        }
        for &(_, hole_m) in &cell.holes {
            used += hole_m;
        }
        used
    }

    /// Original `motion` arithmetic with class masses taken from atoms. For any cell
    /// whose packets contain the same multiset of (class, mass) rows this returns a
    /// bit-identical `Motion` (the class reduction is an exactly rounded sum).
    fn qim_motion(&self, i: usize, c: &QimCell, dt: f64, factor: f64) -> CoreResult<Motion> {
        self.qim_motion_ext(&[], i, c, dt, factor)
    }
    fn qim_motion_ext(&self, ext: &[(Vec<usize>, usize)], i: usize, c: &QimCell, dt: f64, factor: f64) -> CoreResult<Motion> {
        let mut counts: BTreeMap<usize, RoadExpansion> = BTreeMap::new();
        for a in &c.queue {
            counts.entry(self.qim_class_ext(ext, a.tag)).or_default().add_finite(a.mass)?;
        }
        let counts: BTreeMap<usize, f64> = counts.into_iter().map(|(k, v)| (k, v.finish())).collect();
        if counts.is_empty() {
            return Ok(Motion {
                dx: 0.,
                speed: 0.,
                v0: 0.,
                target: 0.,
                tau: 1.,
                accel: 1.,
                brake: 1.,
                latent: BTreeMap::new(),
                initial: BTreeMap::new(),
                hazards: BTreeMap::new(),
            });
        }
        let total = sum(counts.values().copied());
        let occupied = sum(counts.iter().map(|(k, m)| m * self.classes[*k][6]));
        if occupied > self.groups[i][4] {
            return Err(val("PHYSICAL_INFEASIBLE: class lengths exceed lane space"));
        }
        let gap = (self.groups[i][4] - occupied) / total;
        let cap = if factor == 0.0 { 0.0 } else { self.groups[i][1] };
        let mut inverse = Vec::new();
        let mut initial = BTreeMap::new();
        let mut mid = BTreeMap::new();
        let mut latent = BTreeMap::new();
        let mut hazards = BTreeMap::new();
        let mut admissible = f64::INFINITY;
        let mut accel = f64::INFINITY;
        let mut brake = f64::INFINITY;
        for (&k, &n) in &counts {
            let c0 = &self.classes[k];
            let p = c.latent[k].unwrap_or(c0[7]);
            let nu = c0[9] * (c0[10] / (gap + c0[6])).powi(2);
            let rate = c0[8] + nu;
            if !rate.is_finite() {
                return Err(arithmetic("latent relaxation overflow"));
            }
            let relax = |p: f64, h: f64| {
                if rate == 0.0 { p } else { p + (c0[8] / rate - p) * (-(-rate * h).exp_m1()) }
            };
            let ph = relax(p, dt / 2.0);
            initial.insert(k, p);
            mid.insert(k, ph);
            latent.insert(k, relax(ph, dt / 2.0));
            hazards.insert(k, nu);
            inverse.push((n / total) / c0[1]);
            admissible = admissible.min(c0[0].min(cap).min(((gap - c0[4]) / c0[5]).max(0.0)));
            accel = accel.min(c0[2]);
            brake = brake.min(c0[3]);
        }
        let inverse = sum(inverse);
        let target = admissible
            * sum(counts.iter().map(|(&k, &n)| (n / total) * mid[&k] / self.classes[k][1]))
            / inverse;
        if !target.is_finite() || !inverse.is_finite() {
            return Err(arithmetic("nonfinite closure coefficients"));
        }
        let (dx, speed) = characteristic(c.speed, target, dt, 1.0 / inverse, accel, brake);
        Ok(Motion {
            dx,
            speed,
            v0: c.speed,
            target,
            tau: 1.0 / inverse,
            accel,
            brake,
            latent,
            initial,
            hazards,
        })
    }

    fn qim_footprint(&self, ext: &[(Vec<usize>, usize)], tag: u32) -> f64 {
        self.classes[self.qim_class_ext(ext, tag)][12]
    }
    fn qim_class(&self, ext: &[(Vec<usize>, usize)], a: &QimAtom) -> usize {
        self.qim_class_ext(ext, a.tag)
    }
    fn qim_dest(&self, ext: &[(Vec<usize>, usize)], a: &QimAtom) -> Option<usize> {
        self.qim_path_ext(ext, a.tag).get(a.offset as usize + 1).copied()
    }
    // All positions matter. A preceding vehicle can leave the queue during this segment.
    pub(crate) fn qim_no_sink_before(&self, s: &QimRoadState, end: f64) -> bool {
        end.is_finite() && s.cells.iter().all(|c| c.queue.iter().all(|a|
            a.target.is_finite() && (a.target >= end || self.qim_dest(&s.extra_routes, a).is_some())
        ))
    }

    /// Unified R06/C04 eligibility predicate shared across `v1_qim_road.rs` and `v1_qim_engine.rs`.
    /// When this returns `false`, strict event-skip elision is forbidden.
    pub(crate) fn qim_strict_elision_eligible(s: &QimRoadState, dt: f64) -> bool {
        s.law != QimLaw::V03Bulk
            && s.admission == QimAdmission::WholeFootprint
            && s.clock_events
            && s.clock_anchors
            && s.t.is_finite()
            && dt.is_finite()
            && dt > 0.0
            && (s.t + dt).is_finite()
            && (s.t + dt) > s.t
    }

    /// Single-pass strict no-sink decision directly parameterized by `dt` (matching
    /// `qim_step_with_scratch` midpoint/endpoint arithmetic bit-for-bit) and separating
    /// candidate, premise eligibility, basic check, strict check, and extra strict elisions.
    pub(crate) fn qim_no_sink_decision_dt(&self, s: &QimRoadState, dt: f64) -> QimStrictDecision {
        if !Self::qim_strict_elision_eligible(s, dt) {
            return QimStrictDecision {
                candidate: true,
                eligible: false,
                basic_holds: false,
                strict_holds: false,
                extra_elision: false,
            };
        }
        let end = s.t + dt;
        let mid = s.t + dt / 2.0;
        let ext: &[(Vec<usize>, usize)] = &s.extra_routes;
        let waves_causal = s.law == QimLaw::KinematicWave && s.holes_event && s.source_causal;
        let mut any_ready_sink = false;
        for (i, c) in s.cells.iter().enumerate() {
            if c.queue.is_empty() {
                continue;
            }
            let mut has_ready_sink = false;
            for a in &c.queue {
                if !a.target.is_finite() || !a.mass.is_finite() || !(a.mass > 0.0) {
                    return QimStrictDecision {
                        candidate: true,
                        eligible: true,
                        basic_holds: false,
                        strict_holds: false,
                        extra_elision: false,
                    };
                }
                if a.target < end && self.qim_dest(ext, a).is_none() {
                    has_ready_sink = true;
                }
            }
            if !has_ready_sink {
                continue;
            }
            any_ready_sink = true;
            let send_hi =
                self.groups[i][3] * self.factor(i, mid) * s.scale * if self.green(i, mid) { 1.0 } else { 0.0 };
            if !(send_hi > 0.0) {
                continue;
            }
            let t_free = match c.debt_epoch {
                Some(ep) if !ep.due(s.t) => {
                    let rem = ep.remaining(s.t);
                    if rem > 0.0 && rem.is_finite() {
                        (s.t + (rem / send_hi) * (1.0 - 1e-12)).next_down().max(s.t)
                    } else {
                        s.t
                    }
                }
                _ => s.t,
            };
            let mut earliest = t_free;
            for a in &c.queue {
                let cross = a.target.max(earliest);
                if cross >= end {
                    break;
                }
                match self.qim_dest(ext, a) {
                    None => {
                        return QimStrictDecision {
                            candidate: true,
                            eligible: true,
                            basic_holds: false,
                            strict_holds: false,
                            extra_elision: false,
                        };
                    }
                    Some(j) => {
                        let rec_j = self.groups[j][2] * self.factor(j, mid) * s.scale;
                        // Conservative margin below `qim_step`'s `free[j] > 1e-13` threshold.
                        if !(rec_j * dt > 1e-14) {
                            break;
                        }
                        if waves_causal && dt * s.wave_speed < self.groups[j][0] {
                            let cj = &s.cells[j];
                            let occ_j: f64 = cj
                                .queue
                                .iter()
                                .map(|b| b.mass * self.qim_footprint(ext, b.tag))
                                .sum();
                            let holes_after: f64 = cj
                                .holes
                                .iter()
                                .filter(|&&(r, _)| r > end + 1e-12)
                                .map(|&(_, h)| h)
                                .sum();
                            let space_ub = (self.qim_storage(s, j) - occ_j - holes_after).max(0.0);
                            let fp = a.mass * self.qim_footprint(ext, a.tag);
                            if space_ub + QIM_SPACE_EPS + 1e-6 < fp {
                                break;
                            }
                        }
                        earliest = (cross + (a.mass / send_hi) * (1.0 - 1e-12)).next_down().max(cross);
                    }
                }
            }
        }
        let basic_holds = !any_ready_sink;
        QimStrictDecision {
            candidate: true,
            eligible: true,
            basic_holds,
            strict_holds: true,
            extra_elision: !basic_holds,
        }
    }

    /// Sound FIFO + signal/window + persistent service-debt + kinematic-wave downstream-storage
    /// horizon check directly parameterized by `dt`. Returns `false` whenever R06 premises fail.
    pub(crate) fn qim_no_sink_before_strict_dt(&self, s: &QimRoadState, dt: f64) -> bool {
        self.qim_no_sink_decision_dt(s, dt).strict_holds
    }

    /// Endpoint wrapper delegating directly to `qim_no_sink_before_strict_dt`.
    pub(crate) fn qim_no_sink_before_strict(&self, s: &QimRoadState, end: f64) -> bool {
        if !end.is_finite() || !s.t.is_finite() || !(end > s.t) {
            return false;
        }
        self.qim_no_sink_before_strict_dt(s, end - s.t)
    }

    /// Validate offers and push them, in the given order, into the pending (source)
    /// queue of the first path cell. Offers are atoms with offset 0.
    fn qim_offer(&self, s: &mut QimRoadState, offers: Vec<QimAtom>, end: f64) -> CoreResult<()> {
        let t = s.t;
        // v4 event-time sources accept atoms released inside the coming step.
        let latest = if s.source_event && s.admission == QimAdmission::WholeFootprint { end } else { t };
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        for mut a in offers {
            let tag = a.tag as usize;
            if tag >= self.routes.len() + ext.len() || !(a.mass > 0.) || !a.mass.is_finite() || !finite_nonnegative(a.birth) || a.birth > latest + if s.clock_events { 0. } else { 1e-9 } {
                return Err(val("QIM invalid offer"));
            }
            // Assumption A5 of the G0 proposition (review 2.3): every cell on the route stores at
            // least the vehicle's footprint; otherwise the vehicle would wait for ever without any
            // gridlock. Rejected here instead of stalling silently.
            if s.law != QimLaw::PointQueue {
                let fp = a.mass * self.qim_footprint(ext, a.tag);
                if self.qim_path_ext(ext, a.tag).iter().any(|&c| self.qim_storage(s, c) + QIM_SPACE_EPS < fp) {
                    return Err(val("QIM PHYSICAL_INFEASIBLE: a footprint exceeds the storage of a cell on its route"));
                }
            }
            let offered = a.target;
            a.offset = 0;
            if s.admit_offer {
                // qim-offer-v1: the offer instant (earliest admission) rides in `target` while
                // the atom is pending; release <= offer <= step end is required.
                let ready = a.target.max(t);
                if !a.target.is_finite() || !ready.is_finite() || ready > latest + if s.clock_events { 0. } else { 1e-9 } || offered + if s.clock_events { 0. } else { 1e-9 } < a.birth {
                    return Err(val("QIM invalid offer instant (release <= offer <= step end required)"));
                }
                a.target = ready;
            } else {
                a.target = t;
            }
            a.enter = t;
            let first = self.qim_path_ext(ext, a.tag)[0];
            let k = self.qim_class_ext(ext, a.tag);
            s.ledger[k][0] += a.mass;
            s.totals[0] += a.mass;
            s.totals[2] += a.mass * a.birth;
            if s.wait_from_offer {
                // b <= o <= max(o,t) <= entry. Existing admission code charges waiting
                // from max(o,t); account once for the remaining interval at insertion.
                let inherited = (offered - a.birth).max(0.);
                let lag = (t - offered).max(0.);
                s.totals[6] += a.mass * inherited;
                s.totals[4] += a.mass * lag;
                s.ledger[k][2] += a.mass * lag;
            } else if s.admit_offer {
                // Pre-offer time (release to offer: the access walk) is inherited, not source wait.
                s.totals[6] += a.mass * a.target - a.mass * a.birth;
            } else if a.birth <= t {
                s.totals[6] += a.mass * t - a.mass * a.birth;
            }
            s.cells[first].pending.push_back(a);
        }
        Ok(())
    }

    /// One fixed step of the QIM law. `emit` receives every crossing event in
    /// physical order of completion (node by node, as in the original).
    pub(crate) fn qim_step(
        &self,
        s: &mut QimRoadState,
        dt: f64,
        offers: Vec<QimAtom>,
        emit: &mut dyn FnMut(QimEvent),
    ) -> CoreResult<QimTickStats> {
        let mut scratch = QimStepScratch::default();
        self.qim_step_with_scratch(s, dt, offers, &mut scratch, emit)
    }

    /// Complete C08 ablation path (`METROFLOW_QIM_ABLATE_C08=1`): disables cross-step
    /// scratch reuse, signal-edge caching, empty-window/empty-cell short-circuits, and
    /// the `!bulk` idle `Motion`-struct skip to match pre-C08 step allocation work.
    pub(crate) fn qim_step_ablated(
        &self,
        s: &mut QimRoadState,
        dt: f64,
        offers: Vec<QimAtom>,
        emit: &mut dyn FnMut(QimEvent),
    ) -> CoreResult<QimTickStats> {
        let mut scratch = QimStepScratch {
            ablate_inner: true,
            ..QimStepScratch::default()
        };
        self.qim_step_with_scratch(s, dt, offers, &mut scratch, emit)
    }

    /// Zero-allocation SoA scratch implementation of `qim_step` (Theorems R05.1–R05.2).
    /// Bit-identical to `qim_step` across all laws, clocks, and admission modes.
    pub(crate) fn qim_step_with_scratch(
        &self,
        s: &mut QimRoadState,
        dt: f64,
        offers: Vec<QimAtom>,
        scratch: &mut QimStepScratch,
        emit: &mut dyn FnMut(QimEvent),
    ) -> CoreResult<QimTickStats> {
        if self.classes.len() > 3 {
            return Err(val("QIM supports at most three vehicle classes (latent array)"));
        }
        if !dt.is_finite() || dt < 0. || (dt == 0. && !s.source_causal) {
            return Err(val("positive finite interval required (zero settlement only for causal source)"));
        }
        s.adaptive_entries.clear();
        s.adaptive_passages.clear();
        if let Some(rejs) = scratch.rej_capture.as_mut() {
            rejs.clear();
        }
        if let Some(cap) = scratch.q16_step_capture.as_mut() {
            cap.clear();
        }
        let anchors = s.clock_anchors;
        if s.adaptive_free.is_some() && (!anchors || !matches!(s.law, QimLaw::PointQueue | QimLaw::KinematicWave)) {
            return Err(val("adaptive free passage requires anchor-clock KW or point queue"));
        }
        if anchors && (!s.clock_events || !s.source_causal) {
            return Err(val("anchor clock requires strict event clock and causal sources"));
        }
        let settle = dt == 0.;
        let t = s.t;
        let end = t + dt;
        let incoming_cg_seq = s.cg_seq;
        s.cg_seq = 0;
        scratch.cg_scratch.begin_step(incoming_cg_seq, s.scale.to_bits(), s.law.code());
        let whole = s.admission == QimAdmission::WholeFootprint;
        let waves = s.law == QimLaw::KinematicWave;
        let bulk = s.law == QimLaw::V03Bulk;
        let source_event = whole && s.source_event;
        let weighted = source_event && s.source_weighted;
        let causal = source_event && s.source_causal;
        let joined = weighted || causal;
        let road_ptr = self as *const V1Road as usize;
        let fast_sparse = !bulk && whole && source_event && causal && !scratch.ablate_inner;
        if fast_sparse && s.cycle_guard_causal {
            scratch.cg_scratch.prepare_occ_f64_step(road_ptr, self.groups.len());
        }
        if anchors && !fast_sparse {
            for c in &s.cells {
                for (epoch, cached) in [(c.debt_epoch, c.debt), (c.src_debt_epoch, c.src_debt)] {
                    if !(match epoch { Some(e) => e.valid_at(t, cached), None => cached == 0. }) {
                        return Err(val("QIM service epoch is inconsistent with its cached debt"));
                    }
                }
            }
        }
        for &(_, a, b, _) in &self.windows {
            if if s.clock_events { (t < a && a < end) || (t < b && b < end) } else { (t + 1e-10 < a && a < end - 1e-10) || (t + 1e-10 < b && b < end - 1e-10) } {
                return Err(val("interval crosses a closure boundary"));
            }
        }
        let sig_hit = !scratch.ablate_inner
            && scratch.sig_cache_valid
            && scratch.sig_cache_road_ptr == road_ptr
            && scratch.sig_cache_clock == s.clock_events
            && t >= scratch.sig_cache_t
            && end <= scratch.sig_cache_min_edge - 1e-9;
        if !sig_hit {
            let mut min_edge = f64::INFINITY;
            let mut all_finite = true;
            for &(cycle, green, offset) in self.signals.iter().flatten() {
                for phase in [0., green] {
                    let edge = offset + phase + (((t - offset - phase) / cycle).floor() + 1.) * cycle;
                    if !edge.is_finite() {
                        all_finite = false;
                    } else if edge < min_edge {
                        min_edge = edge;
                    }
                    if if s.clock_events { t < edge && edge < end } else { t + 1e-10 < edge && edge < end - 1e-10 } {
                        return Err(val("interval crosses a signal boundary"));
                    }
                }
            }
            if all_finite {
                scratch.sig_cache_valid = true;
                scratch.sig_cache_road_ptr = road_ptr;
                scratch.sig_cache_clock = s.clock_events;
                scratch.sig_cache_t = t;
                scratch.sig_cache_min_edge = min_edge;
            } else {
                scratch.sig_cache_valid = false;
            }
        }
        if s.source_causal { self.qim_prepare_causal_cached(s, dt, scratch)?; }
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        let scale = s.scale;
        let wave_speed = s.wave_speed;
        let mut stats = QimTickStats::default();
        if !fast_sparse {
            scratch.sparse_ready = false;
        }
        self.qim_offer(s, offers, end)?;
        let admit_offer = s.admit_offer;
        // Source waiting accrues for every pending atom, exactly like the original
        // ledger term dt*mass over pending parts after offer insertion (v3, source=step).
        // v4 event-time sources record each atom's wait from its release (or the step start)
        // to its admission at the admission itself.
        let mut source_wait = 0.;
        for c in &s.cells {
            if source_event {
                break;
            }
            for a in &c.pending {
                source_wait += dt * a.mass;
                let k = self.qim_class(ext, a);
                s.ledger[k][2] += dt * a.mass;
            }
        }
        let n = self.groups.len();
        let nnodes = self.incoming.len();
        let mid = t + dt / 2.;
        let win_hit = !scratch.ablate_inner
            && scratch.win_cache_valid
            && scratch.win_road_ptr == road_ptr
            && scratch.win_scale_bits == scale.to_bits()
            && scratch.factor.len() == n
            && scratch.receive.len() == n
            && scratch.win_lo <= mid
            && mid < scratch.win_hi;
        if !win_hit {
            scratch.factor.resize(n, 1.0);
            if !scratch.ablate_inner {
                capacity::factors(&mut scratch.factor, &self.windows, mid);
            } else {
                for i in 0..n {
                    scratch.factor[i] = self.factor(i, mid);
                }
            }
            scratch.receive.resize(n, 0.0);
            for i in 0..n {
                scratch.receive[i] = self.groups[i][2] * scratch.factor[i] * scale;
            }
            if !scratch.ablate_inner {
                let mut lo = f64::NEG_INFINITY;
                let mut hi = f64::INFINITY;
                for &(_, a, b, _) in &self.windows {
                    if a <= mid { lo = lo.max(a); } else { hi = hi.min(a); }
                    if b <= mid { lo = lo.max(b); } else { hi = hi.min(b); }
                }
                scratch.win_cache_valid = lo <= mid && mid < hi;
                scratch.win_road_ptr = road_ptr;
                scratch.win_scale_bits = scale.to_bits();
                scratch.win_lo = lo;
                scratch.win_hi = hi;
            } else {
                scratch.win_cache_valid = false;
            }
        }
        scratch.free.resize(n, 0.0);
        // Kinematic wave: a hole that reaches the upstream end by the end of this step is
        // available to this step's receiving budget (the LTM receiving function uses
        // N_down(t + dt - L/w)).
        let holes_event = waves && whole && s.holes_event;
        let fair = whole && s.fair_merge;
        let cutoff = if holes_event { t } else { end };
        let mut motions: Vec<(Motion, f64)> = if bulk || scratch.ablate_inner {
            Vec::with_capacity(n)
        } else {
            Vec::new()
        };

        if fast_sparse {
            if scratch.down_road_ptr != road_ptr || scratch.down_node.len() != n {
                scratch.down_node.clear();
                scratch.down_node.resize(n, usize::MAX);
                for (ni, inc) in self.incoming.iter().enumerate() {
                    for &c in inc {
                        scratch.down_node[c] = ni;
                    }
                }
                scratch.down_road_ptr = road_ptr;
            }
            let total = self.routes.len() + ext.len();
            if s.up_node.len() != n {
                s.up_node = vec![usize::MAX; n];
                s.up_routes = 0;
            }
            if s.up_routes < total {
                for tag in s.up_routes..total {
                    for w in self.qim_path_ext(ext, tag as u32).windows(2) {
                        if s.up_node[w[1]] == usize::MAX {
                            s.up_node[w[1]] = scratch.down_node[w[0]];
                        }
                    }
                }
                s.up_routes = total;
            }
            if !scratch.sparse_ready
                || scratch.ready.len() != n
                || scratch.cross_in.len() != n
                || scratch.use_ev.len() != n
                || scratch.incoming.len() != n
                || scratch.node_srcs.len() != nnodes
                || scratch.position.len() != n
                || scratch.space.len() != n
                || scratch.space_start.len() != n
                || scratch.start_holes.len() != n
                || scratch.mat_ptr.len() != n
                || scratch.node_seen.len() != nnodes
                || scratch.cell_seen.len() != n
            {
                scratch.ready.resize_with(n, Vec::new);
                scratch.cross_in.resize_with(n, Vec::new);
                scratch.use_ev.resize_with(n, Vec::new);
                scratch.incoming.resize_with(n, Vec::new);
                scratch.node_srcs.resize_with(nnodes, Vec::new);
                for v in &mut scratch.ready[..n] { v.clear(); }
                for v in &mut scratch.cross_in[..n] { v.clear(); }
                for v in &mut scratch.use_ev[..n] { v.clear(); }
                for v in &mut scratch.incoming[..n] { v.clear(); }
                for v in &mut scratch.node_srcs[..nnodes] { v.clear(); }
                scratch.position.clear();
                scratch.position.resize(n, 0);
                scratch.space.resize(n, 0.0);
                scratch.space_start.resize(n, 0.0);
                scratch.start_holes.clear();
                scratch.start_holes.resize(n, 0);
                scratch.mat_ptr.clear();
                scratch.mat_ptr.resize(n, 0);
                scratch.node_seen.clear();
                scratch.node_seen.resize(nnodes, 0);
                scratch.node_stamp = 0;
                scratch.cell_seen.clear();
                scratch.cell_seen.resize(n, 0);
                scratch.cell_stamp = 0;
                scratch.dirty_ready.clear();
                scratch.dirty_cross_in.clear();
                scratch.dirty_use_ev.clear();
                scratch.dirty_incoming.clear();
                scratch.dirty_node_srcs.clear();
                scratch.sparse_ready = true;
            } else {
                for i in scratch.dirty_ready.drain(..) {
                    scratch.ready[i].clear();
                    scratch.position[i] = 0;
                }
                for i in scratch.dirty_cross_in.drain(..) {
                    scratch.cross_in[i].clear();
                }
                for i in scratch.dirty_use_ev.drain(..) {
                    scratch.use_ev[i].clear();
                }
                for i in scratch.dirty_incoming.drain(..) {
                    scratch.incoming[i].clear();
                }
                for u in scratch.dirty_node_srcs.drain(..) {
                    scratch.node_srcs[u].clear();
                }
            }
            scratch.active_cells.clear();
            scratch.active_sources.clear();
            scratch.active_nodes.clear();
            scratch.node_stamp = scratch.node_stamp.wrapping_add(1);
            if scratch.node_stamp == 0 {
                scratch.node_seen.fill(0);
                scratch.node_stamp = 1;
            }
            let nstamp = scratch.node_stamp;
            let hole_cut = cutoff + if s.clock_events { 0. } else { 1e-9 };
            let mut any_claim = false;
            let check_zero_settle = settle
                && anchors
                && s.clock_events
                && scratch.rej_capture.is_none()
                && scratch.q16_step_capture.is_none()
                && scratch.q16_hold_rules.is_none();
            let mut settle_needs_work = !check_zero_settle;
            let mut fast_atoms_on_road = 0usize;
            let mut fast_atoms_pending = 0usize;
            if check_zero_settle {
                for i in 0..n {
                    let c = &mut s.cells[i];
                    if c.is_idle(anchors) {
                        if holes_event {
                            scratch.start_holes[i] = 0;
                        }
                        continue;
                    }
                    for (epoch, cached) in [(c.debt_epoch, c.debt), (c.src_debt_epoch, c.src_debt)] {
                        if !(match epoch { Some(e) => e.valid_at(t, cached), None => cached == 0. }) {
                            return Err(val("QIM service epoch is inconsistent with its cached debt"));
                        }
                    }
                    scratch.active_cells.push(i);
                    if waves {
                        while let Some(&(r, _)) = c.holes.front() {
                            if r <= hole_cut {
                                c.holes.pop_front();
                            } else {
                                break;
                            }
                        }
                    }
                    fast_atoms_on_road += c.queue.len();
                    let road_busy_i = c.road_busy(anchors);
                    let src_busy_i = c.source_busy(anchors);
                    if !settle_needs_work {
                        if c.debt_epoch.is_some_and(|e| e.due(t))
                            || c.src_debt_epoch.is_some_and(|e| e.due(t))
                            || (!road_busy_i && c.queue.front().is_some_and(|a| a.target <= t))
                        {
                            settle_needs_work = true;
                        }
                    }
                    if !c.pending.is_empty() || src_busy_i {
                        fast_atoms_pending += c.pending.len();
                        let u = s.up_node[i];
                        if !settle_needs_work {
                            if !src_busy_i
                                && c.pending
                                    .front()
                                    .is_some_and(|a| (if admit_offer { a.target } else { a.birth }) <= t)
                            {
                                settle_needs_work = true;
                            } else if u != usize::MAX
                                && c.pending
                                    .iter()
                                    .any(|a| ((if admit_offer { a.target } else { a.birth }) - t).max(0.) != 0.)
                            {
                                settle_needs_work = true;
                            }
                        }
                    }
                }
                if !settle_needs_work {
                    stats.node_iterations = nnodes as u64;
                    stats.node_iteration_max = u64::from(nnodes > 0);
                    stats.atoms_on_road = fast_atoms_on_road;
                    stats.atoms_pending = fast_atoms_pending;
                    s.t = end;
                    if fast_sparse && s.cycle_guard_causal {
                        scratch.cg_scratch.finish_step(&mut s.cg_seq);
                    }
                    return Ok(stats);
                }
                if s.law == QimLaw::PointQueue {
                    scratch.space.fill(f64::INFINITY);
                } else {
                    for i in 0..n {
                        scratch.space[i] = self.groups[i][4] * scale;
                    }
                }
                for idx in 0..scratch.active_cells.len() {
                    let i = scratch.active_cells[idx];
                    let c = &s.cells[i];
                    if holes_event {
                        scratch.start_holes[i] = c.holes.len();
                        scratch.mat_ptr[i] = 0;
                    }
                    if c.head_claim || c.pending_claim {
                        any_claim = true;
                    }
                    let occ = if c.queue.is_empty() {
                        0.0
                    } else if s.cycle_guard_causal {
                        scratch.cg_scratch.get_or_compute_occ_f64(i, &c.queue, |q| {
                            sum(q.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                        })
                    } else {
                        sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                    };
                    let holes_m = if !waves || c.holes.is_empty() {
                        0.0
                    } else {
                        sum(c.holes.iter().map(|h| h.1))
                    };
                    let st_i = if s.law == QimLaw::PointQueue {
                        f64::INFINITY
                    } else {
                        self.groups[i][4] * scale
                    };
                    scratch.space[i] = (st_i - occ - holes_m).max(0.);
                    let rvec = &mut scratch.ready[i];
                    for a in &c.queue {
                        let off = a.target - t;
                        if off <= dt + 1e-10 {
                            rvec.push(off.max(0.));
                        } else {
                            break;
                        }
                    }
                    let has_ready = !rvec.is_empty();
                    if has_ready {
                        scratch.dirty_ready.push(i);
                    }
                    let road_busy_i = c.road_busy(anchors);
                    let src_busy_i = c.source_busy(anchors);
                    let road_wakes = if road_busy_i {
                        c.debt_epoch.is_some_and(|e| e.due(t))
                    } else {
                        has_ready
                    };
                    if road_wakes {
                        let ni = scratch.down_node[i];
                        if ni != usize::MAX && scratch.node_seen[ni] != nstamp {
                            scratch.node_seen[ni] = nstamp;
                            scratch.active_nodes.push(ni);
                        }
                    }
                    if !c.pending.is_empty() || src_busy_i {
                        scratch.active_sources.push(i);
                        scratch.space_start[i] = scratch.space[i];
                        let src_wakes = !c.pending.is_empty() || c.src_debt_epoch.is_some_and(|e| e.due(t));
                        let u = s.up_node[i];
                        if src_wakes && u != usize::MAX {
                            if scratch.node_srcs[u].is_empty() {
                                scratch.dirty_node_srcs.push(u);
                            }
                            scratch.node_srcs[u].push(i);
                            if scratch.node_seen[u] != nstamp {
                                scratch.node_seen[u] = nstamp;
                                scratch.active_nodes.push(u);
                            }
                        }
                    }
                }
            } else {
                for i in 0..n {
                    let c = &mut s.cells[i];
                    if c.is_idle(anchors) {
                        scratch.space[i] = if s.law == QimLaw::PointQueue {
                            f64::INFINITY
                        } else {
                            self.groups[i][4] * scale
                        };
                        if holes_event {
                            scratch.start_holes[i] = 0;
                        }
                        continue;
                    }
                    if anchors {
                        for (epoch, cached) in [(c.debt_epoch, c.debt), (c.src_debt_epoch, c.src_debt)] {
                            if !(match epoch { Some(e) => e.valid_at(t, cached), None => cached == 0. }) {
                                return Err(val("QIM service epoch is inconsistent with its cached debt"));
                            }
                        }
                    }
                    scratch.active_cells.push(i);
                    if waves {
                        while let Some(&(r, _)) = c.holes.front() {
                            if r <= hole_cut {
                                c.holes.pop_front();
                            } else {
                                break;
                            }
                        }
                    }
                    if holes_event {
                        scratch.start_holes[i] = c.holes.len();
                        scratch.mat_ptr[i] = 0;
                    }
                    if c.head_claim || c.pending_claim {
                        any_claim = true;
                    }
                    let occ = if c.queue.is_empty() {
                        0.0
                    } else {
                        fast_atoms_on_road += c.queue.len();
                        if s.cycle_guard_causal {
                            scratch.cg_scratch.get_or_compute_occ_f64(i, &c.queue, |q| {
                                sum(q.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                            })
                        } else {
                            sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                        }
                    };
                    let holes_m = if !waves || c.holes.is_empty() {
                        0.0
                    } else {
                        sum(c.holes.iter().map(|h| h.1))
                    };
                    let st_i = if s.law == QimLaw::PointQueue {
                        f64::INFINITY
                    } else {
                        self.groups[i][4] * scale
                    };
                    scratch.space[i] = (st_i - occ - holes_m).max(0.);
                    let rvec = &mut scratch.ready[i];
                    for a in &c.queue {
                        let off = a.target - t;
                        if off <= dt + 1e-10 {
                            rvec.push(off.max(0.));
                        } else {
                            break;
                        }
                    }
                    let has_ready = !rvec.is_empty();
                    if has_ready {
                        scratch.dirty_ready.push(i);
                    }
                    let road_busy_i = c.road_busy(anchors);
                    let src_busy_i = c.source_busy(anchors);
                    if road_busy_i || has_ready {
                        let ni = scratch.down_node[i];
                        if ni != usize::MAX && scratch.node_seen[ni] != nstamp {
                            scratch.node_seen[ni] = nstamp;
                            scratch.active_nodes.push(ni);
                        }
                    }
                    if !c.pending.is_empty() || src_busy_i {
                        fast_atoms_pending += c.pending.len();
                        scratch.active_sources.push(i);
                        scratch.space_start[i] = scratch.space[i];
                        let u = s.up_node[i];
                        if u != usize::MAX {
                            if scratch.node_srcs[u].is_empty() {
                                scratch.dirty_node_srcs.push(u);
                            }
                            scratch.node_srcs[u].push(i);
                            if scratch.node_seen[u] != nstamp {
                                scratch.node_seen[u] = nstamp;
                                scratch.active_nodes.push(u);
                            }
                        }
                    }
                }
            }
            if any_claim {
                scratch.reserved.resize(n, 0.0);
                scratch.reserved.fill(0.0);
                for &i in &scratch.active_cells {
                    let c = &s.cells[i];
                    if c.head_claim {
                        if let Some(a) = c.queue.front() {
                            if let Some(j) = self.qim_dest(ext, a) {
                                scratch.reserved[j] += a.mass * self.qim_footprint(ext, a.tag);
                            }
                        }
                    }
                    if c.pending_claim {
                        if let Some(a) = c.pending.front() {
                            scratch.reserved[i] += a.mass * self.qim_footprint(ext, a.tag);
                        }
                    }
                }
                for i in 0..n {
                    if scratch.reserved[i] > 0.0 {
                        let c = &s.cells[i];
                        let occ = if s.cycle_guard_causal {
                            scratch.cg_scratch.get_or_compute_occ_f64(i, &c.queue, |q| {
                                sum(q.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                            })
                        } else {
                            sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                        };
                        let holes_m = if !waves { 0.0 } else { sum(c.holes.iter().map(|h| h.1)) };
                        scratch.space[i] = (self.qim_storage(s, i) - occ - scratch.reserved[i] - holes_m).max(0.);
                        scratch.space_start[i] = scratch.space[i];
                    }
                }
            }
            if !settle_needs_work {
                stats.node_iterations = nnodes as u64;
                stats.node_iteration_max = u64::from(nnodes > 0);
                stats.atoms_on_road = fast_atoms_on_road;
                stats.atoms_pending = fast_atoms_pending;
                s.t = end;
                if fast_sparse && s.cycle_guard_causal {
                    scratch.cg_scratch.finish_step(&mut s.cg_seq);
                }
                return Ok(stats);
            }
            if settle {
                scratch.free.copy_from_slice(&scratch.receive);
            } else {
                capacity::budgets(&scratch.receive, &mut scratch.free, dt);
            }
            scratch.active_nodes.sort_unstable();
        } else {
            if scratch.ablate_inner {
                for i in 0..n {
                    let r = scratch.receive[i];
                    scratch.free[i] = if settle { r } else { r * dt };
                }
            } else if settle {
                scratch.free.copy_from_slice(&scratch.receive);
            } else {
                capacity::budgets(&scratch.receive, &mut scratch.free, dt);
            }
            if waves {
                for c in s.cells.iter_mut() {
                    while let Some(&(r, _)) = c.holes.front() {
                        if r <= cutoff + if s.clock_events { 0. } else { 1e-9 } {
                            c.holes.pop_front();
                        } else {
                            break;
                        }
                    }
                }
            }
            scratch.start_holes.clear();
            scratch.mat_ptr.clear();
            if holes_event {
                scratch.start_holes.reserve(n);
                for c in &s.cells {
                    scratch.start_holes.push(c.holes.len());
                }
                scratch.mat_ptr.resize(n, 0);
            }
            scratch.reserved.resize(n, 0.0);
            scratch.reserved.fill(0.0);
            for c in s.cells.iter() {
                if let Some(a) = c.queue.front() {
                    if whole {
                        if c.head_claim {
                            if let Some(j) = self.qim_dest(ext, a) {
                                scratch.reserved[j] += a.mass * self.qim_footprint(ext, a.tag);
                            }
                        }
                    } else if c.credit > 0. {
                        if let Some(j) = self.qim_dest(ext, a) {
                            scratch.reserved[j] += c.credit * self.qim_footprint(ext, a.tag);
                        }
                    }
                }
            }
            for (i, c) in s.cells.iter().enumerate() {
                if let Some(a) = c.pending.front() {
                    if whole {
                        if c.pending_claim {
                            scratch.reserved[i] += a.mass * self.qim_footprint(ext, a.tag);
                        }
                    } else if c.pending_credit > 0. {
                        scratch.reserved[i] += c.pending_credit * self.qim_footprint(ext, a.tag);
                    }
                }
            }
            scratch.space.resize(n, 0.0);
            for i in 0..n {
                let c = &s.cells[i];
                let occ = if !scratch.ablate_inner && c.queue.is_empty() {
                    0.0
                } else {
                    sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)))
                };
                let holes = if !waves || (!scratch.ablate_inner && c.holes.is_empty()) {
                    0.0
                } else {
                    sum(c.holes.iter().map(|h| h.1))
                };
                scratch.space[i] = (self.qim_storage(s, i) - occ - scratch.reserved[i] - holes).max(0.);
            }
            if source_event {
                scratch.space_start.clear();
                scratch.space_start.extend_from_slice(&scratch.space[..n]);
                if scratch.cross_in.len() < n {
                    scratch.cross_in.resize_with(n, Vec::new);
                }
                if scratch.use_ev.len() < n {
                    scratch.use_ev.resize_with(n, Vec::new);
                }
                for i in 0..n {
                    if !scratch.cross_in[i].is_empty() { scratch.cross_in[i].clear(); }
                    if !scratch.use_ev[i].is_empty() { scratch.use_ev[i].clear(); }
                }
            }
            if scratch.ready.len() < n {
                scratch.ready.resize_with(n, Vec::new);
            }
            for i in 0..n {
                let r = &mut scratch.ready[i];
                if !r.is_empty() { r.clear(); }
                let c = &s.cells[i];
                if !bulk {
                    for a in &c.queue {
                        let off = a.target - t;
                        if off <= dt + 1e-10 {
                            r.push(off.max(0.));
                        } else {
                            break;
                        }
                    }
                    if scratch.ablate_inner {
                        let idle = Motion {
                            dx: 0.,
                            speed: 0.,
                            v0: 0.,
                            target: 0.,
                            tau: 1.,
                            accel: 1.,
                            brake: 1.,
                            latent: BTreeMap::new(),
                            initial: BTreeMap::new(),
                            hazards: BTreeMap::new(),
                        };
                        motions.push((idle, 0.));
                    }
                    continue;
                }
                let m = self.qim_motion_ext(ext, i, c, dt, scratch.factor[i])?;
                let distance = sum(c.queue.iter().map(|a| a.mass * m.dx.min((a.target - c.x).max(0.))));
                let mut cached: Option<(u64, f64)> = None;
                for a in &c.queue {
                    let d = a.target - c.x;
                    if d <= m.dx + 1e-10 {
                        let dd = d.max(0.);
                        let value = match cached {
                            Some((bits, v)) if bits == dd.to_bits() => v,
                            _ => {
                                stats.readiness_evaluations += 1;
                                let v = m.passage(dd)?;
                                cached = Some((dd.to_bits(), v));
                                v
                            }
                        };
                        r.push(value);
                    } else {
                        break;
                    }
                }
                motions.push((m, distance));
            }
            if scratch.ablate_inner {
                std::hint::black_box(&motions);
            }
            for i in 0..n {
                if !bulk {
                    break;
                }
                let (m, distance) = &motions[i];
                let c = &mut s.cells[i];
                c.x += m.dx;
                c.speed = m.speed;
                c.latent = [None; 3];
                for (&k, &v) in &m.latent {
                    c.latent[k] = Some(v);
                }
                c.counters[4] += *distance;
            }
            if joined {
                let total = self.routes.len() + ext.len();
                if s.up_node.len() != n {
                    s.up_node = vec![usize::MAX; n];
                    s.up_routes = 0;
                }
                if s.up_routes < total {
                    let mut down = vec![usize::MAX; n];
                    for (ni, inc) in self.incoming.iter().enumerate() {
                        for &c in inc {
                            down[c] = ni;
                        }
                    }
                    for tag in s.up_routes..total {
                        for w in self.qim_path_ext(ext, tag as u32).windows(2) {
                            if s.up_node[w[1]] == usize::MAX {
                                s.up_node[w[1]] = down[w[0]];
                            }
                        }
                    }
                    s.up_routes = total;
                }
                if scratch.node_srcs.len() < nnodes {
                    scratch.node_srcs.resize_with(nnodes, Vec::new);
                }
                for v in &mut scratch.node_srcs[..nnodes] {
                    if !v.is_empty() { v.clear(); }
                }
                for i in 0..n {
                    let u = s.up_node[i];
                    if u != usize::MAX && (!s.cells[i].pending.is_empty() || s.cells[i].source_busy(anchors)) {
                        scratch.node_srcs[u].push(i);
                    }
                }
            }
            scratch.position.resize(n, 0);
            scratch.position.fill(0);
            if scratch.incoming.len() < n {
                scratch.incoming.resize_with(n, Vec::new);
            }
            for v in &mut scratch.incoming[..n] {
                if !v.is_empty() { v.clear(); }
            }
        }
        let QimStepScratch {
            ref factor,
            ref receive,
            ref mut free,
            ref start_holes,
            ref mut mat_ptr,
            ref mut space,
            ref space_start,
            ref mut position,
            ref ready,
            ref mut cross_in,
            ref mut use_ev,
            ref mut incoming,
            ref node_srcs,
            ref mut cands,
            ref mut el,
            ref mut fair_out,
            ref mut future,
            ref mut rej_capture,
            ref mut q16_step_capture,
            ref q16_hold_rules,
            q16_hold_mode,
            ref mut q16_rule_latched,
            ref dirty_ready,
            ref mut dirty_cross_in,
            ref mut dirty_use_ev,
            ref mut dirty_incoming,
            ref active_cells,
            ref active_sources,
            ref active_nodes,
            ref mut cell_seen,
            ref mut cell_stamp,
            ablate_inner,
            ref mut cg_scratch,
            ..
        } = *scratch;
        if let Some(cap) = q16_step_capture.as_mut() {
            cap.begin_slab(
                self,
                s,
                ext,
                t,
                end,
                dt,
                settle,
                receive,
                free,
                start_holes,
                &[],
                holes_event,
            );
        }
        let (mut sink, mut exit1, mut hold) = (0., 0., 0.);
        let send_of = |i: usize| self.groups[i][3] * factor[i] * scale * if self.green(i, t + dt / 2.) { 1. } else { 0. };
        if whole {
            // qim-road-v3 passage convention (Vickrey point queue, LTM): a ready head crosses
            // the stop line at once when its approach is free, its stop line is green, the
            // receiving budget of its next cell is not exhausted and the residual storage of
            // that cell holds its whole footprint. The crossing occupies the approach for one
            // vehicle of service (`debt`), paid at the progressive-filling rate of the original
            // node model, so departures obey d_n = max(r_n, d_{n-1} + 1/mu) and an isolated
            // vehicle passes without delay. Heads compete in order of readiness (cell index
            // breaks ties).
            let node_count = if fast_sparse {
                let skipped = nnodes.saturating_sub(active_nodes.len());
                if skipped > 0 {
                    stats.node_iterations += skipped as u64;
                    stats.node_iteration_max = stats.node_iteration_max.max(1);
                }
                active_nodes.len()
            } else {
                nnodes
            };
            for idx_n in 0..node_count {
                let ni = if fast_sparse { active_nodes[idx_n] } else { idx_n };
                let inc = &self.incoming[ni];
                let srcs: &[usize] = if joined { &node_srcs[ni] } else { &[] };
                if !fast_sparse
                    && !ablate_inner
                    && srcs.is_empty()
                    && inc
                        .iter()
                        .all(|&i| !s.cells[i].road_busy(anchors) && ready[i].is_empty())
                {
                    stats.node_iterations += 1;
                    stats.node_iteration_max = stats.node_iteration_max.max(1);
                    continue;
                }
                let mut cursor = 0.0f64;
                let mut anchor_now = t;
                let mut iterations = 0u64;
                loop {
                    // A positive call excludes its represented absolute right endpoint.
                    // Local cursor arithmetic can round below dt while t+cursor == end.
                    let now = if anchors { anchor_now } else { t + cursor };
                    if anchors {
                        for &i in inc {
                            let c = &mut s.cells[i];
                            if qim_anchor_settle(&mut c.debt_epoch, &mut c.debt, now) {
                                c.debt_to = usize::MAX;
                            }
                        }
                        for &j in srcs {
                            let c = &mut s.cells[j];
                            qim_anchor_settle(&mut c.src_debt_epoch, &mut c.src_debt, now);
                        }
                    }
                    if s.clock_events && !settle && now >= end { break; }
                    iterations += 1;
                    if iterations > 4_000_000 {
                        return Err(budget("QIM node event bound (4e6) exceeded"));
                    }
                    cands.clear();
                    for &i in inc {
                        let c = &s.cells[i];
                        let p = position[i];
                        if c.road_busy(anchors) || p >= c.queue.len() || p >= ready[i].len() {
                            continue;
                        }
                        if if anchors { c.queue[p].target <= now } else { ready[i][p] <= cursor } {
                            if q16_hold_mode == q16_causal::HoldMode::LegacyQ16PreCand {
                                if let Some(rules) = q16_hold_rules.as_deref() {
                                    let a0 = c.queue[p];
                                    let dest0 = self.qim_dest(ext, &a0);
                                    if let Some((rule_idx, rule)) = q16_causal::find_hold_rule(rules, a0.id, a0.offset, i, dest0) {
                                        if now < rule.release_t {
                                            if let Some(cap) = q16_step_capture.as_mut() {
                                                let sp_m = dest0.map_or(f64::NAN, |j| space[j]);
                                                cap.push_event(
                                                    now,
                                                    ni,
                                                    q16_causal::RawQ16EventKind::HoldHeld {
                                                        rule_idx,
                                                        from: i,
                                                        to: rule.to_cell,
                                                        atom_id: a0.id,
                                                        required_m: a0.mass * self.qim_footprint(ext, a0.tag),
                                                        space_m: sp_m,
                                                        contested: false,
                                                    },
                                                );
                                            }
                                            continue;
                                        } else if let Some(cap) = q16_step_capture.as_mut() {
                                            cap.push_event(
                                                now,
                                                ni,
                                                q16_causal::RawQ16EventKind::HoldReleased {
                                                    rule_idx,
                                                    from: i,
                                                    to: rule.to_cell,
                                                    atom_id: a0.id,
                                                },
                                            );
                                        }
                                    }
                                }
                            }
                            cands.push((ready[i][p], i));
                        }
                    }
                    // Weighted sources: the source of cell i is a contender with key n + i, ready
                    // at its offer (birth law: its birth), free when it owes no passage.
                    for &i in srcs {
                        let c = &s.cells[i];
                        if c.source_busy(anchors) {
                            continue;
                        }
                        if let Some(a) = c.pending.front() {
                            let r = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                            if if anchors { (if admit_offer { a.target } else { a.birth }) <= now } else { r <= cursor } {
                                cands.push((r, n + i));
                            }
                        }
                    }
                    if causal {
                        // Local clipping is only an integration origin. Absolute ready time
                        // remains the rank key across any slab partition. Roads settle first.
                        let rank = |i: usize| if i < n { s.cells[i].queue[position[i]].target } else {
                            let a = s.cells[i - n].pending.front().unwrap();
                            if admit_offer { a.target } else { a.birth }
                        };
                        cands.sort_by(|x, y| (x.1 >= n).cmp(&(y.1 >= n))
                            .then_with(|| rank(x.1).total_cmp(&rank(y.1))).then(x.1.cmp(&y.1)));
                    } else if cands.len() > 1 {
                        cands.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
                    }
                    // v4: holes of the candidates' destinations that have arrived by now.
                    if holes_event {
                        for &(_, i) in cands.iter() {
                            if i >= n {
                                let j = i - n;
                                space[j] += qim_mature_until(&s.cells[j].holes, start_holes[j], &mut mat_ptr[j], now, s.clock_events);
                                continue;
                            }
                            let a = s.cells[i].queue[position[i]];
                            if let Some(j) = self.qim_dest(ext, &a) {
                                space[j] += qim_mature_until(&s.cells[j].holes, start_holes[j], &mut mat_ptr[j], now, s.clock_events);
                            }
                        }
                    }
                    // v4 contested storage (review 2.2).
                    if fair && cands.len() >= 2 {
                        el.clear();
                        for &(r, i) in cands.iter() {
                            if i >= n {
                                if causal { continue; } // Sources do not change road storage weights.
                                let j = i - n;
                                let a = *s.cells[j].pending.front().unwrap();
                                let fp = a.mass * self.qim_footprint(ext, a.tag);
                                if receive[j] > 0. && free[j] > 1e-13
                                    && (space[j] + QIM_SPACE_EPS < fp
                                        || !cycle_guard::would_violate(
                                            self, s, ext, None, j, &a, position, incoming, cg_scratch,
                                        ))
                                {
                                    el.push((r, i, j, fp));
                                }
                                continue;
                            }
                            if !(send_of(i) > 0.) {
                                continue;
                            }
                            let a = s.cells[i].queue[position[i]];
                            if let Some(j) = self.qim_dest(ext, &a) {
                                let fp = a.mass * self.qim_footprint(ext, a.tag);
                                if free[j] > 1e-13
                                    && (space[j] + QIM_SPACE_EPS < fp
                                        || !cycle_guard::would_violate(
                                            self, s, ext, Some(i), j, &a, position, incoming, cg_scratch,
                                        ))
                                {
                                    el.push((r, i, j, fp));
                                }
                            }
                        }
                        let mut by_dest: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                        for (k, e) in el.iter().enumerate() {
                            by_dest.entry(e.2).or_default().push(k);
                        }
                        let contested: Vec<usize> = by_dest
                            .iter()
                            .filter(|(&j, ks)| ks.len() >= 2 && sum(ks.iter().map(|&k| el[k].3)) > space[j] + QIM_SPACE_EPS)
                            .map(|(&j, _)| j)
                            .collect();
                        if !contested.is_empty() {
                            fair_out.clear();
                            let mut emitted: Vec<usize> = Vec::new();
                            for &(r, i) in cands.iter() {
                                if causal && i >= n { fair_out.push((r, i)); continue; }
                                let dest = if i >= n { Some(i - n) } else { self.qim_dest(ext, &s.cells[i].queue[position[i]]) };
                                match dest {
                                    Some(j) if contested.contains(&j) => {
                                        if emitted.contains(&j) {
                                            continue;
                                        }
                                        emitted.push(j);
                                        let ks = &by_dest[&j];
                                        let wt = |key: usize| if key >= n { self.groups[key - n][5] } else { self.groups[key][5] };
                                        let mut room = space[j];
                                        let mut done = vec![false; ks.len()];
                                        let mut withdrawn_by_hold = vec![false; ks.len()];
                                        let check_lawful_hold = q16_hold_mode == q16_causal::HoldMode::LawfulQ17
                                            && q16_hold_rules.is_some();
                                        loop {
                                            let mut best: Option<usize> = None;
                                            for (m, &k) in ks.iter().enumerate() {
                                                if done[m] || withdrawn_by_hold[m] || room + QIM_SPACE_EPS < el[k].3 {
                                                    continue;
                                                }
                                                let sh = |key: usize| if key >= n { s.cells[key - n].src_share } else { s.cells[key].share };
                                                best = match best {
                                                    Some(b) if sh(el[k].1) <= sh(el[ks[b]].1) + 1e-12 => Some(b),
                                                    _ => Some(m),
                                                };
                                            }
                                            let Some(m) = best else { break };
                                            let wk = el[ks[m]].1;
                                            if check_lawful_hold && wk < n {
                                                let a0 = s.cells[wk].queue[position[wk]];
                                                if let Some(rules) = q16_hold_rules.as_deref() {
                                                    if let Some((rule_idx, rule)) = q16_causal::find_hold_rule(rules, a0.id, a0.offset, wk, Some(j)) {
                                                        if now < rule.release_t {
                                                            if let Some(cap) = q16_step_capture.as_mut() {
                                                                cap.push_event(
                                                                    now,
                                                                    ni,
                                                                    q16_causal::RawQ16EventKind::HoldHeld {
                                                                        rule_idx,
                                                                        from: wk,
                                                                        to: rule.to_cell,
                                                                        atom_id: a0.id,
                                                                        required_m: el[ks[m]].3,
                                                                        space_m: room,
                                                                        contested: true,
                                                                    },
                                                                );
                                                            }
                                                            withdrawn_by_hold[m] = true;
                                                            continue;
                                                        } else if rule_idx < q16_rule_latched.len() && !q16_rule_latched[rule_idx] {
                                                            q16_rule_latched[rule_idx] = true;
                                                            if let Some(cap) = q16_step_capture.as_mut() {
                                                                cap.push_event(
                                                                    now,
                                                                    ni,
                                                                    q16_causal::RawQ16EventKind::HoldReleased {
                                                                        rule_idx,
                                                                        from: wk,
                                                                        to: rule.to_cell,
                                                                        atom_id: a0.id,
                                                                    },
                                                                );
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            let wsum_active = sum(
                                                ks.iter()
                                                    .enumerate()
                                                    .filter(|&(idx, _)| !withdrawn_by_hold[idx])
                                                    .map(|(_, &k)| wt(el[k].1)),
                                            );
                                            stats.repeat_blocked = true;
                                            done[m] = true;
                                            room = (room - el[ks[m]].3).max(0.);
                                            for (idx, &k) in ks.iter().enumerate() {
                                                if withdrawn_by_hold[idx] {
                                                    continue;
                                                }
                                                let c = el[k].1;
                                                if c >= n {
                                                    s.cells[c - n].src_share += wt(c) / wsum_active;
                                                } else {
                                                    s.cells[c].share += wt(c) / wsum_active;
                                                }
                                            }
                                            if wk >= n {
                                                s.cells[wk - n].src_share -= 1.;
                                            } else {
                                                s.cells[wk].share -= 1.;
                                            }
                                            fair_out.push((el[ks[m]].0, el[ks[m]].1));
                                        }
                                        if let Some(rejs) = rej_capture.as_mut() {
                                            for (m, &k) in ks.iter().enumerate() {
                                                if done[m] || withdrawn_by_hold[m] {
                                                    continue;
                                                }
                                                let ci = el[k].1;
                                                let (from_opt, vid, ready_s) = if ci >= n {
                                                    let a0 = s.cells[ci - n].pending.front().copied().unwrap();
                                                    (None, a0.id, if admit_offer { a0.target } else { a0.birth })
                                                } else {
                                                    let a0 = s.cells[ci].queue[position[ci]];
                                                    (Some(ci), a0.id, a0.target)
                                                };
                                                record_reject(
                                                    rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                                    from_opt, Some(j), vid, ready_s, 2, el[k].3, room,
                                                );
                                            }
                                        }
                                        if let Some(cap) = q16_step_capture.as_mut() {
                                            for (m, &k) in ks.iter().enumerate() {
                                                if done[m] || withdrawn_by_hold[m] {
                                                    continue;
                                                }
                                                let ci = el[k].1;
                                                let (from_opt, vid) = if ci >= n {
                                                    (None, s.cells[ci - n].pending.front().copied().unwrap().id)
                                                } else {
                                                    (Some(ci), s.cells[ci].queue[position[ci]].id)
                                                };
                                                if from_opt.and_then(q16_causal::cycle_pos).is_some()
                                                    || q16_causal::cycle_pos(j).is_some()
                                                {
                                                    cap.push_event(
                                                        now,
                                                        ni,
                                                        q16_causal::RawQ16EventKind::Reject {
                                                            from: from_opt,
                                                            to: Some(j),
                                                            atom_id: vid,
                                                            reason_code: 2,
                                                            required_m: el[k].3,
                                                            space_m: room,
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    _ => fair_out.push((r, i)),
                                }
                            }
                            std::mem::swap(cands, fair_out);
                        }
                    }
                    // Cached once after all current road crossings; source admissions cannot
                    // change road debt. Reused for the service interval below.
                    let mut causal_road_rates: Option<BTreeMap<usize, f64>> = None;
                    for &(r, i) in cands.iter() {
                        if i >= n {
                            // Weighted source admission at the loop instant: receiving budget and
                            // whole-footprint residual storage of its cell, then one passage owed.
                            let j = i - n;
                            let Some(a0) = s.cells[j].pending.front().copied() else { continue };
                            let fp = a0.mass * self.qim_footprint(ext, a0.tag);
                            if !(receive[j] > 0.) || !(free[j] > 1e-13) || space[j] + QIM_SPACE_EPS < fp {
                                if let Some(rejs) = rej_capture.as_mut() {
                                    let reason = if !(receive[j] > 0.) { 1 } else if !(free[j] > 1e-13) { 3 } else { 4 };
                                    record_reject(
                                        rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                        None, Some(j), a0.id, if admit_offer { a0.target } else { a0.birth },
                                        reason, fp, space[j],
                                    );
                                }
                                if let Some(cap) = q16_step_capture.as_mut() {
                                    if q16_causal::cycle_pos(j).is_some() {
                                        let reason = if !(receive[j] > 0.) { 1 } else if !(free[j] > 1e-13) { 3 } else { 4 };
                                        cap.push_event(
                                            now,
                                            ni,
                                            q16_causal::RawQ16EventKind::Reject {
                                                from: None,
                                                to: Some(j),
                                                atom_id: a0.id,
                                                reason_code: reason,
                                                required_m: fp,
                                                space_m: space[j],
                                            },
                                        );
                                    }
                                }
                                continue;
                            }
                            if causal {
                                if causal_road_rates.is_none() {
                                    causal_road_rates = Some(self.qim_causal_road_rates(&s.cells, inc, &receive, &free, &send_of, anchors)?);
                                }
                                let used = sum(causal_road_rates.as_ref().unwrap().iter()
                                    .filter(|(key, _)| s.cells[**key].debt_to == j).map(|(_, &r)| r));
                                if qim_causal_residual(receive[j], used) == 0. {
                                    if let Some(rejs) = rej_capture.as_mut() {
                                        record_reject(
                                            rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                            None, Some(j), a0.id, if admit_offer { a0.target } else { a0.birth },
                                            5, fp, space[j],
                                        );
                                    }
                                    if let Some(cap) = q16_step_capture.as_mut() {
                                        if q16_causal::cycle_pos(j).is_some() {
                                            cap.push_event(
                                                now,
                                                ni,
                                                q16_causal::RawQ16EventKind::Reject {
                                                    from: None,
                                                    to: Some(j),
                                                    atom_id: a0.id,
                                                    reason_code: 5,
                                                    required_m: fp,
                                                    space_m: space[j],
                                                },
                                            );
                                        }
                                    }
                                    continue;
                                }
                            }
                            if cycle_guard::would_violate(self, s, ext, None, j, &a0, position, incoming, cg_scratch) {
                                cycle_guard::note_hold(s, None, j, now);
                                if let Some(rejs) = rej_capture.as_mut() {
                                    record_reject(
                                        rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                        None, Some(j), a0.id, if admit_offer { a0.target } else { a0.birth },
                                        6, fp, space[j],
                                    );
                                }
                                if let Some(cap) = q16_step_capture.as_mut() {
                                    if q16_causal::cycle_pos(j).is_some() {
                                        cap.push_event(
                                            now,
                                            ni,
                                            q16_causal::RawQ16EventKind::Reject {
                                                from: None,
                                                to: Some(j),
                                                atom_id: a0.id,
                                                reason_code: 6,
                                                required_m: fp,
                                                space_m: space[j],
                                            },
                                        );
                                    }
                                }
                                continue;
                            }
                            space[j] = (space[j] - fp).max(0.);
                            let mut a = s.cells[j].pending.pop_front().unwrap();
                            cycle_guard::on_source_admit(self, s, ext, j, &a, now, cg_scratch);
                            if let Some(cap) = q16_step_capture.as_mut() {
                                if q16_causal::cycle_pos(j).is_some() {
                                    cap.push_event(
                                        now,
                                        ni,
                                        q16_causal::RawQ16EventKind::SourceAdmit {
                                            to: j,
                                            atom_id: a.id,
                                            tag: a.tag,
                                            offset: a.offset,
                                            fp_m: fp,
                                        },
                                    );
                                }
                            }
                            let kc = self.qim_class(ext, &a);
                            s.ledger[kc][2] += a.mass * (cursor - r);
                            source_wait += a.mass * (cursor - r);
                            a.enter = now;
                            if fast_sparse && incoming[j].is_empty() {
                                dirty_incoming.push(j);
                            }
                            incoming[j].push((a, (self.classes[kc][11], self.classes[kc][7])));
                            stats.admissions += 1;
                            s.cells[j].src_debt = a.mass;
                            if anchors {
                                s.cells[j].src_debt_epoch = Some(QimServiceEpoch::new(now, a.mass, 0.)?);
                            }
                            continue;
                        }
                        if !(send_of(i) > 0.) {
                            let a = s.cells[i].queue[position[i]];
                            let j = self.qim_dest(ext, &a);
                            let fp = a.mass * self.qim_footprint(ext, a.tag);
                            let sp = j.map_or(f64::NAN, |x| space[x]);
                            if let Some(rejs) = rej_capture.as_mut() {
                                record_reject(
                                    rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                    Some(i), j, a.id, a.target, 1, fp, sp,
                                );
                            }
                            if let Some(cap) = q16_step_capture.as_mut() {
                                if q16_causal::cycle_pos(i).is_some()
                                    || j.and_then(q16_causal::cycle_pos).is_some()
                                {
                                    cap.push_event(
                                        now,
                                        ni,
                                        q16_causal::RawQ16EventKind::Reject {
                                            from: Some(i),
                                            to: j,
                                            atom_id: a.id,
                                            reason_code: 1,
                                            required_m: fp,
                                            space_m: sp,
                                        },
                                    );
                                }
                            }
                            continue;
                        }
                        let a = s.cells[i].queue[position[i]];
                        let j = self.qim_dest(ext, &a);
                        let fp = a.mass * self.qim_footprint(ext, a.tag);
                        if let Some(j) = j {
                            if !(free[j] > 1e-13) || space[j] + QIM_SPACE_EPS < fp {
                                let reason = if !(free[j] > 1e-13) { 3 } else { 4 };
                                if let Some(rejs) = rej_capture.as_mut() {
                                    record_reject(
                                        rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                        Some(i), Some(j), a.id, a.target, reason, fp, space[j],
                                    );
                                }
                                if let Some(cap) = q16_step_capture.as_mut() {
                                    if q16_causal::cycle_pos(i).is_some()
                                        || q16_causal::cycle_pos(j).is_some()
                                    {
                                        cap.push_event(
                                            now,
                                            ni,
                                            q16_causal::RawQ16EventKind::Reject {
                                                from: Some(i),
                                                to: Some(j),
                                                atom_id: a.id,
                                                reason_code: reason,
                                                required_m: fp,
                                                space_m: space[j],
                                            },
                                        );
                                    }
                                }
                                continue;
                            }
                            if cycle_guard::would_violate(self, s, ext, Some(i), j, &a, position, incoming, cg_scratch) {
                                cycle_guard::note_hold(s, Some(i), j, now);
                                if let Some(rejs) = rej_capture.as_mut() {
                                    record_reject(
                                        rejs, self, s, start_holes, mat_ptr, anchors, now, t + dt / 2.,
                                        Some(i), Some(j), a.id, a.target, 6, fp, space[j],
                                    );
                                }
                                if let Some(cap) = q16_step_capture.as_mut() {
                                    if q16_causal::cycle_pos(i).is_some()
                                        || q16_causal::cycle_pos(j).is_some()
                                    {
                                        cap.push_event(
                                            now,
                                            ni,
                                            q16_causal::RawQ16EventKind::Reject {
                                                from: Some(i),
                                                to: Some(j),
                                                atom_id: a.id,
                                                reason_code: 6,
                                                required_m: fp,
                                                space_m: space[j],
                                            },
                                        );
                                    }
                                }
                                continue;
                            }
                            if q16_hold_mode == q16_causal::HoldMode::LawfulQ17 {
                                if let Some(rules) = q16_hold_rules.as_deref() {
                                    if let Some((rule_idx, rule)) = q16_causal::find_hold_rule(rules, a.id, a.offset, i, Some(j)) {
                                        if now < rule.release_t {
                                            if let Some(cap) = q16_step_capture.as_mut() {
                                                cap.push_event(
                                                    now,
                                                    ni,
                                                    q16_causal::RawQ16EventKind::HoldHeld {
                                                        rule_idx,
                                                        from: i,
                                                        to: rule.to_cell,
                                                        atom_id: a.id,
                                                        required_m: fp,
                                                        space_m: space[j],
                                                        contested: false,
                                                    },
                                                );
                                            }
                                            continue;
                                        } else if rule_idx < q16_rule_latched.len() && !q16_rule_latched[rule_idx] {
                                            q16_rule_latched[rule_idx] = true;
                                            if let Some(cap) = q16_step_capture.as_mut() {
                                                cap.push_event(
                                                    now,
                                                    ni,
                                                    q16_causal::RawQ16EventKind::HoldReleased {
                                                        rule_idx,
                                                        from: i,
                                                        to: rule.to_cell,
                                                        atom_id: a.id,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                            space[j] = (space[j] - fp).max(0.);
                            if source_event {
                                if fast_sparse && cross_in[j].is_empty() {
                                    dirty_cross_in.push(j);
                                }
                                cross_in[j].push((cursor, fp));
                            }
                        }
                        let cross = now;
                        position[i] += 1;
                        cycle_guard::on_road_move(self, s, ext, i, j, &a, cross, cg_scratch);
                        if let Some(cap) = q16_step_capture.as_mut() {
                            if let Some(rules) = q16_hold_rules.as_deref() {
                                if let Some((rule_idx, rule)) = q16_causal::find_hold_rule(rules, a.id, a.offset, i, j) {
                                    cap.push_event(
                                        cross,
                                        ni,
                                        q16_causal::RawQ16EventKind::HoldPassed {
                                            rule_idx,
                                            from: i,
                                            to: rule.to_cell,
                                            atom_id: a.id,
                                        },
                                    );
                                }
                            }
                            if q16_causal::cycle_pos(i).is_some()
                                || j.and_then(q16_causal::cycle_pos).is_some()
                            {
                                let mut next_atom = a;
                                next_atom.offset += 1;
                                let dest_after = j.and_then(|_| self.qim_dest(ext, &next_atom));
                                let hole_mat_t = if waves { Some(cross + self.groups[i][0] / wave_speed) } else { None };
                                cap.push_event(
                                    cross,
                                    ni,
                                    q16_causal::RawQ16EventKind::RoadMove {
                                        from: i,
                                        to: j,
                                        atom_id: a.id,
                                        tag: a.tag,
                                        offset: a.offset,
                                        fp_m: fp,
                                        dest_after,
                                        target_before: a.target,
                                        hole_mat_t,
                                    },
                                );
                            }
                        }
                        let k = self.qim_class(ext, &a);
                        s.ledger[k][3] += a.mass * (cursor - r).max(0.);
                        let c = &mut s.cells[i];
                        c.debt = a.mass;
                        if anchors { c.debt_epoch = Some(QimServiceEpoch::new(cross, a.mass, 0.)?); }
                        c.debt_to = j.unwrap_or(n);
                        c.counters[1] += a.mass;
                        c.counters[3] += a.mass * cross;
                        if waves {
                            c.holes.push_back((cross + self.groups[i][0] / wave_speed, fp));
                        }
                        let adaptive_speed = if let Some(marks) = &mut s.adaptive_free {
                            let [_, free_time, free_speed] = marks.remove(&a.id)
                                .ok_or_else(|| val("missing active adaptive passage mark"))?;
                            s.adaptive_passages.insert(a.id, free_time);
                            Some(self.qim_boundary_speed(k, free_speed, cross-(a.enter+free_time)))
                        } else { None };
                        emit(QimEvent { atom: a, from: i as u32, to: j.map(|x| x as u32), start: cross, end: cross });
                        if let Some(j) = j {
                            s.ledger[k][4] += a.mass * (end - cross);
                            hold += a.mass * (end - cross);
                            let mark = if bulk {
                                let m = &motions[i].0;
                                let rate_k = self.classes[k][8] + m.hazards[&k];
                                let p0 = m.initial[&k];
                                let lat = if rate_k == 0. { p0 } else { p0 + (self.classes[k][8] / rate_k - p0) * (-(-rate_k * cursor).exp_m1()) };
                                (m.sample(cursor).1, lat)
                            } else {
                                let speed = adaptive_speed.unwrap_or_else(|| {
                                    if cross - a.target > 2.0 { 0. } else { self.qim_free_speed(i, k) }
                                });
                                (speed, self.classes[k][7])
                            };
                            let mut b = a;
                            b.offset += 1;
                            b.enter = cross;
                            if fast_sparse && incoming[j].is_empty() {
                                dirty_incoming.push(j);
                            }
                            incoming[j].push((b, mark));
                            stats.transfers += 1;
                        } else {
                            sink += a.mass;
                            s.ledger[k][1] += a.mass;
                            exit1 += a.mass * cross;
                            stats.sinks += 1;
                        }
                    }
                    if settle {
                        // On the non-anchor event clock, a change in allocation can
                        // put a positive residual's represented deadline at `now`.
                        // Check actual rates below only if a rate ceiling allows it.
                        let due = |debt: f64, rate: f64| debt > 0. && rate > 0. && now + debt / rate == now;
                        if anchors || !s.clock_events || !(inc.iter().any(|&i| due(s.cells[i].debt, send_of(i)))
                            || srcs.iter().any(|&j| due(s.cells[j].src_debt, receive[j]))) {
                            break;
                        }
                    }
                    // Service of the outstanding debts at the original node allocation rates.
                    let mut beta: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                    future.clear();
                    for &i in inc {
                        let c = &s.cells[i];
                        if c.road_busy(anchors) {
                            beta.insert(i, BTreeMap::from([(c.debt_to, 1.0)]));
                        } else {
                            let p = position[i];
                            if p < c.queue.len() && p < ready[i].len() {
                                if anchors {
                                    if c.queue[p].target > now && c.queue[p].target < end {
                                        future.push(c.queue[p].target);
                                    } else if c.queue[p].target <= now {
                                        if let Some(rules) = q16_hold_rules.as_deref() {
                                            let a0 = c.queue[p];
                                            if let Some((_, rule)) = q16_causal::find_hold_rule(rules, a0.id, a0.offset, i, self.qim_dest(ext, &a0)) {
                                                if rule.release_t > now && rule.release_t < end {
                                                    future.push(rule.release_t);
                                                }
                                            }
                                        }
                                    }
                                } else if ready[i][p] > cursor && ready[i][p] < dt {
                                    future.push(ready[i][p]);
                                } else if ready[i][p] <= cursor {
                                    if let Some(rules) = q16_hold_rules.as_deref() {
                                        let a0 = c.queue[p];
                                        if let Some((_, rule)) = q16_causal::find_hold_rule(rules, a0.id, a0.offset, i, self.qim_dest(ext, &a0)) {
                                            let rel_c = rule.release_t - t;
                                            if rel_c > cursor && rel_c < dt {
                                                future.push(rel_c);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    for &j in srcs {
                        let c = &s.cells[j];
                        if c.source_busy(anchors) {
                            beta.insert(n + j, BTreeMap::from([(j, 1.0)]));
                        } else if let Some(a) = c.pending.front() {
                            let r = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                            let absolute_ready = (if admit_offer { a.target } else { a.birth }).max(t);
                            if if anchors { absolute_ready > now && absolute_ready < end } else { r > cursor && r < dt } {
                                future.push(if anchors { absolute_ready } else { r });
                            } else if (if anchors { absolute_ready <= now } else { r <= cursor }) && holes_event && mat_ptr[j] < start_holes[j] && space[j] + QIM_SPACE_EPS < a.mass * self.qim_footprint(ext, a.tag) {
                                let absolute_maturity = s.cells[j].holes[mat_ptr[j]].0;
                                let m = absolute_maturity - t;
                                if if anchors { absolute_maturity > now && absolute_maturity < end } else { m > cursor && m < dt } {
                                    future.push(if anchors { absolute_maturity } else { m });
                                }
                            }
                        }
                    }
                    // v4: a head that waits only for storage resumes at the arrival of the next
                    // hole of its destination (event boundary of the loop).
                    if holes_event {
                        for &i in inc {
                            let c = &s.cells[i];
                            let p = position[i];
                            if c.road_busy(anchors) || p >= c.queue.len() || p >= ready[i].len()
                                || (if anchors { c.queue[p].target > now } else { ready[i][p] > cursor }) {
                                continue;
                            }
                            let a = c.queue[p];
                            if let Some(j) = self.qim_dest(ext, &a) {
                                if mat_ptr[j] < start_holes[j] && space[j] + QIM_SPACE_EPS < a.mass * self.qim_footprint(ext, a.tag) {
                                    let absolute_maturity = s.cells[j].holes[mat_ptr[j]].0;
                                    let m = absolute_maturity - t;
                                    if if anchors { absolute_maturity > now && absolute_maturity < end } else { m > cursor && m < dt } {
                                        future.push(if anchors { absolute_maturity } else { m });
                                    }
                                }
                            }
                        }
                    }
                    let send: BTreeMap<usize, f64> = beta.keys().map(|&i| (i, if i >= n { receive[i - n] } else { send_of(i) })).collect();
                    let rec: BTreeMap<usize, f64> = beta
                        .values()
                        .flat_map(|b| b.keys().filter(|&&j| j < n).map(|&j| (j, if free[j] > 1e-13 { receive[j] } else { 0. })))
                        .collect();
                    let rates: BTreeMap<usize, f64> = if causal {
                        let mut q = match causal_road_rates {
                            Some(q) => q,
                            None => self.qim_causal_road_rates(&s.cells, inc, &receive, &free, &send_of, anchors)?,
                        };
                        for &j in srcs {
                            if !s.cells[j].source_busy(anchors) || free[j] <= 1e-13 { continue; }
                            let used = sum(q.iter().filter(|(key, _)| **key < n && s.cells[**key].debt_to == j).map(|(_, &r)| r));
                            let residual = qim_causal_residual(receive[j], used);
                            if residual > 0. { q.insert(n + j, residual); }
                        }
                        q
                    } else if beta.is_empty() {
                        BTreeMap::new()
                    } else {
                        self.rates_w(&beta, &send, &rec, &|k| if k >= n { self.groups[k - n][5] } else { self.groups[k][5] })?.into_iter().filter(|(_, r)| *r > 0.).collect()
                    };
                    if settle {
                        let mut paid = false;
                        for (&i, &rate) in &rates {
                            if i >= n {
                                let cell = &mut s.cells[i - n];
                                if now + cell.src_debt / rate == now {
                                    cell.src_debt = 0.;
                                    paid = true;
                                }
                            } else {
                                let cell = &mut s.cells[i];
                                if now + cell.debt / rate == now {
                                    cell.debt = 0.;
                                    cell.debt_to = usize::MAX;
                                    paid = true;
                                }
                            }
                        }
                        if paid { continue; }
                        break;
                    }
                    if anchors {
                        // Missing positive allocation is a genuine pause, including preemption
                        // and an exhausted receiving budget. Inert cuts preserve equal-rate epochs.
                        for &i in inc {
                            let c = &mut s.cells[i];
                            qim_anchor_rate(&mut c.debt_epoch, &mut c.debt, now, rates.get(&i).copied().unwrap_or(0.))?;
                        }
                        for &j in srcs {
                            let c = &mut s.cells[j];
                            qim_anchor_rate(&mut c.src_debt_epoch, &mut c.src_debt, now, rates.get(&(n+j)).copied().unwrap_or(0.))?;
                        }
                    }
                    if rates.is_empty() {
                        match future.iter().copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.min(x)))) {
                            Some(x) => {
                                if anchors { anchor_now = x; cursor = x - t; } else { cursor = x; }
                                continue;
                            }
                            None => break,
                        }
                    }
                    let dr: BTreeMap<usize, f64> = rec
                        .keys()
                        .map(|&j| (j, sum(rates.iter().map(|(&i, &r)| beta[&i].get(&j).copied().unwrap_or(0.) * r))))
                        .collect();
                    let mut h = if anchors { end - now } else { dt - cursor };
                    let mut anchor_next = end;
                    for &x in future.iter() {
                        let remaining = if anchors { x - now } else { x - cursor };
                        if remaining > 0. && remaining < h {
                            h = remaining;
                            if anchors { anchor_next = x; }
                        }
                    }
                    let mut binding: Option<usize> = None;
                    for (&i, &r) in &rates {
                        let deadline = if anchors {
                            let epoch = if i >= n { s.cells[i-n].src_debt_epoch } else { s.cells[i].debt_epoch };
                            Some(epoch.ok_or_else(|| arithmetic("QIM allocated inactive service epoch"))?.deadline)
                        } else { None };
                        let limit = if let Some(deadline) = deadline { (deadline - now).max(0.) }
                            else { (if i >= n { s.cells[i - n].src_debt } else { s.cells[i].debt }) / r };
                        if limit < h {
                            h = limit;
                            binding = Some(i);
                            if let Some(deadline) = deadline { anchor_next = deadline; }
                        }
                    }
                    for (&j, &r) in &dr {
                        if r > 0. {
                            let limit = free[j] / r;
                            if limit < h {
                                h = limit;
                                binding = None;
                                if anchors { anchor_next = now + limit; }
                            }
                        }
                    }
                    if !(h > 0.) && binding.is_none() {
                        return Err(arithmetic(&format!("QIM nonpositive event duration at t={t}, cursor={cursor}, h={h}")));
                    }
                    let h = h.max(0.);
                    for (&j, &r) in &dr {
                        free[j] = (free[j] - r * h).max(0.);
                    }
                    if source_event {
                        for (&j, &r) in &dr {
                            if r > 0. && h > 0. {
                                if fast_sparse && use_ev[j].is_empty() {
                                    dirty_use_ev.push(j);
                                }
                                use_ev[j].push((cursor, cursor + h, r));
                            }
                        }
                    }
                    for (&i, &r) in &rates {
                        if anchors {
                            if i >= n {
                                let c = &mut s.cells[i-n];
                                qim_anchor_settle(&mut c.src_debt_epoch, &mut c.src_debt, anchor_next);
                            } else {
                                let c = &mut s.cells[i];
                                if qim_anchor_settle(&mut c.debt_epoch, &mut c.debt, anchor_next) {
                                    c.debt_to = usize::MAX;
                                }
                            }
                            continue;
                        }
                        if i >= n {
                            let c = &mut s.cells[i - n];
                            let left = c.src_debt - r * h;
                            // Use the old service rate and the same absolute-time association
                            // as event emission. Completion can round to this boundary even
                            // when subtracting r*h leaves a positive representational residue.
                            let due = s.clock_events && t + (cursor + c.src_debt / r) <= t + (cursor + h);
                            let paid = if s.clock_events { due } else { binding == Some(i) || left <= 1e-14 * c.src_debt.max(1.) };
                            c.src_debt = if paid { 0. } else { left };
                            continue;
                        }
                        let c = &mut s.cells[i];
                        let left = c.debt - r * h;
                        let due = s.clock_events && t + (cursor + c.debt / r) <= t + (cursor + h);
                        let paid = if s.clock_events { due } else { binding == Some(i) || left <= 1e-14 * c.debt.max(1.) };
                        if paid {
                            c.debt = 0.;
                            c.debt_to = usize::MAX;
                        } else {
                            c.debt = left;
                        }
                    }
                    if anchors {
                        anchor_now = anchor_next;
                        cursor = anchor_now - t;
                    } else { cursor += h; }
                    if if anchors { anchor_now >= end } else { cursor >= dt } {
                        break;
                    }
                }
                stats.node_iterations += iterations;
                stats.node_iteration_max = stats.node_iteration_max.max(iterations);
            }
        }
        for inc in self.incoming.iter() {
            if whole {
                break;
            }
            let mut cursor = 0.0f64;
            let mut iterations = 0u64;
            while cursor < dt {
                iterations += 1;
                if iterations > 4_000_000 {
                    return Err(budget("QIM node event bound (4e6) exceeded"));
                }
                let mut heads: BTreeMap<usize, f64> = BTreeMap::new();
                let mut future: Vec<f64> = Vec::new();
                let mut beta: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                let mut beta_space: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                for &i in inc {
                    let c = &s.cells[i];
                    let p = position[i];
                    if p >= c.queue.len() || p >= ready[i].len() {
                        continue;
                    }
                    let r = ready[i][p];
                    if r > cursor {
                        if r < dt {
                            future.push(r);
                        }
                        continue;
                    }
                    let a = &c.queue[p];
                    let j = self.qim_dest(ext, a).unwrap_or(n);
                    heads.insert(i, a.mass - c.credit);
                    beta.insert(i, BTreeMap::from([(j, 1.0)]));
                    beta_space.insert(i, BTreeMap::from([(j, self.qim_footprint(ext, a.tag))]));
                }
                let send: BTreeMap<usize, f64> = heads.keys().map(|&i| (i, send_of(i))).collect();
                let rec: BTreeMap<usize, f64> = beta
                    .values()
                    .flat_map(|b| {
                        b.keys().filter(|&&j| j < n).map(|&j| {
                            (j, if free[j] > 1e-13 && space[j] > 1e-13 { receive[j] } else { 0. })
                        })
                    })
                    .collect();
                let q = self.rates(&beta, &send, &rec)?;
                let rates: BTreeMap<usize, f64> = q.into_iter().filter(|(_, r)| *r > 0.).collect();
                if rates.is_empty() {
                    if future.is_empty() {
                        break;
                    }
                    cursor = future.into_iter().fold(f64::INFINITY, f64::min);
                    continue;
                }
                let dr: BTreeMap<usize, f64> = rec
                    .keys()
                    .map(|&j| (j, sum(rates.iter().map(|(&i, &r)| beta[&i].get(&j).copied().unwrap_or(0.) * r))))
                    .collect();
                let sr: BTreeMap<usize, f64> = rec
                    .keys()
                    .map(|&j| (j, sum(rates.iter().map(|(&i, &r)| beta_space[&i].get(&j).copied().unwrap_or(0.) * r))))
                    .collect();
                let mut h = dt - cursor;
                for &x in &future {
                    let remaining = x - cursor;
                    if remaining > 0. && remaining < h {
                        h = remaining;
                    }
                }
                let mut binding: Option<usize> = None;
                for (&i, &r) in &rates {
                    let limit = heads[&i] / r;
                    if limit < h {
                        h = limit;
                        binding = Some(i);
                    }
                }
                for (&j, &r) in &dr {
                    if r > 0. {
                        let limit = free[j] / r;
                        if limit < h {
                            h = limit;
                            binding = None;
                        }
                    }
                }
                for (&j, &r) in &sr {
                    if r > 0. {
                        let limit = space[j] / r;
                        if limit < h {
                            h = limit;
                            binding = None;
                        }
                    }
                }
                if !(h > 0.) && binding.is_none() {
                    return Err(arithmetic(&format!(
                        "QIM nonpositive event duration at t={t}, cursor={cursor}, h={h}, heads={heads:?}"
                    )));
                }
                let h = h.max(0.);
                let start_time = t + cursor;
                let end_time = t + cursor + h;
                for (&j, &r) in &dr {
                    free[j] = (free[j] - r * h).max(0.);
                }
                for (&j, &r) in &sr {
                    space[j] = (space[j] - r * h).max(0.);
                }
                for (&i, &rate) in &rates {
                    let c = &mut s.cells[i];
                    if c.head_start.is_none() {
                        c.head_start = Some(start_time);
                    }
                    let remaining = heads[&i];
                    let served = rate * h;
                    let complete = binding == Some(i) || remaining - served <= 1e-14 * remaining.max(1.);
                    if !complete {
                        c.credit += served;
                        continue;
                    }
                    let mut a = c.queue[position[i]];
                    let ready_i = ready[i][position[i]];
                    let svc_start = c.head_start.take().unwrap_or(start_time);
                    let svc_mid = (svc_start - t + (cursor + h)) / 2.;
                    c.credit = 0.;
                    c.head_claim = false;
                    position[i] += 1;
                    let k = self.qim_class(ext, &a);
                    s.ledger[k][3] += a.mass * (svc_mid - ready_i).max(0.);
                    let mid_abs = t + svc_mid;
                    c.counters[1] += a.mass;
                    c.counters[3] += a.mass * mid_abs;
                    if waves {
                        // The released space travels upstream at the backward wave speed.
                        c.holes.push_back((end_time + self.groups[i][0] / wave_speed, a.mass * self.qim_footprint(ext, a.tag)));
                    }
                    let j = self.qim_dest(ext, &a);
                    emit(QimEvent { atom: a, from: i as u32, to: j.map(|x| x as u32), start: svc_start, end: end_time });
                    if let Some(j) = j {
                        s.ledger[k][4] += a.mass * (end - mid_abs);
                        hold += a.mass * (end - mid_abs);
                        let mark = if bulk {
                            // qim-road-v2: the motion of this step is defined on [0, dt]; a service
                            // that started in an earlier step has a negative midpoint, and sampling
                            // the characteristic there extrapolates it backward. Use the midpoint of
                            // the part of the service that lies inside this step.
                            let local = ((svc_start - t).max(0.) + cursor + h) / 2.;
                            let m = &motions[i].0;
                            let rate_k = self.classes[k][8] + m.hazards[&k];
                            let p0 = m.initial[&k];
                            let lat = if rate_k == 0. { p0 } else { p0 + (self.classes[k][8] / rate_k - p0) * (-(-rate_k * local).exp_m1()) };
                            (m.sample(local).1, lat)
                        } else {
                            // Leaves at free speed unless it waited at the stop line. qim-road-v2:
                            // compare with the absolute ready time (`target`), so that an atom that
                            // became ready in an earlier step is not treated as just arrived.
                            let waited = svc_start - a.target > 2.0;
                            (if waited { 0. } else { self.qim_free_speed(i, k) }, self.classes[k][7])
                        };
                        a.offset += 1;
                        a.enter = end_time;
                        incoming[j].push((a, mark));
                        stats.transfers += 1;
                    } else {
                        sink += a.mass;
                        s.ledger[k][1] += a.mass;
                        exit1 += a.mass * mid_abs;
                        stats.sinks += 1;
                    }
                }
                cursor += h;
            }
            stats.node_iterations += iterations;
            stats.node_iteration_max = stats.node_iteration_max.max(iterations);
        }
        // Waiting delay of every atom not served this step, and removal of served heads.
        if fast_sparse {
            for &i in dirty_ready.iter() {
                let c = &mut s.cells[i];
                let p = position[i];
                for (idx, a) in c.queue.iter().enumerate().take(ready[i].len()).skip(p) {
                    let r = ready[i][idx];
                    let k = self.qim_class(ext, a);
                    s.ledger[k][3] += a.mass * (dt - r).max(0.);
                }
                if p > 0 {
                    cg_scratch.invalidate_occ_f64(i);
                }
                c.queue.drain(..p);
                if c.queue.is_empty() {
                    c.speed = 0.;
                    c.latent = [None; 3];
                    c.credit = 0.;
                    c.head_start = None;
                    c.head_claim = false;
                }
            }
        } else {
            for i in 0..n {
                let c = &mut s.cells[i];
                let p = position[i];
                // Unready suffix has infinite ready offset. Its finite wait increment is exactly +0.
                for (idx, a) in c.queue.iter().enumerate().take(ready[i].len()).skip(p) {
                    let r = ready[i][idx];
                    let k = self.qim_class(ext, a);
                    s.ledger[k][3] += a.mass * (dt - r).max(0.);
                }
                c.queue.drain(..p);
                if c.queue.is_empty() {
                    c.speed = 0.;
                    c.latent = [None; 3];
                    c.credit = 0.;
                    c.head_start = None;
                    c.head_claim = false;
                }
            }
        }
        // v4 event-time source admission: the passage convention applied to each cell's source
        // queue on the receiving rate the node left unused. Node service keeps its priority inside
        // the step: a source atom may use only the residual rate (receive minus the node service
        // into the cell) and only storage that no node crossing of this step needs later (the
        // suffix minimum of the cell's storage profile, including hole arrivals). It enters at the
        // earliest time that is not before its release, at which its source approach owes no
        // service and the storage condition holds; the source approach then owes one vehicle.
        if source_event {
            let src_len = if fast_sparse { active_sources.len() } else { n };
            for src_idx in 0..src_len {
                let i = if fast_sparse { active_sources[src_idx] } else { src_idx };
                if s.cells[i].pending.is_empty() && !(s.cells[i].source_busy(anchors)) {
                    continue;
                }
                if joined && s.up_node[i] != usize::MAX {
                    for a in &s.cells[i].pending {
                        let b = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                        stats.repeat_blocked |= b != 0.;
                        let kc = self.qim_class(ext, a);
                        s.ledger[kc][2] += a.mass * (dt - b);
                        source_wait += a.mass * (dt - b);
                    }
                    continue;
                }
                if settle {
                    // A cell with no upstream node has its independent FIFO source.
                    // Positive traversal prevents any just-admitted atom from exiting now.
                    if !s.cells[i].source_busy(anchors) && qim_causal_residual(receive[i], 0.) > 0. {
                        if let Some(a0) = s.cells[i].pending.front().copied() {
                            let release = if admit_offer { a0.target } else { a0.birth };
                            let fp = a0.mass * self.qim_footprint(ext, a0.tag);
                            if release <= t && space[i] + QIM_SPACE_EPS >= fp {
                                if cycle_guard::would_violate(self, s, ext, None, i, &a0, position, incoming, cg_scratch) {
                                    cycle_guard::note_hold(s, None, i, t);
                                } else {
                                    let mut a = s.cells[i].pending.pop_front().unwrap();
                                    cycle_guard::on_source_admit(self, s, ext, i, &a, t, cg_scratch);
                                    let kc = self.qim_class(ext, &a);
                                    a.enter = t;
                                    space[i] = (space[i] - fp).max(0.);
                                    s.cells[i].src_debt = a.mass;
                                    if anchors {
                                        s.cells[i].src_debt_epoch = Some(QimServiceEpoch::new(t, a.mass, 0.)?);
                                    }
                                    if fast_sparse && incoming[i].is_empty() {
                                        dirty_incoming.push(i);
                                    }
                                    incoming[i].push((a, (self.classes[kc][11], self.classes[kc][7])));
                                    stats.admissions += 1;
                                }
                            }
                        }
                    }
                    continue;
                }
                let uses = &mut use_ev[i];
                uses.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut segs: Vec<(f64, f64, f64)> = Vec::new();
                let mut x0 = 0f64;
                for &(a, b, r) in uses.iter() {
                    if a > x0 + if s.clock_events { 0. } else { 1e-15 } {
                        segs.push((x0, a, receive[i]));
                    }
                    segs.push((a.max(x0), b, (receive[i] - r).max(0.)));
                    x0 = x0.max(b);
                }
                if x0 < dt {
                    segs.push((x0, dt, receive[i]));
                }
                let mut ev: Vec<(f64, f64)> = cross_in[i].iter().map(|&(tt, fp)| (tt, -fp)).collect();
                if holes_event {
                    let h = &s.cells[i].holes;
                    for k in 0..start_holes[i] {
                        let rel = h[k].0 - t;
                        if if s.clock_events { h[k].0 > end } else { rel > dt + 1e-9 } {
                            break;
                        }
                        ev.push((rel.max(0.), h[k].1));
                    }
                }
                ev.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
                let mut bt: Vec<f64> = vec![0.];
                let mut bp: Vec<f64> = vec![space_start[i]];
                for (tt, d) in ev {
                    let last = *bp.last().unwrap();
                    bt.push(tt.max(*bt.last().unwrap()));
                    bp.push(last + d);
                }
                let mut sm = bp.clone();
                for k in (0..sm.len().saturating_sub(1)).rev() {
                    sm[k] = sm[k].min(sm[k + 1]);
                }
                let mut d = s.cells[i].src_debt;
                let mut source_epoch = s.cells[i].src_debt_epoch;
                let mut tau = 0f64;
                let mut anchor_tau = t;
                let mut used = 0f64;
                let mut stalled = false;
                loop {
                    if if anchors { source_epoch.is_some() } else { d > 0. } {
                        if anchors {
                            match qim_pay_anchors(&segs, &mut source_epoch, anchor_tau, t)? {
                                Some(absolute) => { anchor_tau = absolute; tau = absolute - t; d = 0.; }
                                None => {
                                    d = source_epoch.map_or(0., |e| e.remaining(end));
                                    stalled = true;
                                    break;
                                }
                            }
                        } else {
                            match if s.clock_events { qim_pay_clock(&segs,d,tau,t) } else { qim_pay(&segs,d,tau) } {
                                (Some(tp), _) => {
                                    tau = tp.min(dt);
                                    d = 0.;
                                }
                                (None, left) => {
                                    d = left;
                                    stalled = true;
                                    break;
                                }
                            }
                        }
                    }
                    let Some(a) = s.cells[i].pending.front().copied() else { break };
                    let b = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                    let need = used + a.mass * self.qim_footprint(ext, a.tag);
                    let ta = tau.max(b);
                    let anchor_ta = anchor_tau.max((if admit_offer { a.target } else { a.birth }).max(t));
                    if if anchors { anchor_ta >= end } else if s.clock_events { t + ta >= end } else { ta > dt - 1e-12 } {
                        break;
                    }
                    let mut k = bt.partition_point(|&x| if s.clock_events { t+x <= t+ta } else { x <= ta + 1e-12 }).saturating_sub(1);
                    let tm = if sm[k] + QIM_SPACE_EPS >= need {
                        Some(ta)
                    } else {
                        loop {
                            k += 1;
                            if k >= bt.len() {
                                break None;
                            }
                            if sm[k] + QIM_SPACE_EPS >= need {
                                break Some(bt[k].max(ta));
                            }
                        }
                    };
                    let Some(tm) = tm else { break };
                    let anchor_tm = if tm == ta { anchor_ta } else { t + tm };
                    let eligible = if anchors {
                        anchor_tm < end && segs.iter().any(|&(a,b,r)| t+a <= anchor_tm && anchor_tm < t+b && qim_causal_residual(r,0.) > 0.)
                    } else if s.clock_events {
                        t + tm < end && segs.iter().any(|&(a,b,r)| a <= tm && tm < b && qim_causal_residual(r,0.) > 0.)
                    } else { tm <= dt - 1e-12 && qim_left_after(&segs,tm) > 1e-13 };
                    if !eligible {
                        break;
                    }
                    if cycle_guard::would_violate(self, s, ext, None, i, &a, position, incoming, cg_scratch) {
                        cycle_guard::note_hold(s, None, i, anchor_tm);
                        break;
                    }
                    let mut a = s.cells[i].pending.pop_front().unwrap();
                    cycle_guard::on_source_admit(self, s, ext, i, &a, anchor_tm, cg_scratch);
                    if let Some(cap) = q16_step_capture.as_mut() {
                        if q16_causal::cycle_pos(i).is_some() {
                            let ev_t = if anchors { anchor_tm } else { t + tm };
                            cap.push_event(
                                ev_t,
                                usize::MAX,
                                q16_causal::RawQ16EventKind::SourceAdmit {
                                    to: i,
                                    atom_id: a.id,
                                    tag: a.tag,
                                    offset: a.offset,
                                    fp_m: a.mass * self.qim_footprint(ext, a.tag),
                                },
                            );
                        }
                    }
                    let kc = self.qim_class(ext, &a);
                    s.ledger[kc][2] += a.mass * (tm - b);
                    source_wait += a.mass * (tm - b);
                    used = need;
                    a.enter = if anchors { anchor_tm } else { t + tm };
                    if fast_sparse && incoming[i].is_empty() {
                        dirty_incoming.push(i);
                    }
                    incoming[i].push((a, (self.classes[kc][11], self.classes[kc][7])));
                    stats.admissions += 1;
                    d = a.mass;
                    tau = tm;
                    if anchors {
                        anchor_tau = anchor_tm;
                        source_epoch = Some(QimServiceEpoch::new(anchor_tm, a.mass, 0.)?);
                    }
                }
                if !stalled && (if anchors { source_epoch.is_some() } else { d > 0. }) {
                    if anchors {
                        qim_pay_anchors(&segs, &mut source_epoch, anchor_tau, t)?;
                        d = source_epoch.map_or(0., |e| e.remaining(end));
                    } else {
                        d = if s.clock_events { qim_pay_clock(&segs,d,tau,t).1 } else { qim_pay(&segs,d,tau).1 };
                    }
                }
                for a in &s.cells[i].pending {
                    let b = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                    let kc = self.qim_class(ext, a);
                    s.ledger[kc][2] += a.mass * (dt - b);
                    source_wait += a.mass * (dt - b);
                }
                s.cells[i].src_debt = if !s.clock_events && d <= 1e-14 { 0. } else { d };
                if anchors { s.cells[i].src_debt_epoch = source_epoch; }
            }
        }
        // Source admission at the end of the step, indivisible, FIFO, with credit (v3 and the
        // legacy `source=step` mode).
        for i in 0..n {
            if source_event {
                break;
            }
            while let Some(a) = s.cells[i].pending.front().copied() {
                let fp = self.qim_footprint(ext, a.tag);
                if whole {
                    if !s.cells[i].pending_claim {
                        let need_space = a.mass * fp;
                        if space[i] + QIM_SPACE_EPS < need_space {
                            break;
                        }
                        if cycle_guard::would_violate(self, s, ext, None, i, &a, position, incoming, cg_scratch) {
                            cycle_guard::note_hold(s, None, i, end);
                            break;
                        }
                        space[i] = (space[i] - need_space).max(0.);
                        s.cells[i].pending_claim = true;
                    }
                    let c = &mut s.cells[i];
                    let need = a.mass - c.pending_credit;
                    let possible = free[i].max(0.);
                    if possible + 1e-14 >= need {
                        free[i] = (free[i] - need).max(0.);
                        c.pending_credit = 0.;
                        c.pending_claim = false;
                        let mut a = c.pending.pop_front().unwrap();
                        a.enter = end;
                        cycle_guard::on_source_admit(self, s, ext, i, &a, end, cg_scratch);
                        let k = self.qim_class(ext, &a);
                        incoming[i].push((a, (self.classes[k][11], self.classes[k][7])));
                        stats.admissions += 1;
                        continue;
                    }
                    c.pending_credit += possible;
                    free[i] = (free[i] - possible).max(0.);
                    break;
                }
                let possible = if free[i] > 0. && space[i] > 0. { free[i].min(space[i] / fp) } else { 0. };
                let c = &mut s.cells[i];
                let need = a.mass - c.pending_credit;
                if possible + 1e-14 >= need {
                    free[i] = (free[i] - need).max(0.);
                    space[i] = (space[i] - need * fp).max(0.);
                    c.pending_credit = 0.;
                    let mut a = c.pending.pop_front().unwrap();
                    a.enter = end;
                    let k = self.qim_class(ext, &a);
                    incoming[i].push((a, (self.classes[k][11], self.classes[k][7])));
                    stats.admissions += 1;
                } else {
                    c.pending_credit += possible;
                    free[i] = (free[i] - possible).max(0.);
                    space[i] = (space[i] - possible * fp).max(0.);
                    break;
                }
            }
        }
        // Receiving: same common-bulk projection of speed and latent moments.
        if fast_sparse {
            dirty_incoming.sort_unstable();
            dirty_incoming.dedup();
            for &i in dirty_incoming.iter() {
                if incoming[i].is_empty() {
                    continue;
                }
                incoming[i].sort_by(|x, y| x.0.enter.total_cmp(&y.0.enter));
                cg_scratch.invalidate_occ_f64(i);
                let mut last = s.cells[i].queue.back().map(|a| a.target).unwrap_or(f64::NEG_INFINITY);
                let mut added = 0.;
                for (mut a, m) in incoming[i].drain(..) {
                    let k = self.qim_class(ext, &a);
                    let free = if let Some(marks) = &mut s.adaptive_free {
                        let passage = self.qim_free_passage(i, k, m.0)?;
                        if marks.insert(a.id, [m.0, passage.elapsed_s, passage.exit_speed_m_s]).is_some() {
                            return Err(val("duplicate active adaptive passage mark"));
                        }
                        if a.offset == 0 {
                            s.adaptive_entries.push((a.id, i as u32, a.enter));
                        }
                        passage.elapsed_s
                    } else { self.qim_traversal(i, k, m.0)? };
                    let tt = (a.enter + free).max(last);
                    a.target = tt;
                    last = tt;
                    added += a.mass;
                    s.cells[i].queue.push_back(a);
                }
                s.cells[i].counters[0] += added;
                s.cells[i].counters[2] += added * end;
            }
            for (j, v) in [0., sink, 0., exit1, source_wait, hold, 0.].into_iter().enumerate() {
                s.totals[j] += v;
            }
            *cell_stamp = cell_stamp.wrapping_add(1);
            if *cell_stamp == 0 {
                cell_seen.fill(0);
                *cell_stamp = 1;
            }
            let cstamp = *cell_stamp;
            let mut on_road = 0usize;
            let mut pending_n = 0usize;
            for &i in active_cells.iter().chain(dirty_incoming.iter()) {
                if cell_seen[i] == cstamp {
                    continue;
                }
                cell_seen[i] = cstamp;
                let c = &mut s.cells[i];
                if anchors {
                    c.settle_anchors(end);
                }
                on_road += c.queue.len();
                pending_n += c.pending.len();
            }
            s.t = end;
            stats.atoms_on_road = on_road;
            stats.atoms_pending = pending_n;
            if s.cycle_guard_causal {
                scratch.cg_scratch.finish_step(&mut s.cg_seq);
            }
            return Ok(stats);
        }
        for i in 0..n {
            if incoming[i].is_empty() {
                continue;
            }
            if !bulk {
                // qim-road-v1: an atom enters the downstream lane group at the instant its
                // service completed (`enter`), not at the end of the step. Each lane group is
                // fed by one node whose events are processed in time order, and admissions
                // carry the step end, so `rows` is already ordered by `enter`; the stable sort
                // only guards that invariant.
                incoming[i].sort_by(|x, y| x.0.enter.total_cmp(&y.0.enter));
                cg_scratch.invalidate_occ_f64(i);
                let mut last = s.cells[i].queue.back().map(|a| a.target).unwrap_or(f64::NEG_INFINITY);
                let mut added = 0.;
                for (mut a, m) in incoming[i].drain(..) {
                    let k = self.qim_class(ext, &a);
                    let free = if let Some(marks) = &mut s.adaptive_free {
                        let passage = self.qim_free_passage(i, k, m.0)?;
                        if marks.insert(a.id, [m.0, passage.elapsed_s, passage.exit_speed_m_s]).is_some() {
                            return Err(val("duplicate active adaptive passage mark"));
                        }
                        if a.offset == 0 {
                            s.adaptive_entries.push((a.id, i as u32, a.enter));
                        }
                        passage.elapsed_s
                    } else { self.qim_traversal(i, k, m.0)? };
                    let tt = (a.enter + free).max(last);
                    a.target = tt;
                    last = tt;
                    added += a.mass;
                    s.cells[i].queue.push_back(a);
                }
                s.cells[i].counters[0] += added;
                s.cells[i].counters[2] += added * end;
                continue;
            }
            let c = &mut s.cells[i];
            let old = sum(c.queue.iter().map(|a| a.mass));
            let weighted_speed = sum(incoming[i].iter().map(|(a, m)| a.mass * m.0));
            let mut byclass: BTreeMap<usize, ClassMoments> = BTreeMap::new();
            for a in &c.queue {
                let k = self.qim_class(ext, a);
                byclass.entry(k).or_default().add(a.mass, c.latent[k].unwrap_or(self.classes[k][7]));
            }
            for (a, m) in incoming[i].iter() {
                let k = self.qim_class(ext, a);
                byclass.entry(k).or_default().add(a.mass, m.1);
            }
            let added = sum(incoming[i].iter().map(|(a, _)| a.mass));
            if added == 0. {
                incoming[i].clear();
                continue;
            }
            c.speed = (old * c.speed + weighted_speed) / (old + added);
            c.latent = [None; 3];
            for (k, v) in byclass {
                c.latent[k] = Some(v.mean());
            }
            let target = c.x + self.groups[i][0];
            for (mut a, _) in incoming[i].drain(..) {
                a.target = target;
                c.queue.push_back(a);
            }
            c.counters[0] += added;
            c.counters[2] += added * end;
        }
        for (j, v) in [0., sink, 0., exit1, source_wait, hold, 0.].into_iter().enumerate() {
            s.totals[j] += v;
        }
        if anchors {
            for c in &mut s.cells { c.settle_anchors(end); }
        }
        s.t = end;
        stats.atoms_on_road = s.cells.iter().map(|c| c.queue.len()).sum();
        stats.atoms_pending = s.cells.iter().map(|c| c.pending.len()).sum();
        Ok(stats)
    }

    /// Cells upstream of `cell` on the registered routes, up to `hops` links: (cell, hops,
    /// distance in m from the upstream end of `cell` to the downstream end of that cell).
    pub(crate) fn qim_upstream_cells(&self, cell: usize, hops: usize) -> Vec<(usize, usize, f64)> {
        let mut best: BTreeMap<usize, (usize, f64)> = BTreeMap::new();
        for p in &self.paths {
            if let Some(pos) = p.iter().position(|&c| c == cell) {
                let mut dist = 0.;
                for k in 1..=hops.min(pos) {
                    let c = p[pos - k];
                    let e = best.entry(c).or_insert((k, dist));
                    if k < e.0 {
                        *e = (k, dist);
                    }
                    dist += self.groups[c][0];
                }
            }
        }
        best.into_iter().map(|(c, (k, d))| (c, k, d)).collect()
    }
    /// (occupied m, atoms, atoms ready at the stop line) of cell i; diagnostics only.
    pub(crate) fn qim_cell_load(&self, s: &QimRoadState, i: usize) -> (f64, usize, usize) {
        let ext_arc = s.extra_routes.clone();
        let c = &s.cells[i];
        let occ = sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(&ext_arc, a.tag)));
        let ready = c.queue.iter().take_while(|a| a.target <= s.t + if s.clock_events { 0. } else { 1e-9 }).count();
        (occ, c.queue.len(), ready)
    }
    pub(crate) fn qim_cell_storage(&self, i: usize) -> f64 {
        self.groups[i][4]
    }
    /// Diagnostics: footprint (m) of the holes of cell `i` that are still travelling to its
    /// upstream end at the current time (kinematic-wave law; zero for the other laws).
    pub(crate) fn qim_cell_holes(&self, s: &QimRoadState, i: usize) -> f64 {
        sum(s.cells[i].holes.iter().filter(|h| h.0 > s.t + if s.clock_events { 0. } else { 1e-9 }).map(|h| h.1))
    }
    /// Diagnostics: cells that are the first cell of at least one registered route (where
    /// source admission happens), so that a bottleneck can be placed on a through link.
    pub(crate) fn qim_origin_cells(&self) -> Vec<bool> {
        let mut o = vec![false; self.groups.len()];
        for p in &self.paths {
            if let Some(&c) = p.first() {
                o[c] = true;
            }
        }
        o
    }

    /// Diagnostic census of stopped/full cells (no effect on the transition).
    pub(crate) fn qim_jam_census(&self, s: &QimRoadState) -> serde_json::Value {
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        let (mut nonempty, mut stopped, mut stopped_none_ready, mut gap_below_min) = (0usize, 0usize, 0usize, 0usize);
        let mut atoms_in_stopped = 0usize;
        let mut worst: Vec<(usize, usize, f64, f64)> = Vec::new();
        for (i, c) in s.cells.iter().enumerate() {
            if c.queue.is_empty() {
                continue;
            }
            nonempty += 1;
            let total = c.queue.len() as f64;
            let storage = self.groups[i][4] * s.scale;
            let occupied: f64 = c.queue.iter().map(|a| a.mass * self.classes[self.qim_class(ext, a)][6]).sum();
            let gap = (storage - occupied) / total;
            if gap < self.classes[0][4] {
                gap_below_min += 1;
            }
            let blocked = if s.law == QimLaw::V03Bulk {
                c.speed == 0.
            } else {
                c.queue.front().map_or(false, |a| a.target < s.t - 60.) && occupied / storage > 0.9
            };
            if blocked {
                stopped += 1;
                atoms_in_stopped += c.queue.len();
                let ready_front = if s.law == QimLaw::V03Bulk {
                    c.queue.front().map_or(false, |a| a.target - c.x <= 1e-10)
                } else {
                    c.queue.front().map_or(false, |a| a.target <= s.t)
                };
                if !ready_front {
                    stopped_none_ready += 1;
                }
                worst.push((i, c.queue.len(), occupied / storage, c.queue.front().map_or(0., |a| if s.law == QimLaw::V03Bulk { a.target - c.x } else { a.target - s.t })));
            }
        }
        worst.sort_by(|a, b| b.1.cmp(&a.1));
        worst.truncate(8);
        serde_json::json!({"t": s.t, "nonempty_cells": nonempty, "stopped_cells": stopped,
            "stopped_cells_without_ready_head": stopped_none_ready, "cells_gap_below_min_gap": gap_below_min,
            "atoms_in_stopped_cells": atoms_in_stopped,
            "largest_stopped": worst.iter().map(|w| serde_json::json!({"cell":w.0,"atoms":w.1,"occupancy":w.2,"head_distance_m":w.3})).collect::<Vec<_>>()})
    }

    /// Stuck-state census (G0), no effect on the transition. For every ready queue head
    /// that is destined to a cell and does not hold a whole-footprint claim, compare the
    /// residual physical space of that cell (storage minus the footprints of the atoms on
    /// it and of the holes still travelling upstream; claims and reservations excluded)
    /// with the head's footprint. A head that would fit physically is held back only by
    /// storage that other vehicles hold in advance (reservation-blocked, an artefact of the
    /// admission rule); a head that does not fit is physically blocked. Physically blocked
    /// heads form a functional wait-for graph (one next cell per head); its cycles are
    /// physical gridlocks. The census describes a state; whether the state is permanent is
    /// decided by the caller (no crossing for a declared time).
    pub(crate) fn qim_stuck_census(&self, s: &QimRoadState) -> serde_json::Value {
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        let n = self.groups.len();
        let whole = s.admission == QimAdmission::WholeFootprint;
        let mut occ = vec![0f64; n];
        let mut holes = vec![0f64; n];
        let mut held = vec![0f64; n];
        for (i, c) in s.cells.iter().enumerate() {
            occ[i] = sum(c.queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)));
            holes[i] = sum(c.holes.iter().filter(|h| h.0 > s.t + if s.clock_events { 0. } else { 1e-9 }).map(|h| h.1));
        }
        for (i, c) in s.cells.iter().enumerate() {
            if let Some(a) = c.queue.front() {
                if let Some(j) = self.qim_dest(ext, a) {
                    let fp = self.qim_footprint(ext, a.tag);
                    held[j] += if whole { if c.head_claim { a.mass * fp } else { 0. } } else { c.credit * fp };
                }
            }
            if let Some(a) = c.pending.front() {
                let fp = self.qim_footprint(ext, a.tag);
                held[i] += if whole { if c.pending_claim { a.mass * fp } else { 0. } } else { c.pending_credit * fp };
            }
        }
        let mut wait: Vec<Option<usize>> = vec![None; n];
        let (mut physical, mut reservation, mut claimed, mut partial) = (0usize, 0usize, 0usize, 0usize);
        let mut examples = Vec::new();
        for (i, c) in s.cells.iter().enumerate() {
            let Some(a) = c.queue.front() else { continue };
            let ready = if s.law == QimLaw::V03Bulk { a.target - c.x <= 1e-10 } else { a.target <= s.t + if s.clock_events { 0. } else { 1e-9 } };
            if !ready {
                continue;
            }
            let Some(j) = self.qim_dest(ext, a) else { continue };
            if whole && (c.head_claim || c.road_busy(s.clock_anchors)) {
                claimed += 1;
                continue;
            }
            if c.credit > 0. {
                partial += 1;
            }
            let fp = a.mass * self.qim_footprint(ext, a.tag);
            let phys = self.qim_storage(s, j) - occ[j] - holes[j];
            if phys + QIM_SPACE_EPS >= fp {
                reservation += 1;
                if examples.len() < 8 {
                    examples.push(serde_json::json!({"cell": i, "next": j, "footprint_m": fp, "physical_free_m": phys,
                        "held_m": held[j], "credit": c.credit}));
                }
            } else {
                physical += 1;
                wait[i] = Some(j);
            }
        }
        let mut color = vec![0u8; n];
        let mut cycles: Vec<Vec<usize>> = Vec::new();
        for start in 0..n {
            if color[start] != 0 || wait[start].is_none() {
                continue;
            }
            let mut path = Vec::new();
            let mut x = start;
            loop {
                if color[x] == 1 {
                    let pos = path.iter().position(|&y| y == x).unwrap_or(0);
                    cycles.push(path[pos..].to_vec());
                    break;
                }
                if color[x] == 2 {
                    break;
                }
                color[x] = 1;
                path.push(x);
                match wait[x] {
                    Some(y) => x = y,
                    None => break,
                }
            }
            for &y in &path {
                color[y] = 2;
            }
        }
        let cells_in_cycles: usize = cycles.iter().map(|c| c.len()).sum();
        serde_json::json!({"t": s.t, "admission": s.admission.id(), "law": s.law.id(),
            "heads_waiting_physical": physical, "heads_waiting_reservation": reservation,
            "heads_claimed_in_service": claimed, "heads_partly_served_unclaimed": partial,
            "physical_gridlock_cycles": cycles.len(), "cells_in_physical_cycles": cells_in_cycles,
            "cycles": cycles.iter().take(8).collect::<Vec<_>>(), "reservation_examples": examples,
            "held_total_m": sum(held.iter().copied())})
    }

    /// Structural and conservation checks of a QIM road state (O(atoms)).
    pub(crate) fn qim_check(&self, s: &QimRoadState) -> CoreResult<()> {
        if s.clock_anchors && (!s.clock_events || !s.source_causal || !s.t.is_finite() || s.t < 0.) {
            return Err(val("QIM anchor clock state configuration or time"));
        }
        if s.cells.len() != self.groups.len() || s.ledger.len() != self.classes.len() {
            return Err(val("QIM state schema"));
        }
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        let n = self.groups.len();
        let whole = s.admission == QimAdmission::WholeFootprint;
        let mut claims = vec![0f64; n];
        for (i, c) in s.cells.iter().enumerate() {
            if (c.head_claim || c.pending_claim) && !whole {
                return Err(val("QIM claim under the legacy admission rule"));
            }
            if c.head_claim {
                let a = c.queue.front().ok_or_else(|| val("QIM head claim without head"))?;
                let j = self.qim_dest(ext, a).ok_or_else(|| val("QIM head claim toward the sink"))?;
                claims[j] += a.mass * self.qim_footprint(ext, a.tag);
            }
            if c.pending_claim {
                let a = c.pending.front().ok_or_else(|| val("QIM source claim without pending atom"))?;
                claims[i] += a.mass * self.qim_footprint(ext, a.tag);
            }
            if whole {
                if c.credit > 0. && !c.head_claim && c.queue.front().map_or(false, |a| self.qim_dest(ext, a).is_some()) {
                    return Err(val("QIM partly served head without claim"));
                }
                if c.pending_credit > 0. && !c.pending_claim {
                    return Err(val("QIM partly admitted source without claim"));
                }
            }
            if s.law != QimLaw::KinematicWave && !c.holes.is_empty() {
                return Err(val("QIM holes outside the kinematic-wave law"));
            }
            if s.clock_anchors {
                for (epoch, cached) in [(c.debt_epoch, c.debt), (c.src_debt_epoch, c.src_debt)] {
                    if !(match epoch { Some(e) => e.valid_at(s.t, cached), None => cached == 0. }) {
                        return Err(val("QIM service epoch is inconsistent with its cached debt"));
                    }
                }
                if if c.debt_epoch.is_some() { c.debt_to > n } else { c.debt_to != usize::MAX } {
                    return Err(val("QIM service epoch destination is inconsistent"));
                }
            } else if c.debt_epoch.is_some() || c.src_debt_epoch.is_some() {
                return Err(val("QIM service epoch outside anchor mode"));
            }
            if !(c.src_debt >= 0. && c.src_debt < 1. + 1e-9) || (!whole && c.src_debt != 0.) || !c.share.is_finite() || c.share.abs() > 1e6
                || !c.src_share.is_finite() || c.src_share.abs() > 1e6 || (!s.source_weighted && c.src_share != 0.)
            {
                return Err(val("QIM source debt or storage entitlement out of range"));
            }
            if !(c.debt >= 0. && c.debt < 1. + 1e-9) || (c.debt > 0. && c.debt_to > n) || (!whole && c.debt != 0.) {
                return Err(val("QIM approach debt out of range"));
            }
            if whole && (c.credit != 0. || c.head_claim) {
                return Err(val("QIM passage convention keeps no head credit"));
            }
        }
        let mut stored = vec![0f64; self.classes.len()];
        for (i, c) in s.cells.iter().enumerate() {
            let mut last = f64::NEG_INFINITY;
            let mut occupied = 0.;
            for a in &c.queue {
                if a.target < last - 1e-10 {
                    return Err(val("QIM FIFO target order"));
                }
                last = a.target;
                if self.qim_path_ext(ext, a.tag).get(a.offset as usize) != Some(&i) {
                    return Err(val("QIM route suffix mismatch"));
                }
                occupied += a.mass * self.qim_footprint(ext, a.tag);
                stored[self.qim_class(ext, a)] += a.mass;
            }
            for a in &c.pending {
                if a.offset != 0 || self.qim_path_ext(ext, a.tag)[0] != i {
                    return Err(val("QIM pending route mismatch"));
                }
                stored[self.qim_class(ext, a)] += a.mass;
            }
            let mut previous = f64::NEG_INFINITY;
            let mut holes = 0.;
            for h in &c.holes {
                if !(h.0 >= previous && h.1 > 0. && h.1.is_finite()) {
                    return Err(val("QIM hole order"));
                }
                previous = h.0;
                if h.0 > s.t + if s.clock_events { 0. } else { 1e-9 } {
                    holes += h.1;
                }
            }
            let storage = self.qim_storage(s, i);
            let held = if whole { occupied + holes + claims[i] } else { occupied };
            if held > storage * (1. + 1e-9) + 1e-9 {
                return Err(val("QIM cell storage exceeded"));
            }
            if !(c.credit >= 0. && c.credit < 1. + 1e-9 && c.pending_credit >= 0. && c.pending_credit < 1. + 1e-9) {
                return Err(val("QIM credit out of range"));
            }
            if !(c.speed.is_finite() && c.speed >= 0. && c.x.is_finite())
                || c.latent.iter().flatten().any(|&p| !(p >= -1e-12 && p <= 1. + 1e-12)) {
                return Err(val("QIM bulk kinematic state out of range"));
            }
        }
        for (k, l) in s.ledger.iter().enumerate() {
            if (l[0] - l[1] - stored[k]).abs() > 1e-9 * l[0].max(1.) {
                return Err(arithmetic("QIM class mass ledger"));
            }
        }
        Ok(())
    }
}

/// v4 hole maturity: storage released by the holes of a cell present at the step start that
/// arrive at the upstream end by `until` (absolute time); `ptr` counts the released holes.
fn qim_mature_until(h: &VecDeque<(f64, f64)>, start: usize, ptr: &mut usize, until: f64, clock_events: bool) -> f64 {
    let mut add = 0.;
    while *ptr < start && h[*ptr].0 <= until + if clock_events { 0. } else { 1e-9 } {
        add += h[*ptr].1;
        *ptr += 1;
    }
    add
}

/// v4 event-time sources: time at which a service debt `d` (veh) starting at `from` is paid by
/// the piecewise-constant residual rate `segs` [(start, end, rate)], or the debt left at the end.
fn qim_pay(segs: &[(f64, f64, f64)], mut d: f64, from: f64) -> (Option<f64>, f64) {
    for &(a, b, r) in segs {
        if b <= from || !(r > 0.) {
            continue;
        }
        let s0 = a.max(from);
        let cap = r * (b - s0);
        if cap + 1e-14 >= d {
            return (Some(s0 + d / r), 0.);
        }
        d -= cap;
    }
    (None, d)
}

/// Same source-service rule in represented absolute clock time. Keep the old
/// rate on each segment; completion at a right endpoint is settled by the next
/// zero-duration call, never by an artificial positive time increment.
/// Persistent source service. Segment boundaries with unchanged represented rate
/// do not materialize the residual or move the epoch. Completion returns its stored
/// absolute deadline, including when that deadline is the segment's right endpoint.
fn qim_pay_anchors(
    segs: &[(f64, f64, f64)], epoch: &mut Option<QimServiceEpoch>, from: f64, t: f64,
) -> CoreResult<Option<f64>> {
    for &(a, b, rate) in segs {
        let stop = t + b;
        if stop <= from { continue; }
        let start = (t + a).max(from);
        let Some(old) = *epoch else { return Ok(None) };
        if old.due(start) {
            *epoch = None;
            return Ok(Some(old.deadline));
        }
        let updated = old.with_rate(start, rate)?;
        if updated.due(stop) {
            *epoch = None;
            return Ok(Some(updated.deadline));
        }
        *epoch = Some(updated);
    }
    Ok(None)
}

fn qim_pay_clock(segs: &[(f64,f64,f64)], mut d:f64, from:f64, t:f64) -> (Option<f64>,f64) {
    for &(a,b,r) in segs {
        if b <= from || !(r > 0.) { continue; }
        let start=a.max(from);
        let finish=start+d/r;
        if t+finish <= t+b { return (Some(finish),0.); }
        d=(d-r*(b-start)).max(0.);
    }
    (None,d)
}

/// v4 event-time sources: residual service left after `from`.
fn qim_left_after(segs: &[(f64, f64, f64)], from: f64) -> f64 {
    sum(segs.iter().filter(|x| x.1 > from).map(|&(a, b, r)| r * (b - a.max(from))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traversal_cache_road_state_events_discarded_preview_and_cold_clone_parity() {
        fn run(previews: bool, clear_midway: bool, warm: bool) -> (Vec<String>, Vec<String>) {
            traversal_cache::clear_for_test();
            let road = V1Road::new_shared_routes(
                "traversal-cache-native-parity".into(), 0.25,
                vec![
                    vec![100.,10.,1.3,1.3,100.,1.],
                    vec![125.,9.,0.8,0.8,100.,1.],
                    vec![90.,8.,1.1,1.1,100.,1.],
                ],
                vec![None;3], vec![vec![0,1,2]], vec![(0,0),(0,1)],
                vec![car_class(),truck_class()], vec![vec![0],vec![1],vec![2]],
                vec![], 10_000_000, Some(10_000_000), true,
            ).unwrap();
            if warm {
                for cell in 0..3 {
                    for class in 0..2 {
                        for speed in [0.,8.,9.,10.] {
                            road.qim_traversal(cell,class,speed).unwrap();
                        }
                    }
                }
            }
            let mut cfg = nodewait_config(true);
            cfg.clock_events = true;
            cfg.clock_anchors = true;
            let mut state = road.qim_blank_config(0.125,&cfg).unwrap();
            let mut states = Vec::new();
            let mut events = Vec::new();
            for step in 0..480 {
                if clear_midway && step == 80 {
                    // Modeled state is retained, while execution-only cache is cold.
                    // No cache is copied by the same Clone used by previews.
                    state = state.clone();
                    traversal_cache::clear_for_test();
                }
                let offers = if step < 12 {
                    vec![QimAtom {
                        id:step, tag:step % 2, offset:0, mass:1.,
                        birth:state.t, target:state.t, enter:state.t,
                    }]
                } else { vec![] };
                road.qim_step(&mut state,0.,offers,
                    &mut |event| events.push(format!("{event:?}"))).unwrap();
                if previews {
                    let mut discarded = state.clone();
                    road.qim_step(&mut discarded,0.25,vec![],&mut |_|{}).unwrap();
                    // This preview may populate the cache, but cannot publish
                    // physical counters, road state or observer events.
                    drop(discarded);
                }
                road.qim_step(&mut state,0.25,vec![],
                    &mut |event| events.push(format!("{event:?}"))).unwrap();
                road.qim_check(&state).unwrap();
                states.push(format!("{state:?}"));
            }
            assert_eq!(state.ledger.iter().map(|x| x[1]).sum::<f64>(),12.);
            (states,events)
        }
        let control = traversal_cache::without_cache(|| run(false,false,false));
        let cold = run(true,true,false);
        let warm = run(true,false,true);
        assert!(!control.1.is_empty());
        assert_eq!(cold,control,"cold cache/clone or rejected preview changed modeled fields");
        assert_eq!(warm,control,"warm cache changed modeled fields or event order");
    }

    /// The atom motion is bit-identical to the original packet motion for the same
    /// class masses, independent of the packet partition.
    #[test]
    fn qim_motion_matches_original_motion_bits() {
        let groups = vec![vec![200.0, 14.0, 1.1, 1.1, 400.0, 3.0], vec![150.0, 13.0, 1.1, 1.1, 300.0, 3.0]];
        let classes = vec![
            vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0],
            vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 10.0, 1.0, 0.2, 0.3, 10.0, 0.0, 10.0],
        ];
        let road = V1Road::new_shared_routes(
            "qim-test".into(), 10.0, groups, vec![None, None], vec![vec![0, 1]], vec![(0, 0), (0, 1)],
            classes, vec![vec![0], vec![1]], vec![], 1000, Some(1000), true,
        ).unwrap();
        for (cars, trucks, speed) in [(3usize, 0usize, 0.0), (5, 2, 7.5), (1, 1, 13.0), (17, 4, 2.25)] {
            let mut qc = QimCell::blank();
            qc.speed = speed;
            qc.latent = [Some(0.7), Some(0.4), None];
            let mut parts = Vec::new();
            for k in 0..cars + trucks {
                let tag = if k < cars { 0 } else { 1 };
                qc.queue.push_back(QimAtom { id: k as u32, tag, offset: 0, mass: 1.0, birth: 0.0, target: 50.0, enter: 0.0 });
                parts.push(Part { tag: tag as usize, offset: 0, mass: 1.0, birth: 0.0, a: PackedTime(PackedTime::NONE), b: PackedTime(PackedTime::NONE) });
            }
            // Original packets with an arbitrary partition of the same rows.
            let split = parts.len() / 2;
            let p1 = Packet { target: 50.0, parts: PacketParts::Mixed(Arc::new(parts[..split].to_vec())) };
            let p2 = Packet { target: 50.0, parts: PacketParts::Mixed(Arc::new(parts[split..].to_vec())) };
            let mut v = [0.; 8];
            v[7] = speed;
            let mut latent = BTreeMap::new();
            latent.insert(0usize, 0.7);
            latent.insert(1usize, 0.4);
            let cell = Cell { v, packets: [p1, p2].into_iter().filter(|p| !p.parts.is_empty()).collect(), latent };
            for factor in [1.0, 0.0] {
                let a = road.motion(0, &cell, 10.0, factor).unwrap();
                let b = road.qim_motion(0, &qc, 10.0, factor).unwrap();
                assert_eq!(a.dx.to_bits(), b.dx.to_bits());
                assert_eq!(a.speed.to_bits(), b.speed.to_bits());
                assert_eq!(a.target.to_bits(), b.target.to_bits());
                assert_eq!(a.tau.to_bits(), b.tau.to_bits());
                for d in [0.0, 1.0, 17.5, a.dx * 0.5] {
                    assert_eq!(a.passage(d).unwrap().to_bits(), b.passage(d).unwrap().to_bits());
                }
            }
        }
    }

    fn line_road(n_cells: usize, signals: bool) -> V1Road {
        let groups: Vec<Vec<f64>> = (0..n_cells).map(|_| vec![100.0, 14.0, 1.1, 1.1, 200.0, 3.0]).collect();
        let classes = vec![vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]];
        let sig = (0..n_cells).map(|i| if signals && i == 0 { Some((60.0, 30.0, 0.0)) } else { None }).collect();
        V1Road::new_shared_routes(
            "qim-line".into(), 10.0, groups, sig, vec![(0..n_cells).collect()], vec![(0, 0)], classes,
            (0..n_cells).map(|i| vec![i]).collect(), vec![], 100000, Some(100000), true,
        ).unwrap()
    }

    /// Braided corridor: k stages, each with two parallel cells (a_j, b_j) between
    /// nodes; 2^k routes choose a or b at every stage. Every node is a merge and a
    /// diverge with mixed-destination heads. Returns (road, number of routes).
    fn braided_road(k: usize, intervals: bool) -> (V1Road, usize) {
        braided_road_len(k, intervals, 300.0)
    }
    fn braided_road_len(k: usize, intervals: bool, len: f64) -> (V1Road, usize) {
        // cell 0 = source cell, cells 1..=2k = a_1,b_1,...,a_k,b_k, cell 2k+1 = exit.
        let n = 2 * k + 2;
        let groups: Vec<Vec<f64>> = (0..n).map(|_| vec![len, 14.0, 1.1, 1.1, 2.0 * len, 3.0]).collect();
        let classes = vec![vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]];
        let mut paths = Vec::new();
        for mask in 0..(1usize << k) {
            let mut p = vec![0usize];
            for j in 0..k {
                p.push(1 + 2 * j + ((mask >> j) & 1));
            }
            p.push(n - 1);
            paths.push(p);
        }
        let routes: Vec<(usize, usize)> = (0..paths.len()).map(|r| (r, 0)).collect();
        let mut incoming = vec![vec![0usize]];
        for j in 1..k {
            incoming.push(vec![1 + 2 * (j - 1), 2 + 2 * (j - 1)]);
        }
        incoming.push(vec![1 + 2 * (k - 1), 2 + 2 * (k - 1)]);
        incoming.push(vec![n - 1]);
        let r = routes.len();
        (
            V1Road::new_shared_routes(
                "qim-braid".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
                50_000_000, Some(50_000_000), intervals,
            )
            .unwrap(),
            r,
        )
    }

    /// Minimal discriminating case for the E8 multiplicity: identical physics with and
    /// without inherited entry intervals. Packets and node events grow with the number
    /// of upstream service boundaries only when intervals are preserved, while the
    /// physical mass trajectory is the same to rounding. Run with --nocapture.
    #[test]
    fn braided_corridor_interval_inheritance_multiplies_packets_not_mass() {
        let k = 5;
        let mut report = Vec::new();
        for intervals in [true, false] {
            let (road, nroutes) = braided_road(k, intervals);
            let mut s = road.blank(0.0);
            let mut rows = Vec::new();
            for step in 0..90 {
                let t = s.t;
                // 0.5 veh/s total offered, split evenly over the 2^k routes.
                let offers: Vec<Offer> = if step < 60 {
                    (0..nroutes).map(|r| { let m = 5.0 / nroutes as f64; (r, m, m * t, None, None) }).collect()
                } else { vec![] };
                let (next, events) = road.step_state(&s, 10.0, offers, None).unwrap();
                let packets: usize = next.cells.iter().map(|c| c.packets.len()).sum();
                let parts: usize = next.cells.iter().flat_map(|c| &c.packets).map(|p| p.parts.len()).sum();
                let mass = sum(next.cells.iter().flat_map(|c| &c.packets).flat_map(|p| p.parts.iter().map(|x| x.mass)));

                rows.push((next.t, packets, parts, events.len(), mass));
                s = next;
            }
            report.push(rows);
        }
        let (on, off) = (&report[0], &report[1]);
        let mut max_mass_diff = 0f64;
        for (a, b) in on.iter().zip(off) {
            max_mass_diff = max_mass_diff.max((a.4 - b.4).abs());
        }
        let peak_on = on.iter().map(|r| r.1).max().unwrap();
        let peak_off = off.iter().map(|r| r.1).max().unwrap();
        let ev_on: usize = on.iter().map(|r| r.3).sum();
        let ev_off: usize = off.iter().map(|r| r.3).sum();
        println!("QIM_BRAID k={k} peak_packets intervals={peak_on} no_intervals={peak_off} events {ev_on} vs {ev_off} max_mass_diff={max_mass_diff:e}");
        for (a, b) in on.iter().zip(off).step_by(5) {
            println!("QIM_BRAID t={} packets {} vs {} parts {} vs {} mass {:.6} vs {:.6}", a.0, a.1, b.1, a.2, b.2, a.4, b.4);
        }
        // Same physics up to the event-order rounding of the exact interval sweep.
        assert!(max_mass_diff < 1e-2, "mass trajectories must agree");
        assert!(ev_on > 0 && ev_off > 0, "network must flow in this discriminating case");
        assert!(peak_on > 2 * peak_off && ev_on > ev_off, "interval inheritance multiplies packets and events");
    }

    /// Original V03 bulk link law, unchanged code: a single 120 m cell (240 m lane
    /// space) fed from rest at 0.9 veh/s (< 1.1 veh/s capacity) stops before its first
    /// packet reaches the stop line and never discharges (absorbing jam), with or
    /// without inherited intervals. The QIM spatial-queue law on the same inputs
    /// discharges everything. Documents the B1/K02 defect at the production law.
    #[test]
    fn original_bulk_law_absorbing_jam_and_spatial_queue_discharge() {
        for intervals in [true, false] {
            let (road, nroutes) = braided_road_len(1, intervals, 120.0);
            let mut s = road.blank(0.0);
            let mut exited = 0usize;
            for step in 0..120 {
                let t = s.t;
                let offers: Vec<Offer> = if step < 6 {
                    (0..nroutes).map(|r| { let m = 9.0 / nroutes as f64; (r, m, m * t, None, None) }).collect()
                } else { vec![] };
                let (next, events) = road.step_state(&s, 10.0, offers, None).unwrap();
                exited += events.len();
                s = next;
            }
            let mass = sum(s.cells.iter().flat_map(|c| &c.packets).flat_map(|p| p.parts.iter().map(|x| x.mass)));
            println!("QIM_JAM intervals={intervals} after 1200 s: events={exited} mass_on_road={mass} cell0_speed={:e} cell0_x={} head_target={}",
                s.cells[0].v[7], s.cells[0].v[0], s.cells[0].packets[0].target);
            assert_eq!(exited, 0, "original bulk law never serves the jammed cell");
            assert!((mass - 54.0).abs() < 1e-9 || mass > 40.0);
        }
        let (road, nroutes) = braided_road_len(1, true, 120.0);
        let mut q = road.qim_blank_law(0.0, QimLaw::SpatialQueue);
        let (mut next_id, mut sinks) = (0u32, 0usize);
        let mut admitted = 0usize;
        for step in 0..120 {
            let t = q.t;
            let offers: Vec<QimAtom> = if step < 6 {
                (0..9).map(|k| { next_id += 1; QimAtom { id: next_id, tag: (k % nroutes) as u32, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect()
            } else { vec![] };
            let st = road.qim_step(&mut q, 10.0, offers, &mut |e| if e.to.is_none() { sinks += 1 }).unwrap();
            admitted += st.admissions;
            road.qim_check(&q).unwrap();
        }
        println!("QIM_JAM spatial-queue: offered={next_id} admitted={admitted} sinks={sinks}");
        assert_eq!(sinks, next_id as usize, "spatial-queue law discharges every atom");
    }

    /// Spatial-queue law: stop-line discharge never exceeds the send capacity and the
    /// minimum traversal equals the finite-response passage from rest.
    #[test]
    fn spatial_queue_capacity_and_traversal() {
        let road = line_road(2, false);
        let mut q = road.qim_blank_law(0.0, QimLaw::SpatialQueue);
        let mut exits: Vec<f64> = Vec::new();
        let mut id = 0u32;
        for step in 0..240 {
            let t = q.t;
            let offers: Vec<QimAtom> = if step < 30 { (0..3).map(|_| { id += 1; QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect() } else { vec![] };
            road.qim_step(&mut q, 10.0, offers, &mut |e| if e.to.is_none() { exits.push(e.end) }).unwrap();
        }
        assert_eq!(exits.len(), id as usize);
        // Sink discharge of the last cell: at most send*dt (+1 credit carry) per step.
        let mut per = std::collections::BTreeMap::<i64, usize>::new();
        for t in &exits { *per.entry(((t - 1e-9) / 10.0).floor() as i64).or_default() += 1; }
        assert!(per.values().all(|&c| c <= 12), "{per:?}");
        let tr = road.qim_traversal(0, 0, 0.0).unwrap();
        // From rest with accel 2 m/s^2 toward 10 m/s over 100 m: more than 100/10 s.
        assert!(tr > 10.0 && tr < 20.0, "traversal {tr}");
    }

    /// Writes randomized small-network cases and the Rust QIM spatial-queue event
    /// D/D/1 at the stop line: one cell with a fast entry (5 veh/s) and a slow exit
    /// (mu = 1.1 veh/s), 16 offers per 10 s step for 600 s. Every departure must equal the
    /// deterministic single-server recursion d_n = max(r_n, d_{n-1}) + 1/mu, where r_n is the
    /// admission instant (end of the offer step) plus the free traversal from rest. This is an
    /// analytic check derived from queueing theory, not from the implementation.
    #[test]
    fn spatial_queue_ddone_matches_lindley_recursion() {
        let groups = vec![vec![100.0, 14.0, 5.0, 1.1, 100000.0, 3.0]];
        let classes = vec![vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]];
        let road = V1Road::new_shared_routes(
            "qim-dd1".into(), 10.0, groups, vec![None], vec![vec![0]], vec![(0, 0)], classes,
            vec![vec![0]], vec![], 100000, Some(100000), true,
        ).unwrap();
        // Legacy (v2) server convention: d_n = max(r_n, d_{n-1}) + 1/mu. v3 passage convention
        // (Vickrey point queue): d_n = max(r_n, d_{n-1} + 1/mu), an isolated vehicle passes at r_n.
        // v4: with event-time sources the k-th atom offered at t enters at t + k/5 (passage
        // convention of the source approach at the cell's receiving rate 5 veh/s); with step
        // sources (v3) every atom offered at t enters at the step end t + 10.
        for (admission, source_event) in [(QimAdmission::FractionalV2, false), (QimAdmission::WholeFootprint, false), (QimAdmission::WholeFootprint, true)] {
            let mut cfgx = QimConfig::new(QimLaw::SpatialQueue);
            cfgx.admission = admission;
            cfgx.source_event = source_event;
            let mut q = road.qim_blank_config(0.0, &cfgx).unwrap();
            let (mu, per_step, steps_on) = (1.1f64, 16u32, 60usize);
            let tau = road.qim_traversal(0, 0, 0.0).unwrap();
            let mut exits: Vec<f64> = Vec::new();
            let mut ready: Vec<f64> = Vec::new();
            let mut id = 0u32;
            for step in 0..400 {
                let t = q.t;
                let offers: Vec<QimAtom> = if step < steps_on {
                    (0..per_step).map(|k| { id += 1; ready.push(if source_event { t + k as f64 / 5.0 + tau } else { t + 10.0 + tau }); QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect()
                } else { vec![] };
                road.qim_step(&mut q, 10.0, offers, &mut |e| if e.to.is_none() { exits.push(e.end) }).unwrap();
            }
            assert_eq!(exits.len(), ready.len());
            let mut d = f64::NEG_INFINITY;
            let mut worst = 0f64;
            let mut delay = 0f64;
            for (n, r) in ready.iter().enumerate() {
                d = if admission == QimAdmission::FractionalV2 { d.max(*r) + 1.0 / mu } else { r.max(d + 1.0 / mu) };
                worst = worst.max((exits[n] - d).abs());
                delay += exits[n] - r - if admission == QimAdmission::FractionalV2 { 1.0 / mu } else { 0. };
            }
            assert!(worst < 1e-6, "{} source_event={source_event}: max |QIM - recursion| = {worst} s", admission.id());
            let (lam, tt) = (1.6f64, 600.0f64);
            let fluid = (lam - mu) * tt * tt * lam / (2.0 * mu);
            assert!(delay > 0.9 * fluid && delay < 1.2 * fluid, "delay {delay} vs fluid {fluid}");
        }
    }

    /// streams for the independent Python reference (tools/research/qim_reference.py).
    /// Run explicitly: cargo test ... qim_export_reference_cases -- --ignored
    #[test]
    #[ignore]
    fn qim_export_reference_cases() {
        let path = std::env::var("QIM_REFERENCE_CASES").unwrap_or_else(|_| "/tmp/qim_reference_cases.json".into());
        // qim-road-v3: the rule and the law are chosen by the environment; the first 32 cases
        // are drawn exactly as in v2, so the legacy rule can be compared with v2 exports.
        let admission = match std::env::var("QIM_REFERENCE_ADMISSION").as_deref() {
            Ok("v2") => QimAdmission::FractionalV2,
            _ => QimAdmission::WholeFootprint,
        };
        let law = match std::env::var("QIM_REFERENCE_LAW").as_deref() {
            Ok("pq") => QimLaw::PointQueue,
            Ok("kw") => QimLaw::KinematicWave,
            _ => QimLaw::SpatialQueue,
        };
        let wave: f64 = std::env::var("QIM_REFERENCE_WAVE").ok().and_then(|x| x.parse().ok()).unwrap_or(QIM_DEFAULT_WAVE_SPEED);
        let rings = std::env::var("QIM_REFERENCE_RINGS").map(|x| x != "0").unwrap_or(true);
        let mut config = QimConfig::new(law);
        config.admission = admission;
        config.wave_speed = wave;
        // QIM_REFERENCE_V3: the v3 law (hole release at the step start, readiness-then-index
        // order, step-end sources), for the bitwise Python reference of v3.
        if std::env::var("QIM_REFERENCE_V3").is_ok() {
            config.holes_event = false;
            config.source_event = false;
            config.fair_merge = false;
        }
        let mut lcg = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |m: u64| { lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (lcg >> 33) % m };
        let mut cases = Vec::new();
        for case in 0..32u64 {
            // Cases 24..31 are congested: small storage, a slow exit and denser offers, so that
            // storage, receiving rates and partial source admission bind (review finding M3).
            let congested = case >= 24;
            let k = 1 + (case % 4) as usize;
            let n = 2 * k + 2;
            let len: Vec<f64> = (0..n).map(|_| 60.0 + 40.0 * next(8) as f64).collect();
            let groups: Vec<Vec<f64>> = (0..n).map(|i| {
                let lanes = 1.0 + next(2) as f64;
                let mut g = vec![len[i], 9.0 + next(8) as f64, 0.5 + 0.2 * next(5) as f64, 0.5 + 0.2 * next(5) as f64, lanes * len[i], 1.0 + next(3) as f64];
                if congested {
                    g[4] = 0.35 * g[4];
                    if i == n - 1 { g[3] = 0.15; }
                }
                g
            }).collect();
            let classes = vec![
                vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0],
                vec![8.0, 2.0, 1.0, 3.0, 2.0, 1.0, 12.0, 1.0, 0.2, 0.3, 10.0, 0.0, 12.0],
            ];
            let signals: Vec<Option<(f64, f64, f64)>> = (0..n).map(|i| if next(3) == 0 && i < n - 1 { Some((60.0, 30.0, 10.0 * next(6) as f64)) } else { None }).collect();
            let mut paths = Vec::new();
            for mask in 0..(1usize << k) {
                let mut p = vec![0usize];
                for j in 0..k { p.push(1 + 2 * j + ((mask >> j) & 1)); }
                p.push(n - 1);
                paths.push(p);
            }
            let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|r| [(r, 0), (r, 1)]).collect();
            let mut incoming = vec![vec![0usize]];
            for j in 1..k { incoming.push(vec![1 + 2 * (j - 1), 2 + 2 * (j - 1)]); }
            incoming.push(vec![1 + 2 * (k - 1), 2 + 2 * (k - 1)]);
            incoming.push(vec![n - 1]);
            let road = V1Road::new_shared_routes("qim-ref".into(), 10.0, groups.clone(), signals.clone(), paths.clone(), routes.clone(),
                classes.clone(), incoming.clone(), vec![], 1_000_000, Some(1_000_000), true).unwrap();
            let mut q = road.qim_blank_config(0.0, &config).unwrap();
            let mut offers_all = Vec::new();
            let mut events = Vec::new();
            let mut id = 0u32;
            let steps = if congested { 160 } else { 90 };
            for step in 0..steps {
                let t = q.t;
                let count = if step < (if congested { 60 } else { 40 }) { if congested { next(6) } else { next(4) } } else { 0 };
                let offers: Vec<QimAtom> = (0..count).map(|_| {
                    id += 1;
                    let tag = next(routes.len() as u64) as u32;
                    offers_all.push(serde_json::json!([t, id, tag]));
                    QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                }).collect();
                road.qim_step(&mut q, 10.0, offers, &mut |e| events.push(serde_json::json!([e.atom.id, e.from, e.to.map(|x| x as i64).unwrap_or(-1), e.start, e.end]))).unwrap();
                road.qim_check(&q).unwrap();
            }
            cases.push(serde_json::json!({"case": case, "dt": 10.0, "steps": steps, "groups": groups, "classes": classes, "signals": signals,
                "paths": paths, "routes": routes, "incoming": incoming, "offers": offers_all, "events": events,
                "admission": admission.id(), "law": law.id(), "wave_speed": wave}));
        }
        // qim-road-v3: 16 ring cases (cyclic spillback, multi-inflow competition, small
        // feeders with pending sources, cars and trucks), appended after the v2 cases.
        for case in 32..(if rings { 48u64 } else { 32 }) {
            let r = 2 + (case % 3) as usize;
            let classes = vec![car_class(), truck_class()];
            let ring_storage = 12.0 + 2.5 * next(8) as f64;
            let feeder_storage = 12.0 + 5.0 * next(4) as f64;
            let hops = 1 + next(r as u64) as usize;
            let len = 40.0 + 20.0 * next(4) as f64;
            let (road, nroutes) = ring_road(r, ring_storage, feeder_storage, len, hops, classes.clone());
            let mut q = road.qim_blank_config(0.0, &config).unwrap();
            let mut offers_all = Vec::new();
            let mut events = Vec::new();
            let mut id = 0u32;
            let steps = 300;
            for step in 0..steps {
                let t = q.t;
                let count = if step < 30 { next(4) } else { 0 };
                let offers: Vec<QimAtom> = (0..count).map(|_| {
                    id += 1;
                    let tag = next(nroutes as u64) as u32;
                    offers_all.push(serde_json::json!([t, id, tag]));
                    QimAtom { id, tag, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                }).collect();
                road.qim_step(&mut q, 10.0, offers, &mut |e| events.push(serde_json::json!([e.atom.id, e.from, e.to.map(|x| x as i64).unwrap_or(-1), e.start, e.end]))).unwrap();
                road.qim_check(&q).unwrap();
            }
            let n = 3 * r;
            let groups: Vec<Vec<f64>> = (0..n).map(|i| {
                let storage = if i < r { ring_storage } else if i < 2 * r { feeder_storage } else { 1e6 };
                vec![len, 14.0, 1.1, 1.1, storage, 1.0]
            }).collect();
            let mut paths = Vec::new();
            for k in 0..r { for d in 1..=hops { let mut p = vec![r + k]; for h in 0..d { p.push((k + h) % r); } p.push(2 * r + (k + d) % r); paths.push(p); } }
            let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..2usize).map(move |c| (p, c))).collect();
            let mut incoming = Vec::new();
            for k in 0..r { incoming.push(vec![(k + r - 1) % r, r + k]); }
            for k in 0..r { incoming.push(vec![2 * r + k]); }
            cases.push(serde_json::json!({"case": case, "dt": 10.0, "steps": steps, "groups": groups, "classes": classes, "signals": vec![serde_json::Value::Null; n],
                "paths": paths, "routes": routes, "incoming": incoming, "offers": offers_all, "events": events,
                "admission": admission.id(), "law": law.id(), "wave_speed": wave}));
        }
        std::fs::write(&path, serde_json::to_vec(&cases).unwrap()).unwrap();
        println!("QIM_REFERENCE_CASES {} cases written to {path}", cases.len());
    }

    /// Mass conservation, FIFO order and route suffixes on a signalized line with a
    /// steady inflow: every offered atom leaves exactly once and in FIFO order.
    #[test]
    fn qim_line_conserves_atoms_and_fifo() {
        let road = line_road(4, true);
        let mut s = road.qim_blank(0.0);
        let mut next = 0u32;
        let mut exits: Vec<(u32, f64)> = Vec::new();
        for step in 0..360 {
            let t = s.t;
            let offers: Vec<QimAtom> = if step < 120 {
                (0..2).map(|_| { next += 1; QimAtom { id: next, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect()
            } else { vec![] };
            road.qim_step(&mut s, 10.0, offers, &mut |e| if e.to.is_none() { exits.push((e.atom.id, e.end)) }).unwrap();
            road.qim_check(&s).unwrap();
        }
        assert_eq!(exits.len(), next as usize, "all atoms leave");
        for w in exits.windows(2) {
            assert!(w[0].0 < w[1].0 && w[0].1 <= w[1].1, "FIFO exit order");
        }
        assert_eq!(s.ledger[0][0], next as f64);
        assert_eq!(s.ledger[0][1], next as f64);
        let mut by_step = std::collections::BTreeMap::<i64, usize>::new();
        for (_, t) in &exits { *by_step.entry(((t - 1e-9) / 10.0).floor() as i64).or_default() += 1; }
        assert!(by_step.values().all(|&c| c <= 12), "send budget respected: {by_step:?}");
    }

    // ---------------------------------------------------------------------------------
    // G0: whole-footprint admission and the reservation-deadlock study (qim-road-v3).
    // ---------------------------------------------------------------------------------

    fn car_class() -> Vec<f64> {
        vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]
    }
    fn truck_class() -> Vec<f64> {
        vec![8.0, 2.0, 1.0, 3.0, 2.0, 1.0, 12.0, 1.0, 0.2, 0.3, 10.0, 0.0, 12.0]
    }

    /// Ring of r cells with one feeder and one exit per ring node. Cells: ring k = k
    /// (node k -> node k+1), feeder k = r + k (source -> node k), exit k = 2r + k (node k ->
    /// sink). Path (k, d): feeder k, d ring cells, exit at node k + d. Every route exists
    /// for every class; the tag of (path p, class c) is p * nclasses + c.
    fn ring_road(r: usize, ring_storage: f64, feeder_storage: f64, len: f64, hops: usize, classes: Vec<Vec<f64>>) -> (V1Road, usize) {
        let n = 3 * r;
        let groups: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                let storage = if i < r { ring_storage } else if i < 2 * r { feeder_storage } else { 1e6 };
                vec![len, 14.0, 1.1, 1.1, storage, 1.0]
            })
            .collect();
        let mut paths = Vec::new();
        for k in 0..r {
            for d in 1..=hops {
                let mut p = vec![r + k];
                for h in 0..d {
                    p.push((k + h) % r);
                }
                p.push(2 * r + (k + d) % r);
                paths.push(p);
            }
        }
        let nk = classes.len();
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..nk).map(move |c| (p, c))).collect();
        let mut incoming = Vec::new();
        for k in 0..r {
            incoming.push(vec![(k + r - 1) % r, r + k]);
        }
        for k in 0..r {
            incoming.push(vec![2 * r + k]);
        }
        let nroutes = routes.len();
        let road = V1Road::new_shared_routes(
            "qim-ring".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
            10_000_000, Some(10_000_000), true,
        )
        .unwrap();
        (road, nroutes)
    }

    /// Merge of `k` feeders into one cell of storage `storage` followed by an exit.
    fn merge_road(k: usize, storage: f64, classes: Vec<Vec<f64>>) -> (V1Road, usize) {
        let n = k + 2;
        let groups: Vec<Vec<f64>> = (0..n)
            .map(|i| vec![100.0, 14.0, 1.1, 1.1, if i == k { storage } else { 1e6 }, 1.0])
            .collect();
        let paths: Vec<Vec<usize>> = (0..k).map(|f| vec![f, k, k + 1]).collect();
        let nk = classes.len();
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..nk).map(move |c| (p, c))).collect();
        let incoming = vec![(0..k).collect::<Vec<_>>(), vec![k], vec![k + 1]];
        let nroutes = routes.len();
        let road = V1Road::new_shared_routes(
            "qim-merge".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
            10_000_000, Some(10_000_000), true,
        )
        .unwrap();
        (road, nroutes)
    }

    #[derive(Debug)]
    struct Outcome {
        offered: usize,
        exited: usize,
        stuck: bool,
        census: serde_json::Value,
        t: f64,
    }
    impl Outcome {
        /// "drained", "reservation-deadlock" (a held-back head that would fit physically),
        /// "physical-gridlock" (cycle of physically full cells) or "stuck-other".
        fn class(&self) -> &'static str {
            if !self.stuck {
                return "drained";
            }
            if self.census["heads_waiting_reservation"].as_u64().unwrap_or(0) > 0 {
                return "reservation-deadlock";
            }
            if self.census["physical_gridlock_cycles"].as_u64().unwrap_or(0) > 0 {
                return "physical-gridlock";
            }
            "stuck-other"
        }
    }

    /// Run `offers` (step, tag) and stop when the network is empty, or when no crossing and
    /// no admission happened for `quiet` seconds after the last offer (stuck).
    fn run_case(road: &V1Road, cfg: &QimConfig, offers: &[(usize, u32)], max_steps: usize, quiet: f64) -> Outcome {
        let mut q = road.qim_blank_config(0.0, cfg).unwrap();
        let last_offer = offers.iter().map(|o| o.0).max().unwrap_or(0);
        let (mut id, mut exited) = (0u32, 0usize);
        let mut last_event = 0.0f64;
        for step in 0..max_steps {
            let t = q.t;
            let os: Vec<QimAtom> = offers
                .iter()
                .filter(|o| o.0 == step)
                .map(|o| {
                    id += 1;
                    QimAtom { id, tag: o.1, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }
                })
                .collect();
            let mut moved = false;
            let st = road
                .qim_step(&mut q, 10.0, os, &mut |e| {
                    moved = true;
                    if e.to.is_none() {
                        exited += 1;
                    }
                })
                .unwrap();
            road.qim_check(&q).unwrap();
            if moved || st.admissions > 0 {
                last_event = q.t;
            }
            let remaining: usize = q.cells.iter().map(|c| c.queue.len() + c.pending.len()).sum();
            if step > last_offer && remaining == 0 {
                return Outcome { offered: offers.len(), exited, stuck: false, census: road.qim_stuck_census(&q), t: q.t };
            }
            if step > last_offer && q.t - last_event >= quiet {
                return Outcome { offered: offers.len(), exited, stuck: true, census: road.qim_stuck_census(&q), t: q.t };
            }
        }
        Outcome { offered: offers.len(), exited, stuck: true, census: road.qim_stuck_census(&q), t: q.t }
    }

    fn cfg(law: QimLaw, admission: QimAdmission) -> QimConfig {
        let mut c = QimConfig::new(law);
        c.admission = admission;
        c
    }

    /// G0 case 1 (multi-inflow competition, acyclic): two cars reach a merge at once and the
    /// merged cell stores 1.5 cars. The v2 rule serves both heads in proportion, the storage
    /// runs out at credit 0.75 each, the reserved 7.5 m locks the empty cell for ever. The
    /// whole-footprint rule lets one car claim 5 m and pass; the second follows after the
    /// first leaves the cell.
    #[test]
    fn g0_merge_small_storage_v2_deadlocks_whole_footprint_drains() {
        let (road, _) = merge_road(2, 7.5, vec![car_class()]);
        let offers = vec![(0, 0u32), (0, 1u32)];
        let v2 = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::FractionalV2), &offers, 400, 1800.);
        let v3 = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint), &offers, 400, 1800.);
        println!("G0_MERGE v2 {} {} | v3 {} {}", v2.class(), v2.census, v3.class(), v3.census);
        assert_eq!(v2.class(), "reservation-deadlock");
        assert_eq!(v2.exited, 0);
        assert_eq!(v3.class(), "drained");
        assert_eq!(v3.exited, 2);
    }

    /// G0 case 2 (existing occupants): the merged cell already holds vehicles, so its
    /// residual space, not its storage, decides admission. A cell of 30 m keeps five cars
    /// queued behind a slow exit, and two feeders deliver heads into the last 5 m. Both rules
    /// drain this acyclic case (the occupants leave), but the v2 rule holds fractions of the
    /// residual space in advance while the whole-footprint rule never holds a fraction.
    #[test]
    fn g0_existing_occupants_residual_space() {
        let classes = vec![car_class()];
        let n = 4;
        let groups: Vec<Vec<f64>> = vec![
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
            vec![100.0, 14.0, 1.1, 0.02, 30.0, 1.0],
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
        ];
        let paths = vec![vec![0, 2, 3], vec![1, 2, 3]];
        let routes = vec![(0, 0), (1, 0)];
        let incoming = vec![vec![0, 1], vec![2], vec![3]];
        let road = V1Road::new_shared_routes("qim-occupied".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming,
            vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let mut offers: Vec<(usize, u32)> = (0..5).map(|s| (s, 0u32)).collect();
        offers.extend([(12, 0u32), (12, 1u32), (13, 0), (13, 1)]);
        for admission in [QimAdmission::FractionalV2, QimAdmission::WholeFootprint] {
            let mut q = road.qim_blank_config(0.0, &cfg(QimLaw::SpatialQueue, admission)).unwrap();
            let mut id = 0u32;
            let mut max_partial_unclaimed = 0u64;
            let mut exited = 0usize;
            for step in 0..2000 {
                let t = q.t;
                let os: Vec<QimAtom> = offers.iter().filter(|o| o.0 == step).map(|o| { id += 1; QimAtom { id, tag: o.1, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect();
                road.qim_step(&mut q, 10.0, os, &mut |e| if e.to.is_none() { exited += 1 }).unwrap();
                road.qim_check(&q).unwrap();
                let c = road.qim_stuck_census(&q);
                max_partial_unclaimed = max_partial_unclaimed.max(c["heads_partly_served_unclaimed"].as_u64().unwrap());
            }
            println!("G0_OCCUPIED {} exited {exited} of {} max_partly_served_unclaimed {max_partial_unclaimed}", admission.id(), offers.len());
            assert_eq!(exited, offers.len(), "acyclic case drains under {}", admission.id());
            if admission == QimAdmission::WholeFootprint {
                assert_eq!(max_partial_unclaimed, 0, "no fraction of storage is held without a whole claim");
            }
        }
    }

    /// G0 case 3 (source admission with pending credit): the first cell of a route stores
    /// 1.5 cars; a source atom and a head from upstream compete for it. Under v2 the
    /// end-of-step source admission and the node service each hold a fraction and lock the
    /// empty cell; under the whole-footprint rule both pass in turn.
    #[test]
    fn g0_source_admission_and_pending_credit() {
        let classes = vec![car_class()];
        let n = 3;
        let groups: Vec<Vec<f64>> = vec![
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
            vec![100.0, 14.0, 1.1, 1.1, 7.5, 1.0],
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
        ];
        // route 0: upstream cell 0 -> cell 1 -> exit 2; route 1: source directly at cell 1.
        let paths = vec![vec![0, 1, 2], vec![1, 2]];
        let routes = vec![(0, 0), (1, 0)];
        let incoming = vec![vec![0], vec![1], vec![2]];
        let road = V1Road::new_shared_routes("qim-source".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming,
            vec![], 10_000_000, Some(10_000_000), true).unwrap();
        // Release the upstream car first so that its head reaches the stop line while the
        // source atom is pending at cell 1; offer the source atom in the same step.
        // Sequential FIFO source admission holds at most one partial source per cell, so in
        // this acyclic case the v2 rule is recorded, not asserted; the cyclic search below
        // covers sources with pending credit inside cycles.
        for delay in 0..6usize {
            for extra in 1..4usize {
                let mut offers = vec![(0, 0u32), (1, 0u32)];
                offers.extend((0..extra).map(|_| (delay, 1u32)));
                let v2 = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::FractionalV2), &offers, 600, 1800.);
                let v3 = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint), &offers, 600, 1800.);
                println!("G0_SOURCE delay {delay} sources {extra}: v2 {} (exited {}) | v3 {} (exited {})", v2.class(), v2.exited, v3.class(), v3.exited);
                assert_eq!(v3.class(), "drained");
                assert_eq!(v3.exited, offers.len());
            }
        }
    }

    fn lcg_next(state: &mut u64, m: u64) -> u64 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*state >> 33) % m
    }

    /// Randomized reachability search on ring networks (cyclic spillback, multi-inflow
    /// competition, sources, existing occupants, mixed footprints). Returns counts per
    /// outcome class for each rule, plus up to four examples of each non-drained class.
    /// Ring-search configuration. `QIM_G0_MODES` (e.g. "holes=step,source=step,merge=index")
    /// switches v4 transition modes off, for the decomposition of the search counts by mode.
    fn ring_cfg(law: QimLaw, admission: QimAdmission) -> QimConfig {
        let mut c = cfg(law, admission);
        if let Ok(m) = std::env::var("QIM_G0_MODES") {
            for item in m.split(',') {
                match item.trim() {
                    "holes=step" => c.holes_event = false,
                    "source=step" => c.source_event = false,
                    "merge=index" => c.fair_merge = false,
                    "" => {}
                    other => panic!("QIM_G0_MODES: unknown item {other}"),
                }
            }
        }
        c
    }

    fn g0_ring_search(seeds: u64) -> serde_json::Value {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut transitions: BTreeMap<String, usize> = BTreeMap::new();
        let mut examples: Vec<serde_json::Value> = Vec::new();
        for seed in 0..seeds {
            let mut st = 0x2545_f491_4f6c_dd1du64 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let r = 2 + lcg_next(&mut st, 3) as usize;
            let mixed = lcg_next(&mut st, 2) == 1;
            let classes = if mixed { vec![car_class(), truck_class()] } else { vec![car_class()] };
            let fpmax = if mixed { 12.0 } else { 5.0 };
            let ring_storage = fpmax + 2.5 * lcg_next(&mut st, 9) as f64;
            let feeder_storage = if lcg_next(&mut st, 2) == 0 { 1e6 } else { fpmax + 2.5 * lcg_next(&mut st, 6) as f64 };
            let hops = 1 + lcg_next(&mut st, r as u64) as usize;
            let len = 40.0 + 20.0 * lcg_next(&mut st, 4) as f64;
            let (road, nroutes) = ring_road(r, ring_storage, feeder_storage, len, hops, classes.clone());
            let on = 3 + lcg_next(&mut st, 30) as usize;
            let rate = 1 + lcg_next(&mut st, 4);
            let mut offers = Vec::new();
            for step in 0..on {
                for _ in 0..lcg_next(&mut st, rate + 1) {
                    offers.push((step, lcg_next(&mut st, nroutes as u64) as u32));
                }
            }
            if offers.is_empty() {
                continue;
            }
            let mut seen: BTreeMap<(u8, u8), &'static str> = BTreeMap::new();
            for admission in [QimAdmission::FractionalV2, QimAdmission::WholeFootprint] {
                for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                    let o = run_case(&road, &ring_cfg(law, admission), &offers, 4000, 1800.);
                    seen.insert((law.code(), (admission == QimAdmission::WholeFootprint) as u8), o.class());
                    let key = format!("{}|{}|{}", admission.id(), law.id(), o.class());
                    *counts.entry(key.clone()).or_default() += 1;
                    if o.class() != "drained" && examples.iter().filter(|e| e["key"] == key.as_str()).count() < 4 {
                        examples.push(serde_json::json!({"key": key, "seed": seed, "ring_cells": r, "mixed": mixed,
                            "ring_storage_m": ring_storage, "feeder_storage_m": feeder_storage, "hops": hops, "len_m": len,
                            "offered": o.offered, "exited": o.exited, "t": o.t, "census": o.census}));
                    }
                }
            }
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                let k = format!("{}|v2:{}->whole:{}", law.id(), seen[&(law.code(), 0)], seen[&(law.code(), 1)]);
                if seen[&(law.code(), 0)] == "drained" && seen[&(law.code(), 1)] != "drained" {
                    let o = run_case(&road, &ring_cfg(law, QimAdmission::WholeFootprint), &offers, 4000, 1800.);
                    examples.push(serde_json::json!({"key": k, "seed": seed, "ring_cells": r, "mixed": mixed,
                        "ring_storage_m": ring_storage, "feeder_storage_m": feeder_storage, "hops": hops, "len_m": len,
                        "offers": offers, "offered": o.offered, "exited": o.exited, "t": o.t, "census": o.census}));
                }
                *transitions.entry(k).or_default() += 1;
            }
        }
        serde_json::json!({"seeds": seeds, "counts": counts, "transitions": transitions, "examples": examples})
    }

    /// G0 acceptance on the randomized ring search: the whole-footprint rule never ends in
    /// a reservation deadlock (and never leaves a stuck state that is not a physical
    /// gridlock cycle); the v2 rule does, which shows that its deadlock is reachable on
    /// cyclic networks from states with occupants, not only on tiny storages.
    #[test]
    fn g0_ring_search_whole_footprint_has_no_reservation_deadlock() {
        let seeds: u64 = std::env::var("QIM_G0_SEEDS").ok().and_then(|x| x.parse().ok()).unwrap_or(300);
        let report = g0_ring_search(seeds);
        if let Ok(path) = std::env::var("QIM_G0_REPORT") {
            std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        }
        println!("G0_RING_SEARCH {}", report["counts"]);
        println!("G0_RING_TRANSITIONS {}", report["transitions"]);
        let counts = report["counts"].as_object().unwrap();
        for (k, v) in counts {
            if k.starts_with("whole-footprint") {
                assert!(k.ends_with("|drained") || k.ends_with("|physical-gridlock"), "whole-footprint outcome {k}: {v}");
            }
        }
        let v2_dead: u64 = counts.iter().filter(|(k, _)| k.starts_with("fractional-v2") && k.ends_with("reservation-deadlock")).map(|(_, v)| v.as_u64().unwrap()).sum();
        assert!(v2_dead > 0, "the legacy rule's deadlock is reachable in the search");
    }

    /// G0 with unequal node weights (multimodal round, item 6): the same randomized rings with the
    /// node-model weights of the ring approach and of the feeder drawn from {1, 2, 3, 4} per seed
    /// (groups[i][5]; equal weights reproduce the search above). Whole-footprint admission under
    /// both queue laws must end drained or in a physical gridlock cycle, never in a reservation
    /// deadlock; the counts are compared with the equal-weight rings on the same seeds and offers.
    #[test]
    fn g0_ring_search_unequal_weights_has_no_reservation_deadlock() {
        let seeds: u64 = std::env::var("QIM_G0_SEEDS").ok().and_then(|x| x.parse().ok()).unwrap_or(300);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut changed: BTreeMap<String, usize> = BTreeMap::new();
        for seed in 0..seeds {
            let mut st = 0x2545_f491_4f6c_dd1du64 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let r = 2 + lcg_next(&mut st, 3) as usize;
            let mixed = lcg_next(&mut st, 2) == 1;
            let classes = if mixed { vec![car_class(), truck_class()] } else { vec![car_class()] };
            let fpmax = if mixed { 12.0 } else { 5.0 };
            let ring_storage = fpmax + 2.5 * lcg_next(&mut st, 9) as f64;
            let feeder_storage = if lcg_next(&mut st, 2) == 0 { 1e6 } else { fpmax + 2.5 * lcg_next(&mut st, 6) as f64 };
            let hops = 1 + lcg_next(&mut st, r as u64) as usize;
            let len = 40.0 + 20.0 * lcg_next(&mut st, 4) as f64;
            let (w_ring, w_feed) = (1.0 + lcg_next(&mut st, 4) as f64, 1.0 + lcg_next(&mut st, 4) as f64);
            let (equal, nroutes) = ring_road(r, ring_storage, feeder_storage, len, hops, classes.clone());
            let (mut road, _) = ring_road(r, ring_storage, feeder_storage, len, hops, classes.clone());
            for i in 0..2 * r {
                road.groups[i][5] = if i < r { w_ring } else { w_feed };
            }
            let on = 3 + lcg_next(&mut st, 30) as usize;
            let rate = 1 + lcg_next(&mut st, 4);
            let mut offers = Vec::new();
            for step in 0..on {
                for _ in 0..lcg_next(&mut st, rate + 1) {
                    offers.push((step, lcg_next(&mut st, nroutes as u64) as u32));
                }
            }
            if offers.is_empty() {
                continue;
            }
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                let c = ring_cfg(law, QimAdmission::WholeFootprint);
                let a = run_case(&equal, &c, &offers, 4000, 1800.).class();
                let b = run_case(&road, &c, &offers, 4000, 1800.).class();
                let unequal = w_ring != w_feed;
                *counts.entry(format!("{}|{}|{}", law.id(), if unequal { "unequal" } else { "equal" }, b)).or_default() += 1;
                if a != b {
                    *changed.entry(format!("{}|{a}->{b}", law.id())).or_default() += 1;
                }
                assert!(b == "drained" || b == "physical-gridlock", "seed {seed} {}: weights {w_ring}:{w_feed} end in {b}", law.id());
            }
        }
        println!("G0_RING_UNEQUAL {}", serde_json::json!(counts));
        println!("G0_RING_UNEQUAL_CHANGED {}", serde_json::json!(changed));
    }

    /// Point queue: no storage, no spillback. A cell of 1 car storage accepts a burst of
    /// ten cars at its receiving rate and they queue vertically at its stop line.
    #[test]
    fn point_queue_has_no_spillback() {
        let (road, _) = merge_road(1, 5.0, vec![car_class()]);
        let offers: Vec<(usize, u32)> = (0..10).map(|_| (0usize, 0u32)).collect();
        let pq = run_case(&road, &cfg(QimLaw::PointQueue, QimAdmission::WholeFootprint), &offers, 400, 1800.);
        let sq = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint), &offers, 400, 1800.);
        assert_eq!(pq.class(), "drained");
        assert_eq!(sq.class(), "drained");
        let mut q = road.qim_blank_config(0.0, &cfg(QimLaw::PointQueue, QimAdmission::WholeFootprint)).unwrap();
        let os: Vec<QimAtom> = (0..10).map(|k| QimAtom { id: k + 1, tag: 0, offset: 0, mass: 1.0, birth: 0., target: 0., enter: 0. }).collect();
        let mut peak = 0usize;
        road.qim_step(&mut q, 10.0, os, &mut |_| {}).unwrap();
        for _ in 0..30 {
            road.qim_step(&mut q, 10.0, vec![], &mut |_| {}).unwrap();
            peak = peak.max(q.cells[1].queue.len());
        }
        assert!(peak >= 2, "point queue holds more than its storage: {peak}");
    }

    /// Kinematic wave: after a full cell starts to discharge at T, the space released at its
    /// downstream end reaches the upstream end only after L/w, so the first upstream entry
    /// into the cell is delayed by the hole travel time compared with the spatial queue.
    #[test]
    fn kinematic_wave_delays_space_release_by_hole_travel_time() {
        // cell 0 (feeder, large) -> cell 1 (100 m, stores 4 cars, slow exit) -> cell 2 (exit).
        let classes = vec![car_class()];
        let groups: Vec<Vec<f64>> = vec![
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
            vec![100.0, 14.0, 1.1, 0.1, 20.0, 1.0],
            vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
        ];
        // Cell 1 is red on [0, 200) s, so it fills (4 cars) and the rest wait upstream; at
        // 200 s it discharges at 0.1 veh/s and every exit releases one car length.
        let signals = vec![None, Some((1000.0, 500.0, 200.0)), None];
        let road = V1Road::new_shared_routes("qim-hole".into(), 10.0, groups, signals, vec![vec![0, 1, 2]], vec![(0, 0)], classes,
            vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let offers: Vec<(usize, u32)> = (0..12).map(|s| (s / 2, 0u32)).collect();
        let mut first_entries = BTreeMap::new();
        for (law, w) in [(QimLaw::SpatialQueue, 5.0), (QimLaw::KinematicWave, 5.0), (QimLaw::KinematicWave, 2.5)] {
            let mut c = cfg(law, QimAdmission::WholeFootprint);
            c.wave_speed = w;
            let mut q = road.qim_blank_config(0.0, &c).unwrap();
            let mut id = 0u32;
            let mut exits_1: Vec<f64> = Vec::new();
            let mut entries_1: Vec<f64> = Vec::new();
            for step in 0..600 {
                let t = q.t;
                let os: Vec<QimAtom> = offers.iter().filter(|o| o.0 == step).map(|o| { id += 1; QimAtom { id, tag: o.1, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect();
                road.qim_step(&mut q, 10.0, os, &mut |e| {
                    if e.from == 1 { exits_1.push(e.end) }
                    if e.to == Some(1) { entries_1.push(e.end) }
                }).unwrap();
                road.qim_check(&q).unwrap();
            }
            assert_eq!(exits_1.len(), offers.len());
            // Gap between the first exit from the full cell and the next entry into it.
            let first_exit = exits_1[0];
            let next_entry = entries_1.iter().copied().filter(|&x| x > first_exit).fold(f64::INFINITY, f64::min);
            first_entries.insert(format!("{}|w={w}", law.id()), next_entry - first_exit);
        }
        println!("QIM_HOLE gaps {first_entries:?}");
        let sq = first_entries["spatial-queue-finite-response|w=5"];
        let kw5 = first_entries["kinematic-wave-holes-finite-response|w=5"];
        let kw25 = first_entries["kinematic-wave-holes-finite-response|w=2.5"];
        // L/w = 20 s and 40 s. The spatial queue frees the space at the next step; the
        // kinematic wave frees it when the hole has reached the upstream end. qim-road-v4: never
        // earlier than the hole's arrival (review 2.1; v3 allowed up to one step earlier), and at
        // most one step later (a hole created inside a step is released from the next step on).
        let dt = 10.0;
        assert!(sq <= dt + 1e-9, "SQ: {sq}");
        assert!(kw5 >= 20.0 - 1e-9 && kw5 <= 20.0 + dt + 1e-9, "w=5: {kw5}");
        assert!(kw25 >= 40.0 - 1e-9 && kw25 <= 40.0 + dt + 1e-9, "w=2.5: {kw25}");
        assert!((kw25 - kw5 - 20.0).abs() <= dt + 1e-9, "hole travel time difference {}", kw25 - kw5);
    }

    // ---------------------------------------------------------------------------------
    // G5: exported fixtures for the independent analytic references (tools/research/
    // qim_g5_reference.py): corridor bottleneck (spillback onset and recovery against
    // LWR), merge capacity shares, FIFO diverge blocking, finite storage, free traversal.
    // ---------------------------------------------------------------------------------

    /// Corridor of `n` one-lane links of length `len` feeding a sink. The last link's
    /// discharge is cut to `cut` of its capacity on [t_on, t_off). Constant inflow
    /// `q_in` veh/s offered at the source from 0 to `t_in`.
    fn corridor_events(law: QimLaw, wave: f64, n: usize, len: f64, q_in: f64, t_in: f64, cut: f64, t_on: f64, t_off: f64, steps: usize, dt: f64)
        -> (Vec<Vec<usize>>, Vec<f64>, usize) {
        let classes = vec![car_class()];
        let groups: Vec<Vec<f64>> = (0..n).map(|_| vec![len, 14.0, 0.45, 0.45, len, 1.0]).collect();
        let windows = vec![(n - 1, t_on, t_off, cut)];
        let road = V1Road::new_shared_routes("qim-corridor".into(), dt, groups, vec![None; n], vec![(0..n).collect()], vec![(0, 0)], classes,
            (0..n).map(|i| vec![i]).collect(), windows, 10_000_000, Some(10_000_000), true).unwrap();
        let mut c = QimConfig::new(law);
        c.wave_speed = wave;
        let mut q = road.qim_blank_config(0.0, &c).unwrap();
        let mut counts: Vec<Vec<usize>> = Vec::new();
        let mut sink_times: Vec<f64> = Vec::new();
        let (mut id, mut owed) = (0u32, 0.0f64);
        for _ in 0..steps {
            let t = q.t;
            let mut os = Vec::new();
            if t < t_in {
                owed += q_in * dt;
                while owed >= 1.0 - 1e-12 {
                    owed -= 1.0;
                    id += 1;
                    os.push(QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. });
                }
            }
            road.qim_step(&mut q, dt, os, &mut |e| if e.to.is_none() { sink_times.push(e.end) }).unwrap();
            road.qim_check(&q).unwrap();
            let mut row: Vec<usize> = q.cells.iter().map(|c| c.queue.len()).collect();
            row.push(q.cells[0].pending.len());
            counts.push(row);
        }
        (counts, sink_times, id as usize)
    }

    /// Writes the G5 fixtures. Run explicitly:
    /// QIM_G5_CASES=/tmp/qim_g5.json cargo test ... qim_export_g5_cases -- --ignored
    #[test]
    #[ignore]
    fn qim_export_g5_cases() {
        let path = std::env::var("QIM_G5_CASES").unwrap_or_else(|_| "/tmp/qim_g5_cases.json".into());
        let mut out = serde_json::Map::new();
        // Corridor: 8 links x 200 m, 1 lane (storage 200 m = 40 cars at 5 m), capacity
        // 0.45 veh/s, inflow 0.3 veh/s for 2 h; last link cut to 10 % on [600, 3600) s.
        let (n, len, q_in, t_in, t_on, t_off) = (8usize, 200.0, 0.3, 7200.0, 600.0, 3600.0);
        let mut runs = Vec::new();
        for cut in [0.5f64, 0.1] {
            for dt in [10.0f64, 5.0, 2.5] {
                for (law, wave) in [(QimLaw::SpatialQueue, 5.0), (QimLaw::KinematicWave, 5.0), (QimLaw::KinematicWave, 2.5), (QimLaw::PointQueue, 5.0)] {
                    let steps = (10800.0 / dt) as usize;
                    let (counts, sinks, offered) = corridor_events(law, wave, n, len, q_in, t_in, cut, t_on, t_off, steps, dt);
                    runs.push(serde_json::json!({"law": law.id(), "wave_speed": wave, "dt": dt, "cut_factor": cut, "offered": offered,
                        "link_counts_per_step_then_source_pending": counts, "sink_times": sinks}));
                }
            }
        }
        out.insert("corridor".into(), serde_json::json!({"links": n, "length_m": len, "lanes": 1, "storage_m": len,
            "footprint_m": 5.0, "capacity_veh_s": 0.45, "free_speed_m_s": 10.0, "inflow_veh_s": q_in, "inflow_until_s": t_in,
            "bottleneck": "receive and send of the last link multiplied by cut_factor on [cut_on_s, cut_off_s)",
            "cut_on_s": t_on, "cut_off_s": t_off, "runs": runs}));
        // Merge: two saturated approaches (weights 1 and 3) into one cell of receive 1.1 veh/s.
        {
            let classes = vec![car_class()];
            let groups = vec![
                vec![100.0, 14.0, 5.0, 1.1, 1e6, 1.0],
                vec![100.0, 14.0, 5.0, 1.1, 1e6, 3.0],
                vec![100.0, 14.0, 1.1, 5.0, 1e6, 1.0],
            ];
            let road = V1Road::new_shared_routes("qim-merge-share".into(), 10.0, groups, vec![None; 3], vec![vec![0, 2], vec![1, 2]], vec![(0, 0), (1, 0)], classes,
                vec![vec![0, 1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
            let mut q = road.qim_blank_config(0.0, &QimConfig::new(QimLaw::SpatialQueue)).unwrap();
            let mut ev = Vec::new();
            let mut id = 0u32;
            for step in 0..400 {
                let t = q.t;
                let os: Vec<QimAtom> = if step < 360 { (0..20).map(|k| { id += 1; QimAtom { id, tag: (k % 2) as u32, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect() } else { vec![] };
                road.qim_step(&mut q, 10.0, os, &mut |e| ev.push(serde_json::json!([e.atom.id, e.from, e.to.map(|x| x as i64).unwrap_or(-1), e.start, e.end]))).unwrap();
            }
            out.insert("merge".into(), serde_json::json!({"send": [1.1, 1.1], "weights": [1.0, 3.0], "receive": 1.1, "events": ev}));
        }
        // FIFO diverge: one approach with alternating destinations; branch B is red on
        // [300, 900) s and has storage for 3 cars.
        {
            let classes = vec![car_class()];
            let groups = vec![
                vec![100.0, 14.0, 5.0, 1.1, 1e6, 1.0],
                vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                vec![100.0, 14.0, 1.1, 1.1, 15.0, 1.0],
            ];
            let signals = vec![None, None, Some((1200.0, 300.0, 0.0))];
            let road = V1Road::new_shared_routes("qim-diverge".into(), 10.0, groups, signals, vec![vec![0, 1], vec![0, 2]], vec![(0, 0), (1, 0)], classes,
                vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
            let mut q = road.qim_blank_config(0.0, &QimConfig::new(QimLaw::SpatialQueue)).unwrap();
            let mut ev = Vec::new();
            let mut id = 0u32;
            for step in 0..240 {
                let t = q.t;
                let os: Vec<QimAtom> = if step < 120 { (0..4).map(|_| { id += 1; QimAtom { id, tag: (id % 2) as u32, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect() } else { vec![] };
                road.qim_step(&mut q, 10.0, os, &mut |e| ev.push(serde_json::json!([e.atom.id, e.from, e.to.map(|x| x as i64).unwrap_or(-1), e.start, e.end]))).unwrap();
            }
            out.insert("diverge".into(), serde_json::json!({"red_on_branch_b": [300.0, 1200.0], "branch_b_storage_m": 15.0, "events": ev}));
        }
        // Free traversal from rest and at free speed for the car class on cells of several
        // lengths and speed limits (independent ODE check in Python).
        {
            let mut rows = Vec::new();
            for (len, vmax) in [(50.0, 14.0), (123.6, 8.24), (200.0, 6.72), (290.4, 16.56)] {
                let groups = vec![vec![len, vmax, 1.1, 1.1, 1e6, 1.0]];
                let road = V1Road::new_shared_routes("qim-free".into(), 10.0, groups, vec![None], vec![vec![0]], vec![(0, 0)], vec![car_class()],
                    vec![vec![0]], vec![], 1000, Some(1000), true).unwrap();
                for v0 in [0.0, 5.0, 10.0] {
                    rows.push(serde_json::json!([len, vmax, v0, road.qim_traversal(0, 0, v0).unwrap()]));
                }
            }
            out.insert("free_traversal".into(), serde_json::json!({"class": car_class(), "rows_len_vmax_v0_time": rows}));
        }
        // Finite storage: a cell of storage 37 m blocked downstream holds floor(37/5) = 7 cars.
        {
            let groups = vec![vec![100.0, 14.0, 5.0, 5.0, 1e6, 1.0], vec![100.0, 14.0, 5.0, 5.0, 37.0, 1.0], vec![100.0, 14.0, 5.0, 5.0, 1e6, 1.0]];
            let signals = vec![None, Some((10000.0, 100.0, 9000.0)), None];
            let mut peaks = serde_json::Map::new();
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave, QimLaw::PointQueue] {
                let road = V1Road::new_shared_routes("qim-storage".into(), 10.0, groups.clone(), signals.clone(), vec![vec![0, 1, 2]], vec![(0, 0)], vec![car_class()],
                    vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
                let mut q = road.qim_blank_config(0.0, &QimConfig::new(law)).unwrap();
                let mut peak = 0usize;
                for step in 0..60 {
                    let t = q.t;
                    let os: Vec<QimAtom> = if step < 2 { (0..10).map(|k| QimAtom { id: (step * 10 + k + 1) as u32, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. }).collect() } else { vec![] };
                    road.qim_step(&mut q, 10.0, os, &mut |_| {}).unwrap();
                    road.qim_check(&q).unwrap();
                    peak = peak.max(q.cells[1].queue.len());
                }
                peaks.insert(law.id().into(), serde_json::json!(peak));
            }
            out.insert("finite_storage".into(), serde_json::json!({"storage_m": 37.0, "footprint_m": 5.0, "peak_atoms_by_law": peaks}));
        }
        std::fs::write(&path, serde_json::to_vec(&serde_json::Value::Object(out)).unwrap()).unwrap();
        println!("QIM_G5_CASES written to {path}");
    }

    // ---- qim-road-v4 causality and capacity contract (review items 2.1 and 2.2) ----

    /// One feeder (cell 0) into a short receiving cell (cell 1, storage `storage`) whose own
    /// discharge is slow (`exit_send` veh/s), then an exit cell. Cell 1 spills back, so every
    /// entry into it waits for storage released by a departure.
    fn slow_exit_road(feeders: usize, storage: f64, exit_send: f64, classes: Vec<Vec<f64>>) -> (V1Road, usize) {
        let k = feeders;
        let n = k + 2;
        let groups: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                if i == k {
                    vec![100.0, 14.0, 1.1, exit_send, storage, 1.0]
                } else {
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]
                }
            })
            .collect();
        let paths: Vec<Vec<usize>> = (0..k).map(|f| vec![f, k, k + 1]).collect();
        let nk = classes.len();
        let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..nk).map(move |c| (p, c))).collect();
        let incoming = vec![(0..k).collect::<Vec<_>>(), vec![k], vec![k + 1]];
        let nroutes = routes.len();
        let road = V1Road::new_shared_routes(
            "qim-slow-exit".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
            10_000_000, Some(10_000_000), true,
        )
        .unwrap();
        (road, nroutes)
    }

    /// Crossing log (atom, from, to or -1, crossing time) of a run with `per_step` offers per
    /// feeder route on the first `offer_steps` steps.
    fn crossing_log(road: &V1Road, cfg: &QimConfig, nroutes: usize, per_step: usize, offer_steps: usize, steps: usize, dt: f64) -> Vec<(u32, u32, i64, f64)> {
        let mut q = road.qim_blank_config(0.0, cfg).unwrap();
        let mut log = Vec::new();
        let mut id = 0u32;
        for step in 0..steps {
            let t = q.t;
            let mut offers = Vec::new();
            if step < offer_steps {
                for r in 0..nroutes {
                    for _ in 0..per_step {
                        id += 1;
                        offers.push(QimAtom { id, tag: r as u32, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. });
                    }
                }
            }
            road.qim_step(&mut q, dt, offers, &mut |e| log.push((e.atom.id, e.from, e.to.map(|x| x as i64).unwrap_or(-1), e.start))).unwrap();
            road.qim_check(&q).unwrap();
        }
        log
    }

    /// Storage held in cell j at each crossing into j, by replaying the crossing log: vehicles
    /// on j plus (kinematic wave) the holes of departures from j that have not yet travelled
    /// back to j's upstream end (release = departure + L/w). Returns the number of crossings
    /// for which vehicles + immature holes + the entering footprint exceed the storage, and the
    /// largest excess in metres.
    fn immature_space_violations(log: &[(u32, u32, i64, f64)], j: u32, fp: f64, storage: f64, hole_time: f64) -> (usize, f64) {
        let mut entries: Vec<f64> = log.iter().filter(|e| e.2 == j as i64).map(|e| e.3).collect();
        let exits: Vec<f64> = log.iter().filter(|e| e.1 == j).map(|e| e.3).collect();
        entries.sort_by(f64::total_cmp);
        let (mut count, mut worst) = (0usize, 0f64);
        for (k, &tau) in entries.iter().enumerate() {
            let gone = exits.iter().filter(|&&x| x <= tau + 1e-9).count() as f64;
            let on = k as f64 - gone;
            let holes = exits.iter().filter(|&&x| x <= tau + 1e-9 && x + hole_time > tau + 1e-9).count() as f64;
            let need = (on + holes + 1.) * fp;
            if need > storage + 1e-9 {
                count += 1;
                worst = worst.max(need - storage);
            }
        }
        (count, worst)
    }

    /// Review item 2.1: under the kinematic wave no vehicle may enter a cell before the hole
    /// that frees its storage has travelled back to the upstream end.
    #[test]
    fn kw_crossing_never_uses_immature_holes() {
        let (road, nroutes) = slow_exit_road(1, 10.0, 0.05, vec![car_class()]);
        let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
        c.wave_speed = 5.0;
        let log = crossing_log(&road, &c, nroutes, 2, 15, 400, 10.0);
        let entered = log.iter().filter(|e| e.2 == 1).count();
        let (bad, worst) = immature_space_violations(&log, 1, 5.0, 10.0, 100.0 / 5.0);
        println!("KW_MATURITY entries {entered} violations {bad} worst_excess_m {worst}");
        assert!(entered >= 25, "the test must exercise the spillback ({entered} entries)");
        assert_eq!(bad, 0, "{bad} crossings used storage of holes that had not reached the upstream end (worst {worst} m)");
    }

    /// Review item 2.2: when several approaches compete for the storage of one receiving cell
    /// that frees one vehicle at a time, the long-run shares follow the node model's
    /// capacity-proportional allocation, not the cell index.
    #[test]
    fn contested_storage_is_shared_by_the_node_model() {
        for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
            let (road, nroutes) = slow_exit_road(2, 10.0, 0.05, vec![car_class()]);
            let log = crossing_log(&road, &cfg(law, QimAdmission::WholeFootprint), nroutes, 2, 40, 600, 10.0);
            let into: Vec<u32> = {
                let mut v: Vec<(f64, u32)> = log.iter().filter(|e| e.2 == 2).map(|e| (e.3, e.1)).collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                v.into_iter().map(|x| x.1).collect()
            };
            let first: Vec<u32> = into.iter().take(40).copied().collect();
            let a = first.iter().filter(|&&f| f == 0).count();
            let b = first.iter().filter(|&&f| f == 1).count();
            println!("CONTESTED {} first40 feeder0 {a} feeder1 {b}", law.id());
            assert!(first.len() == 40, "the test must exercise the contested merge");
            assert!((a as i64 - b as i64).abs() <= 2, "{}: contested storage split {a}:{b}, expected 20:20 within 2", law.id());
        }
    }

    // ---- passage convention capacity contract (review item 2.2) ----

    /// Crossing times out of cell `i` (sorted).
    fn exits_of(log: &[(u32, u32, i64, f64)], i: u32) -> Vec<f64> {
        let mut v: Vec<f64> = log.iter().filter(|e| e.1 == i).map(|e| e.3).collect();
        v.sort_by(f64::total_cmp);
        v
    }

    /// Largest excess of the crossings of a sorted time list over `rate x measure(a, b) + slack`
    /// on all windows [a, b] spanned by two crossings.
    fn window_excess(times: &[f64], measure: &dyn Fn(f64, f64) -> f64, rate: f64, slack: f64) -> f64 {
        let mut worst = f64::NEG_INFINITY;
        for a in 0..times.len() {
            for b in a..times.len() {
                let cnt = (b - a + 1) as f64;
                worst = worst.max(cnt - rate * measure(times[a], times[b]) - slack);
            }
        }
        worst
    }

    /// Review 2.2: the integer passage keeps every approach within one vehicle of its capacity on
    /// every window (N_i(b) - N_i(a) <= mu_i x green(a, b) + 1) and every receiving cell within its
    /// in-degree; a saturated merge reproduces the node model's weighted shares; a short green
    /// (one vehicle of capacity per green) does not gain a vehicle per cycle; a capacity window and
    /// mixed classes are charged in vehicles like the original node model.
    #[test]
    fn passage_capacity_contract() {
        let car = car_class();
        let truck = truck_class();
        // (a) saturated three-way merge, weights 1:2:3, receiving 0.6 veh/s, ample storage.
        {
            let n = 5;
            let groups: Vec<Vec<f64>> = (0..n)
                .map(|i| match i {
                    0 | 1 | 2 => vec![100.0, 14.0, 1.1, 1.1, 1e6, (i + 1) as f64],
                    3 => vec![100.0, 14.0, 0.6, 1.1, 1e6, 1.0],
                    _ => vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                })
                .collect();
            let paths = vec![vec![0, 3, 4], vec![1, 3, 4], vec![2, 3, 4]];
            let routes = vec![(0, 0), (1, 0), (2, 0)];
            let incoming = vec![vec![0, 1, 2], vec![3], vec![4]];
            let road = V1Road::new_shared_routes("qim-merge3".into(), 10.0, groups, vec![None; n], paths, routes, vec![car.clone()], incoming, vec![],
                10_000_000, Some(10_000_000), true).unwrap();
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                let log = crossing_log(&road, &cfg(law, QimAdmission::WholeFootprint), 3, 4, 60, 260, 10.0);
                let into = exits_of(&log, 0).len() + exits_of(&log, 1).len() + exits_of(&log, 2).len();
                let ent: Vec<f64> = {
                    let mut v: Vec<f64> = log.iter().filter(|e| e.2 == 3).map(|e| e.3).collect();
                    v.sort_by(f64::total_cmp);
                    v
                };
                let ex = window_excess(&ent, &|a, b| b - a, 0.6, 3.0);
                println!("CONTRACT merge3 {} entries {} worst_receive_excess {ex}", law.id(), ent.len());
                assert!(ex <= 1e-6, "{}: receiving cell exceeded capacity + in-degree by {ex}", law.id());
                // shares while all three are saturated: the first 300 entries
                let mut first: Vec<(f64, u32)> = log.iter().filter(|e| e.2 == 3).map(|e| (e.3, e.1)).collect();
                first.sort_by(|a, b| a.0.total_cmp(&b.0));
                let c: Vec<usize> = (0..3).map(|f| first.iter().take(300).filter(|x| x.1 == f).count()).collect();
                println!("CONTRACT merge3 {} shares first300 {:?} expected [50, 100, 150]", law.id(), c);
                assert!(into >= 300 && (c[0] as i64 - 50).abs() <= 3 && (c[1] as i64 - 100).abs() <= 3 && (c[2] as i64 - 150).abs() <= 3,
                    "{}: saturated merge shares {:?} differ from the node model's 1:2:3", law.id(), c);
            }
        }
        // (b) short green: one approach, cycle 20 s, green 2 s, send 0.5 veh/s (one vehicle per green).
        {
            let groups = vec![vec![100.0, 14.0, 1.1, 0.5, 1e6, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
            let signals = vec![Some((20.0, 2.0, 0.0)), None];
            let road = V1Road::new_shared_routes("qim-short-green".into(), 2.0, groups, signals, vec![vec![0, 1]], vec![(0, 0)], vec![car.clone()],
                vec![vec![0], vec![1]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
            let log = crossing_log(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint), 1, 1, 400, 1000, 2.0);
            let ex = exits_of(&log, 0);
            let green = |a: f64, b: f64| -> f64 {
                let mut tot = 0.;
                let mut t = a;
                while t < b - 1e-12 {
                    let ph = t.rem_euclid(20.0);
                    let nxt = if ph < 2.0 { (t + 2.0 - ph).min(b) } else { (t + 20.0 - ph).min(b) };
                    if ph < 2.0 {
                        tot += nxt - t;
                    }
                    t = nxt;
                }
                tot
            };
            let worst = window_excess(&ex, &green, 0.5, 1.0);
            let total_green = green(0.0, ex.last().copied().unwrap_or(0.0) + 1e-9);
            println!("CONTRACT short-green crossings {} green_s {total_green} worst_window_excess {worst}", ex.len());
            assert!(worst <= 1e-6, "short green: crossings exceed mu x green + 1 by {worst}");
            assert!(ex.len() as f64 >= 0.5 * total_green - 2.0, "short green: crossings {} below capacity {}", ex.len(), 0.5 * total_green);
        }
        // (c) capacity window on the approach (10 % on [600, 1600)) and (d) mixed cars and trucks.
        {
            let groups = vec![vec![100.0, 14.0, 1.1, 1.0, 1e6, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
            let windows = vec![(0usize, 600.0, 1600.0, 0.1)];
            let road = V1Road::new_shared_routes("qim-window".into(), 10.0, groups, vec![None, None], vec![vec![0, 1]], vec![(0, 0), (0, 1)],
                vec![car.clone(), truck.clone()], vec![vec![0], vec![1]], windows, 10_000_000, Some(10_000_000), true).unwrap();
            let log = crossing_log(&road, &cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint), 2, 1, 150, 400, 10.0);
            let ex = exits_of(&log, 0);
            let cap = |a: f64, b: f64| -> f64 {
                let inside = (b.min(1600.0) - a.max(600.0)).max(0.);
                (b - a) - inside + 0.1 * inside
            };
            let worst = window_excess(&ex, &cap, 1.0, 1.0);
            let in_window = ex.iter().filter(|&&x| (600.0..1600.0).contains(&x)).count();
            println!("CONTRACT window+mixed crossings {} in_window {in_window} worst_window_excess {worst}", ex.len());
            assert!(worst <= 1e-6, "capacity window / mixed classes: crossings exceed capacity + 1 by {worst}");
            assert!(in_window as f64 >= 0.1 * 1000.0 - 2.0, "capacity window starves the approach ({in_window})");
        }
    }

    // ---- independent review follow-ups (items 2.1 to 2.3) ----

    /// Review 2.1 (I3): a jammed kinematic-wave corridor released at T_g empties link by link
    /// exactly at the hole arrival times, first entry into link k at T_g + (n - k) L/w, whatever
    /// the step: the front moves at w, not faster.
    #[test]
    fn kw_jammed_corridor_front_moves_at_w() {
        let n = 6usize;
        let len = 200.0;
        let tg = 2000.0;
        for (w, dt) in [(5.0, 10.0), (5.0, 5.0), (5.0, 2.5), (200.0 / 38.0, 10.0), (200.0 / 41.0, 10.0)] {
            let groups: Vec<Vec<f64>> = (0..n).map(|_| vec![len, 10.0, 0.45, 0.45, len, 1.0]).collect();
            let mut signals = vec![None; n];
            signals[n - 1] = Some((1e6, 1e6 - tg, tg));
            let road = V1Road::new_shared_routes("qim-jam".into(), dt, groups, signals, vec![(0..n).collect()], vec![(0, 0)], vec![car_class()],
                (0..n).map(|i| vec![i]).collect(), vec![], 10_000_000, Some(10_000_000), true).unwrap();
            let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
            c.wave_speed = w;
            let mut q = road.qim_blank_config(0.0, &c).unwrap();
            let mut id = 0u32;
            let mut entries: Vec<(u32, f64)> = Vec::new();
            let steps = ((tg + 2000.0) / dt).round() as usize;
            let mut acc = 0f64;
            for _ in 0..steps {
                let t = q.t;
                let mut offers = Vec::new();
                if t < 1500.0 {
                    acc += 0.5 * dt;
                    while acc >= 1.0 - 1e-12 {
                        acc -= 1.0;
                        id += 1;
                        offers.push(QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. });
                    }
                }
                road.qim_step(&mut q, dt, offers, &mut |e| {
                    if let Some(j) = e.to {
                        entries.push((j, e.start))
                    }
                })
                .unwrap();
                road.qim_check(&q).unwrap();
            }
            for k in 1..n {
                let first = entries.iter().filter(|e| e.0 as usize == k && e.1 >= tg - 1e-9).map(|e| e.1).fold(f64::INFINITY, f64::min);
                let expect = tg + (n - k) as f64 * len / w;
                println!("KW_JAM w={w:.4} dt={dt} link {k} first entry {first} expected {expect}");
                assert!((first - expect).abs() < 1e-6, "w={w} dt={dt} link {k}: first entry {first} vs {expect}");
            }
        }
    }

    /// Review 2.2 (T5): a storage-limited merge with node weights 1:3 shares the released storage
    /// 25:75, and swapping the weights between the cells swaps the counts (within one vehicle).
    #[test]
    fn contested_storage_follows_weights_and_is_label_invariant() {
        for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
            let mut counts = Vec::new();
            for weights in [(1.0, 3.0), (3.0, 1.0)] {
                let groups = vec![
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, weights.0],
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, weights.1],
                    vec![100.0, 14.0, 1.1, 0.1, 50.0, 1.0],
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                ];
                let road = V1Road::new_shared_routes("qim-wmerge".into(), 10.0, groups, vec![None; 4], vec![vec![0, 2, 3], vec![1, 2, 3]],
                    vec![(0, 0), (1, 0)], vec![car_class()], vec![vec![0, 1], vec![2], vec![3]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
                let log = crossing_log(&road, &cfg(law, QimAdmission::WholeFootprint), 2, 3, 250, 300, 10.0);
                let a = log.iter().filter(|e| e.2 == 2 && e.1 == 0 && (1000.0..2000.0).contains(&e.3)).count();
                let b = log.iter().filter(|e| e.2 == 2 && e.1 == 1 && (1000.0..2000.0).contains(&e.3)).count();
                counts.push((a as i64, b as i64));
            }
            println!("WEIGHTED_CONTEST {} weights 1:3 -> {:?}, swapped 3:1 -> {:?}", law.id(), counts[0], counts[1]);
            assert!((counts[0].0 - 25).abs() <= 2 && (counts[0].1 - 75).abs() <= 2, "{}: 1:3 shares {:?}", law.id(), counts[0]);
            assert!((counts[1].0 - counts[0].1).abs() <= 1 && (counts[1].1 - counts[0].0).abs() <= 1,
                "{}: swapping the weights does not swap the counts: {:?} vs {:?}", law.id(), counts[0], counts[1]);
        }
    }

    /// Review 2.3: G0 scope under finite demand. A truck competing with a car stream for a
    /// storage-limited merge enters in finite time and every vehicle exits; its wait grows with the
    /// competing demand (no bounded-waiting claim). The gate's literal case, two 12 m trucks reaching
    /// a 20 m cell at once, deadlocks under the legacy rule and drains under the whole-footprint rule.
    #[test]
    fn g0_finite_demand_truck_and_two_truck_gate() {
        for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
            let mut waits = Vec::new();
            for nsteps in [20usize, 40] {
                let groups = vec![
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                    vec![100.0, 14.0, 1.1, 0.1, 30.0, 1.0],
                    vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0],
                ];
                let road = V1Road::new_shared_routes("qim-s1".into(), 10.0, groups, vec![None; 4], vec![vec![0, 2, 3], vec![1, 2, 3]],
                    vec![(0, 0), (1, 1)], vec![car_class(), truck_class()], vec![vec![0, 1], vec![2], vec![3]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
                let mut q = road.qim_blank_config(0.0, &cfg(law, QimAdmission::WholeFootprint)).unwrap();
                let mut id = 0u32;
                let (mut truck_in, mut exits, mut offered) = (f64::NAN, 0usize, 0usize);
                for step in 0..2000 {
                    let t = q.t;
                    let mut offers = Vec::new();
                    if step < nsteps {
                        for _ in 0..2 {
                            id += 1;
                            offered += 1;
                            offers.push(QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. });
                        }
                    }
                    if step == 5 {
                        offered += 1;
                        offers.push(QimAtom { id: 100_000, tag: 1, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. });
                    }
                    road.qim_step(&mut q, 10.0, offers, &mut |e| {
                        if e.atom.id == 100_000 && e.to == Some(2) {
                            truck_in = e.start
                        }
                        if e.to.is_none() {
                            exits += 1
                        }
                    })
                    .unwrap();
                }
                assert_eq!(exits, offered, "finite demand drains ({})", law.id());
                assert!(truck_in.is_finite(), "the truck enters in finite time ({})", law.id());
                waits.push(truck_in);
            }
            println!("G0_S1 {} truck entry with 20 / 40 competing steps: {:?}", law.id(), waits);
        }
        let (road, _) = merge_road(2, 20.0, vec![truck_class()]);
        let offers = vec![(0usize, 0u32), (0, 1)];
        let v2 = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::FractionalV2), &offers, 400, 1800.);
        let wf = run_case(&road, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint), &offers, 400, 1800.);
        println!("G0_TWO_TRUCKS v2 {} whole-footprint {}", v2.class(), wf.class());
        assert_eq!(v2.class(), "reservation-deadlock");
        assert_eq!(wf.class(), "drained");
    }

    /// Review 2.3 (assumption A5): a route through a cell smaller than the vehicle's footprint is
    /// rejected at the offer instead of stalling silently.
    #[test]
    fn route_through_cell_smaller_than_footprint_is_rejected() {
        let groups = vec![vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0], vec![10.0, 14.0, 1.1, 1.1, 10.0, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-a5".into(), 10.0, groups, vec![None; 3], vec![vec![0, 1, 2]], vec![(0, 1)],
            vec![car_class(), truck_class()], vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let mut q = road.qim_blank_config(0.0, &cfg(QimLaw::SpatialQueue, QimAdmission::WholeFootprint)).unwrap();
        let r = road.qim_step(&mut q, 10.0, vec![QimAtom { id: 1, tag: 0, offset: 0, mass: 1.0, birth: 0., target: 0., enter: 0. }], &mut |_| {});
        let msg = format!("{:?}", r.err());
        assert!(msg.contains("PHYSICAL_INFEASIBLE"), "expected PHYSICAL_INFEASIBLE, got {msg}");
    }
    /// qim-offer-v1 (admit=offer): one source scenario at the road level.
    /// Returns first-cell entry instants (offer order), source wait, inherited time, birth moment.
    fn offer_case(road: &V1Road, cases: &[(f64, f64)], admit: bool, t0: f64, warm: Option<(f64, f64)>) -> (Vec<f64>, f64, f64, f64) {
        let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
        c.admit_offer = admit;
        let mut q = road.qim_blank_config(t0, &c).unwrap();
        let mut entered = std::collections::BTreeMap::new();
        let mut id = 0u32;
        let mut pending: Vec<QimAtom> = cases.iter().map(|&(b, o)| { id += 1; QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: b, target: o, enter: 0. } }).collect();
        for step in 0..40 {
            let t = q.t;
            let mut os = Vec::new();
            if step == 0 {
                if let Some((b, o)) = warm {
                    os.push(QimAtom { id: 1000, tag: 0, offset: 0, mass: 1.0, birth: b, target: o, enter: 0. });
                }
            }
            let (now, later): (Vec<QimAtom>, Vec<QimAtom>) = pending.into_iter().partition(|a| a.target < t + 10.0 - 1e-9);
            pending = later;
            os.extend(now);
            road.qim_step(&mut q, 10.0, os, &mut |e| { if e.atom.offset == 0 { entered.insert(e.atom.id, e.atom.enter); } }).unwrap();
        }
        let xs = (1..=cases.len() as u32).map(|k| entered[&k]).collect();
        (xs, q.ledger[0][2], q.totals[6], q.totals[2])
    }

    /// Offer/entry contract: release <= offer <= entry for every source vehicle under admit=offer,
    /// with the release kept as the ledger's birth, the release-to-offer time inherited and the
    /// source wait measured from the offer; the birth law enters up to one step early. Covers a
    /// release inside the step with an access walk, a release in the previous step, a congested
    /// source queue, and a hole arriving at the same instant as the offer.
    #[test]
    fn admit_offer_never_enters_before_the_offer() {
        let free = vec![vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-offer".into(), 10.0, free, vec![None; 2], vec![vec![0, 1]], vec![(0, 0)],
            vec![car_class()], vec![vec![0], vec![1]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        // Released inside the step (walk 3 s) and in the previous step (walk 10 s).
        for (b, o) in [(11.0, 14.0), (6.0, 16.0)] {
            let (x, w, inh, bm) = offer_case(&road, &[(b, o)], true, 10.0, None);
            assert_eq!(x[0], o, "admit=offer enters at the offer");
            assert!(w.abs() < 1e-12 && (inh - (o - b)).abs() < 1e-12 && (bm - b).abs() < 1e-12);
            let (x, w, inh, _) = offer_case(&road, &[(b, o)], false, 10.0, None);
            assert_eq!(x[0], b.max(10.0), "birth law enters at max(release, step start)");
            assert!(x[0] < o - 1e-9, "birth law enters before the offer");
            assert!((w - (x[0] - b.max(10.0))).abs() < 1e-12 && (inh - (10.0 - b).max(0.)).abs() < 1e-12);
        }
        // Congested source queue, offers in time order (as the engine pushes them): FIFO, entries
        // spaced by the receiving rate, never before the own offer; wait = sum(entry - offer).
        let cases = vec![(12.0, 12.5), (12.0, 12.5), (12.0, 12.5), (12.0, 12.5), (11.0, 14.0), (6.0, 16.0)];
        let (x, w, inh, bm) = offer_case(&road, &cases, true, 10.0, None);
        let mut last = f64::NEG_INFINITY;
        for (k, &(b, o)) in cases.iter().enumerate() {
            assert!(x[k] >= o - 1e-9 && x[k] >= last + 1.0 / 1.1 - 1e-9 || k == 0 && x[k] >= o - 1e-9, "entry {} offer {o}", x[k]);
            assert!(x[k] >= b);
            last = x[k];
        }
        assert!((w - cases.iter().zip(&x).map(|(c, x)| x - c.1).sum::<f64>()).abs() < 1e-9, "source wait from the offer");
        assert!((inh - cases.iter().map(|c| c.1 - c.0).sum::<f64>()).abs() < 1e-9, "release-to-offer inherited");
        assert!((bm - cases.iter().map(|c| c.0).sum::<f64>()).abs() < 1e-9, "birth moment kept");
        // A hole arriving inside a step at the source cell (KW, w = 5 m/s, 75 m cell storing one
        // car): the warm-up car admitted at 0 joins the queue at the step end, crosses in the next
        // step, and its hole reaches the upstream end inside the step [20, 30) at H (measured from
        // an early offer). Offers at 22, at H (same instant as the hole) and at H + 2 enter at H, H
        // and H + 2; the birth law (release 21) enters all three at H.
        let tight = vec![vec![75.0, 10.0, 1.1, 1.1, 5.0, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-offer-hole".into(), 10.0, tight, vec![None; 2], vec![vec![0, 1]], vec![(0, 0)],
            vec![car_class()], vec![vec![0], vec![1]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let h = offer_case(&road, &[(21.0, 22.0)], true, 0.0, Some((0.0, 0.0))).0[0];
        assert!(h > 22.0 && h < 30.0, "hole-limited entry inside the step, got {h}");
        for (o, want) in [(22.0, h), (h, h), (h + 2.0, h + 2.0)] {
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at {h})", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - h).abs() < 1e-9, "birth law: entry at the hole, got {}", x[0]);
        }
        // An offer after the step end, or before its release, is refused.
        let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
        c.admit_offer = true;
        let mut q = road.qim_blank_config(0.0, &c).unwrap();
        assert!(road.qim_step(&mut q, 10.0, vec![QimAtom { id: 1, tag: 0, offset: 0, mass: 1.0, birth: 1., target: 12., enter: 0. }], &mut |_| {}).is_err());
        let mut q = road.qim_blank_config(0.0, &c).unwrap();
        assert!(road.qim_step(&mut q, 10.0, vec![QimAtom { id: 1, tag: 0, offset: 0, mass: 1.0, birth: 5., target: 3., enter: 0. }], &mut |_| {}).is_err());
    }
    #[test]
    fn late_offer_clock_charges_each_interval_once_and_rejects_hidden_negative_walk() {
        let groups = vec![vec![100., 14., 1.1, 1.1, 1e6, 1.]];
        let road = V1Road::new_shared_routes("clock".into(), 10., groups, vec![None], vec![vec![0]],
            vec![(0, 0)], vec![car_class()], vec![vec![0]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        for (weighted, from_offer) in [(false, false), (false, true), (true, true)] {
            let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
            c.admit_offer = true;
            c.source_weighted = weighted;
            c.wait_from_offer = from_offer;
            let mut q = road.qim_blank_config(10., &c).unwrap();
            let atom = QimAtom { id: 1, tag: 0, offset: 0, mass: 1., birth: 5., target: 7., enter: 0. };
            let bad = QimAtom { target: 3., ..atom };
            assert!(road.qim_step(&mut q, 10., vec![bad], &mut |_| {}).is_err());
            assert_eq!(q.totals, [0.; 7]);
            road.qim_step(&mut q, 10., vec![atom], &mut |_| {}).unwrap();
            let (wait, inherited) = if from_offer { (3., 2.) } else { (0., 5.) };
            assert_eq!((q.totals[4], q.ledger[0][2], q.totals[6]), (wait, wait, inherited));
            road.qim_step(&mut q, 10., vec![], &mut |_| {}).unwrap();
            assert_eq!((q.totals[4], q.totals[6]), (wait, inherited));
        }
    }

    /// Weighted sources (qim-source-weighted-v1). A through approach (cell 0) and the source of the
    /// next cell (cell 1, five cars of storage) both feed cell 1, which spills back from a slow
    /// exit (cell 2). Node-first: the source takes only what the approach leaves; weighted: the two
    /// share the scarce storage by their equal node weights. Both drain (finite demand).
    #[test]
    fn weighted_source_shares_a_jammed_cell() {
        let groups = vec![vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0], vec![50.0, 14.0, 1.1, 1.1, 25.0, 1.0], vec![100.0, 14.0, 0.2, 0.2, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-wsrc".into(), 10.0, groups, vec![None; 3], vec![vec![0, 1, 2], vec![1, 2]], vec![(0, 0), (1, 0)],
            vec![car_class()], vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let mut shares = Vec::new();
        for weighted in [false, true] {
            let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
            c.source_weighted = weighted;
            let mut q = road.qim_blank_config(0.0, &c).unwrap();
            let mut order: Vec<u32> = Vec::new();
            let mut exits = 0;
            for step in 0..3000 {
                let os: Vec<QimAtom> = if step == 0 {
                    (0..120u32).map(|k| QimAtom { id: k + 1, tag: k % 2, offset: 0, mass: 1.0, birth: 0., target: 0., enter: 0. }).collect()
                } else {
                    vec![]
                };
                road.qim_step(&mut q, 10.0, os, &mut |e| {
                    if e.from == 1 {
                        order.push(e.atom.tag);
                    }
                    if e.to.is_none() {
                        exits += 1;
                    }
                })
                .unwrap();
                road.qim_check(&q).unwrap();
            }
            assert_eq!(exits, 120, "finite demand drains (weighted = {weighted})");
            let src_first40 = order.iter().take(40).filter(|&&g| g == 1).count();
            shares.push(src_first40);
        }
        println!("WEIGHTED_SOURCE first 40 leaving the jammed cell from the source: node-first {}, weighted {}", shares[0], shares[1]);
        assert!(shares[1] >= 15 && shares[1] <= 25, "weighted: about half, got {}", shares[1]);
        assert!(shares[0] < shares[1], "node-first gives the source less");
    }

    /// Rings with sources on the ring cells (each ring cell is fed by the previous ring cell and a
    /// feeder; its own source competes at that node under source=weighted). Whole-footprint
    /// admission must end drained or in a physical gridlock cycle, never in a reservation deadlock.
    #[test]
    fn g0_ring_weighted_sources_have_no_reservation_deadlock() {
        let seeds: u64 = std::env::var("QIM_G0_SEEDS").ok().and_then(|x| x.parse().ok()).unwrap_or(200);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for seed in 0..seeds {
            let mut st = 0x9e37_79b9_7f4a_7c15u64 ^ seed.wrapping_mul(0x2545_f491_4f6c_dd1d);
            let r = 2 + lcg_next(&mut st, 3) as usize;
            let classes = if lcg_next(&mut st, 2) == 1 { vec![car_class(), truck_class()] } else { vec![car_class()] };
            let fpmax = if classes.len() == 2 { 12.0 } else { 5.0 };
            let ring_storage = fpmax + 2.5 * lcg_next(&mut st, 9) as f64;
            let len = 40.0 + 20.0 * lcg_next(&mut st, 4) as f64;
            let hops = 1 + lcg_next(&mut st, r as u64) as usize;
            let n = 3 * r;
            let groups: Vec<Vec<f64>> = (0..n).map(|i| vec![len, 14.0, 1.1, 1.1, if i < r { ring_storage } else { 1e6 }, 1.0 + lcg_next(&mut st, 3) as f64]).collect();
            let mut paths = Vec::new();
            for k in 0..r {
                for d in 1..=hops {
                    let mut f = vec![r + k];
                    let mut g = Vec::new();
                    for h in 0..d {
                        f.push((k + h) % r);
                        g.push((k + h) % r);
                    }
                    f.push(2 * r + (k + d) % r);
                    g.push(2 * r + (k + d) % r);
                    paths.push(f);
                    paths.push(g);
                }
            }
            let nk = classes.len();
            let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..nk).map(move |c| (p, c))).collect();
            let mut incoming = Vec::new();
            for k in 0..r {
                incoming.push(vec![(k + r - 1) % r, r + k]);
            }
            for k in 0..r {
                incoming.push(vec![2 * r + k]);
            }
            let nroutes = routes.len();
            let road = V1Road::new_shared_routes("qim-ring-src".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
                10_000_000, Some(10_000_000), true).unwrap();
            let on = 3 + lcg_next(&mut st, 30) as usize;
            let rate = 1 + lcg_next(&mut st, 4);
            let mut offers = Vec::new();
            for step in 0..on {
                for _ in 0..lcg_next(&mut st, rate + 1) {
                    offers.push((step, lcg_next(&mut st, nroutes as u64) as u32));
                }
            }
            if offers.is_empty() {
                continue;
            }
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                for weighted in [false, true] {
                    let mut c = ring_cfg(law, QimAdmission::WholeFootprint);
                    c.source_weighted = weighted;
                    let o = run_case(&road, &c, &offers, 4000, 1800.);
                    let class = o.class();
                    *counts.entry(format!("{}|{}|{}", law.id(), if weighted { "weighted" } else { "node-first" }, class)).or_default() += 1;
                    assert!(class == "drained" || class == "physical-gridlock", "seed {seed} {} weighted={weighted}: {class}", law.id());
                }
            }
        }
        println!("G0_RING_WEIGHTED_SOURCES {}", serde_json::json!(counts));
    }

    // Nodewait candidate interface is initially passive: these tests must fail
    // against the pre-correction transition, then pass without changing the test.
    fn nodewait_config(causal: bool) -> QimConfig {
        let mut c = QimConfig::new(QimLaw::KinematicWave);
        c.admit_offer = true;
        c.wait_from_offer = true;
        c.source_causal = causal;
        c
    }
    fn nodewait_source_case(dt: f64, causal: bool) -> (f64, u32) {
        let road = V1Road::new_shared_routes("nodewait-source".into(), dt,
            vec![vec![100.,10.,1.,1.,100.,1.], vec![100.,10.,1.,1.,5.,1.]],
            vec![None;2], vec![vec![0,1],vec![1]], vec![(0,0),(1,0)],
            vec![car_class()], vec![vec![0],vec![1]], vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut q=road.qim_blank_config(10.,&nodewait_config(causal)).unwrap();
        q.cells[0].queue.push_back(QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:10.75,enter:0.});
        q.cells[0].counters[0]=1.;
        q.ledger[0][0]=1.; q.totals[0]=1.;
        road.qim_check(&q).unwrap();
        while q.t < 11.-1e-12 {
            let os=if q.t==10. {vec![QimAtom{id:2,tag:1,offset:0,mass:1.,birth:10.,target:10.,enter:10.}]}else{vec![]};
            road.qim_step(&mut q,dt,os,&mut |_|{}).unwrap();
            road.qim_check(&q).unwrap();
        }
        (q.ledger[0][2]+q.ledger[0][3],q.cells[1].queue.front().unwrap().id)
    }
    #[test]
    fn nodewait_source_partition_is_causal() {
        let coarse=nodewait_source_case(1.,true);
        let fine=nodewait_source_case(0.5,true);
        println!("NODEWAIT_SOURCE coarse={coarse:?} fine={fine:?}");
        assert_eq!(coarse,(0.25,2));
        assert_eq!(fine,coarse);
        assert_eq!(nodewait_source_case(1.,false),(1.,1));
        assert_eq!(nodewait_source_case(0.5,false),(0.25,2));
    }
    fn nodewait_ready_case(dt:f64,causal:bool)->u32{
        let road=V1Road::new_shared_routes("nodewait-order".into(),dt,
            vec![vec![100.,10.,1.,1.,100.,1.],vec![100.,10.,1.,1.,100.,1.],vec![100.,10.,1.,1.,5.,1.]],
            vec![None;3],vec![vec![0,2],vec![1,2]],vec![(0,0),(1,0)],vec![car_class()],
            vec![vec![0,1],vec![2]],vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut q=road.qim_blank_config(10.,&nodewait_config(causal)).unwrap();
        for (i,r) in [(0,10.75),(1,10.5)] {
            q.cells[i].queue.push_back(QimAtom{id:i as u32,tag:i as u32,offset:0,mass:1.,birth:0.,target:r,enter:0.});
            q.cells[i].counters[0]=1.;
        }
        q.cells[2].holes.push_back((11.25,5.));
        q.ledger[0][0]=2.;q.totals[0]=2.;
        road.qim_check(&q).unwrap();
        while q.t <12.-1e-12 {
            road.qim_step(&mut q,dt,vec![],&mut |_|{}).unwrap();
            road.qim_check(&q).unwrap();
        }
        q.cells[2].queue.front().unwrap().id
    }
    #[test]
    fn nodewait_absolute_ready_order_survives_split(){
        let coarse=nodewait_ready_case(2.,true);
        let fine=nodewait_ready_case(1.,true);
        println!("NODEWAIT_READY coarse={coarse} fine={fine}");
        assert_eq!(coarse,1);
        assert_eq!(fine,coarse);
        assert_eq!(nodewait_ready_case(2.,false),1);
        assert_eq!(nodewait_ready_case(1.,false),0);
    }

    #[test]
    fn nodewait_zero_residual_and_preemption_are_partition_consistent() {
        for ready_at in [10., 10.5] {
            let mut entries = Vec::new();
            for dt in [1.5, 1., 0.25] {
                let road = V1Road::new_shared_routes("nodewait-preempt".into(), dt,
                    vec![vec![100.,10.,1.,1.,100.,1.], vec![100.,10.,1.,1.,20.,1.]],
                    vec![None;2], vec![vec![0,1],vec![1]], vec![(0,0),(1,0)],
                    vec![car_class()], vec![vec![0],vec![1]], vec![],10_000_000,Some(10_000_000),true).unwrap();
                let mut q=road.qim_blank_config(10.,&nodewait_config(true)).unwrap();
                q.cells[0].queue.push_back(QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:ready_at,enter:0.});
                q.cells[0].counters[0]=1.; q.ledger[0][0]=1.; q.totals[0]=1.;
                while q.t < 13.-1e-12 {
                    let h=dt.min(13.-q.t);
                    let os=if q.t==10. {(2..4).map(|id|QimAtom{id,tag:1,offset:0,mass:1.,birth:10.,target:10.,enter:10.}).collect()}else{vec![]};
                    road.qim_step(&mut q,h,os,&mut |_|{}).unwrap();
                    road.qim_check(&q).unwrap();
                }
                let actual:Vec<_>=q.cells[1].queue.iter().filter(|a|a.tag==1).map(|a|(a.id,a.enter)).collect();
                let expected=if ready_at==10. {vec![(2,11.),(3,12.)]}else{vec![(2,10.),(3,12.)]};
                assert_eq!(actual,expected);
                entries.push(q.ledger[0][2]+q.ledger[0][3]);
            }
            for &y in &entries {assert!((y-entries[0]).abs()<1e-12);}
        }
    }
    #[test]
    fn nodewait_fixed_history_trace_and_wait_survive_refinement() {
        let mut reference:Option<(Vec<(u32,u32,f64)>,f64)>=None;
        for dt in [2.,1.,0.5,0.25] {
            let road=V1Road::new_shared_routes("nodewait-trace".into(),dt,
                vec![vec![100.,10.,1.,1.5,100.,1.],vec![100.,10.,1.,1.5,100.,2.],vec![100.,10.,0.75,1.,20.,1.]],
                vec![None;3],vec![vec![0,2],vec![1,2],vec![2]],vec![(0,0),(1,0),(2,0)],vec![car_class()],
                vec![vec![0,1],vec![2]],vec![],10_000_000,Some(10_000_000),true).unwrap();
            let mut q=road.qim_blank_config(10.,&nodewait_config(true)).unwrap();
            for i in 0..2 {
                for (j,target) in [10.,10.5,10.5,11.].into_iter().enumerate() {
                    q.cells[i].queue.push_back(QimAtom{id:(4*i+j) as u32,tag:i as u32,offset:0,mass:1.,birth:0.,target,enter:0.});
                }
                q.cells[i].counters[0]=4.;
            }
            q.ledger[0][0]=8.; q.totals[0]=8.;
            let mut next=0usize; let offers=[10.25,11.,13.]; let mut trace=Vec::new();
            while q.t<120.-1e-12 {
                let h=dt.min(120.-q.t); let mut os=Vec::new();
                while next<offers.len() && offers[next]<=q.t+h {
                    os.push(QimAtom{id:8+next as u32,tag:2,offset:0,mass:1.,birth:offers[next],target:offers[next],enter:offers[next]});
                    next+=1;
                }
                road.qim_step(&mut q,h,os,&mut |e|trace.push((e.atom.id,e.from,e.end))).unwrap();
                road.qim_check(&q).unwrap();
            }
            assert_eq!(q.ledger[0][1],11.);
            trace.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            let y=q.ledger[0][2]+q.ledger[0][3];
            if let Some((old,old_y))=&reference {
                assert_eq!(trace.len(),old.len());
                for (a,b) in trace.iter().zip(old) {
                    assert_eq!((a.0,a.1),(b.0,b.1));
                    assert!((a.2-b.2).abs()<1e-10,"dt={dt}, {a:?} != {b:?}");
                }
                assert!((y-old_y).abs()<1e-8,"dt={dt}, Y={y} != {old_y}");
            } else {reference=Some((trace,y));}
        }
    }
    #[test]
    fn nodewait_guards_reject_before_offers_mutate_state() {
        let road=V1Road::new_shared_routes("nodewait-guard".into(),1.,
            vec![vec![100.,10.,1.,1.,100.,1.];3],vec![None;3],
            vec![vec![0,2],vec![1,2]],vec![(0,0),(1,0)],vec![car_class()],
            vec![vec![0],vec![1],vec![2]],vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut q=road.qim_blank_config(0.,&nodewait_config(true)).unwrap();
        let a=QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:0.,enter:0.};
        assert!(road.qim_step(&mut q,1.,vec![a],&mut |_|{}).unwrap_err().to_string().contains("ownership"));
        assert_eq!(q.t,0.); assert_eq!(q.ledger[0],[0.;5]); assert!(q.cells.iter().all(|c|c.pending.is_empty()));
        // Equality at the traversal lower bound is unsupported, not rounded into acceptance.
        assert!(road.qim_step(&mut q,10.,vec![a],&mut |_|{}).unwrap_err().to_string().contains("delays"));
        assert_eq!(q.totals,[0.;7]);
        for law in [QimLaw::SpatialQueue,QimLaw::V03Bulk] {
            let mut c=nodewait_config(true); c.law=law;
            assert!(road.qim_blank_config(0.,&c).is_err());
        }
        for flip in 0..3 {
            let mut c=nodewait_config(true);
            match flip {0=>c.holes_event=false,1=>c.source_event=false,_=>c.source_weighted=true}
            assert!(road.qim_blank_config(0.,&c).is_err());
        }
    }

    #[test]
    fn nodewait_saturated_receive_cannot_admit_on_roundoff_residue() {
        let road=V1Road::new_shared_routes("nodewait-roundoff".into(),1.,
            vec![vec![100.,10.,1.,1.,100.,1.],vec![100.,10.,1.,1.,100.,5.],vec![100.,10.,0.1,1.,100.,1.]],
            vec![None;3],vec![vec![0,2],vec![1,2],vec![2]],vec![(0,0),(1,0),(2,0)],vec![car_class()],
            vec![vec![0,1],vec![2]],vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut q=road.qim_blank_config(0.,&nodewait_config(true)).unwrap();
        for i in 0..2 {
            q.cells[i].queue.push_back(QimAtom{id:i as u32,tag:i as u32,offset:0,mass:1.,birth:0.,target:0.,enter:0.});
            q.cells[i].counters[0]=1.;
        }
        q.ledger[0][0]=2.;q.totals[0]=2.;
        road.qim_step(&mut q,1.,vec![QimAtom{id:2,tag:2,offset:0,mass:1.,birth:0.,target:0.,enter:0.}],&mut |_|{}).unwrap();
        road.qim_check(&q).unwrap();
        assert_eq!(q.cells[2].pending.len(),1,"a saturated destination cannot admit a whole source footprint on roundoff");
        assert_eq!(q.cells[2].queue.len(),2);
        assert_eq!(q.cells[2].src_debt,0.);
        assert_eq!(q.ledger[0][2],1.);
    }

    #[test]
    fn nodewait_exact_boundary_settlement_is_idempotent() {
        let road=V1Road::new_shared_routes("nodewait-boundary".into(),1.,
            vec![vec![100.,10.,1.,1.,100.,1.];2],vec![None;2],
            vec![vec![0,1],vec![1]],vec![(0,0),(1,0)],vec![car_class()],
            vec![vec![0],vec![1]],vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut q=road.qim_blank_config(10.,&nodewait_config(true)).unwrap();
        q.cells[0].queue.push_back(QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:10.,enter:0.});
        q.cells[0].counters[0]=1.;q.ledger[0][0]=1.;q.totals[0]=1.;
        let mut events=Vec::new();
        road.qim_step(&mut q,0.,vec![QimAtom{id:2,tag:1,offset:0,mass:1.,birth:10.,target:10.,enter:10.}],&mut |e|events.push(e)).unwrap();
        road.qim_check(&q).unwrap();
        assert_eq!(events.len(),1);
        assert_eq!(q.t,10.);assert_eq!(q.cells[0].debt,1.);assert_eq!(q.cells[1].pending.len(),1);
        assert_eq!(q.ledger[0][2]+q.ledger[0][3],0.);
        let before=format!("{q:?}");
        road.qim_step(&mut q,0.,vec![],&mut |_|panic!("repeated settlement emitted an extra event")).unwrap();
        assert_eq!(format!("{q:?}"),before,"zero settlement must not repay service or accumulate counters");
        road.qim_step(&mut q,1.,vec![],&mut |_|{}).unwrap();
        assert_eq!(q.cells[1].pending.len(),1,"positive interval excludes its right boundary");
        road.qim_step(&mut q,0.,vec![],&mut |_|{}).unwrap();
        road.qim_check(&q).unwrap();
        assert_eq!(q.cells[1].pending.len(),0);
        let a=q.cells[1].queue.iter().find(|a|a.id==2).unwrap();
        assert_eq!(a.enter,11.);assert_eq!(q.cells[1].src_debt,1.);assert_eq!(q.ledger[0][2],1.);
        let mut legacy=road.qim_blank_config(0.,&nodewait_config(false)).unwrap();
        assert!(road.qim_step(&mut legacy,0.,vec![],&mut |_|{}).is_err());
        assert!(road.qim_step(&mut q,-1.,vec![],&mut |_|{}).is_err());
    }

    #[test]
    fn event_clock_settles_only_service_due_at_the_represented_start() {
        let t = 39906.936302484566_f64;
        let ulp = f64::from_bits(t.to_bits() + 1) - t;
        let road = V1Road::new_shared_routes("coastal-residual".into(), 1.,
            vec![vec![100.,10.,1.,1.,100.,1.]], vec![None], vec![vec![0]],
            vec![(0,0)], vec![car_class()], vec![vec![0]], vec![],
            10_000_000, Some(10_000_000), true).unwrap();
        let mut cfg = nodewait_config(true);
        cfg.clock_events = true;
        for remaining in [ulp, 2.910366392328001e-12] {
            let mut q = road.qim_blank_config(t, &cfg).unwrap();
            q.cells[0].queue.push_back(QimAtom {
                id: 1, tag: 0, offset: 0, mass: 1., birth: 0., target: t, enter: 0.,
            });
            q.cells[0].debt = remaining;
            q.cells[0].debt_to = 1;
            let mut times = Vec::new();
            road.qim_step(&mut q, 0., vec![], &mut |e| times.push(e.end)).unwrap();
            if t + remaining == t {
                assert_eq!(times, [t]);
            } else {
                assert!(times.is_empty());
                assert_eq!(q.cells[0].debt, remaining);
            }
        }
    }

    fn nodewait_represented_service_deadline(rate:f64) {
        let road=V1Road::new_shared_routes("nodewait-represented-deadline".into(),1.,
            vec![vec![100.,10.,rate,rate,100.,1.]],vec![None],
            vec![vec![0]],vec![(0,0)],vec![car_class()],vec![vec![0]],
            vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut cfg=nodewait_config(true);cfg.law=QimLaw::PointQueue;cfg.clock_events=true;
        let mut q=road.qim_blank_config(24000.,&cfg).unwrap();
        q.cells[0].queue.push_back(QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:24000.,enter:0.});
        q.cells[0].debt=1.;q.cells[0].debt_to=1;
        q.cells[0].counters=[2.,1.,0.,24000.,0.];
        q.ledger[0]=[2.,1.,0.,0.,0.];q.totals=[2.,1.,0.,24000.,0.,0.,0.];
        road.qim_check(&q).unwrap();
        let mut preview=q.clone();let mut predicted=Vec::new();
        road.qim_step(&mut preview,1.,vec![],&mut|e|predicted.push(e)).unwrap();
        assert_eq!(predicted.len(),1);assert_eq!(predicted[0].atom.id,1);
        let boundary=predicted[0].end;
        assert_eq!(boundary,24000.+1./rate);
        let mut committed=Vec::new();
        road.qim_step(&mut q,boundary-24000.,vec![],&mut|e|committed.push(e)).unwrap();
        road.qim_check(&q).unwrap();
        assert!(committed.is_empty(),"positive prefix must exclude represented right endpoint: rate={rate},events={committed:?}");
        road.qim_step(&mut q,0.,vec![],&mut|e|committed.push(e)).unwrap();
        road.qim_check(&q).unwrap();
        assert_eq!(committed.len(),1,"boundary settlement must finish represented service: rate={rate},remaining={}",q.cells[0].debt);
        assert_eq!(committed[0].end,boundary);assert_eq!(committed[0].atom.id,1);
        road.qim_step(&mut q,0.,vec![],&mut|_|panic!("duplicate boundary output")).unwrap();
        assert_eq!(q.ledger[0][1],2.);
    }
    #[test]
    fn nodewait_represented_deadline_rounds_down(){nodewait_represented_service_deadline(3.);}
    #[test]
    fn nodewait_represented_deadline_rounds_up(){nodewait_represented_service_deadline(6.);}

    #[test]
    fn nodewait_isolated_source_respects_represented_boundary(){
        for rate in [3.,6.] {
            let road=V1Road::new_shared_routes("nodewait-isolated-deadline".into(),1.,
                vec![vec![100.,10.,rate,rate,100.,1.]],vec![None],
                vec![vec![0]],vec![(0,0)],vec![car_class()],vec![vec![0]],
                vec![],10_000_000,Some(10_000_000),true).unwrap();
            let mut cfg=nodewait_config(true);cfg.law=QimLaw::PointQueue;cfg.clock_events=true;
            let mut q=road.qim_blank_config(24000.,&cfg).unwrap();
            q.cells[0].queue.push_back(QimAtom{id:0,tag:0,offset:0,mass:1.,birth:24000.,target:24010.,enter:24000.});
            q.cells[0].src_debt=1.;q.cells[0].counters=[1.,0.,24000.,0.,0.];
            q.ledger[0]=[1.,0.,0.,0.,0.];q.totals=[1.,0.,24000.,0.,0.,0.,0.];
            road.qim_step(&mut q,0.,vec![QimAtom{id:1,tag:0,offset:0,mass:1.,birth:24000.,target:24000.,enter:24000.}],&mut |_|{}).unwrap();
            road.qim_check(&q).unwrap();
            let boundary=24000.+1./rate;
            road.qim_step(&mut q,boundary-24000.,vec![],&mut |_|panic!("no sink before free traversal")).unwrap();
            assert_eq!(q.cells[0].pending.len(),1,"source prefix is left limit,rate={rate}");
            road.qim_step(&mut q,0.,vec![],&mut |_|{}).unwrap();
            road.qim_check(&q).unwrap();
            assert!(q.cells[0].pending.is_empty(),"source debt must complete at represented boundary,rate={rate},debt={}",q.cells[0].src_debt);
            assert_eq!(q.cells[0].queue.iter().find(|a|a.id==1).unwrap().enter,boundary);
        }
    }

    #[test]
    fn nodewait_clock_hole_matures_at_its_represented_time(){
        let road=V1Road::new_shared_routes("nodewait-hole-boundary".into(),1.,
            vec![vec![100.,10.,1.,1.,100.,1.],vec![100.,10.,1.,1.,5.,1.]],
            vec![None;2],vec![vec![0,1]],vec![(0,0)],vec![car_class()],
            vec![vec![0],vec![1]],vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut cfg=nodewait_config(true);cfg.clock_events=true;
        let t=24000f64;let maturity=f64::from_bits(t.to_bits()+128);
        assert!(maturity>t && maturity-t<1e-9);
        let mut q=road.qim_blank_config(t,&cfg).unwrap();
        q.cells[0].queue.push_back(QimAtom{id:1,tag:0,offset:0,mass:1.,birth:0.,target:t,enter:0.});
        q.cells[0].counters[0]=1.;q.ledger[0][0]=1.;q.totals[0]=1.;
        q.cells[1].holes.push_back((maturity,5.));
        road.qim_check(&q).unwrap();
        let mut events=Vec::new();
        road.qim_step(&mut q,0.,vec![],&mut|e|events.push(e)).unwrap();
        assert!(events.is_empty(),"distinct future hole must not release storage during settlement");
        road.qim_step(&mut q,maturity-t,vec![],&mut|e|events.push(e)).unwrap();
        assert!(events.is_empty(),"positive interval excludes maturity endpoint");
        road.qim_step(&mut q,0.,vec![],&mut|e|events.push(e)).unwrap();
        road.qim_check(&q).unwrap();
        assert_eq!(events.len(),1);assert_eq!(events[0].end,maturity);
        assert_eq!(events[0].to,Some(1));
    }

fn nodewait_anchor_inert_cut_case(anchors: bool) {
    let t = 24008.433656517882f64;
    let rate = 0.9452214196324349f64;
    let cut = 24008.75f64; // A representable 1.25 s reporting-grid boundary.
    let end = t + 5.;
    let residual = 1. - rate * (cut - t);
    let direct = t + 1. / rate;
    let divided = cut + residual / rate;
    let ready = divided - 2.;
    let entered = ready - 10.;
    assert!(t < cut && cut < divided && divided < end);
    assert_eq!(ready - entered, 10.);
    assert_eq!(divided - ready, 2.);
    assert!(direct - ready > 2.);

    // Previously completed id0 used route[0]. Current id1 uses route[0,1].
    // The old service debt therefore points to sink sentinel n=2; after id1
    // crosses it points to cell1. This avoids any receiving-budget constraint
    // on the service interval responsible for the witness.
    let road = V1Road::new_shared_routes(
        "nodewait-inert-cut-mark".into(), 5.,
        vec![
            vec![100., 10., rate, rate, 100., 1.],
            vec![100., 10., 10., 10., 100., 1.],
        ],
        vec![None; 2],
        vec![vec![0], vec![0,1]],
        vec![(0,0), (1,0)],
        vec![car_class()],
        vec![vec![0], vec![1]],
        vec![], 10_000_000, Some(10_000_000), true,
    ).unwrap();
    let mut config = nodewait_config(true);
    config.law = QimLaw::PointQueue;
    config.clock_events = true;
    config.clock_anchors = anchors;
    let mut initial = road.qim_blank_config(t, &config).unwrap();
    initial.cells[0].queue.push_back(QimAtom {
        id:1, tag:1, offset:0, mass:1.,
        birth:entered, enter:entered, target:ready,
    });
    initial.cells[0].debt = 1.;
    initial.cells[0].debt_to = 2;
    if anchors { initial.cells[0].debt_epoch = Some(QimServiceEpoch::new(t,1.,rate).unwrap()); }
    // Ledger offsets describe one already-departed vehicle and one stored head.
    // Only equality of the identical prescribed initial offsets is used.
    let prior_entry = t - 20.;
    initial.cells[0].counters = [2.,1.,prior_entry+entered,t,0.];
    initial.ledger[0] = [2.,1.,0.,10.,0.];
    initial.totals = [2.,1.,prior_entry+entered,t,0.,0.,0.];
    road.qim_check(&initial).unwrap();

    let mut coarse = initial.clone();
    let mut coarse_events = Vec::new();
    road.qim_step(&mut coarse, end-t, vec![],
        &mut |e| coarse_events.push(e)).unwrap();
    road.qim_check(&coarse).unwrap();

    let mut split = initial;
    let mut split_events = Vec::new();
    road.qim_step(&mut split, cut-t, vec![],
        &mut |e| split_events.push(e)).unwrap();
    road.qim_check(&split).unwrap();
    assert!(split_events.is_empty(), "the extra cut precedes any passage");
    road.qim_step(&mut split, end-cut, vec![],
        &mut |e| split_events.push(e)).unwrap();
    road.qim_check(&split).unwrap();

    assert_eq!(coarse.t,end); assert_eq!(split.t,end);
    assert_eq!(coarse_events.len(),1); assert_eq!(split_events.len(),1);
    assert_eq!(coarse_events[0].atom.id,1); assert_eq!(split_events[0].atom.id,1);
    assert_eq!(coarse_events[0].to,Some(1)); assert_eq!(split_events[0].to,Some(1));
    assert_eq!(coarse.cells[1].queue.len(),1); assert_eq!(split.cells[1].queue.len(),1);
    let a = coarse.cells[1].queue.front().unwrap();
    let b = split.cells[1].queue.front().unwrap();
    println!("NODEWAIT_INERT_CUT direct={direct:.17} divided={divided:.17} ready={ready:.17} coarse_enter={:.17} split_enter={:.17} coarse_target={:.17} split_target={:.17}",
        a.enter,b.enter,a.target,b.target);
    // Require agreement of a future physical ready time. This deliberately
    // does not demand bit equality of hold or occupation accumulators.
    // The old event-clock control is verified to differ by >=2.5 s:
    // coarse wait>2 -> entry speed0; split wait==2 -> entry speed10.
    if anchors {
        assert_eq!(a.enter.to_bits(),b.enter.to_bits(),"stored absolute service deadline changed");
        assert_eq!(a.target.to_bits(),b.target.to_bits(),"inert cut changed downstream physical readiness");
    } else {
        assert!((a.target-b.target).abs() > 2.5,
            "v5 control must retain its verified physical counterexample");
        assert_eq!(a.enter,direct); assert_eq!(b.enter,divided);
    }
}


    #[test]
    fn nodewait_anchor_inert_cut_preserves_downstream_start_speed() {
        nodewait_anchor_inert_cut_case(true);
    }
    #[test]
    fn nodewait_event_clock_retains_inert_cut_control() {
        nodewait_anchor_inert_cut_case(false);
    }

    fn nodewait_anchor_config() -> QimConfig {
        let mut cfg = nodewait_config(true);
        cfg.law = QimLaw::PointQueue;
        cfg.clock_events = true;
        cfg.clock_anchors = true;
        cfg
    }

    #[test]
    fn adaptive_passage_anchor_two_link_carry_and_absorption() {
        let road = line_road(2, false);
        let mut state = road.qim_blank_config(0., &nodewait_anchor_config()).unwrap();
        state.adaptive_free = Some(BTreeMap::new());
        let mut admitted = Vec::new();
        let mut previously = BTreeMap::new();
        let mut crossings = Vec::new();
        for n in 0..120 {
            let offers = if n == 0 {
                (0..2).map(|id| QimAtom { id, tag:0,offset:0,mass:1.,birth:0.,target:0.,enter:0. }).collect()
            } else {Vec::new()};
            let mut events=Vec::new();
            road.qim_step(&mut state,1.,offers,&mut |e| events.push(e)).unwrap();
            admitted.extend_from_slice(&state.adaptive_entries);
            for e in events {
                let [_,time,exit]: [f64;3] = previously[&e.atom.id];
                assert_eq!(state.adaptive_passages[&e.atom.id],time);
                if e.to.is_some() {
                    let now=state.adaptive_free.as_ref().unwrap()[&e.atom.id];
                    assert_eq!(now[0],road.qim_boundary_speed(0,exit,e.start-(e.atom.enter+time)));
                    assert_eq!(now[1],road.qim_free_passage(1,0,now[0]).unwrap().elapsed_s);
                }
                crossings.push(e);
            }
            road.qim_check(&state).unwrap();
            let marks=state.adaptive_free.as_ref().unwrap();
            assert_eq!(marks.len(),state.cells.iter().map(|c|c.queue.len()).sum::<usize>());
            previously.clone_from(marks);
        }
        assert_eq!(admitted.len(),2);
        assert_eq!(crossings.iter().filter(|e|e.to==Some(1)).count(),2);
        assert_eq!(crossings.iter().filter(|e|e.to.is_none()).map(|e|e.atom.id).collect::<Vec<_>>(),vec![0,1]);
        assert!(state.adaptive_free.as_ref().unwrap().is_empty());
        println!("A03 anchor two links: 2 arrivals, 2 transfers, 2 sinks, exact free time receipts and FIFO order");
    }

    fn nodewait_anchor_changed_rate_case(source: bool, pieces: usize) -> (f64, f64) {
        let t = 24000.12345f64;
        let rate = 1.3f64;
        let a = t + 0.17;
        let b = t + 0.43;
        let c = t + 1.07;
        let d = t + 1.5;
        let end = t + 3.;
        let r1 = rate * 0.4;
        let r2 = rate * 0.7;
        // Independent piecewise service calculation at genuine rate changes only.
        let debt_a = 1. - rate * (a - t);
        let debt_b = debt_a - r1 * (b - a);
        let debt_d = debt_b - r2 * (d - c);
        let expected = d + debt_d / rate;
        assert!(d < expected && expected < end);
        let road = V1Road::new_shared_routes("nodewait-anchor-rate-changes".into(), 3.,
            vec![vec![100.,10.,rate,rate,100.,1.]], vec![None],
            vec![vec![0]], vec![(0,0)], vec![car_class()], vec![vec![0]],
            vec![(0,a,b,0.4),(0,b,c,0.),(0,c,d,0.7)],
            10_000_000,Some(10_000_000),true).unwrap();
        let mut q = road.qim_blank_config(t, &nodewait_anchor_config()).unwrap();
        if source {
            q.cells[0].queue.push_back(QimAtom {
                id:0,tag:0,offset:0,mass:1.,birth:t,enter:t,target:t+10.,
            });
            q.cells[0].src_debt = 1.;
            q.cells[0].src_debt_epoch = Some(QimServiceEpoch::new(t,1.,rate).unwrap());
            q.cells[0].counters = [1.,0.,t,0.,0.];
            q.ledger[0] = [1.,0.,0.,0.,0.];
            q.totals = [1.,0.,t,0.,0.,0.,0.];
            road.qim_check(&q).unwrap();
            road.qim_step(&mut q,0.,vec![QimAtom {
                id:1,tag:0,offset:0,mass:1.,birth:t,enter:t,target:t,
            }],&mut |_|{}).unwrap();
        } else {
            let ready = t - 1.;
            let entered = ready - 10.;
            q.cells[0].queue.push_back(QimAtom {
                id:1,tag:0,offset:0,mass:1.,birth:entered,enter:entered,target:ready,
            });
            q.cells[0].debt = 1.;
            q.cells[0].debt_to = 1;
            q.cells[0].debt_epoch = Some(QimServiceEpoch::new(t,1.,rate).unwrap());
            q.cells[0].counters = [2.,1.,entered+t-20.,t,0.];
            q.ledger[0] = [2.,1.,0.,0.,0.];
            q.totals = [2.,1.,entered+t-20.,t,0.,0.,0.];
        }
        road.qim_check(&q).unwrap();
        let mut exits = Vec::new();
        let mut start = t;
        for stop in [a,b,c,d,end] {
            for k in 1..=pieces {
                let cut = if k == pieces { stop } else { start + (stop-start) * k as f64 / pieces as f64 };
                let h = cut - q.t;
                road.qim_step(&mut q,h,vec![],&mut |e| exits.push(e.end)).unwrap();
                road.qim_check(&q).unwrap();
                road.qim_step(&mut q,0.,vec![],&mut |e| exits.push(e.end)).unwrap();
                road.qim_check(&q).unwrap();
            }
            if stop == c {
                let epoch = if source { q.cells[0].src_debt_epoch } else { q.cells[0].debt_epoch }.unwrap();
                assert_eq!(epoch.rate,0.);
                assert_eq!(epoch.start.to_bits(),b.to_bits(),"pause must start at the real capacity change");
                assert_eq!(epoch.deadline.to_bits(),b.to_bits());
                assert_eq!(epoch.debt.to_bits(),debt_b.to_bits(),"inert pause cuts cannot repay service");
            }
            start = stop;
        }
        let actual = if source {
            assert!(exits.is_empty(),"positive free traversal keeps both source vehicles inside");
            let atom = q.cells[0].queue.iter().find(|a|a.id==1).unwrap();
            (atom.enter,atom.target)
        } else {
            assert_eq!(exits.len(),1);
            (exits[0],exits[0])
        };
        assert_eq!(actual.0.to_bits(),expected.to_bits(),
            "non-dyadic rate/pause history source={source} pieces={pieces}");
        actual
    }
    #[test]
    fn nodewait_anchor_road_rate_change_pause_and_resume() {
        let coarse = nodewait_anchor_changed_rate_case(false,1);
        for pieces in [2,3,7] {
            let fine = nodewait_anchor_changed_rate_case(false,pieces);
            assert_eq!(coarse.0.to_bits(),fine.0.to_bits());
        }
    }
    #[test]
    fn nodewait_anchor_isolated_source_rate_change_pause_and_resume() {
        let coarse = nodewait_anchor_changed_rate_case(true,1);
        for pieces in [2,3,7] {
            let fine = nodewait_anchor_changed_rate_case(true,pieces);
            assert_eq!(coarse.0.to_bits(),fine.0.to_bits());
            assert_eq!(coarse.1.to_bits(),fine.1.to_bits());
        }
    }
    #[test]
    fn nodewait_anchor_state_rejects_unbound_and_corrupted_epochs() {
        let t = 24000f64;
        let road = V1Road::new_shared_routes("nodewait-anchor-state".into(), 1.,
            vec![vec![100.,10.,0.9,0.9,100.,1.]],vec![None],
            vec![vec![0]],vec![(0,0)],vec![car_class()],vec![vec![0]],
            vec![],10_000_000,Some(10_000_000),true).unwrap();
        let mut valid = road.qim_blank_config(t,&nodewait_anchor_config()).unwrap();
        valid.cells[0].debt = 1.;
        valid.cells[0].debt_to = 1;
        valid.cells[0].debt_epoch = Some(QimServiceEpoch::new(t,1.,0.9).unwrap());
        valid.cells[0].counters = [1.,1.,t-20.,t,0.];
        valid.ledger[0] = [1.,1.,0.,0.,0.];
        valid.totals = [1.,1.,t-20.,t,0.,0.,0.];
        road.qim_check(&valid).unwrap();
        for corruption in 0..7 {
            let mut q = valid.clone();
            match corruption {
                0 => q.cells[0].debt_epoch = None,
                1 => q.cells[0].debt = f64::from_bits(1f64.to_bits()-1),
                2 => {
                    let e=q.cells[0].debt_epoch.as_mut().unwrap();
                    e.deadline=f64::from_bits(e.deadline.to_bits()+1);
                }
                3 => q.cells[0].debt_epoch.as_mut().unwrap().rate = -0.9,
                4 => q.cells[0].debt_epoch.as_mut().unwrap().start = t+1.,
                5 => q.cells[0].debt_to = usize::MAX,
                _ => q.clock_anchors = false,
            }
            assert!(road.qim_check(&q).is_err(),"accepted corrupted epoch {corruption}");
        }
        let mut paused = valid.clone();
        paused.cells[0].debt_epoch = Some(QimServiceEpoch::new(t,1.,0.).unwrap());
        road.qim_check(&paused).unwrap();
        paused.cells[0].debt_epoch.as_mut().unwrap().deadline = t+1.;
        assert!(road.qim_check(&paused).is_err());
        let mut incompatible = nodewait_anchor_config();
        incompatible.clock_events = false;
        assert!(road.qim_blank_config(t,&incompatible).is_err());
    }

    #[test]
    fn q06_scratch_reuse_and_signal_cache_bit_identity() {
        // 3-link merge into link 2 with signal (cycle=30, green=15, offset=5) and closure window
        let road = V1Road::new_shared_routes(
            "q06-scratch-parity".into(),
            1.25,
            vec![
                vec![120., 12., 0.8, 0.8, 30., 1.0],
                vec![120., 12., 0.8, 0.8, 30., 1.5],
                vec![150., 12., 0.8, 0.8, 25., 1.0],
            ],
            vec![Some((30., 15., 5.)), Some((30., 15., 20.)), None],
            vec![vec![0, 2], vec![1, 2]],
            vec![(0, 0), (1, 0)],
            vec![car_class()],
            vec![vec![0, 1], vec![2]],
            vec![(2, 60., 75., 0.25)],
            10_000_000,
            Some(10_000_000),
            true,
        )
        .unwrap();
        let cfg = QimConfig {
            law: QimLaw::KinematicWave,
            admission: QimAdmission::WholeFootprint,
            wave_speed: 5.0,
            scale: 1.0,
            extra_routes: Arc::new(Vec::new()),
            holes_event: true,
            source_event: true,
            fair_merge: true,
            admit_offer: true,
            wait_from_offer: true,
            source_weighted: false,
            source_causal: false,
            clock_events: false,
            clock_anchors: false,
            cycle_guard_causal: true,
        };
        let mut s_fresh = road.qim_blank_config(0., &cfg).unwrap();
        let mut s_reuse = road.qim_blank_config(0., &cfg).unwrap();
        let mut scratch = QimStepScratch::default();
        let mut next_id = 1u32;
        for step in 0..120usize {
            let t = step as f64 * 1.25;
            let mut offers = Vec::new();
            if step < 80 {
                for tag in 0..2u32 {
                    offers.push(QimAtom {
                        id: next_id,
                        tag,
                        offset: 0,
                        mass: 1.0,
                        birth: t,
                        target: t,
                        enter: t,
                    });
                    next_id += 1;
                }
            }
            let mut ev_f = Vec::new();
            let mut ev_r = Vec::new();
            let st_f = road.qim_step(&mut s_fresh, 1.25, offers.clone(), &mut |e| ev_f.push(e)).unwrap();
            let st_r = road.qim_step_with_scratch(&mut s_reuse, 1.25, offers, &mut scratch, &mut |e| ev_r.push(e)).unwrap();
            assert_eq!(st_f.transfers, st_r.transfers, "transfers step {step}");
            assert_eq!(st_f.sinks, st_r.sinks, "sinks step {step}");
            assert_eq!(st_f.admissions, st_r.admissions, "admissions step {step}");
            assert_eq!(ev_f.len(), ev_r.len(), "events len step {step}");
            for (a, b) in ev_f.iter().zip(ev_r.iter()) {
                assert_eq!(a.atom.id, b.atom.id);
                assert_eq!(a.from, b.from);
                assert_eq!(a.to, b.to);
                assert_eq!(a.start.to_bits(), b.start.to_bits());
                assert_eq!(a.end.to_bits(), b.end.to_bits());
            }
            assert_eq!(s_fresh.t.to_bits(), s_reuse.t.to_bits());
            assert_eq!(s_fresh.totals.map(f64::to_bits), s_reuse.totals.map(f64::to_bits));
            assert_eq!(s_fresh.ledger[0].map(f64::to_bits), s_reuse.ledger[0].map(f64::to_bits));
            for i in 0..3 {
                assert_eq!(s_fresh.cells[i].queue.len(), s_reuse.cells[i].queue.len());
                assert_eq!(s_fresh.cells[i].holes.len(), s_reuse.cells[i].holes.len());
                assert_eq!(s_fresh.cells[i].debt.to_bits(), s_reuse.cells[i].debt.to_bits());
                assert_eq!(s_fresh.cells[i].share.to_bits(), s_reuse.cells[i].share.to_bits());
            }
        }
        // Signal boundary crossing rejection must also match identically with warm cache
        let mut s_err = road.qim_blank_config(0., &cfg).unwrap();
        let err_f = road.qim_step(&mut s_err.clone(), 10.0, vec![], &mut |_| {});
        let err_r = road.qim_step_with_scratch(&mut s_err, 10.0, vec![], &mut scratch, &mut |_| {});
        assert!(err_f.is_err() && err_r.is_err(), "signal boundary crossing must fail identically");
    }

    #[test]
    fn qim_no_sink_before_strict_soundness_2000_trials() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next_u64 = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            seed >> 32
        };
        let mut strict_extra_true = 0usize;
        let mut strict_total_true = 0usize;
        for trial in 0..2000usize {
            let cap = 0.25 + ((next_u64() % 16) as f64) * 0.125;
            let s1 = 10.0 + ((next_u64() % 4) as f64) * 5.0;
            let red = (next_u64() % 4) == 0;
            let closed_down = (next_u64() % 5) == 0;
            let windows = if closed_down {
                vec![(1, 0.0, 100.0, 0.0)]
            } else {
                vec![]
            };
            let signals = if red {
                vec![Some((10.0, 5.0, 0.0)), None]
            } else {
                vec![None, None]
            };
            let road = V1Road::new_shared_routes(
                "q09-strict-no-sink".into(),
                1.0,
                vec![
                    vec![50.0, 10.0, cap, cap, 200.0, 1.0],
                    vec![50.0, 10.0, cap, cap, s1, 1.0],
                ],
                signals,
                vec![vec![0, 1], vec![0], vec![1]],
                vec![(0, 0), (1, 0), (2, 0)],
                vec![car_class()],
                vec![vec![0], vec![1]],
                windows,
                10_000_000,
                Some(10_000_000),
                true,
            )
            .unwrap();
            let t = if red { 6.0 } else { 1.0 };
            let dt = 0.25 + ((next_u64() % 8) as f64) * 0.25;
            let end = t + dt;
            let cfg = QimConfig {
                law: QimLaw::KinematicWave,
                admission: QimAdmission::WholeFootprint,
                wave_speed: 5.0,
                scale: 1.0,
                extra_routes: Arc::new(Vec::new()),
                holes_event: true,
                source_event: true,
                fair_merge: true,
                admit_offer: true,
                wait_from_offer: true,
                source_weighted: false,
                source_causal: true,
                clock_events: true,
                clock_anchors: true,
                cycle_guard_causal: true,
            };
            let mut s = road.qim_blank_config(t, &cfg).unwrap();
            road.qim_prepare_causal(&mut s, dt).unwrap();
            // Populate cell 1 (downstream) with 0..floor(s1/5) vehicles
            let cap_n = (s1 / 5.0) as usize;
            let occ_n = (next_u64() as usize) % (cap_n + 1);
            for k in 0..occ_n {
                s.cells[1].queue.push_back(QimAtom {
                    id: 100 + k as u32,
                    tag: 2,
                    offset: 0,
                    mass: 1.0,
                    birth: 0.0,
                    target: end + 2.0 + k as f64,
                    enter: 0.0,
                });
                s.totals[0] += 1.0;
                s.ledger[0][0] += 1.0;
            }
            // Populate cell 0 with a FIFO-monotone chain of transfer + sink atoms
            let q0_len = 1 + ((next_u64() as usize) % 4);
            let mut tgt = t - 0.5 + ((next_u64() % 10) as f64) * 0.15;
            for k in 0..q0_len {
                if k > 0 {
                    tgt += ((next_u64() % 6) as f64) * 0.15;
                }
                let tag = if (next_u64() % 2) == 0 { 0 } else { 1 };
                s.cells[0].queue.push_back(QimAtom {
                    id: 1 + k as u32,
                    tag,
                    offset: 0,
                    mass: 1.0,
                    birth: 0.0,
                    target: tgt,
                    enter: 0.0,
                });
                s.totals[0] += 1.0;
                s.ledger[0][0] += 1.0;
            }
            if (next_u64() % 2) == 0 {
                let rem = 0.1 + ((next_u64() % 9) as f64) * 0.1;
                let rate = cap * (0.25 + ((next_u64() % 4) as f64) * 0.25);
                s.cells[0].debt = rem;
                s.cells[0].debt_epoch = Some(QimServiceEpoch::new(t, rem, rate).unwrap());
                s.cells[0].debt_to = 1;
            }
            let base = road.qim_no_sink_before(&s, end);
            let strict = road.qim_no_sink_before_strict(&s, end);
            if base {
                assert!(strict, "trial {trial}: strict must imply base");
            }
            if strict {
                strict_total_true += 1;
                if !base {
                    strict_extra_true += 1;
                }
                let mut ev = Vec::new();
                let st = road.qim_step(&mut s.clone(), dt, vec![], &mut |e| ev.push(e)).unwrap();
                assert_eq!(st.sinks, 0, "trial {trial}: strict returned true but sinks={}", st.sinks);
                assert!(ev.iter().all(|e| e.to.is_some()), "trial {trial}: emitted sink event");
            }
        }
        assert!(strict_total_true > 500, "expected ample true cases: {strict_total_true}");
        assert!(strict_extra_true > 200, "expected strict to eliminate false alarms: {strict_extra_true}");
    }

    fn q17_merge_road() -> V1Road {
        let mut groups = vec![
            vec![100.0, 14.0, 1.1, 1.1, 200.0, 3.0],
            vec![100.0, 14.0, 1.1, 1.1, 200.0, 3.0],
            vec![6.0, 14.0, 1.1, 1.1, 6.0, 3.0],
        ];
        let mut incoming = vec![vec![0, 1], vec![2]];
        for i in 3..600 {
            groups.push(vec![100.0, 14.0, 1.1, 1.1, 200.0, 3.0]);
            incoming.push(vec![i]);
        }
        let classes = vec![vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]];
        V1Road::new_shared_routes(
            "q17-hold-merge".into(),
            10.0,
            groups,
            vec![None; 600],
            vec![vec![0, 2], vec![1, 2]],
            vec![(0, 0), (1, 0)],
            classes,
            incoming,
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .unwrap()
    }

    fn q17_cfg() -> QimConfig {
        let mut cfg = nodewait_config(true);
        cfg.clock_events = true;
        cfg.clock_anchors = true;
        cfg.fair_merge = true;
        cfg
    }

    fn q17_atom(id: u32, tag: u32, target: f64) -> QimAtom {
        QimAtom { id, tag, offset: 0, mass: 1.0, birth: 0.0, target, enter: 0.0 }
    }

    #[test]
    fn q17_lawful_hold_no_hold_on_insufficient_space() {
        let road = q17_merge_road();
        let cfg = q17_cfg();
        let rules = std::sync::Arc::from(vec![q16_causal::HoldRule {
            vehicle_id: 1, offset: 0, from_cell: 0, to_cell: 2, release_t: 5.0,
        }]);
        let run = |mode: q16_causal::HoldMode| -> Vec<q16_causal::RawQ16EventKind> {
            let mut s = road.qim_blank_config(0.25, &cfg).unwrap();
            s.cells[2].queue.push_back(q17_atom(99, 0, 999.0)); // occupies 5.0m of 6.0m -> space = 1.0m
            s.cells[0].queue.push_back(q17_atom(1, 0, 0.0));
            s.totals[0] = 2.0;
            s.ledger[0][0] = 2.0;
            let mut sc = QimStepScratch::default();
            sc.q16_hold_mode = mode;
            sc.q16_hold_rules = Some(std::sync::Arc::clone(&rules));
            sc.q16_rule_latched = vec![false];
            sc.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
            road.qim_step_with_scratch(&mut s, 0.25, vec![], &mut sc, &mut |_| {}).unwrap();
            sc.q16_step_capture.unwrap().events.into_iter().map(|e| e.kind).collect()
        };
        let lawful = run(q16_causal::HoldMode::LawfulQ17);
        assert!(
            !lawful.iter().any(|k| matches!(k, q16_causal::RawQ16EventKind::HoldHeld { .. })),
            "LawfulQ17 must NOT hold when space=1.0m < required=5.0m: {lawful:?}"
        );
        let legacy = run(q16_causal::HoldMode::LegacyQ16PreCand);
        assert!(
            legacy.iter().any(|k| matches!(k, q16_causal::RawQ16EventKind::HoldHeld { space_m, required_m, .. } if *space_m < *required_m)),
            "LegacyQ16PreCand must reproduce premature hold on insufficient space: {legacy:?}"
        );
    }

    #[test]
    fn q17_lawful_hold_contested_winner_zero_unearned_share_and_fifo() {
        let road = q17_merge_road();
        let cfg = q17_cfg();
        let rules = std::sync::Arc::from(vec![q16_causal::HoldRule {
            vehicle_id: 0, offset: 0, from_cell: 0, to_cell: 2, release_t: 5.0,
        }]);
        let mut s = road.qim_blank_config(0.25, &cfg).unwrap();
        s.cells[0].queue.push_back(q17_atom(0, 0, 0.0));
        s.cells[0].queue.push_back(q17_atom(2, 0, 0.0)); // behind 0 on cell 0 (must NOT overtake!)
        s.cells[1].queue.push_back(q17_atom(1, 1, 0.0));
        s.totals[0] = 3.0;
        s.ledger[0][0] = 3.0;
        let mut sc = QimStepScratch::default();
        sc.q16_hold_mode = q16_causal::HoldMode::LawfulQ17;
        sc.q16_hold_rules = Some(rules);
        sc.q16_rule_latched = vec![false];
        sc.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
        let mut moves = Vec::new();
        road.qim_step_with_scratch(&mut s, 0.25, vec![], &mut sc, &mut |e| moves.push((e.atom.id, e.from, e.to))).unwrap();
        let evs = sc.q16_step_capture.unwrap().events;
        assert!(evs.iter().any(|e| matches!(e.kind, q16_causal::RawQ16EventKind::HoldHeld { atom_id: 0, contested: true, space_m, required_m, .. } if space_m >= required_m)), "evs={evs:?}");
        assert_eq!(s.cells[0].share, 0.0, "held head must receive zero unearned share credit");
        assert_eq!(s.cells[0].queue.front().map(|a| a.id), Some(0), "FIFO violated: id=0 displaced");
        assert!(moves.iter().any(|&(id, f, to)| id == 1 && f == 1 && to == Some(2)), "runner-up id=1 must enter cell 2");
        assert!(!moves.iter().any(|&(id, _, _)| id == 2), "FIFO violated: id=2 overtook held id=0");
    }

    #[test]
    fn q17_lawful_hold_observer_on_vs_off_and_empty_mask_parity() {
        let road = q17_merge_road();
        let cfg = q17_cfg();
        let run = |with_obs: bool, with_unmatched_rule: bool| -> String {
            let mut s = road.qim_blank_config(0.25, &cfg).unwrap();
            s.cells[0].queue.push_back(q17_atom(0, 0, 0.0));
            s.cells[1].queue.push_back(q17_atom(1, 1, 0.0));
            s.totals[0] = 2.0;
            s.ledger[0][0] = 2.0;
            let mut sc = QimStepScratch::default();
            sc.q16_hold_mode = q16_causal::HoldMode::LawfulQ17;
            if with_unmatched_rule {
                sc.q16_hold_rules = Some(std::sync::Arc::from(vec![q16_causal::HoldRule {
                    vehicle_id: 99999, offset: 0, from_cell: 0, to_cell: 2, release_t: 5.0,
                }]));
                sc.q16_rule_latched = vec![false];
            }
            if with_obs {
                sc.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
            }
            for _ in 0..16 {
                road.qim_step_with_scratch(&mut s, 0.25, vec![], &mut sc, &mut |_| {}).unwrap();
            }
            format!("{s:?}")
        };
        let base = run(false, false);
        assert_eq!(run(true, false), base, "observer ON must be bit-identical to observer OFF");
        assert_eq!(run(true, true), base, "non-firing rule must be bit-identical to no-hold");
    }

    #[test]
    fn q17_lawful_hold_mid_hold_and_post_release_restart_parity() {
        let road = q17_merge_road();
        let cfg = q17_cfg();
        let rules = std::sync::Arc::from(vec![q16_causal::HoldRule {
            vehicle_id: 0, offset: 0, from_cell: 0, to_cell: 2, release_t: 5.0,
        }]);
        let make_sc = || {
            let mut sc = QimStepScratch::default();
            sc.q16_hold_mode = q16_causal::HoldMode::LawfulQ17;
            sc.q16_hold_rules = Some(std::sync::Arc::clone(&rules));
            sc.q16_rule_latched = vec![false];
            sc.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
            sc
        };
        let mut s_dir = road.qim_blank_config(0.25, &cfg).unwrap();
        s_dir.cells[0].queue.push_back(q17_atom(0, 0, 0.0));
        s_dir.totals[0] = 1.0;
        s_dir.ledger[0][0] = 1.0;
        let mut sc_dir = make_sc();
        let mut s_mid = None;
        for step in 0..48 {
            if step == 12 {
                s_mid = Some(s_dir.clone());
            }
            road.qim_step_with_scratch(&mut s_dir, 0.25, vec![], &mut sc_dir, &mut |_| {}).unwrap();
        }
        let mut s_res = s_mid.unwrap();
        let mut sc_res = make_sc();
        let mut saw_release = false;
        let mut saw_pass = false;
        for _ in 12..48 {
            road.qim_step_with_scratch(&mut s_res, 0.25, vec![], &mut sc_res, &mut |_| {}).unwrap();
            if let Some(cap) = sc_res.q16_step_capture.as_mut() {
                for ev in &cap.events {
                    if matches!(ev.kind, q16_causal::RawQ16EventKind::HoldReleased { atom_id: 0, .. }) { saw_release = true; }
                    if matches!(ev.kind, q16_causal::RawQ16EventKind::HoldPassed { atom_id: 0, .. }) { saw_pass = true; }
                }
                cap.events.clear();
            }
        }
        assert!(saw_release && saw_pass, "resumed run must release and pass after t=5.0");
        assert_eq!(format!("{s_res:?}"), format!("{s_dir:?}"), "mid-hold restart must match direct run");
    }

}
