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
