//! K02: a single actual velocity driven by a modeled active probability.
//! Fixed-weight generator shared by ring and open-cell conditional quadrature.
use crate::pair_dynamics::{Params, Result};
use serde::{Deserialize, Serialize};
pub const ID: &str = "akm3-k02-active-gap-group-clock-v0";
pub const ALPHA: f64 = 0.4;
pub const BETA: f64 = 0.8;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Field {
    pub h: Vec<f64>,
    pub v: Vec<f64>,
    pub p: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Check {
    pub min_slack: f64,
    pub gap_error: f64,
    pub min_p: f64,
    pub max_nu: f64,
}
impl Check {
    pub fn merge(&mut self, o: Self) {
        self.min_slack = self.min_slack.min(o.min_slack);
        self.gap_error = self.gap_error.max(o.gap_error);
        self.min_p = self.min_p.min(o.min_p);
        self.max_nu = self.max_nu.max(o.max_nu);
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Scratch {
    h1: Vec<f64>,
    v1: Vec<f64>,
    h2: Vec<f64>,
    v2: Vec<f64>,
    pub dx: Vec<f64>,
}
impl Scratch {
    pub fn new(n: usize) -> Self {
        Self {
            h1: vec![0.; n],
            v1: vec![0.; n],
            h2: vec![0.; n],
            v2: vec![0.; n],
            dx: vec![0.; n],
        }
    }
}
pub fn hazard(h: &[f64], n: &[u64], par: &[Params], beta: f64) -> f64 {
    let m = n.iter().sum::<u64>();
    if m == 0 {
        return 0.;
    }
    n.iter()
        .enumerate()
        .filter(|(_, w)| **w > 0)
        .map(|(i, &w)| {
            let x = par[i].ell_m / (par[i].ell_m + h[i]);
            w as f64 * beta * x * x
        })
        .sum::<f64>()
        / m as f64
}
fn gap(h: &[f64], n: &[u64]) -> f64 {
    h.iter().zip(n).map(|(&x, &w)| x * w as f64).sum()
}
fn inspect(
    h: &[f64],
    v: &[f64],
    p: f64,
    n: &[u64],
    par: &[Params],
    beta: f64,
    total: f64,
) -> Result<Check> {
    if h.len() != n.len()
        || v.len() != n.len()
        || par.len() != n.len()
        || !p.is_finite()
        || p < ALPHA / (ALPHA + beta) - 1e-12
        || p > 1. + 1e-12
    {
        return Err("coupled state shape or probability".into());
    }
    let mut s = f64::INFINITY;
    for i in 0..n.len() {
        if n[i] == 0 {
            if h[i] != 0. || v[i] != 0. {
                return Err("inactive atom nonzero".into());
            }
            continue;
        }
        let z = h[i] - par[i].cone_s * v[i];
        if !par[i].valid()
            || !h[i].is_finite()
            || !v[i].is_finite()
            || v[i] < -1e-10
            || v[i] > par[i].cap_mps + 1e-10
            || h[i] < -1e-10
            || z < -1e-10
        {
            return Err("coupled invariant cone".into());
        }
        s = s.min(z);
    }
    let e = (gap(h, n) - total).abs();
    let nu = hazard(h, n, par, beta);
    if e > 1e-9 * (1. + total.abs()) || !nu.is_finite() || nu < 0. || nu > beta + 1e-12 {
        return Err("coupled gap or hazard invariant".into());
    }
    Ok(Check {
        min_slack: if s.is_finite() { s } else { 0. },
        gap_error: e,
        min_p: p,
        max_nu: nu,
    })
}
#[allow(clippy::too_many_arguments)]
fn euler(
    h: &[f64],
    v: &[f64],
    p: f64,
    n: &[u64],
    par: &[Params],
    lead: &impl Fn(usize, &[f64]) -> f64,
    beta: f64,
    dt: f64,
    oh: &mut [f64],
    ov: &mut [f64],
) -> f64 {
    let nu = hazard(h, n, par, beta);
    for i in 0..n.len() {
        if n[i] == 0 {
            oh[i] = 0.;
            ov[i] = 0.;
            continue;
        }
        let a = par[i];
        oh[i] = h[i] + dt * (lead(i, v) - v[i]);
        ov[i] = (1. - dt / a.tau_s) * v[i] + (dt / a.tau_s) * (p * a.target(h[i]));
    }
    p + dt * (ALPHA - (ALPHA + nu) * p)
}
pub fn advance(
    f: &mut Field,
    n: &[u64],
    par: &[Params],
    lead: &impl Fn(usize, &[f64]) -> f64,
    beta: f64,
    dt: f64,
    s: &mut Scratch,
) -> Result<Check> {
    if !beta.is_finite()
        || beta < 0.
        || !dt.is_finite()
        || dt <= 0.
        || dt > 1. / (ALPHA + beta)
        || par.iter().any(|p| !p.valid() || dt > p.max_dt())
        || s.dx.len() != n.len()
    {
        return Err("invalid coupled step".into());
    }
    let total = gap(&f.h, n);
    let mut q = inspect(&f.h, &f.v, f.p, n, par, beta, total)?;
    let p1 = euler(
        &f.h, &f.v, f.p, n, par, lead, beta, dt, &mut s.h1, &mut s.v1,
    );
    q.merge(inspect(&s.h1, &s.v1, p1, n, par, beta, total)?);
    let p2 = euler(
        &s.h1, &s.v1, p1, n, par, lead, beta, dt, &mut s.h2, &mut s.v2,
    );
    q.merge(inspect(&s.h2, &s.v2, p2, n, par, beta, total)?);
    for i in 0..n.len() {
        s.dx[i] = dt * (0.5 * f.v[i] + 0.5 * s.v1[i]);
        if !s.dx[i].is_finite() || s.dx[i] < 0. {
            return Err("negative coupled distance".into());
        }
        f.h[i] = 0.5 * f.h[i] + 0.5 * s.h2[i];
        f.v[i] = 0.5 * f.v[i] + 0.5 * s.v2[i];
    }
    f.p = 0.5 * f.p + 0.5 * p2;
    q.merge(inspect(&f.h, &f.v, f.p, n, par, beta, total)?);
    Ok(q)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_target_changes_actual_velocity_once() {
        let par = [Params::default(); 2];
        let n = [1, 1];
        let mut f = Field {
            h: vec![8., 12.],
            v: vec![2., 3.],
            p: 1.,
        };
        let old = f.clone();
        let mut s = Scratch::new(2);
        let q = advance(&mut f, &n, &par, &|i, v| v[1 - i], BETA, 0.25, &mut s).unwrap();
        assert!(f.p < 1. && q.min_slack >= 0.);
        assert!((f.h[0] - old.h[0] - (s.dx[1] - s.dx[0])).abs() < 1e-12);
        let mut z = old;
        advance(&mut z, &n, &par, &|i, v| v[1 - i], 0., 0.25, &mut s).unwrap();
        assert_eq!(z.p, 1.);
        assert!(z.v[0] > f.v[0]);
    }
}

/// Ordered mass-interval shift: a balanced, authored conditional graph,
/// not recovered actual vehicle adjacency.
pub fn overlaps(n: [u64; 4]) -> [[u64; 4]; 4] {
    let total = n.iter().sum::<u64>();
    let delta = 320.min(total / 2);
    let mut starts = [0; 5];
    for i in 0..4 {
        starts[i + 1] = starts[i] + n[i];
    }
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let a = starts[i] + delta;
            let b = starts[i + 1] + delta;
            [0, total]
                .into_iter()
                .map(|k| {
                    b.min(starts[j + 1] + k)
                        .saturating_sub(a.max(starts[j] + k))
                })
                .sum()
        })
    })
}
pub const ROAD_PARAMS: [Params; 4] = [
    Params {
        ell_m: 5.,
        cap_mps: 5.,
        target_s: 1.,
        tau_s: 0.25,
        cone_s: 0.5,
    },
    Params {
        ell_m: 8.,
        cap_mps: 7.,
        target_s: 1.,
        tau_s: 0.25,
        cone_s: 0.5,
    },
    Params {
        ell_m: 8.,
        cap_mps: 13.,
        target_s: 1.,
        tau_s: 0.25,
        cone_s: 0.5,
    },
    Params {
        ell_m: 5.,
        cap_mps: 15.,
        target_s: 1.,
        tau_s: 0.25,
        cone_s: 0.5,
    },
];
pub fn renew(f: &mut Field, old: [u64; 4], new: [u64; 4], free: u64) -> Result<f64> {
    let m = new.iter().sum::<u64>();
    if m == 0 {
        f.h.fill(0.);
        f.v.fill(0.);
        return Ok(0.);
    }
    let g = free as f64 / m as f64;
    for i in 0..4 {
        if new[i] == 0 {
            f.h[i] = 0.;
        } else if old[i] == 0 {
            f.h[i] = g;
        }
    }
    let total = gap(&f.h, &new);
    let mut change = 0f64;
    for i in 0..4 {
        let prev = f.v[i];
        if new[i] == 0 {
            f.h[i] = 0.;
            f.v[i] = 0.;
            continue;
        }
        f.h[i] = if total > 0. {
            f.h[i] * (free as f64 / total)
        } else {
            g
        };
        let p = ROAD_PARAMS[i];
        f.v[i] = if old[i] == 0 {
            f.p * p.target(f.h[i])
        } else {
            prev.min(f.h[i] / p.cone_s).min(p.cap_mps)
        };
        if old[i] > 0 {
            change = change.max((prev - f.v[i]).abs());
        }
    }
    inspect(&f.h, &f.v, f.p, &new, &ROAD_PARAMS, BETA, free as f64)?;
    Ok(change)
}
pub fn block_leader(n: [u64; 4], c: &[[u64; 4]; 4], annealed: bool, i: usize, v: &[f64]) -> f64 {
    if n[i] == 0 {
        return 0.;
    }
    if annealed {
        return n.iter().zip(v).map(|(&w, &x)| w as f64 * x).sum::<f64>()
            / n.iter().sum::<u64>() as f64;
    }
    c[i].iter().zip(v).map(|(&w, &x)| w as f64 * x).sum::<f64>() / n[i] as f64
}
#[cfg(test)]
mod renewal_tests {
    use super::*;
    #[test]
    fn mass_circle_matches_discrete_translation_and_renewal() {
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let n = [a, b, c, d];
                        let m = n.iter().sum::<u64>();
                        let x = overlaps(n);
                        let owners: Vec<_> = n
                            .iter()
                            .enumerate()
                            .flat_map(|(i, &w)| std::iter::repeat_n(i, w as usize))
                            .collect();
                        let mut want = [[0; 4]; 4];
                        for (i, &v) in owners.iter().enumerate() {
                            want[v][owners[(i + (320.min(m / 2)) as usize) % owners.len()]] += 1;
                        }
                        assert_eq!(x, want);
                    }
                }
            }
        }
        let mut f = Field {
            h: vec![0.; 4],
            v: vec![0.; 4],
            p: 1.,
        };
        renew(&mut f, [0; 4], [40, 20, 0, 0], 500).unwrap();
        let before = f.v.clone();
        let impulse = renew(&mut f, [40, 20, 0, 0], [40, 20, 40, 0], 0).unwrap();
        assert_eq!(f.h, vec![0.; 4]);
        assert_eq!(f.v, vec![0.; 4]);
        assert_eq!(impulse, before.into_iter().fold(0f64, f64::max));
        renew(&mut f, [40, 20, 40, 0], [0; 4], 500).unwrap();
        assert_eq!(f.p, 1.);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingSample {
    pub t: f64,
    pub field: Field,
    pub d: Vec<f64>,
    pub arrivals: Vec<Option<f64>>,
    pub obs: super::pair::Observables,
    pub nu: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingRun {
    pub scenario: String,
    pub heldout: bool,
    pub arm: super::pair::Arm,
    pub dt: f64,
    pub beta: f64,
    pub graph: super::pair::Graph,
    pub samples: Vec<RingSample>,
    pub marks: Vec<super::pair::OwnerMark>,
    pub checks: Check,
    pub max_distance_gap_error: f64,
}
fn cross(v0: f64, v1: f64, dt: f64, remaining: f64) -> f64 {
    let mut lo = 0.;
    let mut hi = 1.;
    for _ in 0..48 {
        let s = 0.5 * (lo + hi);
        let x = dt * s * ((1. - 0.5 * s) * v0 + 0.5 * s * v1);
        if x >= remaining {
            hi = s;
        } else {
            lo = s;
        }
    }
    hi * dt
}
pub fn ring(
    sc: &super::pair::Scenario,
    arm: super::pair::Arm,
    dt: f64,
    beta: f64,
) -> Result<RingRun> {
    use super::pair::{Generator, Graph, State, TYPES};
    if ![0.25, 0.125, 0.0625].contains(&dt) {
        return Err("unregistered coupled ring grid".into());
    }
    let g = Graph::new(&sc.types, arm)?;
    let state = State::new(&g);
    let n = g.weights.iter().map(|&x| x as u64).collect::<Vec<_>>();
    let par = (0..n.len()).map(|i| g.params_at(i)).collect::<Vec<_>>();
    let mut f = Field {
        h: state.h,
        v: state.v,
        p: 1.,
    };
    let mut d = state.d;
    let mut arrival = state.arrival;
    let mut scratch = Scratch::new(n.len());
    let mut samples = vec![];
    let mut q = inspect(&f.h, &f.v, f.p, &n, &par, beta, g.initial_gap_sum_m)?;
    let mut max_error = 0f64;
    let mut oldv = vec![0.; n.len()];
    for j in 0..=(32. / dt) as usize {
        let t = j as f64 * dt;
        if j % (1. / dt) as usize == 0 {
            let state = State {
                h: f.h.clone(),
                v: f.v.clone(),
                d: d.clone(),
                arrival: arrival.clone(),
            };
            // All observable kinematics use the actual velocity. K01's
            // observe depends only on h,v and graph, not its acceleration law.
            samples.push(RingSample {
                t,
                field: f.clone(),
                d: d.clone(),
                arrivals: arrival.clone(),
                obs: super::pair::observe(&g, &state)?,
                nu: hazard(&f.h, &n, &par, beta),
            });
        }
        if t == 32. {
            break;
        }
        oldv.copy_from_slice(&f.v);
        q.merge(advance(
            &mut f,
            &n,
            &par,
            &|i, v| g.leader_at(i, v),
            beta,
            dt,
            &mut scratch,
        )?);
        for i in 0..n.len() {
            let old = d[i];
            d[i] += scratch.dx[i];
            if arrival[i].is_none() && d[i] >= 20. {
                arrival[i] = Some(t + cross(oldv[i], scratch.v1[i], dt, 20. - old));
            }
        }
        for i in 0..n.len() {
            let e = (f.h[i] - TYPES[g.types[i]].h - (g.leader_at(i, &d) - d[i])).abs();
            max_error = max_error.max(e);
            if e > 1e-8 * (1. + d[i]) {
                return Err("coupled distance identity".into());
            }
        }
    }
    let marks = g
        .owners
        .iter()
        .enumerate()
        .map(|(i, &a)| super::pair::OwnerMark {
            owner: i,
            group: a,
            atom: sc.types[i],
            birth_s: -((i % 4) as i64),
            route: i % 2,
            class_length_m: TYPES[sc.types[i]].ell,
            arrival_s: arrival[a],
        })
        .collect();
    Ok(RingRun {
        scenario: sc.name.clone(),
        heldout: sc.heldout,
        arm,
        dt,
        beta,
        graph: g,
        samples,
        marks,
        checks: q,
        max_distance_gap_error: max_error,
    })
}
#[cfg(test)]
mod ring_tests {
    use super::*;
    #[test]
    fn beta_zero_recovers_k01_and_active_equitable_lift() {
        use super::super::pair::{scenarios, Arm};
        for sc in scenarios() {
            let a = ring(&sc, Arm::Ordered, 0.125, 0.).unwrap();
            let b = super::super::pair::run(&sc, Arm::Ordered, 0.125).unwrap();
            for (x, y) in a.samples.iter().zip(&b.samples) {
                assert_eq!(x.field.h, y.state.h);
                assert_eq!(x.field.v, y.state.v);
                assert_eq!(x.d, y.state.d);
                assert_eq!(x.arrivals, y.state.arrival);
            }
            let c = ring(&sc, Arm::Context, 0.125, BETA).unwrap();
            let o = ring(&sc, Arm::Ordered, 0.125, BETA).unwrap();
            if c.graph.equitable {
                for (x, y) in c.samples.iter().zip(&o.samples) {
                    for (i, &a) in c.graph.owners.iter().enumerate() {
                        assert!(
                            (x.field.h[a] - y.field.h[i]).abs() < 1e-12
                                && (x.field.v[a] - y.field.v[i]).abs() < 1e-12
                                && (x.d[a] - y.d[i]).abs() < 1e-12
                        );
                    }
                }
            }
        }
    }
}
