//! G04 finite ordered-pair reference and annealed comparator. Not a city solver.
use serde::{Deserialize, Serialize};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Leader {
    Ordered,
    Annealed,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Params {
    pub ell_m: f64,
    pub cap_mps: f64,
    pub target_s: f64,
    pub tau_s: f64,
    pub cone_s: f64,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            ell_m: 5.,
            cap_mps: 6.,
            target_s: 4.,
            tau_s: 0.75,
            cone_s: 2.,
        }
    }
}
impl Params {
    pub fn valid(self) -> bool {
        [
            self.ell_m,
            self.cap_mps,
            self.target_s,
            self.tau_s,
            self.cone_s,
        ]
        .iter()
        .all(|x| x.is_finite() && *x > 0.)
            && self.cone_s < self.target_s
            && self.tau_s <= self.cone_s * (1. - self.cone_s / self.target_s)
    }
    pub fn target(self, h: f64) -> f64 {
        (h / self.target_s).clamp(0., self.cap_mps)
    }
    pub fn max_dt(self) -> f64 {
        self.tau_s.min(self.tau_s * self.target_s / self.cone_s)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub h_m: Vec<f64>,
    pub v_mps: Vec<f64>,
}
pub fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}
impl State {
    pub fn checked(&self, p: Params) -> Result<()> {
        if !p.valid()
            || self.h_m.len() < 2
            || self.h_m.len() != self.v_mps.len()
            || !self.h_m.iter().zip(&self.v_mps).all(|(&h, &v)| {
                h.is_finite()
                    && v.is_finite()
                    && h >= 0.
                    && v >= -1e-10
                    && v <= p.cap_mps + 1e-10
                    && h - p.cone_s * v >= -1e-10
            })
            || !self.h_m.iter().sum::<f64>().is_finite()
        {
            return Err("invalid pair state or invariant cone".into());
        }
        Ok(())
    }
    pub fn rhs(&self, p: Params, leader: Leader) -> Result<Self> {
        self.checked(p)?;
        let n = self.h_m.len();
        let m = mean(&self.v_mps);
        let h_m = (0..n)
            .map(|i| {
                let w = match leader {
                    Leader::Ordered => self.v_mps[(i + 1) % n],
                    Leader::Annealed => m,
                };
                w - self.v_mps[i]
            })
            .collect();
        let v_mps = self
            .h_m
            .iter()
            .zip(&self.v_mps)
            .map(|(&h, &v)| (p.target(h) - v) / p.tau_s)
            .collect();
        Ok(Self { h_m, v_mps })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_and_annealed_witness() {
        let y = State {
            h_m: vec![12., 8., 12., 8.],
            v_mps: vec![3., 2., 3., 2.],
        };
        let p = Params::default();
        let o = y.rhs(p, Leader::Ordered).unwrap();
        let a = y.rhs(p, Leader::Annealed).unwrap();
        assert_eq!(o.h_m, vec![-1., 1., -1., 1.]);
        assert_eq!(a.h_m, vec![-0.5, 0.5, -0.5, 0.5]);
        assert_eq!(o.v_mps, vec![0.; 4]);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Observables {
    pub g_m: f64,
    pub mean_v_mps: f64,
    pub density_veh_per_m: f64,
    pub flow_veh_per_s: f64,
    pub gap_variance_m2: f64,
    pub gap_relative_cov_m2_per_s: f64,
    pub gap_variance_rate_m2_per_s: f64,
    pub relative_variance_m2_per_s2: f64,
    pub neighbor_gap_cov_m2: Option<f64>,
    pub cov_rate_m2_per_s2: f64,
    pub hazard_per_s: f64,
    pub hazard_rate_per_s2: f64,
}
pub fn observables(y: &State, p: Params, leader: Leader) -> Result<Observables> {
    let d = y.rhs(p, leader)?;
    let n = y.h_m.len();
    let g = mean(&y.h_m);
    let m = mean(&y.v_mps);
    let mut variance = 0.;
    let mut cov = 0.;
    let mut d2 = 0.;
    let mut c1 = 0.;
    let mut dc = 0.;
    let mut hazard = 0.;
    let mut hazard_dot = 0.;
    let av = mean(&d.v_mps);
    for i in 0..n {
        let h = y.h_m[i];
        let hc = h - g;
        let di = d.h_m[i];
        variance += hc * hc;
        cov += hc * di;
        d2 += di * di;
        c1 += hc * (y.h_m[(i + 1) % n] - g);
        let dw = match leader {
            Leader::Ordered => d.v_mps[(i + 1) % n],
            Leader::Annealed => av,
        };
        dc += hc * (dw - d.v_mps[i]);
        let r = p.ell_m / (p.ell_m + h);
        hazard += 0.8 * r * r;
        hazard_dot += -1.6 * r * r * di / (p.ell_m + h);
    }
    let inv = 1. / n as f64;
    let rho = 1. / (p.ell_m + g);
    Ok(Observables {
        g_m: g,
        mean_v_mps: m,
        density_veh_per_m: rho,
        flow_veh_per_s: rho * m,
        gap_variance_m2: variance * inv,
        gap_relative_cov_m2_per_s: cov * inv,
        gap_variance_rate_m2_per_s: 2. * cov * inv,
        relative_variance_m2_per_s2: d2 * inv,
        neighbor_gap_cov_m2: match leader {
            Leader::Ordered => Some(c1 * inv),
            Leader::Annealed => None,
        },
        cov_rate_m2_per_s2: (d2 + dc) * inv,
        hazard_per_s: hazard * inv,
        hazard_rate_per_s2: hazard_dot * inv,
    })
}
