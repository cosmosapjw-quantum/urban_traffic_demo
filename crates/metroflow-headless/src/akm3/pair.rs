//! AKM3 K01: fixed-order positive conditional quadrature, not network transport.
use crate::pair_dynamics::{Params, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const HORIZON: u64 = 32;
pub const DISTANCE: f64 = 20.;
pub const ID: &str = "akm3-k01-fixed-order-conditional-v0";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arm {
    Ordered,
    Annealed,
    Local,
    Context,
}
pub const ARMS: [Arm; 4] = [Arm::Ordered, Arm::Annealed, Arm::Local, Arm::Context];
pub const STEPS: [f64; 4] = [0.5, 0.25, 0.125, 0.0625];
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Atom {
    pub h: f64,
    pub v: f64,
    pub ell: f64,
    pub cap: f64,
    pub target: f64,
    pub tau: f64,
}
impl Atom {
    fn params(self) -> Params {
        Params {
            ell_m: self.ell,
            cap_mps: self.cap,
            target_s: self.target,
            tau_s: self.tau,
            cone_s: 2.,
        }
    }
}
pub const TYPES: [Atom; 9] = [
    Atom {
        h: 8.,
        v: 2.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 12.,
        v: 3.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 16.,
        v: 2.5,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 6.,
        v: 1.,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 28.,
        v: 4.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 4.,
        v: 0.5,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 10.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 14.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 6.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub types: Vec<usize>,
    pub heldout: bool,
}
pub fn scenarios() -> Vec<Scenario> {
    let repeat = |name: &str, motif: &[usize], n: usize, heldout: bool| Scenario {
        name: name.into(),
        types: motif.repeat(n),
        heldout,
    };
    let mut pulse = vec![7, 8];
    pulse.extend([6; 30]);
    vec![
        repeat("alternating", &[1, 0, 1, 0], 1, false),
        repeat("clustered", &[1, 1, 0, 0], 1, false),
        repeat("pulse", &pulse, 1, false),
        repeat("mixed_periodic", &[0, 2, 1, 3], 8, false),
        repeat("pair_a", &[0, 0, 1, 1, 0, 0, 1, 1], 4, true),
        repeat("pair_b", &[0, 0, 0, 1, 0, 1, 1, 1], 4, true),
        repeat(
            "mixed_holdout",
            &[
                0, 2, 0, 1, 3, 2, 1, 0, 2, 3, 3, 0, 1, 2, 3, 1, 4, 0, 3, 2, 1, 5, 3, 4, 2, 1, 0, 3,
                5, 4, 1, 2,
            ],
            1,
            true,
        ),
    ]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub arm: Arm,
    pub owners: Vec<usize>,
    pub types: Vec<usize>,
    pub weights: Vec<usize>,
    pub offsets: Vec<usize>,
    pub columns: Vec<usize>,
    pub edge_counts: Vec<usize>,
    pub equitable: bool,
    pub ring_length_m: f64,
    pub initial_gap_sum_m: f64,
}
impl Graph {
    pub fn new(types: &[usize], arm: Arm) -> Result<Self> {
        if types.len() < 2
            || types
                .iter()
                .any(|&t| t >= TYPES.len() || !TYPES[t].params().valid())
        {
            return Err("invalid ring atoms".into());
        }
        let n = types.len();
        let mut keys = BTreeMap::new();
        let mut owners = Vec::with_capacity(n);
        let mut group_types = vec![];
        let mut weights = vec![];
        for (i, &t) in types.iter().enumerate() {
            let key = match arm {
                Arm::Ordered => (i, 0),
                Arm::Context => (t, types[(i + 1) % n]),
                _ => (t, 0),
            };
            let a = *keys.entry(key).or_insert_with(|| {
                let k = group_types.len();
                group_types.push(t);
                weights.push(0usize);
                k
            });
            weights[a] += 1;
            owners.push(a);
        }
        let k = weights.len();
        let mut rows = vec![BTreeMap::<usize, usize>::new(); k];
        for i in 0..n {
            *rows[owners[i]].entry(owners[(i + 1) % n]).or_default() += 1;
        }
        let equitable = arm != Arm::Annealed && rows.iter().all(|r| r.len() == 1);
        let mut offsets = vec![0];
        let mut columns = vec![];
        let mut edge_counts = vec![];
        let mut incoming = vec![0usize; k];
        for (a, r) in rows.iter().enumerate() {
            if r.values().sum::<usize>() != weights[a] {
                return Err("row count mismatch".into());
            }
            for (&b, &c) in r {
                columns.push(b);
                edge_counts.push(c);
                incoming[b] += c;
            }
            offsets.push(columns.len());
        }
        if incoming != weights {
            return Err("stationary mass mismatch".into());
        }
        let initial_gap_sum_m = types.iter().map(|&t| TYPES[t].h).sum::<f64>();
        let ring_length_m = initial_gap_sum_m + types.iter().map(|&t| TYPES[t].ell).sum::<f64>();
        Ok(Self {
            arm,
            owners,
            types: group_types,
            weights,
            offsets,
            columns,
            edge_counts,
            equitable,
            ring_length_m,
            initial_gap_sum_m,
        })
    }
    pub fn leader(&self, a: usize, v: &[f64]) -> f64 {
        if self.arm == Arm::Annealed {
            return self
                .weights
                .iter()
                .zip(v)
                .map(|(&n, &x)| n as f64 * x)
                .sum::<f64>()
                / self.owners.len() as f64;
        }
        let k = self.offsets[a]..self.offsets[a + 1];
        if k.len() == 1 {
            return v[self.columns[k.start]];
        }
        k.map(|j| self.edge_counts[j] as f64 * v[self.columns[j]])
            .sum::<f64>()
            / self.weights[a] as f64
    }
}
#[cfg(test)]
mod graph_tests {
    use super::*;
    #[test]
    fn exact_directed_counts_and_context_certificate() {
        let a = Graph::new(&[1, 0, 1, 0], Arm::Local).unwrap();
        assert_eq!(a.weights, vec![2, 2]);
        assert!(a.equitable);
        assert_eq!(a.leader(0, &[3., 2.]), 2.);
        let c = Graph::new(&[1, 1, 0, 0], Arm::Local).unwrap();
        assert!(!c.equitable);
        assert_eq!(c.leader(0, &[3., 2.]), 2.5);
        let q = Graph::new(&[1, 1, 0, 0], Arm::Context).unwrap();
        assert!(q.equitable);
        assert_eq!(q.weights.len(), 4);
    }
}

/// Common deterministic group generator; graph identity distinguishes physical
/// closure from the arithmetic implementation of the same law.
pub trait Generator {
    fn params_at(&self, a: usize) -> Params;
    fn leader_at(&self, a: usize, v: &[f64]) -> f64;
}
impl Generator for Graph {
    fn params_at(&self, a: usize) -> Params {
        TYPES[self.types[a]].params()
    }
    fn leader_at(&self, a: usize, v: &[f64]) -> f64 {
        self.leader(a, v)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub h: Vec<f64>,
    pub v: Vec<f64>,
    pub d: Vec<f64>,
    pub arrival: Vec<Option<f64>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub min_gap: f64,
    pub min_slack: f64,
    pub min_speed: f64,
    pub max_speed: f64,
    pub max_accel: f64,
    pub max_gap_sum_error: f64,
    pub max_displacement_identity_error: f64,
}
impl Diagnostic {
    fn empty() -> Self {
        Self {
            min_gap: f64::INFINITY,
            min_slack: f64::INFINITY,
            min_speed: f64::INFINITY,
            max_speed: 0.,
            max_accel: 0.,
            max_gap_sum_error: 0.,
            max_displacement_identity_error: 0.,
        }
    }
    fn add(&mut self, b: Self) {
        self.min_gap = self.min_gap.min(b.min_gap);
        self.min_slack = self.min_slack.min(b.min_slack);
        self.min_speed = self.min_speed.min(b.min_speed);
        self.max_speed = self.max_speed.max(b.max_speed);
        self.max_accel = self.max_accel.max(b.max_accel);
        self.max_gap_sum_error = self.max_gap_sum_error.max(b.max_gap_sum_error);
        self.max_displacement_identity_error = self
            .max_displacement_identity_error
            .max(b.max_displacement_identity_error);
    }
}
impl State {
    pub fn new(g: &Graph) -> Self {
        let k = g.types.len();
        Self {
            h: g.types.iter().map(|&i| TYPES[i].h).collect(),
            v: g.types.iter().map(|&i| TYPES[i].v).collect(),
            d: vec![0.; k],
            arrival: vec![None; k],
        }
    }
    fn check(&self, g: &Graph) -> Result<Diagnostic> {
        let mut a = check_hv(g, &self.h, &self.v)?;
        for i in 0..g.types.len() {
            if !self.d[i].is_finite()
                || self.d[i] < 0.
                || self.arrival[i].is_some_and(|t| !t.is_finite() || t < 0.)
            {
                return Err("invalid distance or passage".into());
            }
            let err =
                (self.h[i] - TYPES[g.types[i]].h - (g.leader_at(i, &self.d) - self.d[i])).abs();
            a.max_displacement_identity_error = a.max_displacement_identity_error.max(err);
            if err > 1e-8 * (1. + self.d[i]) {
                return Err("displacement-gap relation".into());
            }
        }
        Ok(a)
    }
}
fn check_hv(g: &Graph, h: &[f64], v: &[f64]) -> Result<Diagnostic> {
    let k = g.types.len();
    if h.len() != k || v.len() != k {
        return Err("state shape".into());
    }
    let mut q = Diagnostic::empty();
    let mut sum = 0.;
    for i in 0..k {
        let p = g.params_at(i);
        let z = h[i] - p.cone_s * v[i];
        if !h[i].is_finite()
            || !v[i].is_finite()
            || h[i] < -1e-10
            || z < -1e-10
            || v[i] < -1e-10
            || v[i] > p.cap_mps + 1e-10
        {
            return Err("invariant cone violated".into());
        }
        q.min_gap = q.min_gap.min(h[i]);
        q.min_slack = q.min_slack.min(z);
        q.min_speed = q.min_speed.min(v[i]);
        q.max_speed = q.max_speed.max(v[i]);
        q.max_accel = q.max_accel.max(((p.target(h[i]) - v[i]) / p.tau_s).abs());
        sum += g.weights[i] as f64 * h[i];
    }
    q.max_gap_sum_error = (sum - g.initial_gap_sum_m).abs();
    if q.max_gap_sum_error > 1e-9 * g.initial_gap_sum_m.max(1.) {
        return Err("weighted gap conservation".into());
    }
    Ok(q)
}
fn euler_point(g: &impl Generator, i: usize, h: &[f64], v: &[f64], dt: f64) -> (f64, f64) {
    let p = g.params_at(i);
    (
        h[i] + dt * (g.leader_at(i, v) - v[i]),
        (1. - dt / p.tau_s) * v[i] + (dt / p.tau_s) * p.target(h[i]),
    )
}
fn dense_distance(v: f64, w: f64, dt: f64, s: f64) -> f64 {
    // Integrate the linearly interpolated nonnegative Euler-stage speed on
    // fraction s of the interval. The endpoint is exactly SSPRK2 distance.
    dt * s * ((1. - 0.5 * s) * v + 0.5 * s * w)
}
fn crossing(d: f64, v: f64, w: f64, dt: f64) -> Result<f64> {
    if d <= 0. || d > dense_distance(v, w, dt, 1.) + 1e-10 {
        return Err("unbracketed crossing".into());
    }
    let (mut a, mut b) = (0., 1.);
    for _ in 0..48 {
        let m = 0.5 * (a + b);
        if dense_distance(v, w, dt, m) >= d {
            b = m;
        } else {
            a = m;
        }
    }
    Ok(b * dt)
}
fn commit_point(s: &mut State, i: usize, h2: f64, v2: f64, v1: f64, t: f64, dt: f64) -> Result<()> {
    let old = s.d[i];
    let dx = dense_distance(s.v[i], v1, dt, 1.);
    if !dx.is_finite() || dx < 0. {
        return Err("nonpositive distance increment".into());
    }
    s.d[i] += dx;
    if s.arrival[i].is_none() && s.d[i] >= DISTANCE {
        s.arrival[i] = Some(t + crossing(DISTANCE - old, s.v[i], v1, dt)?);
    }
    s.h[i] = 0.5 * s.h[i] + 0.5 * h2;
    s.v[i] = 0.5 * s.v[i] + 0.5 * v2;
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Backend {
    Allocated,
    Reused,
    Rayon,
}
pub struct Scratch {
    h1: Vec<f64>,
    v1: Vec<f64>,
    h2: Vec<f64>,
    v2: Vec<f64>,
}
impl Scratch {
    pub fn new(k: usize) -> Self {
        Self {
            h1: vec![0.; k],
            v1: vec![0.; k],
            h2: vec![0.; k],
            v2: vec![0.; k],
        }
    }
    pub fn capacity_bytes(&self) -> usize {
        8 * (self.h1.capacity() + self.v1.capacity() + self.h2.capacity() + self.v2.capacity())
    }
    fn fill(
        g: &Graph,
        h: &[f64],
        v: &[f64],
        dt: f64,
        out_h: &mut [f64],
        out_v: &mut [f64],
        mode: Backend,
    ) {
        if mode == Backend::Rayon {
            use rayon::prelude::*;
            out_h
                .par_iter_mut()
                .zip(out_v.par_iter_mut())
                .enumerate()
                .for_each(|(i, (x, y))| {
                    (*x, *y) = euler_point(g, i, h, v, dt);
                });
        } else {
            for i in 0..h.len() {
                (out_h[i], out_v[i]) = euler_point(g, i, h, v, dt);
            }
        }
    }
}
pub fn step(
    g: &Graph,
    s: &mut State,
    b: &mut Scratch,
    t: f64,
    dt: f64,
    mode: Backend,
) -> Result<Diagnostic> {
    if !dt.is_finite() || dt <= 0. || g.types.iter().any(|&i| dt > TYPES[i].params().max_dt()) {
        return Err("step outside invariant bound".into());
    }
    let mut q = s.check(g)?;
    // Allocated baseline builds AoS stages, then transposes for the same
    // common generator. Reused paths retain the four arrays between ticks.
    if mode == Backend::Allocated {
        let stage: Vec<_> = (0..s.h.len())
            .map(|i| euler_point(g, i, &s.h, &s.v, dt))
            .collect();
        let (h1, v1): (Vec<_>, Vec<_>) = stage.into_iter().unzip();
        q.add(check_hv(g, &h1, &v1)?);
        let stage2: Vec<_> = (0..s.h.len())
            .map(|i| euler_point(g, i, &h1, &v1, dt))
            .collect();
        let (h2, v2): (Vec<_>, Vec<_>) = stage2.into_iter().unzip();
        q.add(check_hv(g, &h2, &v2)?);
        for i in 0..s.h.len() {
            commit_point(s, i, h2[i], v2[i], v1[i], t, dt)?;
        }
    } else {
        Scratch::fill(g, &s.h, &s.v, dt, &mut b.h1, &mut b.v1, mode);
        q.add(check_hv(g, &b.h1, &b.v1)?);
        Scratch::fill(g, &b.h1, &b.v1, dt, &mut b.h2, &mut b.v2, mode);
        q.add(check_hv(g, &b.h2, &b.v2)?);
        for i in 0..s.h.len() {
            commit_point(s, i, b.h2[i], b.v2[i], b.v1[i], t, dt)?;
        }
    }
    q.add(s.check(g)?);
    Ok(q)
}
#[cfg(test)]
mod step_tests {
    use super::*;
    #[test]
    fn homogeneous_reference_and_exact_equitable_lift() {
        for types in [&[1, 0, 1, 0][..], &[1, 1, 0, 0][..], &[7, 8, 6, 6][..]] {
            let g = Graph::new(types, Arm::Ordered).unwrap();
            let mut s = State::new(&g);
            let mut w = Scratch::new(s.h.len());
            let mut ref_s = crate::pair_dynamics::State {
                h_m: s.h.clone(),
                v_mps: s.v.clone(),
            };
            for j in 0..64 {
                step(&g, &mut s, &mut w, j as f64 * 0.125, 0.125, Backend::Reused).unwrap();
                ref_s = crate::pair_dynamics::ssprk2(
                    &ref_s,
                    Params::default(),
                    crate::pair_dynamics::Leader::Ordered,
                    0.125,
                    g.initial_gap_sum_m,
                )
                .unwrap()
                .0;
                assert_eq!(s.h, ref_s.h_m);
                assert_eq!(s.v, ref_s.v_mps);
            }
            let q = Graph::new(types, Arm::Context).unwrap();
            if q.equitable {
                let mut r = State::new(&q);
                let mut b = Scratch::new(r.h.len());
                for j in 0..64 {
                    step(&q, &mut r, &mut b, j as f64 * 0.125, 0.125, Backend::Reused).unwrap();
                }
                for (i, &a) in q.owners.iter().enumerate() {
                    assert_eq!(
                        (s.h[i], s.v[i], s.d[i], s.arrival[i]),
                        (r.h[a], r.v[a], r.d[a], r.arrival[a])
                    );
                }
            }
        }
    }
    #[test]
    fn same_arithmetic_backend_and_monotone_passage() {
        let g = Graph::new(&[0, 2, 1, 3, 4, 5, 1, 2], Arm::Ordered).unwrap();
        let mut a = State::new(&g);
        let mut b = a.clone();
        let mut c = a.clone();
        let mut wa = Scratch::new(a.h.len());
        let mut wb = Scratch::new(a.h.len());
        let mut wc = Scratch::new(a.h.len());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        for j in 0..256 {
            step(
                &g,
                &mut a,
                &mut wa,
                j as f64 * 0.125,
                0.125,
                Backend::Allocated,
            )
            .unwrap();
            step(
                &g,
                &mut b,
                &mut wb,
                j as f64 * 0.125,
                0.125,
                Backend::Reused,
            )
            .unwrap();
            pool.install(|| step(&g, &mut c, &mut wc, j as f64 * 0.125, 0.125, Backend::Rayon))
                .unwrap();
        }
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert!(a.arrival.iter().all(Option::is_some));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observables {
    pub mean_gap: f64,
    pub gap_variance: f64,
    pub gap_variance_rate: f64,
    pub flow_veh_s: f64,
    pub mean_speed: f64,
    pub hazard: f64,
    pub hazard_rate: f64,
    pub lag1_gap_product: f64,
    pub lag2_gap_product: f64,
    pub pair_product_rate: f64,
    pub lifted_leader_residual_max_mps: f64,
    pub first_mode: [f64; 2],
}
pub fn observe(g: &Graph, s: &State) -> Result<Observables> {
    let n = g.owners.len() as f64;
    let avg = |v: &[f64]| {
        g.weights
            .iter()
            .zip(v)
            .map(|(&m, &x)| m as f64 * x)
            .sum::<f64>()
            / n
    };
    let mean = avg(&s.h);
    let speed = avg(&s.v);
    let mut var = 0.;
    let mut vd = 0.;
    let mut haz = 0.;
    let mut hd = 0.;
    let deriv: Vec<_> = (0..s.h.len())
        .map(|i| g.leader_at(i, &s.v) - s.v[i])
        .collect();
    for i in 0..s.h.len() {
        let m = g.weights[i] as f64;
        let x = s.h[i] - mean;
        var += m * x * x;
        vd += m * 2. * x * deriv[i];
        let e = TYPES[g.types[i]].ell;
        let f = e / (e + s.h[i]);
        haz += m * 0.8 * f * f;
        hd -= m * 1.6 * f * f * deriv[i] / (e + s.h[i]);
    }
    let (mut lag1, mut lag2, mut pr, mut residual) = (0., 0., 0., 0f64);
    let mut h = Vec::with_capacity(g.owners.len());
    for (i, &a) in g.owners.iter().enumerate() {
        let b = g.owners[(i + 1) % g.owners.len()];
        let c = g.owners[(i + 2) % g.owners.len()];
        h.push(s.h[a]);
        lag1 += s.h[a] * s.h[b];
        lag2 += s.h[a] * s.h[c];
        pr += deriv[a] * s.h[b] + s.h[a] * deriv[b];
        residual = residual.max((g.leader_at(a, &s.v) - s.v[b]).abs());
    }
    Ok(Observables {
        mean_gap: mean,
        gap_variance: var / n,
        gap_variance_rate: vd / n,
        flow_veh_s: n / g.ring_length_m * speed,
        mean_speed: speed,
        hazard: haz / n,
        hazard_rate: hd / n,
        lag1_gap_product: lag1 / n,
        lag2_gap_product: lag2 / n,
        pair_product_rate: pr / n,
        lifted_leader_residual_max_mps: residual,
        first_mode: crate::pair_dynamics::first_mode(&h),
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub t: f64,
    pub state: State,
    pub obs: Observables,
    pub passive: crate::active_kinetic::Mobility,
    pub passive_clock_s: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnerMark {
    pub owner: usize,
    pub group: usize,
    pub atom: usize,
    pub birth_s: i64,
    pub route: usize,
    pub class_length_m: f64,
    pub arrival_s: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub scenario: String,
    pub heldout: bool,
    pub arm: Arm,
    pub dt: f64,
    pub graph: Graph,
    pub samples: Vec<Sample>,
    pub marks: Vec<OwnerMark>,
    pub diag: Diagnostic,
    pub static_eta8_hazard: f64,
    pub static_eta8_final: crate::active_kinetic::Mobility,
    pub passive_hazard_only: bool,
}
fn passive(
    m: crate::active_kinetic::Mobility,
    nu: f64,
    dt: f64,
) -> Result<(crate::active_kinetic::Mobility, f64)> {
    crate::gap_clock::advance_clock(
        m,
        crate::active_kinetic::Rates {
            alpha: 0.4,
            nu,
            tau: 2.,
            target: 1.,
        },
        1.,
        dt,
    )
}
pub fn run(sc: &Scenario, arm: Arm, dt: f64) -> Result<Run> {
    if !STEPS.contains(&dt) {
        return Err("unregistered time grid".into());
    }
    let g = Graph::new(&sc.types, arm)?;
    let mut s = State::new(&g);
    let mut b = Scratch::new(s.h.len());
    let mut diag = s.check(&g)?;
    let mut m = crate::active_kinetic::Mobility { p: 1., u: 1. };
    let mut fixed = m;
    let mut clock = 0.;
    let phi = sc.types.iter().map(|&i| TYPES[i].ell).sum::<f64>() / g.ring_length_m;
    let static_nu = crate::gap_clock::gap_hazard(phi, 0.8, 0., 0.8)?;
    let mut samples = vec![];
    let ticks = (HORIZON as f64 / dt) as usize;
    let stride = (1. / dt) as usize;
    for j in 0..=ticks {
        if j % stride == 0 {
            samples.push(Sample {
                t: j as f64 * dt,
                state: s.clone(),
                obs: observe(&g, &s)?,
                passive: m,
                passive_clock_s: clock,
            });
        }
        if j == ticks {
            break;
        }
        let nu = g
            .weights
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let e = TYPES[g.types[i]].ell;
                let q = e / (e + s.h[i]);
                n as f64 * 0.8 * q * q
            })
            .sum::<f64>()
            / g.owners.len() as f64;
        let (next, dx) = passive(m, nu, dt)?;
        m = next;
        clock += dx;
        fixed = passive(fixed, static_nu, dt)?.0;
        diag.add(step(
            &g,
            &mut s,
            &mut b,
            j as f64 * dt,
            dt,
            Backend::Reused,
        )?);
    }
    let marks = g
        .owners
        .iter()
        .enumerate()
        .map(|(i, &a)| OwnerMark {
            owner: i,
            group: a,
            atom: sc.types[i],
            birth_s: -((i % 4) as i64),
            route: i % 2,
            class_length_m: TYPES[sc.types[i]].ell,
            arrival_s: s.arrival[a],
        })
        .collect();
    Ok(Run {
        scenario: sc.name.clone(),
        heldout: sc.heldout,
        arm,
        dt,
        graph: g,
        samples,
        marks,
        diag,
        static_eta8_hazard: static_nu,
        static_eta8_final: fixed,
        passive_hazard_only: true,
    })
}
#[cfg(test)]
mod observation_tests {
    use super::*;
    #[test]
    fn one_point_and_pair_nonclosure_witnesses() {
        let cases = scenarios();
        for (i, rate) in [(0, -4.), (1, -2.)] {
            let r = run(&cases[i], Arm::Ordered, 0.5).unwrap();
            assert_eq!(r.samples[0].obs.gap_variance_rate, rate);
        }
        let a = run(&cases[4], Arm::Ordered, 0.5).unwrap();
        let b = run(&cases[5], Arm::Ordered, 0.5).unwrap();
        assert_eq!(
            a.samples[0].obs.lag1_gap_product,
            b.samples[0].obs.lag1_gap_product
        );
        assert_eq!(
            (
                a.samples[0].obs.lag2_gap_product,
                b.samples[0].obs.lag2_gap_product
            ),
            (96., 100.)
        );
        assert_eq!(
            (
                a.samples[0].obs.pair_product_rate,
                b.samples[0].obs.pair_product_rate
            ),
            (0., 1.)
        );
        let q = run(&cases[4], Arm::Context, 0.5).unwrap();
        assert!(q.graph.equitable && q.marks.iter().all(|x| x.arrival_s.is_some()));
    }
    #[test]
    fn shared_generator_constant_speed_and_vacuum_reference() {
        let sc = Scenario {
            name: "constant".into(),
            types: vec![0; 8],
            heldout: false,
        };
        let r = run(&sc, Arm::Context, 0.5).unwrap();
        assert!(r.marks.iter().all(|m| m.arrival_s == Some(10.)));
        let mut work = crate::marked_transport::Work::default();
        assert_eq!(
            crate::marked_transport::schedule(
                &[2],
                40,
                1,
                crate::marked_transport::Backend::Direct,
                &mut work
            )
            .unwrap(),
            vec![20]
        );
        let k = crate::kinetics::Kinetics {
            preferred_mps: 2.,
            response_s: 0.75,
            accel_mps2: 8.,
            brake_mps2: 8.,
            entry_mps: 2.,
        };
        assert_eq!(k.passage(2., 2., 20.).unwrap(), (10., 2.));
        let vacuum = crate::gap_clock::gap_hazard(0., 0.8, 0., 0.8).unwrap();
        assert_eq!(
            passive(
                crate::active_kinetic::Mobility { p: 1., u: 1. },
                vacuum,
                0.5
            )
            .unwrap()
            .1,
            0.5
        );
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MatrixReceipt {
    pub schema: String,
    pub status: String,
    pub model_identity: String,
    pub scope: String,
    pub types: Vec<Atom>,
    pub cases: Vec<Scenario>,
    pub horizon_s: u64,
    pub distance_m: f64,
    pub runs: Vec<Run>,
    pub original_transport_ticks: u64,
    pub original_v03: String,
    pub release_accepted: bool,
}
pub fn matrix() -> Result<MatrixReceipt> {
    let cases = scenarios();
    let mut runs = vec![];
    for sc in &cases {
        for arm in ARMS {
            for dt in STEPS {
                runs.push(run(sc, arm, dt)?);
            }
        }
    }
    Ok(MatrixReceipt{schema:"metroflow_akm3_k01_matrix_v0".into(),status:"EXECUTED_FOR_RESEARCH".into(),model_identity:ID.into(),
        scope:"fixed single-lane cyclic owners, no insertion or network transport; passive hazard clock not P1 feedback".into(),
        types:TYPES.to_vec(),cases,horizon_s:HORIZON,distance_m:DISTANCE,runs,
        original_transport_ticks:0,original_v03:"BLOCKED_UNCHANGED".into(),release_accepted:false})
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Error {
    pub gap_variance: f64,
    pub flux: f64,
    pub hazard: f64,
    pub arrival: Option<f64>,
    pub both_completed: usize,
    pub reference_only: usize,
    pub comparison_only: usize,
    pub both_unfinished: usize,
    pub owner_arrival_mae_s: Option<f64>,
    pub max_owner_arrival_error_s: Option<f64>,
}
pub fn errors(a: &Run, b: &Run) -> Result<Error> {
    if a.scenario != b.scenario
        || a.samples.len() != b.samples.len()
        || a.marks.len() != b.marks.len()
        || a.graph.ring_length_m != b.graph.ring_length_m
    {
        return Err("unmatched comparison".into());
    }
    let (mut gv, mut fl, mut hz) = (0., 0., 0.);
    let g = a.samples[0].obs.mean_gap;
    let f = a.marks.len() as f64 / a.graph.ring_length_m * 6.;
    for (x, y) in a.samples.iter().zip(&b.samples) {
        if x.t != y.t {
            return Err("time samples mismatch".into());
        }
        gv += (x.obs.gap_variance - y.obs.gap_variance).abs() / (g * g);
        fl += (x.obs.flow_veh_s - y.obs.flow_veh_s).abs() / f;
        hz += (x.obs.hazard - y.obs.hazard).abs() / 0.8;
    }
    let (mut both, mut onlya, mut onlyb, mut neither) = (0, 0, 0, 0);
    let (mut e, mut maxe) = (0., 0f64);
    for (x, y) in a.marks.iter().zip(&b.marks) {
        if (x.owner, x.atom, x.birth_s, x.route, x.class_length_m)
            != (y.owner, y.atom, y.birth_s, y.route, y.class_length_m)
        {
            return Err("owner mark mismatch".into());
        }
        match (x.arrival_s, y.arrival_s) {
            (Some(u), Some(v)) => {
                both += 1;
                e += (u - v).abs();
                maxe = maxe.max((u - v).abs());
            }
            (Some(_), None) => onlya += 1,
            (None, Some(_)) => onlyb += 1,
            _ => neither += 1,
        }
    }
    let n = a.samples.len() as f64;
    let mae = (both > 0).then(|| e / both as f64);
    Ok(Error {
        gap_variance: gv / n,
        flux: fl / n,
        hazard: hz / n,
        arrival: mae.map(|x| x / HORIZON as f64),
        both_completed: both,
        reference_only: onlya,
        comparison_only: onlyb,
        both_unfinished: neither,
        owner_arrival_mae_s: mae,
        max_owner_arrival_error_s: (both > 0).then_some(maxe),
    })
}
pub fn summarize(m: &MatrixReceipt) -> Result<serde_json::Value> {
    use serde_json::json;
    if m.schema != "metroflow_akm3_k01_matrix_v0"
        || m.model_identity != ID
        || m.runs.len() != 112
        || m.cases != scenarios()
        || m.types != TYPES
        || m.original_transport_ticks != 0
        || m.release_accepted
    {
        return Err("matrix identity mismatch".into());
    }
    let find = |name: &str, arm: Arm, dt: f64| {
        m.runs
            .iter()
            .find(|x| x.scenario == name && x.arm == arm && x.dt == dt)
            .ok_or("matrix arm missing")
    };
    let mut comparisons = vec![];
    let mut aggregates = [[0.; 4]; 4];
    let mut complete = [true; 4];
    let mut held = 0;
    for sc in &m.cases {
        let reference = find(&sc.name, Arm::Ordered, 0.0625)?;
        for (idx, (arm, dt)) in [
            (Arm::Ordered, 0.125),
            (Arm::Annealed, 0.0625),
            (Arm::Local, 0.0625),
            (Arm::Context, 0.0625),
        ]
        .into_iter()
        .enumerate()
        {
            let r = find(&sc.name, arm, dt)?;
            let e = errors(reference, r)?;
            if sc.heldout {
                if idx == 0 {
                    held += 1;
                }
                aggregates[idx][0] += e.gap_variance;
                aggregates[idx][1] += e.flux;
                aggregates[idx][2] += e.hazard;
                if let Some(a) = e.arrival {
                    aggregates[idx][3] += a;
                } else {
                    complete[idx] = false;
                }
                complete[idx] &= e.both_completed == r.marks.len();
            }
            comparisons.push(json!({"scenario":sc.name,"heldout":sc.heldout,"arm":arm,"dt":dt,"groups":r.graph.types.len(),
                "equitable":r.graph.equitable,"owners":r.marks.len(),"error":e,
                "final_obs":r.samples.last().ok_or("no samples")?.obs,
                "initial_obs":r.samples[0].obs,"final_passive":r.samples.last().unwrap().passive,
                "static_eta8_hazard":r.static_eta8_hazard,"static_eta8_final":r.static_eta8_final}));
        }
    }
    if held != 3 {
        return Err("heldout cardinality".into());
    }
    for x in &mut aggregates {
        for z in x {
            *z /= held as f64;
        }
    }
    let pass = |i: usize| {
        complete[0]
            && complete[1]
            && complete[i]
            && [0, 1, 3]
                .iter()
                .all(|&j| aggregates[1][j] - aggregates[i][j] > aggregates[0][j])
    };
    let score = |i: usize| aggregates[i][0] + aggregates[i][1] + aggregates[i][3];
    let (local, context) = (pass(2), pass(3));
    let selected = match (local, context) {
        (true, true) => {
            if score(3) < score(2) {
                Some("Context")
            } else {
                Some("Local")
            }
        }
        (true, false) => Some("Local"),
        (false, true) => Some("Context"),
        _ => None,
    };
    let mut gap = 0f64;
    let mut slack = f64::INFINITY;
    let mut dx = 0f64;
    let mut arrivals = 0;
    let mut all = 0;
    for r in &m.runs {
        gap = gap.max(r.diag.max_gap_sum_error);
        slack = slack.min(r.diag.min_slack);
        dx = dx.max(r.diag.max_displacement_identity_error);
        arrivals += r.marks.iter().filter(|x| x.arrival_s.is_some()).count();
        all += r.marks.len();
    }
    Ok(
        json!({"schema":"metroflow_akm3_k01_summary_v0","status":if selected.is_some(){"DISCRIMINATOR_PASSED_SCOPED"}else{"NO_CANDIDATE_PASSED"},
        "model_identity":ID,"scope":m.scope,"runs":m.runs.len(),"samples":m.runs.iter().map(|r|r.samples.len()).sum::<usize>(),
        "owner_requests":all,"owner_arrivals":arrivals,"max_gap_sum_error_m":gap,"min_cone_slack_m":slack,"max_displacement_identity_error_m":dx,
        "heldout_cases":held,"metric_order":["gap_variance/g0^2","flux/(rho*6)","hazard/.8","owner_arrival_mae/32"],
        "aggregates":[{"arm":"OrderedAdjacent","errors":aggregates[0],"all_matched":complete[0]},
            {"arm":"Annealed","errors":aggregates[1],"all_matched":complete[1]},
            {"arm":"Local","errors":aggregates[2],"all_matched":complete[2],"gate":local},
            {"arm":"Context","errors":aggregates[3],"all_matched":complete[3],"gate":context}],
        "selected":selected,"comparison_rows":comparisons,"selection_rule":"each gap variance, flux, arrival improvement over Annealed exceeds ordered adjacent discrepancy; lower sum selects when both pass",
        "original_v03":"BLOCKED_UNCHANGED","original_transport_ticks":0,"release_accepted":false}),
    )
}

fn owner_digest(g: &Graph, s: &State) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for &a in &g.owners {
        for x in [s.h[a], s.v[a], s.d[a]] {
            h.update(x.to_bits().to_le_bytes());
        }
        match s.arrival[a] {
            Some(t) => {
                h.update([1]);
                h.update(t.to_bits().to_le_bytes());
            }
            None => h.update([0]),
        }
    }
    format!("{:x}", h.finalize())
}
pub fn benchmark() -> Result<serde_json::Value> {
    use serde_json::json;
    use std::time::Instant;
    let types = [0, 2, 1, 3].repeat(8192);
    let dt = 0.0625;
    let ticks = (HORIZON as f64 / dt) as usize;
    let modes = [
        ("ordered_allocated", Arm::Ordered, Backend::Allocated, 1),
        ("ordered_reused", Arm::Ordered, Backend::Reused, 1),
        ("ordered_rayon4", Arm::Ordered, Backend::Rayon, 4),
        ("equitable_context", Arm::Context, Backend::Reused, 1),
    ];
    let mut trials = vec![];
    let mut digest = None;
    for rep in 0..3 {
        for k in 0..modes.len() {
            let (name, arm, backend, workers) = modes[(k + rep) % modes.len()];
            let total = Instant::now();
            let setup = Instant::now();
            let g = Graph::new(&types, arm)?;
            let mut s = State::new(&g);
            let mut b = Scratch::new(s.h.len());
            let pool = if workers > 1 {
                Some(
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(workers)
                        .build()
                        .map_err(|e| e.to_string())?,
                )
            } else {
                None
            };
            let setup_s = setup.elapsed().as_secs_f64();
            if arm == Arm::Context && !g.equitable {
                return Err("benchmark quotient not exact".into());
            }
            let mut times = Vec::with_capacity(ticks);
            let mut obs_s = 0.;
            let mut diag = s.check(&g)?;
            let mut eval = || -> Result<()> {
                for j in 0..ticks {
                    let t = Instant::now();
                    let d = step(&g, &mut s, &mut b, j as f64 * dt, dt, backend)?;
                    times.push(t.elapsed().as_secs_f64());
                    diag.add(d);
                    if (j + 1) % 16 == 0 {
                        let t = Instant::now();
                        std::hint::black_box(observe(&g, &s)?);
                        obs_s += t.elapsed().as_secs_f64();
                    }
                }
                Ok(())
            };
            if let Some(pool) = &pool {
                pool.install(&mut eval)?;
            } else {
                eval()?;
            }
            let t = Instant::now();
            let hash = owner_digest(&g, &s);
            let final_obs = observe(&g, &s)?;
            let final_hash_and_obs_s = t.elapsed().as_secs_f64();
            if let Some(expected) = &digest {
                if expected != &hash {
                    return Err("matched benchmark owner bytes differ".into());
                }
            } else {
                digest = Some(hash.clone());
            }
            let sum = times.iter().sum::<f64>();
            times.sort_by(f64::total_cmp);
            let p50 = times[(times.len() * 50).div_ceil(100) - 1];
            let p95 = times[(times.len() * 95).div_ceil(100) - 1];
            let graph_vec_bytes = std::mem::size_of::<usize>()
                * (g.owners.capacity()
                    + g.types.capacity()
                    + g.weights.capacity()
                    + g.offsets.capacity()
                    + g.columns.capacity()
                    + g.edge_counts.capacity());
            let state_vec_bytes = 8 * (s.h.capacity() + s.v.capacity() + s.d.capacity())
                + std::mem::size_of::<Option<f64>>() * s.arrival.capacity();
            let scratch_bytes = b.capacity_bytes();
            trials.push(json!({"name":name,"repetition":rep,"order":k,"arm":arm,"backend":backend,"workers":workers,
                "owners":g.owners.len(),"groups":g.types.len(),"edges":g.columns.len(),"equitable":g.equitable,"ticks":ticks,
                "setup_s":setup_s,"step_sum_s":sum,"sample_observe_s":obs_s,"final_hash_and_observe_s":final_hash_and_obs_s,"wall_s":total.elapsed().as_secs_f64(),
                "tick_p50_s":p50,"tick_p95_s":p95,"graph_vec_capacity_bytes":graph_vec_bytes,"state_vec_capacity_bytes":state_vec_bytes,"scratch_vec_capacity_bytes":scratch_bytes,
                "explicit_temporary_stage_vec_constructions":if backend==Backend::Allocated{6*ticks}else{0},
                "owner_state_sha256":hash,"final_obs":final_obs,"diag":diag}));
        }
    }
    Ok(
        json!({"schema":"metroflow_akm3_k01_benchmark_v0","status":"MATCHED_OWNER_STATE_BYTES","scope":"one fixed connected 32768-owner ring, repeated four-atom motif; no source/network or city benchmark",
        "dt":dt,"horizon_s":HORIZON,"distance_m":DISTANCE,"trials":trials,"reference_owner_digest":digest,
        "timing_scope":"graph and state setup, step including invariant checks and passage, 1s sampled observations, final owner digest; excludes JSON serialization",
        "allocation_scope":"explicit stage Vec construction count and capacity accounting, not allocator call census or Rayon internal allocations",
        "original_v03":"BLOCKED_UNCHANGED","release_accepted":false}),
    )
}

#[cfg(test)]
mod matrix_tests {
    use super::*;
    #[test]
    fn finite_matrix_matches_registered_inputs_and_preserves_marks() {
        let m = matrix().unwrap();
        assert_eq!(m.runs.len(), 112);
        assert_eq!(m.cases.iter().filter(|s| s.heldout).count(), 3);
        for r in &m.runs {
            assert_eq!(r.samples.len(), 33);
            assert_eq!(r.samples.last().unwrap().t, 32.);
            assert_eq!(r.marks.len(), r.graph.owners.len());
            assert!(r.diag.min_slack >= -1e-10);
            let sc = m.cases.iter().find(|s| s.name == r.scenario).unwrap();
            for (i, x) in r.marks.iter().enumerate() {
                assert_eq!(
                    (x.owner, x.atom, x.birth_s, x.route),
                    (i, sc.types[i], -((i % 4) as i64), i % 2)
                );
                assert_eq!(
                    x.arrival_s,
                    r.samples.last().unwrap().state.arrival[x.group]
                );
            }
        }
        let s = summarize(&m).unwrap();
        assert_eq!(s["runs"], 112);
        assert_eq!(s["original_transport_ticks"], 0);
        assert_eq!(s["comparison_rows"].as_array().unwrap().len(), 28);
    }
    #[test]
    fn group_linear_spectral_mode_against_existing_eigenmode() {
        let p = Params::default();
        for mode in [1, 4, 8] {
            let eig = crate::pair_dynamics::Eigenmode::new(p, 32, mode).unwrap();
            let g = Graph::new(&vec![6; 32], Arm::Ordered).unwrap();
            // Perturb initial state; the per-type displacement identity is
            // only for authored IC. Here use the generator stages directly.
            let y = eig.state(p, 0.);
            let expected = eig.state(p, 8.);
            let (mut h, mut v) = (y.h_m, y.v_mps);
            let dt = 0.0625;
            let mut b = Scratch::new(h.len());
            for _ in 0..128 {
                Scratch::fill(&g, &h, &v, dt, &mut b.h1, &mut b.v1, Backend::Reused);
                Scratch::fill(&g, &b.h1, &b.v1, dt, &mut b.h2, &mut b.v2, Backend::Reused);
                for i in 0..h.len() {
                    h[i] = 0.5 * h[i] + 0.5 * b.h2[i];
                    v[i] = 0.5 * v[i] + 0.5 * b.v2[i];
                }
            }
            let err = h
                .iter()
                .zip(expected.h_m)
                .map(|(a, b)| (a - b).abs())
                .fold(0f64, f64::max);
            assert!(err < 1e-5, "mode {mode}: {err}");
        }
    }
}
