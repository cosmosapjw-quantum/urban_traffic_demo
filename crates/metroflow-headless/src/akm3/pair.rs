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
