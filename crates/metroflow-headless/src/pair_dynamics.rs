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

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Diagnostics {
    pub min_gap_m: f64,
    pub min_slack_m: f64,
    pub min_v_mps: f64,
    pub max_v_mps: f64,
    pub max_abs_accel_mps2: f64,
    pub max_gap_sum_error_m: f64,
}
impl Diagnostics {
    pub fn from_state(y: &State, p: Params, expected: f64) -> Result<Self> {
        y.checked(p)?;
        let err = (y.h_m.iter().sum::<f64>() - expected).abs();
        if !expected.is_finite() || expected < 0. || err > 1e-9 * expected.max(1.) {
            return Err("gap sum conservation".into());
        }
        let min_gap = y.h_m.iter().copied().fold(f64::INFINITY, f64::min);
        let min_slack = y
            .h_m
            .iter()
            .zip(&y.v_mps)
            .map(|(&h, &v)| h - p.cone_s * v)
            .fold(f64::INFINITY, f64::min);
        let min_v = y.v_mps.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = y.v_mps.iter().copied().fold(0., f64::max);
        let accel = y
            .h_m
            .iter()
            .zip(&y.v_mps)
            .map(|(&h, &v)| ((p.target(h) - v) / p.tau_s).abs())
            .fold(0., f64::max);
        if accel > p.cap_mps / p.tau_s + 1e-9 {
            return Err("acceleration bound".into());
        }
        Ok(Self {
            min_gap_m: min_gap,
            min_slack_m: min_slack,
            min_v_mps: min_v,
            max_v_mps: max_v,
            max_abs_accel_mps2: accel,
            max_gap_sum_error_m: err,
        })
    }
    pub fn include(&mut self, b: Self) {
        self.min_gap_m = self.min_gap_m.min(b.min_gap_m);
        self.min_slack_m = self.min_slack_m.min(b.min_slack_m);
        self.min_v_mps = self.min_v_mps.min(b.min_v_mps);
        self.max_v_mps = self.max_v_mps.max(b.max_v_mps);
        self.max_abs_accel_mps2 = self.max_abs_accel_mps2.max(b.max_abs_accel_mps2);
        self.max_gap_sum_error_m = self.max_gap_sum_error_m.max(b.max_gap_sum_error_m);
    }
}
fn euler(y: &State, p: Params, leader: Leader, dt: f64) -> Result<State> {
    let f = y.rhs(p, leader)?;
    let out = State {
        h_m: y
            .h_m
            .iter()
            .zip(&f.h_m)
            .map(|(&x, &dx)| x + dt * dx)
            .collect(),
        v_mps: y
            .h_m
            .iter()
            .zip(&y.v_mps)
            .map(|(&h, &v)| (1. - dt / p.tau_s) * v + (dt / p.tau_s) * p.target(h))
            .collect(),
    };
    out.checked(p)?;
    Ok(out)
}
pub fn ssprk2(
    y: &State,
    p: Params,
    leader: Leader,
    dt: f64,
    expected: f64,
) -> Result<(State, Diagnostics)> {
    if !p.valid() || !dt.is_finite() || dt <= 0. || dt > p.max_dt() {
        return Err("step outside proved invariant bound".into());
    }
    let mut checks = Diagnostics::from_state(y, p, expected)?;
    let y1 = euler(y, p, leader, dt)?;
    checks.include(Diagnostics::from_state(&y1, p, expected)?);
    let y2 = euler(&y1, p, leader, dt)?;
    checks.include(Diagnostics::from_state(&y2, p, expected)?);
    let out = State {
        h_m: y
            .h_m
            .iter()
            .zip(&y2.h_m)
            .map(|(&x, &z)| 0.5 * x + 0.5 * z)
            .collect(),
        v_mps: y
            .v_mps
            .iter()
            .zip(&y2.v_mps)
            .map(|(&x, &z)| 0.5 * x + 0.5 * z)
            .collect(),
    };
    checks.include(Diagnostics::from_state(&out, p, expected)?);
    Ok((out, checks))
}
#[cfg(test)]
mod invariant_tests {
    use super::*;
    #[test]
    fn exact_cone_boundary_and_reject_invalid_step() {
        let p = Params::default();
        let y = State {
            h_m: vec![0., 6., 12.],
            v_mps: vec![0., 3., 6.],
        };
        for l in [Leader::Ordered, Leader::Annealed] {
            let (x, d) = ssprk2(&y, p, l, p.max_dt(), 18.).unwrap();
            assert!(x
                .h_m
                .iter()
                .zip(x.v_mps)
                .all(|(&h, v)| h >= p.cone_s * v - 1e-10));
            assert!(d.max_gap_sum_error_m < 1e-10);
            assert!(ssprk2(&y, p, l, 1., 18.).is_err());
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Scenario {
    Alternating,
    Clustered,
    Swapped,
    Cosine,
    Pulse,
}
pub const SCENARIOS: [Scenario; 5] = [
    Scenario::Alternating,
    Scenario::Clustered,
    Scenario::Swapped,
    Scenario::Cosine,
    Scenario::Pulse,
];
pub const STEPS: [f64; 4] = [0.5, 0.25, 0.125, 0.0625];
impl Scenario {
    pub fn initial(self) -> State {
        match self {
            Self::Alternating => State {
                h_m: vec![12., 8., 12., 8.],
                v_mps: vec![3., 2., 3., 2.],
            },
            Self::Clustered => State {
                h_m: vec![12., 12., 8., 8.],
                v_mps: vec![3., 3., 2., 2.],
            },
            Self::Swapped => State {
                h_m: vec![12., 8., 12., 8.],
                v_mps: vec![2., 3., 2., 3.],
            },
            Self::Cosine => State {
                h_m: (0..32)
                    .map(|i| 10. + 2. * (std::f64::consts::TAU * i as f64 / 32.).cos())
                    .collect(),
                v_mps: vec![2.5; 32],
            },
            Self::Pulse => {
                let mut h = vec![10.; 32];
                h[0] = 14.;
                h[1] = 6.;
                State {
                    h_m: h,
                    v_mps: vec![2.5; 32],
                }
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Eigenmode {
    pub n: usize,
    pub mode: usize,
    pub k: f64,
    pub lambda_re: f64,
    pub lambda_im: f64,
    pub v_coeff_re: f64,
    pub v_coeff_im: f64,
    pub phase_speed_mps: f64,
}
impl Eigenmode {
    pub fn new(p: Params, n: usize, mode: usize) -> Result<Self> {
        // Restrict the validation fixture to strictly positive sin(k), safe branch.
        if !p.valid()
            || n < 3
            || mode == 0
            || mode >= n.div_ceil(2)
            || 10. >= p.target_s * p.cap_mps
        {
            return Err("invalid linear eigenmode fixture".into());
        }
        let k = std::f64::consts::TAU * mode as f64 / n as f64;
        let a = 1. + 4. * p.tau_s / p.target_s * (k.cos() - 1.);
        let b = 4. * p.tau_s / p.target_s * k.sin();
        let root_re = ((a.hypot(b) + a) / 2.).sqrt();
        if root_re <= 0. {
            return Err("invalid complex square root".into());
        }
        let root_im = b / (2. * root_re);
        let lr = (root_re - 1.) / (2. * p.tau_s);
        let li = root_im / (2. * p.tau_s);
        let ar = 1. + p.tau_s * lr;
        let ai = p.tau_s * li;
        let den = p.target_s * (ar * ar + ai * ai);
        Ok(Self {
            n,
            mode,
            k,
            lambda_re: lr,
            lambda_im: li,
            v_coeff_re: ar / den,
            v_coeff_im: -ai / den,
            phase_speed_mps: 10. / p.target_s - (p.ell_m + 10.) * li / k,
        })
    }
    pub fn state(self, p: Params, t: f64) -> State {
        let amp = 0.1 * (self.lambda_re * t).exp();
        let phases: Vec<_> = (0..self.n)
            .map(|i| self.k * i as f64 + self.lambda_im * t)
            .collect();
        State {
            h_m: phases.iter().map(|&x| 10. + amp * x.cos()).collect(),
            v_mps: phases
                .iter()
                .map(|&x| {
                    10. / p.target_s + amp * (self.v_coeff_re * x.cos() - self.v_coeff_im * x.sin())
                })
                .collect(),
        }
    }
}
pub fn first_mode(h: &[f64]) -> [f64; 2] {
    let g = mean(h);
    let n = h.len() as f64;
    let mut out = [0.; 2];
    for (i, &x) in h.iter().enumerate() {
        let k = std::f64::consts::TAU * i as f64 / n;
        out[0] += (x - g) * k.cos();
        out[1] += (x - g) * k.sin();
    }
    [2. * out[0] / n, 2. * out[1] / n]
}
#[cfg(test)]
mod fixture_tests {
    use super::*;
    #[test]
    fn frozen_fixtures_and_mode_equation() {
        let p = Params::default();
        for s in SCENARIOS {
            let y = s.initial();
            y.checked(p).unwrap();
            assert!((mean(&y.h_m) - 10.).abs() < 1e-12);
        }
        for m in [1, 4, 8] {
            let e = Eigenmode::new(p, 32, m).unwrap();
            let r = e.lambda_re;
            let i = e.lambda_im;
            assert!((p.tau_s * (r * r - i * i) + r - (e.k.cos() - 1.) / p.target_s).abs() < 1e-12);
            assert!((2. * p.tau_s * r * i + i - e.k.sin() / p.target_s).abs() < 1e-12);
            e.state(p, 0.).checked(p).unwrap();
        }
    }
}

#[cfg(test)]
mod science_tests {
    use super::*;
    use crate::kinetics::Kinetics;
    #[test]
    fn actual_covariance_witness_and_hazard_derivative() {
        let p = Params::default();
        let a = observables(&Scenario::Alternating.initial(), p, Leader::Ordered).unwrap();
        let b = observables(&Scenario::Clustered.initial(), p, Leader::Ordered).unwrap();
        let c = observables(&Scenario::Swapped.initial(), p, Leader::Ordered).unwrap();
        assert_eq!(
            [a.gap_variance_m2, b.gap_variance_m2, c.gap_variance_m2],
            [4.; 3]
        );
        assert_eq!(
            [
                a.gap_variance_rate_m2_per_s,
                b.gap_variance_rate_m2_per_s,
                c.gap_variance_rate_m2_per_s
            ],
            [-4., -2., 4.]
        );
        assert!((a.hazard_per_s - b.hazard_per_s).abs() < 1e-15);
        assert!((a.hazard_rate_per_s2 - 2. * b.hazard_rate_per_s2).abs() < 1e-15);
        assert!((a.hazard_rate_per_s2 + c.hazard_rate_per_s2).abs() < 1e-15);
        let a = observables(&Scenario::Alternating.initial(), p, Leader::Annealed).unwrap();
        let b = observables(&Scenario::Clustered.initial(), p, Leader::Annealed).unwrap();
        assert_eq!(a, b);
    }
    #[test]
    fn uniform_relaxation_matches_existing_frozen_characteristic() {
        let p = Params::default();
        let kin = Kinetics {
            preferred_mps: p.cap_mps,
            response_s: p.tau_s,
            accel_mps2: p.cap_mps / p.tau_s,
            brake_mps2: p.cap_mps / p.tau_s,
            entry_mps: 1.,
        };
        let (_, expected) = kin.characteristic(1., 2.5, 3.);
        for l in [Leader::Ordered, Leader::Annealed] {
            let mut y = State {
                h_m: vec![10.; 4],
                v_mps: vec![1.; 4],
            };
            for _ in 0..48 {
                y = ssprk2(&y, p, l, 0.0625, 40.).unwrap().0;
            }
            assert_eq!(y.h_m, vec![10.; 4]);
            assert!((mean(&y.v_mps) - expected).abs() < 0.001);
            let u = State {
                h_m: vec![10.; 4],
                v_mps: vec![2.5; 4],
            };
            assert_eq!(ssprk2(&u, p, l, 0.5, 40.).unwrap().0, u);
        }
    }
    #[test]
    fn physical_cone_including_saturated_target_and_invalid_input() {
        let p = Params::default();
        for l in [Leader::Ordered, Leader::Annealed] {
            let mut y = State {
                h_m: vec![0., 25., 12., 1.],
                v_mps: vec![0., 6., 6., 0.],
            };
            for _ in 0..80 {
                let (next, check) = ssprk2(&y, p, l, 0.25, 38.).unwrap();
                assert!(check.min_slack_m >= -1e-10);
                assert!(check.max_abs_accel_mps2 <= 8. + 1e-9);
                y = next;
            }
            let bad = State {
                h_m: vec![1., 10.],
                v_mps: vec![2., 2.],
            };
            assert!(ssprk2(&bad, p, l, 0.25, 11.).is_err());
        }
    }
    #[test]
    fn nonzero_mode_phase_distinguishes_ordered_and_mixed() {
        let p = Params::default();
        let y = Scenario::Cosine.initial();
        let g = y.h_m.iter().sum();
        let mut o = y.clone();
        let mut a = y;
        for _ in 0..128 {
            o = ssprk2(&o, p, Leader::Ordered, 0.0625, g).unwrap().0;
            a = ssprk2(&a, p, Leader::Annealed, 0.0625, g).unwrap().0;
        }
        assert!(first_mode(&o.h_m)[1].abs() > 0.1);
        assert!(first_mode(&a.h_m)[1].abs() < 1e-10);
    }
}
