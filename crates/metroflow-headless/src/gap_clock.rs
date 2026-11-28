//! GCM-v0 research-only gap-conditioned mean-characteristic prototype.
use crate::active_kinetic::{Mobility, Rates};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

type Result<T> = std::result::Result<T, String>;

/// Equal-gap hazard is the previous density-square law. eta in [0,1).
pub fn gap_hazard(phi: f64, eta: f64, background: f64, beta: f64) -> Result<f64> {
    if !phi.is_finite()
        || !(0. ..=1.).contains(&phi)
        || !eta.is_finite()
        || !(0. ..1.).contains(&eta)
        || !background.is_finite()
        || background < 0.
        || !beta.is_finite()
        || beta < 0.
    {
        return Err("invalid gap closure".into());
    }
    // Direct normalized ratios avoid a large mean-gap intermediate in vacuum.
    let x = (1. - phi) * eta;
    let a = phi / (1. - x);
    let b = phi / (1. + x);
    let nu = background + beta * 0.5 * (a * a + b * b);
    if !nu.is_finite() {
        return Err("nonfinite gap hazard".into());
    }
    Ok(nu)
}
#[cfg(test)]
mod local_tests {
    use super::*;
    #[test]
    fn equal_gap_and_dispersion() {
        assert_eq!(gap_hazard(0.5, 0., 0., 0.8).unwrap(), 0.2);
        let x = gap_hazard(0.5, 0.8, 0., 0.8).unwrap();
        assert!(x > 0.2 && x < 0.8);
        assert_eq!(gap_hazard(0., 0.8, 0.1, 0.8).unwrap(), 0.1);
        assert!(gap_hazard(1.1, 0., 0., 1.).is_err());
        assert!(gap_hazard(0.5, 1., 0., 1.).is_err());
    }
}

/// Exact mean clock increment for a frozen local environment, via integrated u equation.
/// Lab step bounds and absolute roundoff allowance; not a general near-zero cancellation proof.
pub fn advance_clock(m: Mobility, r: Rates, speed: f64, h: f64) -> Result<(Mobility, f64)> {
    if !speed.is_finite() || speed <= 0. || !h.is_finite() || h <= 0. || h > 2. {
        return Err("invalid clock step".into());
    }
    let next = m.advance(r, h).map_err(|e| e.to_string())?;
    let k = r.alpha + r.nu;
    let pstar = r.alpha / k;
    let int_p = pstar * h + (m.p - pstar) * (-(-k * h).exp_m1()) / k;
    let integral = r.target * int_p - r.tau * (next.u - m.u);
    if !integral.is_finite() || integral < -1e-11 || integral > h + 1e-11 {
        return Err("clock distance outside physical bound".into());
    }
    Ok((next, speed * integral.clamp(0., h)))
}
#[cfg(test)]
mod integral_tests {
    use super::*;
    #[test]
    fn frozen_clock_matches_independent_rk4() {
        // Independent ODE integration of p,u,distance for normal bounded coefficients.
        for alpha in [0.1, 0.4, 1.] {
            for nu in [0., 0.3, 0.8] {
                for tau in [0.5, 2., 4.] {
                    for h in [0.25, 0.5, 1., 2.] {
                        let r = Rates {
                            alpha,
                            nu,
                            tau,
                            target: 0.9,
                        };
                        let m = Mobility { p: 0.3, u: 0.7 };
                        let (next, dx) = advance_clock(m, r, 10., h).unwrap();
                        let rhs = |x: [f64; 3]| {
                            [
                                alpha * (1. - x[0]) - nu * x[0],
                                (0.9 * x[0] - x[1]) / tau,
                                10. * x[1],
                            ]
                        };
                        let add = |x: [f64; 3], d: [f64; 3], s: f64| {
                            std::array::from_fn(|i| x[i] + s * d[i])
                        };
                        let mut y = [0.3, 0.7, 0.];
                        let dt = h / 512.;
                        for _ in 0..512 {
                            let a = rhs(y);
                            let b = rhs(add(y, a, dt / 2.));
                            let c = rhs(add(y, b, dt / 2.));
                            let d = rhs(add(y, c, dt));
                            for i in 0..3 {
                                y[i] += dt * (a[i] + 2. * b[i] + 2. * c[i] + d[i]) / 6.;
                            }
                        }
                        assert!(
                            (next.p - y[0]).abs() < 1e-8
                                && (next.u - y[1]).abs() < 1e-8
                                && (dx - y[2]).abs() < 1e-8
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn stationary_freeflow_and_vacuum() {
        let m = Mobility { p: 1., u: 1. };
        let r = Rates {
            alpha: 0.4,
            nu: 0.,
            tau: 2.,
            target: 1.,
        };
        assert_eq!(advance_clock(m, r, 10., 1.).unwrap(), (m, 10.));
    }
}
