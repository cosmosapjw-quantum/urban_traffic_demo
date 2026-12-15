//! Native port of the historical active_meso two-speed residence-stage closure.
//! Distinct from AKM3 aligned rank and active_network moment closures.
use serde::{Deserialize, Serialize};
pub type Result<T> = std::result::Result<T, String>;
mod node;
mod route;
pub use route::wardrop_affine;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reaction {
    alpha: f64,
    rate: f64,
    decay: f64,
    mix: f64,
}
impl Reaction {
    pub fn new(alpha: f64, beta: f64, dt: f64) -> Result<Self> {
        let rate = alpha + beta;
        if ![alpha, beta, dt, rate]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.)
        {
            return Err("invalid finite kinetic rates".into());
        }
        Ok(Self {
            alpha,
            rate,
            decay: (-rate * dt).exp(),
            mix: -(-rate * dt).exp_m1(),
        })
    }
    #[inline]
    pub fn apply(self, s: f64, m: f64) -> (f64, f64) {
        if self.rate == 0. {
            return (s, m);
        }
        let total = s + m;
        let equilibrium = self.alpha * total / self.rate;
        let x = m * self.decay + equilibrium * self.mix;
        ((total - x).max(0.), x.min(total))
    }
}
#[cfg(test)]
mod reaction_tests {
    use super::*;
    #[test]
    fn exact_stationary_and_semigroup() {
        let r = Reaction::new(0.2, 0.3, 100.).unwrap();
        let (s, m) = r.apply(10., 0.);
        assert!((m - 4.).abs() < 1e-10 && (s + m - 10.).abs() < 1e-12);
        let a = Reaction::new(0.2, 0.3, 2.).unwrap().apply(3., 7.);
        let b = Reaction::new(0.2, 0.3, 0.7).unwrap().apply(3., 7.);
        let b = Reaction::new(0.2, 0.3, 1.3).unwrap().apply(b.0, b.1);
        assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12);
        assert_eq!(Reaction::new(0., 0., 10.).unwrap().apply(3., 7.), (3., 7.));
        assert!(Reaction::new(-1., 0., 1.).is_err());
    }
}

// The state below is flat SoA. The old Python nested state is a wire/view only.
use node::{Allocator, Request};
use route::{Graph, Search};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub key: String,
    pub tail: String,
    pub head: String,
    pub length_m: f64,
    pub speed_mps: f64,
    pub capacity_vps: f64,
    pub storage_veh: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub origin: String,
    pub destination: String,
    pub desired_speed_mps: f64,
    pub acceleration_rate: f64,
    pub braking_rate: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub dt: f64,
    pub route_every: usize,
    pub cost_tau_s: f64,
    pub choice_tau_s: f64,
    pub temperature_s: f64,
    pub max_paths: usize,
    pub max_state_values: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            dt: 1.,
            route_every: 10,
            cost_tau_s: 30.,
            choice_tau_s: 60.,
            temperature_s: 10.,
            max_paths: 3,
            max_state_values: 100000,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub arrivals: Vec<f64>,
    pub scales: Vec<f64>,
    pub green: Vec<bool>,
    #[serde(default = "one")]
    pub repeat: usize,
}
fn one() -> usize {
    1
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Initial {
    pub ready: Vec<f64>,
    pub released: Vec<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub name: String,
    pub links: Vec<Link>,
    pub groups: Vec<Group>,
    pub config: Config,
    pub frames: Vec<Frame>,
    #[serde(default = "one")]
    pub sample_every: usize,
    #[serde(default)]
    pub initial: Option<Initial>,
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Leg {
    group: usize,
    edge: usize,
    start: usize,
    len: usize,
    next: Option<usize>,
}
#[derive(Clone, Debug, Serialize)]
struct Route {
    group: usize,
    path: Vec<usize>,
    first: usize,
    end: usize,
}
pub struct Model {
    links: Vec<Link>,
    groups: Vec<Group>,
    config: Config,
    graph: Graph,
    endpoints: Vec<(usize, usize)>,
    routes: Vec<Route>,
    legs: Vec<Leg>,
    by_group: Vec<std::ops::Range<usize>>,
    stages: usize,
    state_values: usize,
    base_cost: Vec<f64>,
    cost_row: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tick: u64,
    pub stopped: Vec<f64>,
    pub moving: Vec<f64>,
    pub ready: Vec<f64>,
    pub pending: Vec<f64>,
    pub completed: Vec<f64>,
    pub released: Vec<f64>,
    pub shares: Vec<f64>,
    pub perceived_costs: Vec<f64>,
    pub route_admissions: Vec<f64>,
    pub vehicle_seconds: f64,
    pub routing_updates: u64,
    pub candidate_regret_s: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LegacyState {
    pub tick: u64,
    pub stopped: Vec<Vec<f64>>,
    pub moving: Vec<Vec<f64>>,
    pub ready: Vec<f64>,
    pub pending: Vec<f64>,
    pub completed: Vec<f64>,
    pub released: Vec<f64>,
    pub shares: Vec<f64>,
    pub perceived_costs: Vec<f64>,
    pub route_admissions: Vec<f64>,
    pub vehicle_seconds: f64,
    pub routing_updates: u64,
    pub candidate_regret_s: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagnostics {
    pub tick: u64,
    pub time_s: f64,
    pub released: f64,
    pub active: f64,
    pub pending: f64,
    pub completed: f64,
    pub mass_error: f64,
    pub max_group_mass_error: f64,
    pub occupancy: Vec<f64>,
    pub ready: Vec<f64>,
    pub moving: f64,
    pub stopped: f64,
    pub max_storage_excess: f64,
    pub shares: Vec<f64>,
    pub route_admissions: Vec<f64>,
    pub vehicle_seconds: f64,
    pub candidate_regret_s: f64,
    pub state_values: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kernel {
    Baseline,
    Cached,
    Avx2,
    Parallel,
    ParallelAvx2,
}
impl Kernel {
    pub fn parse(x: &str) -> Result<Self> {
        match x {
            "baseline" => Ok(Self::Baseline),
            "cached" => Ok(Self::Cached),
            "avx2" => Ok(Self::Avx2),
            "parallel" => Ok(Self::Parallel),
            "parallel-avx2" => Ok(Self::ParallelAvx2),
            _ => Err("unknown kernel".into()),
        }
    }
    fn vector(self) -> bool {
        matches!(self, Self::Avx2 | Self::ParallelAvx2)
    }
    fn parallel(self) -> bool {
        matches!(self, Self::Parallel | Self::ParallelAvx2)
    }
    pub fn check(self) -> Result<()> {
        if self.vector() && !avx2_available() {
            return Err("AVX2 unavailable; choose cached scalar".into());
        }
        Ok(())
    }
}
pub fn avx2_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Work {
    pub stage_updates: u64,
    pub simd_stage_lanes: u64,
    pub parallel_splits: u64,
    pub residual_calls: u64,
}
impl Work {
    fn add(&mut self, x: Self) {
        self.stage_updates += x.stage_updates;
        self.simd_stage_lanes += x.simd_stage_lanes;
        self.parallel_splits += x.parallel_splits;
        self.residual_calls += x.residual_calls;
    }
}
#[derive(Clone, Copy)]
struct Coeff {
    r: Reaction,
    alpha: f64,
    beta: f64,
}
pub struct Workspace {
    next: State,
    transit: Vec<f64>,
    qready: Vec<f64>,
    occupancy: Vec<f64>,
    group_active: Vec<f64>,
    caps: Vec<f64>,
    viable: Vec<bool>,
    costs: Vec<f64>,
    open_costs: Vec<f64>,
    weights: Vec<f64>,
    coeff: Vec<Coeff>,
    request: Vec<Request>,
    alloc: Allocator,
    search: Search,
    pub work: Work,
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn nn(x: f64) -> bool {
    x.is_finite() && x >= 0.
}
fn sum(x: &[f64]) -> f64 {
    x.iter().copied().sum()
}
/// Compensated sum for the old math.fsum nonnegative occupancy inputs.
/// Not claimed byte-identical to Python fsum for arbitrary binary64 sums.
fn stable_sum(xs: &[f64]) -> (f64, f64) {
    let (mut s, mut c) = (0f64, 0f64);
    for &x in xs {
        let t = s + x;
        c += if s.abs() >= x.abs() {
            (s - t) + x
        } else {
            (x - t) + s
        };
        s = t;
    }
    (s + c, s)
}
impl Model {
    pub fn new(links: Vec<Link>, groups: Vec<Group>, config: Config) -> Result<Self> {
        if links.is_empty()
            || groups.is_empty()
            || config.route_every == 0
            || config.max_state_values == 0
            || !(1..=8).contains(&config.max_paths)
            || ![
                config.dt,
                config.cost_tau_s,
                config.choice_tau_s,
                config.temperature_s,
            ]
            .into_iter()
            .all(pos)
        {
            return Err("invalid mesoscopic configuration".into());
        }
        let mut keys = BTreeSet::new();
        for e in &links {
            if e.tail == e.head
                || !keys.insert(&e.key)
                || ![e.length_m, e.speed_mps, e.capacity_vps, e.storage_veh]
                    .into_iter()
                    .all(pos)
            {
                return Err("invalid or duplicate link".into());
            }
        }
        let mut names = BTreeSet::new();
        for g in &groups {
            if g.origin == g.destination
                || !names.insert(&g.name)
                || !pos(g.acceleration_rate)
                || !pos(g.desired_speed_mps)
                || !nn(g.braking_rate)
            {
                return Err("invalid or duplicate cohort".into());
            }
        }
        let graph = Graph::new(&links);
        let mut endpoints = vec![];
        let mut routes = vec![];
        let mut legs = vec![];
        let mut by_group = vec![];
        let mut stages = 0usize;
        let mut base_cost = vec![];
        let mut cost_row = Vec::with_capacity(groups.len());
        let mut speeds = BTreeMap::<u64, usize>::new();
        let mut path_cache = BTreeMap::<(usize, usize, u64), Vec<Vec<usize>>>::new();
        for (gi, g) in groups.iter().enumerate() {
            let o = graph.node(&g.origin)?;
            let d = graph.node(&g.destination)?;
            endpoints.push((o, d));
            let speed_key = g.desired_speed_mps.to_bits();
            let row = if let Some(&r) = speeds.get(&speed_key) {
                r
            } else {
                let row = base_cost.len() / links.len();
                for e in &links {
                    let h = (e.length_m / (e.speed_mps.min(g.desired_speed_mps) * config.dt))
                        .ceil()
                        .max(1.);
                    if !h.is_finite() || !(h * config.dt).is_finite() {
                        return Err("nonfinite residence time".into());
                    }
                    base_cost.push(h * config.dt);
                }
                speeds.insert(speed_key, row);
                row
            };
            cost_row.push(row);
            let cache_key = (o, d, speed_key);
            let paths = if let Some(p) = path_cache.get(&cache_key) {
                p.clone()
            } else {
                let costs: Vec<_> = links
                    .iter()
                    .map(|e| e.length_m / e.speed_mps.min(g.desired_speed_mps))
                    .collect();
                let paths = graph.paths(o, d, &costs, config.max_paths)?;
                path_cache.insert(cache_key, paths.clone());
                paths
            };
            if paths.is_empty() {
                return Err("unreachable cohort destination".into());
            }
            let ri = routes.len();
            for path in paths {
                let first = legs.len();
                for (j, &edge) in path.iter().enumerate() {
                    let h0 = (links[edge].length_m
                        / (links[edge].speed_mps.min(g.desired_speed_mps) * config.dt))
                        .ceil()
                        .max(1.);
                    if h0 > config.max_state_values as f64 {
                        return Err("compiled state budget exceeded".into());
                    }
                    let h = h0 as usize;
                    let start = stages;
                    stages = stages.checked_add(h).ok_or("compiled stage overflow")?;
                    if stages > config.max_state_values / 2 {
                        return Err("compiled state budget exceeded".into());
                    }
                    legs.push(Leg {
                        group: gi,
                        edge,
                        start,
                        len: h,
                        next: (j + 1 < path.len()).then_some(first + j + 1),
                    });
                }
                routes.push(Route {
                    group: gi,
                    path,
                    first,
                    end: legs.len(),
                });
            }
            by_group.push(ri..routes.len());
        }
        let state_values = 2 * stages + legs.len() + 3 * groups.len() + 3 * routes.len() + 5;
        if state_values > config.max_state_values {
            return Err("compiled state budget exceeded".into());
        }
        Ok(Self {
            links,
            groups,
            config,
            graph,
            endpoints,
            routes,
            legs,
            by_group,
            stages,
            state_values,
            base_cost,
            cost_row,
        })
    }
    pub fn initial(&self) -> State {
        let g = self.groups.len();
        let r = self.routes.len();
        State {
            tick: 0,
            stopped: vec![0.; self.stages],
            moving: vec![0.; self.stages],
            ready: vec![0.; self.legs.len()],
            pending: vec![0.; g],
            completed: vec![0.; g],
            released: vec![0.; g],
            shares: self
                .routes
                .iter()
                .map(|x| 1. / self.by_group[x.group].len() as f64)
                .collect(),
            perceived_costs: self
                .routes
                .iter()
                .map(|x| {
                    self.legs[x.first..x.end]
                        .iter()
                        .map(|l| l.len as f64 * self.config.dt)
                        .sum()
                })
                .collect(),
            route_admissions: vec![0.; r],
            vehicle_seconds: 0.,
            routing_updates: 0,
            candidate_regret_s: 0.,
        }
    }
    pub fn workspace(&self) -> Workspace {
        let n = self.links.len();
        let g = self.groups.len();
        let r = self.routes.len();
        let l = self.legs.len();
        Workspace {
            next: self.initial(),
            transit: vec![0.; n],
            qready: vec![0.; n],
            occupancy: vec![0.; n],
            group_active: vec![0.; g],
            caps: vec![0.; 2 * n],
            viable: vec![false; r],
            costs: vec![0.; n],
            open_costs: vec![0.; n],
            weights: vec![0.; r],
            coeff: vec![
                Coeff {
                    r: Reaction::new(0., 0., 0.).unwrap(),
                    alpha: 0.,
                    beta: 0.
                };
                l
            ],
            request: Vec::with_capacity(l.max(r)),
            alloc: Allocator::new(l.max(r), 2 * n),
            search: self.graph.workspace(),
            work: Work::default(),
        }
    }
    pub fn state_values(&self) -> usize {
        self.state_values
    }
    pub fn stages(&self) -> usize {
        self.stages
    }
    pub fn base_cost_values(&self) -> usize {
        self.base_cost.len()
    }
    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn routes(&self) -> Vec<Vec<usize>> {
        self.routes.iter().map(|x| x.path.clone()).collect()
    }
    pub fn route_names(&self) -> Vec<serde_json::Value> {
        self.routes.iter().map(|x|serde_json::json!({"group":self.groups[x.group].name,"links":x.path.iter().map(|&e|self.links[e].key.clone()).collect::<Vec<_>>() })).collect()
    }
    pub fn shape(&self, s: &State) -> bool {
        s.stopped.len() == self.stages
            && s.moving.len() == self.stages
            && s.ready.len() == self.legs.len()
            && [s.pending.len(), s.completed.len(), s.released.len()]
                .iter()
                .all(|&x| x == self.groups.len())
            && [
                s.shares.len(),
                s.perceived_costs.len(),
                s.route_admissions.len(),
            ]
            .iter()
            .all(|&x| x == self.routes.len())
    }
    fn masses(&self, s: &State, transit: &mut [f64], ready: &mut [f64], group_active: &mut [f64]) {
        transit.fill(0.);
        ready.fill(0.);
        group_active.fill(0.);
        for (j, l) in self.legs.iter().enumerate() {
            let range = l.start..l.start + l.len;
            let a = &s.stopped[range.clone()];
            let b = &s.moving[range];
            let (ca, sa) = stable_sum(a);
            let (cb, sb) = stable_sum(b);
            transit[l.edge] += ca + cb;
            ready[l.edge] += s.ready[j];
            group_active[l.group] += sa + sb + s.ready[j];
        }
    }
    fn errors(&self, s: &State, transit: &[f64], ready: &[f64], ga: &[f64]) -> (f64, f64, f64) {
        let mut error = 0.;
        let mut max_error = 0f64;
        for (g, &a) in ga.iter().enumerate() {
            let e = s.released[g] - s.pending[g] - s.completed[g] - a;
            error += e;
            max_error = max_error.max(e.abs());
        }
        let excess = self
            .links
            .iter()
            .enumerate()
            .map(|(i, e)| transit[i] + ready[i] - e.storage_veh)
            .fold(0f64, f64::max);
        (error, max_error, excess)
    }
    fn validate_arrays(&self, s: &State) -> Result<()> {
        if !self.shape(s)
            || [
                &s.stopped,
                &s.moving,
                &s.ready,
                &s.pending,
                &s.completed,
                &s.released,
                &s.shares,
                &s.perceived_costs,
                &s.route_admissions,
            ]
            .iter()
            .any(|v| v.iter().any(|&x| !nn(x)))
            || ![s.vehicle_seconds, s.candidate_regret_s]
                .into_iter()
                .all(nn)
        {
            return Err("invalid two-speed state".into());
        }
        Ok(())
    }
    fn check_mass(&self, s: &State, t: &[f64], r: &[f64], g: &[f64]) -> Result<()> {
        let (a, b, c) = self.errors(s, t, r, g);
        if ![a, b, c].iter().all(|x| x.is_finite()) || a.abs() > 1e-7 || b > 1e-7 || c > 1e-7 {
            return Err(format!("mass/storage invariant violated: {a} {b} {c}"));
        }
        Ok(())
    }
    fn beta(&self, g: usize, e: usize, transit: &[f64]) -> f64 {
        let p = (transit[e] / self.links[e].storage_veh).clamp(0., 1.);
        self.groups[g].braking_rate * p / (1. - p).max(0.05)
    }
    pub fn seeded(&self, initial: Option<&Initial>) -> Result<State> {
        let mut s = self.initial();
        if let Some(x) = initial {
            s.ready = x.ready.clone();
            s.released = x.released.clone();
        }
        self.validate_arrays(&s)?;
        let mut w = self.workspace();
        self.masses(&s, &mut w.transit, &mut w.qready, &mut w.group_active);
        self.check_mass(&s, &w.transit, &w.qready, &w.group_active)?;
        Ok(s)
    }
    pub fn diagnostics(&self, s: &State) -> Diagnostics {
        let mut t = vec![0.; self.links.len()];
        let mut q = t.clone();
        let mut ga = vec![0.; self.groups.len()];
        self.masses(s, &mut t, &mut q, &mut ga);
        let (err, maxerr, excess) = self.errors(s, &t, &q, &ga);
        let occupancy: Vec<_> = t.iter().zip(&q).map(|(a, b)| a + b).collect();
        Diagnostics {
            tick: s.tick,
            time_s: s.tick as f64 * self.config.dt,
            released: sum(&s.released),
            active: sum(&occupancy),
            pending: sum(&s.pending),
            completed: sum(&s.completed),
            mass_error: err,
            max_group_mass_error: maxerr,
            occupancy,
            ready: q,
            moving: self
                .legs
                .iter()
                .map(|l| sum(&s.moving[l.start..l.start + l.len]))
                .sum(),
            stopped: self
                .legs
                .iter()
                .map(|l| sum(&s.stopped[l.start..l.start + l.len]))
                .sum::<f64>()
                + sum(&s.ready),
            max_storage_excess: excess,
            shares: s.shares.clone(),
            route_admissions: s.route_admissions.clone(),
            vehicle_seconds: s.vehicle_seconds,
            candidate_regret_s: s.candidate_regret_s,
            state_values: self.state_values,
        }
    }
    pub fn legacy_view(&self, s: &State) -> LegacyState {
        LegacyState {
            tick: s.tick,
            stopped: self
                .legs
                .iter()
                .map(|l| s.stopped[l.start..l.start + l.len].to_vec())
                .collect(),
            moving: self
                .legs
                .iter()
                .map(|l| s.moving[l.start..l.start + l.len].to_vec())
                .collect(),
            ready: s.ready.clone(),
            pending: s.pending.clone(),
            completed: s.completed.clone(),
            released: s.released.clone(),
            shares: s.shares.clone(),
            perceived_costs: s.perceived_costs.clone(),
            route_admissions: s.route_admissions.clone(),
            vehicle_seconds: s.vehicle_seconds,
            routing_updates: s.routing_updates,
            candidate_regret_s: s.candidate_regret_s,
        }
    }
    pub fn step(
        &self,
        s: &mut State,
        w: &mut Workspace,
        frame: &Frame,
        kernel: Kernel,
    ) -> Result<()> {
        kernel.check()?;
        self.validate_arrays(s)?;
        let n = self.links.len();
        let dt = self.config.dt;
        if frame.arrivals.len() != self.groups.len()
            || frame.scales.len() != n
            || frame.green.len() != n
            || frame.arrivals.iter().any(|&x| !nn(x))
            || frame.scales.iter().any(|&x| !nn(x) || x > 1.)
        {
            return Err("invalid arrivals or controls".into());
        }
        self.masses(s, &mut w.transit, &mut w.qready, &mut w.group_active);
        self.check_mass(s, &w.transit, &w.qready, &w.group_active)?;
        for i in 0..n {
            let l = &self.links[i];
            let a = w.transit[i] + w.qready[i];
            w.occupancy[i] = a;
            let cap = l.capacity_vps * frame.scales[i] * dt;
            w.caps[i] = if frame.green[i] { cap } else { 0. };
            w.caps[n + i] = cap.min((l.storage_veh - a).max(0.));
        }
        let next = &mut w.next;
        next.tick = s.tick.checked_add(1).ok_or("clock overflow")?;
        next.shares.copy_from_slice(&s.shares);
        next.perceived_costs.copy_from_slice(&s.perceived_costs);
        next.candidate_regret_s = s.candidate_regret_s;
        next.routing_updates = s.routing_updates;
        for (i, r) in self.routes.iter().enumerate() {
            w.viable[i] = r.path.iter().all(|&e| frame.scales[e] > 0.);
        }
        if s.tick % self.config.route_every as u64 == 0 {
            next.routing_updates += 1;
            next.candidate_regret_s = 0.;
            let smoothing =
                -(-(self.config.route_every as f64) * dt / self.config.cost_tau_s).exp_m1();
            let relaxation =
                -(-(self.config.route_every as f64) * dt / self.config.choice_tau_s).exp_m1();
            for (gi, g) in self.groups.iter().enumerate() {
                for (i, l) in self.links.iter().enumerate() {
                    let base = self.base_cost[self.cost_row[gi] * n + i]
                        * (1. + self.beta(gi, i, &w.transit) / g.acceleration_rate);
                    let delay = if frame.scales[i] > 0. {
                        w.qready[i] / (l.capacity_vps * frame.scales[i])
                    } else {
                        1e9
                    };
                    w.costs[i] = base + delay;
                    w.open_costs[i] = if frame.scales[i] > 0. {
                        w.costs[i]
                    } else {
                        f64::INFINITY
                    };
                }
                let (o, d) = self.endpoints[gi];
                let phi = self.graph.potential(o, d, &w.open_costs, &mut w.search);
                let mut best_raw = f64::INFINITY;
                let mut best = f64::INFINITY;
                for r in self.by_group[gi].clone().filter(|&r| w.viable[r]) {
                    let raw = self.routes[r].path.iter().map(|&e| w.costs[e]).sum::<f64>();
                    best_raw = best_raw.min(raw);
                    next.perceived_costs[r] += smoothing * (raw - next.perceived_costs[r]);
                    best = best.min(next.perceived_costs[r]);
                }
                if phi.is_finite() {
                    next.candidate_regret_s = if best_raw.is_finite() {
                        next.candidate_regret_s.max((best_raw - phi).max(0.))
                    } else {
                        1e9
                    };
                }
                if best.is_finite() {
                    let mut total = 0.;
                    let mut old = 0.;
                    for r in self.by_group[gi].clone() {
                        let v = if w.viable[r] {
                            (-(next.perceived_costs[r] - best) / self.config.temperature_s).exp()
                        } else {
                            0.
                        };
                        w.weights[r] = v;
                        total += v;
                        if w.viable[r] {
                            old += s.shares[r];
                        }
                    }
                    for r in self.by_group[gi].clone() {
                        let target = w.weights[r] / total;
                        let prior = if old > 0. && w.viable[r] {
                            s.shares[r] / old
                        } else {
                            target
                        };
                        next.shares[r] = if w.viable[r] {
                            (1. - relaxation) * prior + relaxation * target
                        } else {
                            0.
                        };
                    }
                }
            }
        }
        for (i, l) in self.legs.iter().enumerate() {
            let alpha = self.groups[l.group].acceleration_rate;
            let beta = self.beta(l.group, l.edge, &w.transit);
            w.coeff[i] = Coeff {
                r: Reaction::new(alpha, beta, dt)?,
                alpha,
                beta,
            };
        }
        next.ready.copy_from_slice(&s.ready);
        let counts = react_block(
            &self.legs,
            &w.coeff,
            0,
            &s.stopped,
            &s.moving,
            &mut next.stopped,
            &mut next.moving,
            &mut next.ready,
            kernel,
            dt,
        )?;
        w.work.add(counts);
        w.request.clear();
        for (i, l) in self.legs.iter().enumerate() {
            w.request.push(Request {
                d: next.ready[i],
                a: l.edge,
                b: l.next.map(|j| n + self.legs[j].edge),
            });
        }
        let residual0 = w.alloc.residual_calls;
        w.alloc.allocate(&w.request, &w.caps, Some(n))?;
        next.completed.copy_from_slice(&s.completed);
        for (i, l) in self.legs.iter().enumerate() {
            let a = w.alloc.flow[i];
            next.ready[i] = (next.ready[i] - a).max(0.);
            if let Some(j) = l.next {
                next.moving[self.legs[j].start] += a;
            } else {
                next.completed[l.group] += a;
            }
        }
        w.caps.copy_from_slice(&w.alloc.left);
        for i in 0..self.groups.len() {
            next.pending[i] = s.pending[i] + frame.arrivals[i];
            next.released[i] = s.released[i] + frame.arrivals[i];
        }
        w.request.clear();
        // Precompute sum of viable shares once per group, same route order.
        for gi in 0..self.groups.len() {
            let total = self.by_group[gi]
                .clone()
                .filter(|&r| w.viable[r])
                .map(|r| next.shares[r])
                .sum::<f64>();
            for r in self.by_group[gi].clone() {
                let d = if w.viable[r] && total > 0. {
                    next.pending[gi] * next.shares[r] / total
                } else {
                    0.
                };
                w.request.push(Request {
                    d,
                    a: n + self.routes[r].path[0],
                    b: None,
                });
            }
        }
        w.alloc.allocate(&w.request, &w.caps, None)?;
        next.route_admissions.copy_from_slice(&s.route_admissions);
        for (r, x) in self.routes.iter().enumerate() {
            let a = w.alloc.flow[r];
            next.pending[x.group] = (next.pending[x.group] - a).max(0.);
            next.moving[self.legs[x.first].start] += a;
            next.route_admissions[r] += a;
        }
        w.work.residual_calls += w.alloc.residual_calls - residual0;
        next.vehicle_seconds =
            s.vehicle_seconds + (sum(&w.occupancy) + sum(&s.pending) + sum(&frame.arrivals)) * dt;
        self.validate_arrays(next)?;
        self.masses(next, &mut w.transit, &mut w.qready, &mut w.group_active);
        self.check_mass(next, &w.transit, &w.qready, &w.group_active)?;
        std::mem::swap(s, next);
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn react_block(
    legs: &[Leg],
    coeff: &[Coeff],
    offset: usize,
    s: &[f64],
    m: &[f64],
    ns: &mut [f64],
    nm: &mut [f64],
    ready: &mut [f64],
    kernel: Kernel,
    dt: f64,
) -> Result<Work> {
    if kernel.parallel() && legs.len() > 16 && s.len() >= 4096 {
        let mid = legs.len() / 2;
        let p = legs[mid].start - offset;
        let (ns1, ns2) = ns.split_at_mut(p);
        let (nm1, nm2) = nm.split_at_mut(p);
        let (r1, r2) = ready.split_at_mut(mid);
        let (a, b) = rayon::join(
            || {
                react_block(
                    &legs[..mid],
                    &coeff[..mid],
                    offset,
                    &s[..p],
                    &m[..p],
                    ns1,
                    nm1,
                    r1,
                    kernel,
                    dt,
                )
            },
            || {
                react_block(
                    &legs[mid..],
                    &coeff[mid..],
                    offset + p,
                    &s[p..],
                    &m[p..],
                    ns2,
                    nm2,
                    r2,
                    kernel,
                    dt,
                )
            },
        );
        let mut a = a?;
        a.add(b?);
        a.parallel_splits += 1;
        return Ok(a);
    }
    let mut work = Work::default();
    for (i, l) in legs.iter().enumerate() {
        let a = l.start - offset;
        let b = a + l.len;
        let c = coeff[i];
        let xs = &s[a..b];
        let xm = &m[a..b];
        let os = &mut ns[a..b];
        let om = &mut nm[a..b];
        let mut done = 0;
        #[cfg(target_arch = "x86_64")]
        if kernel.vector() && c.r.rate > 0. && l.len >= 4 {
            // check() in step has established runtime AVX2 support; output slices
            // are disjoint and have the same length.
            done = unsafe { reaction_avx2(xs, xm, os, om, c.r) };
        }
        work.simd_stage_lanes += done as u64;
        for j in done..l.len {
            let r = if kernel == Kernel::Baseline {
                Reaction::new(c.alpha, c.beta, dt)?
            } else {
                c.r
            };
            (os[j], om[j]) = r.apply(xs[j], xm[j]);
        }
        ready[i] += om[l.len - 1];
        om.copy_within(..l.len - 1, 1);
        om[0] = 0.;
        work.stage_updates += l.len as u64;
    }
    Ok(work)
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn reaction_avx2(
    s: &[f64],
    m: &[f64],
    ns: &mut [f64],
    nm: &mut [f64],
    r: Reaction,
) -> usize {
    use std::arch::x86_64::*;
    let n = s.len() / 4 * 4;
    let a = _mm256_set1_pd(r.alpha);
    let rate = _mm256_set1_pd(r.rate);
    let decay = _mm256_set1_pd(r.decay);
    let mix = _mm256_set1_pd(r.mix);
    let zero = _mm256_setzero_pd();
    for i in (0..n).step_by(4) {
        let x = _mm256_loadu_pd(s.as_ptr().add(i));
        let y = _mm256_loadu_pd(m.as_ptr().add(i));
        let total = _mm256_add_pd(x, y);
        let eq = _mm256_div_pd(_mm256_mul_pd(a, total), rate);
        let v = _mm256_add_pd(_mm256_mul_pd(y, decay), _mm256_mul_pd(eq, mix));
        _mm256_storeu_pd(
            ns.as_mut_ptr().add(i),
            _mm256_max_pd(_mm256_sub_pd(total, v), zero),
        );
        _mm256_storeu_pd(nm.as_mut_ptr().add(i), _mm256_min_pd(v, total));
    }
    n
}

#[cfg(test)]
mod parity_tests {
    use super::*;
    use serde_json::{json, Value};
    #[derive(Deserialize)]
    struct Expected {
        state: Value,
        diagnostics: Value,
    }
    #[derive(Deserialize)]
    struct Case {
        #[serde(flatten)]
        spec: Spec,
        routes: Vec<Vec<usize>>,
        state_values: usize,
        expected: Vec<Expected>,
    }
    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }
    fn compare(a: &Value, b: &Value, path: &str, stats: &mut (u64, f64)) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                let err = (x - y).abs();
                stats.0 += 1;
                stats.1 = stats.1.max(err);
                assert!(
                    err <= 1e-7 + 1e-10 * x.abs().max(y.abs()),
                    "{path} {x} vs {y} error {err}"
                );
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}");
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    compare(u, v, &format!("{path}/{i}"), stats);
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(x.len(), y.len(), "{path}");
                for (k, v) in x {
                    compare(v, &y[k], &format!("{path}/{k}"), stats);
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }
    #[test]
    fn all_frozen_legacy_trajectories_and_kernel_replay() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../artifacts/rust_backend_recovery_20261130/parity_fixture.json");
        let f: Fixture = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
        let mut stats = (0, 0f64);
        let mut steps = 0;
        let mut samples = 0;
        for c in &f.cases {
            let model = Model::new(
                c.spec.links.clone(),
                c.spec.groups.clone(),
                c.spec.config.clone(),
            )
            .unwrap();
            assert_eq!(model.routes(), c.routes, "{}", c.spec.name);
            assert_eq!(model.state_values(), c.state_values);
            let mut state = model.seeded(c.spec.initial.as_ref()).unwrap();
            let mut w = model.workspace();
            let mut variants = vec![
                (Kernel::Cached, state.clone(), model.workspace()),
                (Kernel::Parallel, state.clone(), model.workspace()),
            ];
            if avx2_available() {
                variants.push((Kernel::Avx2, state.clone(), model.workspace()));
                variants.push((Kernel::ParallelAvx2, state.clone(), model.workspace()));
            }
            let mut at = 0;
            for (i, f) in c.spec.frames.iter().enumerate() {
                model
                    .step(&mut state, &mut w, f, Kernel::Baseline)
                    .unwrap_or_else(|e| panic!("{} at {} {e}", c.spec.name, i));
                steps += 1;
                for (k, x, w) in &mut variants {
                    model.step(x, w, f, *k).unwrap();
                    assert_eq!(*x, state, "{} tick {} {k:?}", c.spec.name, i + 1);
                }
                if (i + 1) % c.spec.sample_every == 0 || i + 1 == c.spec.frames.len() {
                    let exp = &c.expected[at];
                    at += 1;
                    samples += 1;
                    compare(
                        &json!(model.legacy_view(&state)),
                        &exp.state,
                        &format!("{}/state/{}", c.spec.name, i + 1),
                        &mut stats,
                    );
                    compare(
                        &json!(model.diagnostics(&state)),
                        &exp.diagnostics,
                        &format!("{}/diagnostics/{}", c.spec.name, i + 1),
                        &mut stats,
                    );
                }
            }
            assert_eq!(at, c.expected.len());
            let prev = state.clone();
            let mut bad = c.spec.frames[0].clone();
            bad.scales[0] = 2.;
            assert!(model
                .step(&mut state, &mut w, &bad, Kernel::Cached)
                .is_err());
            assert_eq!(state, prev);
        }
        println!("PARITY_CASES {} STEPS {steps} SAMPLES {samples} SCALAR_COMPARISONS {} MAX_ABS_ERROR {:.17e}",f.cases.len(),stats.0,stats.1);
    }
}
