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

pub(crate) const QIM_ROAD_ID: &str = "qim-road-v3";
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
    /// Next cell of the vehicle that created `debt` (cell count = sink; usize::MAX = none).
    pub debt_to: usize,
}
impl QimCell {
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
            debt_to: usize::MAX,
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
}
impl QimConfig {
    pub(crate) fn new(law: QimLaw) -> Self {
        Self { law, admission: QimAdmission::WholeFootprint, wave_speed: QIM_DEFAULT_WAVE_SPEED, scale: 1.0,
            extra_routes: std::sync::Arc::new(Vec::new()) }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct QimRoadState {
    pub law: QimLaw,
    pub admission: QimAdmission,
    pub wave_speed: f64,
    pub scale: f64,
    pub extra_routes: QimRouteExt,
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
    pub atoms_on_road: usize,
    pub atoms_pending: usize,
    pub transfers: usize,
    pub sinks: usize,
    pub admissions: usize,
    pub node_iterations: u64,
    pub node_iteration_max: u64,
    pub readiness_evaluations: u64,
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
        for (p, k) in cfg.extra_routes.iter() {
            if p.is_empty() || p.iter().any(|&c| c >= self.groups.len()) || *k >= self.classes.len() {
                return Err(val("QIM route extension outside the registry"));
            }
        }
        let cells = (0..self.groups.len()).map(|_| QimCell::blank()).collect();
        Ok(QimRoadState {
            law: cfg.law,
            admission: cfg.admission,
            wave_speed: cfg.wave_speed,
            scale: cfg.scale,
            extra_routes: cfg.extra_routes.clone(),
            t,
            cells,
            totals: [0.; 7],
            ledger: vec![[0.; 5]; self.classes.len()],
        })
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
    fn qim_storage(&self, s: &QimRoadState, i: usize) -> f64 {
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
        m.passage(self.groups[i][0])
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

    /// Original `motion` arithmetic with class masses taken from atoms. For any cell
    /// whose packets contain the same multiset of (class, mass) rows this returns a
    /// bit-identical `Motion` (the class reduction is an exactly rounded sum).
    pub(crate) fn qim_motion(&self, i: usize, c: &QimCell, dt: f64, factor: f64) -> CoreResult<Motion> {
        self.qim_motion_ext(&[], i, c, dt, factor)
    }
    pub(crate) fn qim_motion_ext(&self, ext: &[(Vec<usize>, usize)], i: usize, c: &QimCell, dt: f64, factor: f64) -> CoreResult<Motion> {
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

    /// Validate offers and push them, in the given order, into the pending (source)
    /// queue of the first path cell. Offers are atoms with offset 0.
    fn qim_offer(&self, s: &mut QimRoadState, offers: Vec<QimAtom>) -> CoreResult<()> {
        let t = s.t;
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        for mut a in offers {
            let tag = a.tag as usize;
            if tag >= self.routes.len() + ext.len() || !(a.mass > 0.) || !a.mass.is_finite() || !finite_nonnegative(a.birth) || a.birth > t + 1e-9 {
                return Err(val("QIM invalid offer"));
            }
            a.offset = 0;
            a.target = t;
            a.enter = t;
            let first = self.qim_path_ext(ext, a.tag)[0];
            let k = self.qim_class_ext(ext, a.tag);
            s.ledger[k][0] += a.mass;
            s.totals[0] += a.mass;
            s.totals[2] += a.mass * a.birth;
            s.totals[6] += a.mass * t - a.mass * a.birth;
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
        if self.classes.len() > 3 {
            return Err(val("QIM supports at most three vehicle classes (latent array)"));
        }
        if !dt.is_finite() || dt <= 0. {
            return Err(val("positive finite interval required"));
        }
        let t = s.t;
        let end = t + dt;
        for &(_, a, b, _) in &self.windows {
            if (t + 1e-10 < a && a < end - 1e-10) || (t + 1e-10 < b && b < end - 1e-10) {
                return Err(val("interval crosses a closure boundary"));
            }
        }
        for &(cycle, green, offset) in self.signals.iter().flatten() {
            for phase in [0., green] {
                let edge = offset + phase + (((t - offset - phase) / cycle).floor() + 1.) * cycle;
                if t + 1e-10 < edge && edge < end - 1e-10 {
                    return Err(val("interval crosses a signal boundary"));
                }
            }
        }
        let ext_arc = s.extra_routes.clone();
        let ext: &[(Vec<usize>, usize)] = &ext_arc;
        let whole = s.admission == QimAdmission::WholeFootprint;
        let waves = s.law == QimLaw::KinematicWave;
        let scale = s.scale;
        let wave_speed = s.wave_speed;
        let mut stats = QimTickStats::default();
        self.qim_offer(s, offers)?;
        // Source waiting accrues for every pending atom, exactly like the original
        // ledger term dt*mass over pending parts after offer insertion.
        let mut source_wait = 0.;
        for c in &s.cells {
            for a in &c.pending {
                source_wait += dt * a.mass;
                let k = self.qim_class(ext, a);
                s.ledger[k][2] += dt * a.mass;
            }
        }
        let n = self.groups.len();
        let factor: Vec<f64> = (0..n).map(|i| self.factor(i, t + dt / 2.)).collect();
        let receive: Vec<f64> = (0..n).map(|i| self.groups[i][2] * factor[i] * scale).collect();
        let mut free: Vec<f64> = receive.iter().map(|r| r * dt).collect();
        // Kinematic wave: a hole that reaches the upstream end by the end of this step is
        // available to this step's receiving budget (the LTM receiving function uses
        // N_down(t + dt - L/w)).
        if waves {
            for c in s.cells.iter_mut() {
                while let Some(&(r, _)) = c.holes.front() {
                    if r <= end + 1e-9 {
                        c.holes.pop_front();
                    } else {
                        break;
                    }
                }
            }
        }
        // Storage held by vehicles that have started service. Whole-footprint rule: a claim
        // of the whole footprint on the next cell (head) or on the first cell (source). Legacy
        // v2 rule: credit x footprint, the share the fluid law would already have moved.
        let mut reserved = vec![0f64; n];
        for c in s.cells.iter() {
            if let Some(a) = c.queue.front() {
                if whole {
                    if c.head_claim {
                        if let Some(j) = self.qim_dest(ext, a) {
                            reserved[j] += a.mass * self.qim_footprint(ext, a.tag);
                        }
                    }
                } else if c.credit > 0. {
                    if let Some(j) = self.qim_dest(ext, a) {
                        reserved[j] += c.credit * self.qim_footprint(ext, a.tag);
                    }
                }
            }
        }
        for (i, c) in s.cells.iter().enumerate() {
            if let Some(a) = c.pending.front() {
                if whole {
                    if c.pending_claim {
                        reserved[i] += a.mass * self.qim_footprint(ext, a.tag);
                    }
                } else if c.pending_credit > 0. {
                    reserved[i] += c.pending_credit * self.qim_footprint(ext, a.tag);
                }
            }
        }
        let mut space: Vec<f64> = (0..n)
            .map(|i| {
                let occ = sum(s.cells[i].queue.iter().map(|a| a.mass * self.qim_footprint(ext, a.tag)));
                let holes = if waves { sum(s.cells[i].holes.iter().map(|h| h.1)) } else { 0. };
                (self.qim_storage(s, i) - occ - reserved[i] - holes).max(0.)
            })
            .collect();
        // Motion of every cell from the old state; ready times of the atoms that can
        // reach the downstream end inside this step. Atoms are ordered by target.
        let mut motions = Vec::with_capacity(n);
        let mut ready: Vec<Vec<f64>> = Vec::with_capacity(n);
        let bulk = s.law == QimLaw::V03Bulk;
        for i in 0..n {
            let c = &s.cells[i];
            if !bulk {
                // Queue laws: absolute ready times stored in `target`, FIFO-monotone.
                let mut r = Vec::new();
                for a in &c.queue {
                    let off = a.target - t;
                    if off <= dt + 1e-10 {
                        r.push(off.max(0.));
                    } else {
                        break;
                    }
                }
                ready.push(r);
                let idle = Motion {
                    dx: 0., speed: 0., v0: 0., target: 0., tau: 1., accel: 1., brake: 1.,
                    latent: BTreeMap::new(), initial: BTreeMap::new(), hazards: BTreeMap::new(),
                };
                motions.push((idle, 0.));
                continue;
            }
            let m = self.qim_motion_ext(ext, i, c, dt, factor[i])?;
            let distance = sum(c.queue.iter().map(|a| a.mass * m.dx.min((a.target - c.x).max(0.))));
            let mut r = Vec::new();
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
            ready.push(r);
            motions.push((m, distance));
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
        // Node service: event-driven within the step, indivisible vehicles.
        let mut position = vec![0usize; n];
        let mut incoming: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); n];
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
            for inc in self.incoming.iter() {
                let mut cursor = 0.0f64;
                let mut iterations = 0u64;
                loop {
                    iterations += 1;
                    if iterations > 4_000_000 {
                        return Err(budget("QIM node event bound (4e6) exceeded"));
                    }
                    let mut cands: Vec<(f64, usize)> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        let p = position[i];
                        if c.debt > 0. || p >= c.queue.len() || p >= ready[i].len() {
                            continue;
                        }
                        if ready[i][p] <= cursor {
                            cands.push((ready[i][p], i));
                        }
                    }
                    cands.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
                    for (r, i) in cands {
                        if !(send_of(i) > 0.) {
                            continue;
                        }
                        let a = s.cells[i].queue[position[i]];
                        let j = self.qim_dest(ext, &a);
                        let fp = a.mass * self.qim_footprint(ext, a.tag);
                        if let Some(j) = j {
                            if !(free[j] > 1e-13) || space[j] + QIM_SPACE_EPS < fp {
                                continue;
                            }
                            space[j] = (space[j] - fp).max(0.);
                        }
                        let cross = t + cursor;
                        position[i] += 1;
                        let k = self.qim_class(ext, &a);
                        s.ledger[k][3] += a.mass * (cursor - r).max(0.);
                        let c = &mut s.cells[i];
                        c.debt = a.mass;
                        c.debt_to = j.unwrap_or(n);
                        c.counters[1] += a.mass;
                        c.counters[3] += a.mass * cross;
                        if waves {
                            c.holes.push_back((cross + self.groups[i][0] / wave_speed, fp));
                        }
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
                                let waited = cross - a.target > 2.0;
                                (if waited { 0. } else { self.qim_free_speed(i, k) }, self.classes[k][7])
                            };
                            let mut b = a;
                            b.offset += 1;
                            b.enter = cross;
                            incoming[j].push((b, mark));
                            stats.transfers += 1;
                        } else {
                            sink += a.mass;
                            s.ledger[k][1] += a.mass;
                            exit1 += a.mass * cross;
                            stats.sinks += 1;
                        }
                    }
                    // Service of the outstanding debts at the original node allocation rates.
                    let mut beta: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                    let mut future: Vec<f64> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        if c.debt > 0. {
                            beta.insert(i, BTreeMap::from([(c.debt_to, 1.0)]));
                        } else {
                            let p = position[i];
                            if p < c.queue.len() && p < ready[i].len() && ready[i][p] > cursor && ready[i][p] < dt {
                                future.push(ready[i][p]);
                            }
                        }
                    }
                    let send: BTreeMap<usize, f64> = beta.keys().map(|&i| (i, send_of(i))).collect();
                    let rec: BTreeMap<usize, f64> = beta
                        .values()
                        .flat_map(|b| b.keys().filter(|&&j| j < n).map(|&j| (j, if free[j] > 1e-13 { receive[j] } else { 0. })))
                        .collect();
                    let rates: BTreeMap<usize, f64> = if beta.is_empty() {
                        BTreeMap::new()
                    } else {
                        self.rates(&beta, &send, &rec)?.into_iter().filter(|(_, r)| *r > 0.).collect()
                    };
                    if rates.is_empty() {
                        match future.iter().copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.min(x)))) {
                            Some(x) => {
                                cursor = x;
                                continue;
                            }
                            None => break,
                        }
                    }
                    let dr: BTreeMap<usize, f64> = rec
                        .keys()
                        .map(|&j| (j, sum(rates.iter().map(|(&i, &r)| beta[&i].get(&j).copied().unwrap_or(0.) * r))))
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
                        let limit = s.cells[i].debt / r;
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
                    if !(h > 0.) && binding.is_none() {
                        return Err(arithmetic(&format!("QIM nonpositive event duration at t={t}, cursor={cursor}, h={h}")));
                    }
                    let h = h.max(0.);
                    for (&j, &r) in &dr {
                        free[j] = (free[j] - r * h).max(0.);
                    }
                    for (&i, &r) in &rates {
                        let c = &mut s.cells[i];
                        let left = c.debt - r * h;
                        if binding == Some(i) || left <= 1e-14 * c.debt.max(1.) {
                            c.debt = 0.;
                            c.debt_to = usize::MAX;
                        } else {
                            c.debt = left;
                        }
                    }
                    cursor += h;
                    if cursor >= dt {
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
        for i in 0..n {
            let c = &mut s.cells[i];
            let p = position[i];
            for (idx, a) in c.queue.iter().enumerate().skip(p) {
                let r = ready[i].get(idx).copied().unwrap_or(f64::INFINITY);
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
        // Source admission at the end of the step, indivisible, FIFO, with credit.
        for i in 0..n {
            while let Some(a) = s.cells[i].pending.front().copied() {
                let fp = self.qim_footprint(ext, a.tag);
                if whole {
                    let c = &mut s.cells[i];
                    if !c.pending_claim {
                        let need_space = a.mass * fp;
                        if space[i] + QIM_SPACE_EPS < need_space {
                            break;
                        }
                        space[i] = (space[i] - need_space).max(0.);
                        c.pending_claim = true;
                    }
                    let need = a.mass - c.pending_credit;
                    let possible = free[i].max(0.);
                    if possible + 1e-14 >= need {
                        free[i] = (free[i] - need).max(0.);
                        c.pending_credit = 0.;
                        c.pending_claim = false;
                        let mut a = c.pending.pop_front().unwrap();
                        a.enter = end;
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
        for i in 0..n {
            if incoming[i].is_empty() {
                continue;
            }
            let rows = std::mem::take(&mut incoming[i]);
            if !bulk {
                // qim-road-v1: an atom enters the downstream lane group at the instant its
                // service completed (`enter`), not at the end of the step. Each lane group is
                // fed by one node whose events are processed in time order, and admissions
                // carry the step end, so `rows` is already ordered by `enter`; the stable sort
                // only guards that invariant.
                let mut rows = rows;
                rows.sort_by(|x, y| x.0.enter.total_cmp(&y.0.enter));
                let mut last = s.cells[i].queue.back().map(|a| a.target).unwrap_or(f64::NEG_INFINITY);
                let mut added = 0.;
                for (mut a, m) in rows {
                    let k = self.qim_class(ext, &a);
                    let tt = (a.enter + self.qim_traversal(i, k, m.0)?).max(last);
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
            let weighted_speed = sum(rows.iter().map(|(a, m)| a.mass * m.0));
            let mut byclass: BTreeMap<usize, ClassMoments> = BTreeMap::new();
            for a in &c.queue {
                let k = self.qim_class(ext, a);
                byclass.entry(k).or_default().add(a.mass, c.latent[k].unwrap_or(self.classes[k][7]));
            }
            for (a, m) in &rows {
                let k = self.qim_class(ext, a);
                byclass.entry(k).or_default().add(a.mass, m.1);
            }
            let added = sum(rows.iter().map(|(a, _)| a.mass));
            if added == 0. {
                continue;
            }
            c.speed = (old * c.speed + weighted_speed) / (old + added);
            c.latent = [None; 3];
            for (k, v) in byclass {
                c.latent[k] = Some(v.mean());
            }
            let target = c.x + self.groups[i][0];
            for (mut a, _) in rows {
                a.target = target;
                c.queue.push_back(a);
            }
            c.counters[0] += added;
            c.counters[2] += added * end;
        }
        for (j, v) in [0., sink, 0., exit1, source_wait, hold, 0.].into_iter().enumerate() {
            s.totals[j] += v;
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
        let ready = c.queue.iter().take_while(|a| a.target <= s.t + 1e-9).count();
        (occ, c.queue.len(), ready)
    }
    pub(crate) fn qim_cell_storage(&self, i: usize) -> f64 {
        self.groups[i][4]
    }
    /// Diagnostics: footprint (m) of the holes of cell `i` that are still travelling to its
    /// upstream end at the current time (kinematic-wave law; zero for the other laws).
    pub(crate) fn qim_cell_holes(&self, s: &QimRoadState, i: usize) -> f64 {
        sum(s.cells[i].holes.iter().filter(|h| h.0 > s.t + 1e-9).map(|h| h.1))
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
            holes[i] = sum(c.holes.iter().filter(|h| h.0 > s.t + 1e-9).map(|h| h.1));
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
            let ready = if s.law == QimLaw::V03Bulk { a.target - c.x <= 1e-10 } else { a.target <= s.t + 1e-9 };
            if !ready {
                continue;
            }
            let Some(j) = self.qim_dest(ext, a) else { continue };
            if whole && (c.head_claim || c.debt > 0.) {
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
                if h.0 > s.t + 1e-9 {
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

#[cfg(test)]
mod tests {
    use super::*;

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
        for admission in [QimAdmission::FractionalV2, QimAdmission::WholeFootprint] {
            let mut cfgx = QimConfig::new(QimLaw::SpatialQueue);
            cfgx.admission = admission;
            let mut q = road.qim_blank_config(0.0, &cfgx).unwrap();
            let (mu, per_step, steps_on) = (1.1f64, 16u32, 60usize);
            let tau = road.qim_traversal(0, 0, 0.0).unwrap();
            let mut exits: Vec<f64> = Vec::new();
            let mut ready: Vec<f64> = Vec::new();
            let mut id = 0u32;
            for step in 0..400 {
                let t = q.t;
                let offers: Vec<QimAtom> = if step < steps_on {
                    (0..per_step).map(|_| { id += 1; ready.push(t + 10.0 + tau); QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: t, target: 0., enter: 0. } }).collect()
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
            assert!(worst < 1e-6, "{}: max |QIM - recursion| = {worst} s", admission.id());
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
                    let o = run_case(&road, &cfg(law, admission), &offers, 4000, 1800.);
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
                    let o = run_case(&road, &cfg(law, QimAdmission::WholeFootprint), &offers, 4000, 1800.);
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
        // kinematic wave frees it when the hole has reached the upstream end, rounded to the
        // step by the LTM receiving function (Yperman 2007: N_down(t + dt - L/w)).
        let dt = 10.0;
        assert!(sq <= dt + 1e-9, "SQ: {sq}");
        assert!(kw5 >= 20.0 - dt - 1e-9 && kw5 <= 20.0 + dt + 1e-9, "w=5: {kw5}");
        assert!(kw25 >= 40.0 - dt - 1e-9 && kw25 <= 40.0 + dt + 1e-9, "w=2.5: {kw25}");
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
}
