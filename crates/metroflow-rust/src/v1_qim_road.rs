//! QIM road law, research identity `qim-road-v2`.
//! v1: spatial-queue entry at the service-completion instant instead of the step end.
//! v2: stop-line wait judged against the absolute ready time; bulk marks sampled inside the step.
//! Results of v0 and v1 are kept as evidence (step-size bias of v0; review findings for v1).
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

pub(crate) const QIM_ROAD_ID: &str = "qim-road-v2";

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
        }
    }
}

/// Link law used by the QIM road.
/// * `V03Bulk`: the original V03 common-bulk cell kinematics (`motion`), unchanged.
/// * `SpatialQueue`: per-atom free traversal under the same finite-response
///   characteristic (entry speed -> free speed, original accel/brake/tau), then a FIFO
///   stop-line queue; congestion enters only through node capacity and storage
///   spillback. Removes the bulk-coordinate absorbing jam of `V03Bulk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QimLaw {
    V03Bulk,
    SpatialQueue,
}
impl QimLaw {
    pub(crate) fn id(self) -> &'static str {
        match self {
            QimLaw::V03Bulk => "v03-bulk",
            QimLaw::SpatialQueue => "spatial-queue-finite-response",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct QimRoadState {
    pub law: QimLaw,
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
        let cells = (0..self.groups.len()).map(|_| QimCell::blank()).collect();
        QimRoadState { law, t, cells, totals: [0.; 7], ledger: vec![[0.; 5]; self.classes.len()] }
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
        let mut counts: BTreeMap<usize, RoadExpansion> = BTreeMap::new();
        for a in &c.queue {
            counts.entry(self.routes[a.tag as usize].1).or_default().add_finite(a.mass)?;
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

    fn qim_footprint(&self, tag: u32) -> f64 {
        self.footprint(tag as usize)
    }
    fn qim_class(&self, a: &QimAtom) -> usize {
        self.routes[a.tag as usize].1
    }
    fn qim_dest(&self, a: &QimAtom) -> Option<usize> {
        self.path(a.tag as usize).get(a.offset as usize + 1).copied()
    }

    /// Validate offers and push them, in the given order, into the pending (source)
    /// queue of the first path cell. Offers are atoms with offset 0.
    fn qim_offer(&self, s: &mut QimRoadState, offers: Vec<QimAtom>) -> CoreResult<()> {
        let t = s.t;
        for mut a in offers {
            let tag = a.tag as usize;
            if tag >= self.routes.len() || !(a.mass > 0.) || !a.mass.is_finite() || !finite_nonnegative(a.birth) || a.birth > t + 1e-9 {
                return Err(val("QIM invalid offer"));
            }
            a.offset = 0;
            a.target = t;
            a.enter = t;
            let first = self.path(tag)[0];
            let k = self.routes[tag].1;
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
        let mut stats = QimTickStats::default();
        self.qim_offer(s, offers)?;
        // Source waiting accrues for every pending atom, exactly like the original
        // ledger term dt*mass over pending parts after offer insertion.
        let mut source_wait = 0.;
        for c in &s.cells {
            for a in &c.pending {
                source_wait += dt * a.mass;
                let k = self.qim_class(a);
                s.ledger[k][2] += dt * a.mass;
            }
        }
        let n = self.groups.len();
        let factor: Vec<f64> = (0..n).map(|i| self.factor(i, t + dt / 2.)).collect();
        let receive: Vec<f64> = (0..n).map(|i| self.groups[i][2] * factor[i]).collect();
        let mut free: Vec<f64> = receive.iter().map(|r| r * dt).collect();
        // Storage already promised to indivisible atoms whose service started in an
        // earlier step: a head with credit c destined to j has consumed c*footprint of
        // j's storage in earlier budgets, and a pending atom with credit c has done the
        // same in its first cell. The fluid law moves that mass immediately; the atom law
        // must keep it reserved until the atom crosses, otherwise storage overcommits.
        let mut reserved = vec![0f64; n];
        for c in s.cells.iter() {
            if c.credit > 0. {
                if let Some(a) = c.queue.front() {
                    if let Some(j) = self.qim_dest(a) {
                        reserved[j] += c.credit * self.qim_footprint(a.tag);
                    }
                }
            }
        }
        for (i, c) in s.cells.iter().enumerate() {
            if c.pending_credit > 0. {
                if let Some(a) = c.pending.front() {
                    reserved[i] += c.pending_credit * self.qim_footprint(a.tag);
                }
            }
        }
        let mut space: Vec<f64> = (0..n)
            .map(|i| {
                let occ = sum(s.cells[i].queue.iter().map(|a| a.mass * self.qim_footprint(a.tag)));
                (self.groups[i][4] - occ - reserved[i]).max(0.)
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
                // Spatial queue: absolute ready times stored in `target`, FIFO-monotone.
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
            let m = self.qim_motion(i, c, dt, factor[i])?;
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
        // Node service: event-driven within the step, indivisible heads.
        let mut position = vec![0usize; n];
        let mut incoming: Vec<Vec<(QimAtom, (f64, f64))>> = vec![Vec::new(); n];
        let (mut sink, mut exit1, mut hold) = (0., 0., 0.);
        for inc in self.incoming.iter() {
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
                    let j = self.qim_dest(a).unwrap_or(n);
                    heads.insert(i, a.mass - c.credit);
                    beta.insert(i, BTreeMap::from([(j, 1.0)]));
                    beta_space.insert(i, BTreeMap::from([(j, self.qim_footprint(a.tag))]));
                }
                let send: BTreeMap<usize, f64> = heads
                    .keys()
                    .map(|&i| (i, self.groups[i][3] * factor[i] * if self.green(i, t + dt / 2.) { 1. } else { 0. }))
                    .collect();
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
                    position[i] += 1;
                    let k = self.qim_class(&a);
                    s.ledger[k][3] += a.mass * (svc_mid - ready_i).max(0.);
                    let mid_abs = t + svc_mid;
                    c.counters[1] += a.mass;
                    c.counters[3] += a.mass * mid_abs;
                    let j = self.qim_dest(&a);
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
                let k = self.routes[a.tag as usize].1;
                s.ledger[k][3] += a.mass * (dt - r).max(0.);
            }
            c.queue.drain(..p);
            if c.queue.is_empty() {
                c.speed = 0.;
                c.latent = [None; 3];
                c.credit = 0.;
                c.head_start = None;
            }
        }
        // Source admission at the end of the step, indivisible, FIFO, with credit.
        for i in 0..n {
            while let Some(a) = s.cells[i].pending.front().copied() {
                let fp = self.qim_footprint(a.tag);
                let possible = if free[i] > 0. && space[i] > 0. { free[i].min(space[i] / fp) } else { 0. };
                let c = &mut s.cells[i];
                let need = a.mass - c.pending_credit;
                if possible + 1e-14 >= need {
                    free[i] = (free[i] - need).max(0.);
                    space[i] = (space[i] - need * fp).max(0.);
                    c.pending_credit = 0.;
                    let mut a = c.pending.pop_front().unwrap();
                    a.enter = end;
                    let k = self.routes[a.tag as usize].1;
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
                    let k = self.routes[a.tag as usize].1;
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
                let k = self.routes[a.tag as usize].1;
                byclass.entry(k).or_default().add(a.mass, c.latent[k].unwrap_or(self.classes[k][7]));
            }
            for (a, m) in &rows {
                let k = self.routes[a.tag as usize].1;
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

    /// Diagnostic census of stopped/full cells (no effect on the transition).
    pub(crate) fn qim_jam_census(&self, s: &QimRoadState) -> serde_json::Value {
        let (mut nonempty, mut stopped, mut stopped_none_ready, mut gap_below_min) = (0usize, 0usize, 0usize, 0usize);
        let mut atoms_in_stopped = 0usize;
        let mut worst: Vec<(usize, usize, f64, f64)> = Vec::new();
        for (i, c) in s.cells.iter().enumerate() {
            if c.queue.is_empty() {
                continue;
            }
            nonempty += 1;
            let total = c.queue.len() as f64;
            let occupied: f64 = c.queue.iter().map(|a| a.mass * self.classes[self.qim_class(a)][6]).sum();
            let gap = (self.groups[i][4] - occupied) / total;
            if gap < self.classes[0][4] {
                gap_below_min += 1;
            }
            let blocked = if s.law == QimLaw::V03Bulk {
                c.speed == 0.
            } else {
                c.queue.front().map_or(false, |a| a.target < s.t - 60.) && occupied / self.groups[i][4] > 0.9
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
                worst.push((i, c.queue.len(), occupied / self.groups[i][4], c.queue.front().map_or(0., |a| if s.law == QimLaw::V03Bulk { a.target - c.x } else { a.target - s.t })));
            }
        }
        worst.sort_by(|a, b| b.1.cmp(&a.1));
        worst.truncate(8);
        serde_json::json!({"t": s.t, "nonempty_cells": nonempty, "stopped_cells": stopped,
            "stopped_cells_without_ready_head": stopped_none_ready, "cells_gap_below_min_gap": gap_below_min,
            "atoms_in_stopped_cells": atoms_in_stopped,
            "largest_stopped": worst.iter().map(|w| serde_json::json!({"cell":w.0,"atoms":w.1,"occupancy":w.2,"head_distance_m":w.3})).collect::<Vec<_>>()})
    }

    /// Structural and conservation checks of a QIM road state (O(atoms)).
    pub(crate) fn qim_check(&self, s: &QimRoadState) -> CoreResult<()> {
        if s.cells.len() != self.groups.len() || s.ledger.len() != self.classes.len() {
            return Err(val("QIM state schema"));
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
                if self.path(a.tag as usize).get(a.offset as usize) != Some(&i) {
                    return Err(val("QIM route suffix mismatch"));
                }
                occupied += a.mass * self.qim_footprint(a.tag);
                stored[self.qim_class(a)] += a.mass;
            }
            for a in &c.pending {
                if a.offset != 0 || self.path(a.tag as usize)[0] != i {
                    return Err(val("QIM pending route mismatch"));
                }
                stored[self.qim_class(a)] += a.mass;
            }
            if occupied > self.groups[i][4] * (1. + 1e-9) + 1e-9 {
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
        let mut q = road.qim_blank_law(0.0, QimLaw::SpatialQueue);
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
            d = d.max(*r) + 1.0 / mu;
            worst = worst.max((exits[n] - d).abs());
            delay += exits[n] - r - 1.0 / mu;
        }
        assert!(worst < 1e-6, "max |QIM - Lindley| = {worst} s");
        // Continuous D/D/1 with the same batched arrivals is the recursion above; the fluid
        // formula (lambda - mu) T^2 lambda / (2 mu) with lambda = 1.6 is reported for scale only.
        let (lam, tt) = (1.6f64, 600.0f64);
        let fluid = (lam - mu) * tt * tt * lam / (2.0 * mu);
        assert!(delay > 0.9 * fluid && delay < 1.2 * fluid, "delay {delay} vs fluid {fluid}");
    }

    /// streams for the independent Python reference (tools/research/qim_reference.py).
    /// Run explicitly: cargo test ... qim_export_reference_cases -- --ignored
    #[test]
    #[ignore]
    fn qim_export_reference_cases() {
        let path = std::env::var("QIM_REFERENCE_CASES").unwrap_or_else(|_| "/tmp/qim_reference_cases.json".into());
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
            let mut q = road.qim_blank_law(0.0, QimLaw::SpatialQueue);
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
                "paths": paths, "routes": routes, "incoming": incoming, "offers": offers_all, "events": events}));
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
}
