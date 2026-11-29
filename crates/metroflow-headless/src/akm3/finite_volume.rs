//! K04: a separate first-order homogeneous occupancy law.
use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
pub const V: f64 = 10.;
pub const W: f64 = 5.;
pub const CAP: f64 = 10. / 3.;
pub const RANK_PER_M: u64 = 1920;
pub const MASS_PER_VEH: u64 = 76800;
pub const BASE_TICKS: u64 = 32;
pub fn flux(l: f64, r: f64) -> f64 {
    (V * l).min(CAP).min(W * (1. - r))
}
#[cfg(test)]
mod flux_tests {
    use super::*;
    #[test]
    fn flux_distinguishes_free_and_receiving() {
        assert_eq!(flux(0.2, 0.1), 2.);
        assert!((flux(0.8, 0.8) - 1.).abs() < 1e-14);
        assert_eq!(flux(1., 0.), CAP);
        assert_eq!(flux(1., 1.), 0.);
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FvRun {
    pub name: String,
    pub cells: usize,
    pub step_ticks: u64,
    pub left: f64,
    pub right: f64,
    pub shock_speed_mps: f64,
    pub exact_front_m: f64,
    pub inferred_front_m: f64,
    pub density: Vec<f64>,
    pub exact_average: Vec<f64>,
    pub l1_profile_m: f64,
    pub l1_cell_average_m: f64,
    pub mass_error_m: f64,
    pub min_density: f64,
    pub max_density: f64,
    pub cfl: f64,
}
pub fn riemann(name: &str, cells: usize, step: u64) -> Result<FvRun> {
    if ![1, 2, 4, 8].contains(&cells) || ![1, 2, 4].contains(&step) {
        return Err("unregistered FV grid".into());
    }
    let (left, right) = match name {
        "free" => (0.1, 0.2),
        "congested" => (0.6, 0.8),
        "shock" => (0.2, 0.8),
        _ => return Err("unknown Riemann case".into()),
    };
    let dx = 160. / cells as f64;
    let dt = step as f64 / BASE_TICKS as f64;
    let cfl = V.max(W) * dt / dx;
    if cfl > 1. {
        return Err("CFL violation".into());
    }
    let average = |i: usize, x: f64| {
        let z = (x - i as f64 * dx).clamp(0., dx) / dx;
        z * left + (1. - z) * right
    };
    let mut rho: Vec<f64> = (0..cells).map(|i| average(i, 80.)).collect();
    let mass0 = rho.iter().sum::<f64>() * dx;
    let mut net = 0.;
    let mut min = rho.iter().copied().fold(f64::INFINITY, f64::min);
    let mut max = rho.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut faces = vec![0.; cells + 1];
    let mut next = vec![0.; cells];
    for _ in 0..(4 * BASE_TICKS / step) {
        faces[0] = flux(left, rho[0]);
        faces[cells] = flux(rho[cells - 1], right);
        for i in 1..cells {
            faces[i] = flux(rho[i - 1], rho[i]);
        }
        for i in 0..cells {
            next[i] = rho[i] + dt / dx * (faces[i] - faces[i + 1]);
            if !(0. ..=1.).contains(&next[i]) {
                return Err("FV cone".into());
            }
            min = min.min(next[i]);
            max = max.max(next[i]);
        }
        net += dt * (faces[0] - faces[cells]);
        std::mem::swap(&mut rho, &mut next);
    }
    let speed = (flux(right, right) - flux(left, left)) / (right - left);
    let x = 80. + 4. * speed;
    let reference: Vec<_> = (0..cells).map(|i| average(i, x)).collect();
    let mut l1 = 0.;
    let mut avg = 0.;
    for i in 0..cells {
        let l = (x - i as f64 * dx).clamp(0., dx);
        l1 += l * (rho[i] - left).abs() + (dx - l) * (rho[i] - right).abs();
        avg += dx * (rho[i] - reference[i]).abs();
    }
    let mass = rho.iter().sum::<f64>() * dx;
    Ok(FvRun {
        name: name.into(),
        cells,
        step_ticks: step,
        left,
        right,
        shock_speed_mps: speed,
        exact_front_m: x,
        inferred_front_m: (160. * right - mass) / (right - left),
        density: rho,
        exact_average: reference,
        l1_profile_m: l1,
        l1_cell_average_m: avg,
        mass_error_m: (mass - mass0 - net).abs(),
        min_density: min,
        max_density: max,
        cfl,
    })
}
#[cfg(test)]
mod fv_tests {
    use super::*;
    #[test]
    fn bounded_and_conservative_fv() {
        for n in ["free", "congested", "shock"] {
            for k in [1, 2, 4, 8] {
                for dt in [1, 2, 4] {
                    let r = riemann(n, k, dt).unwrap();
                    assert!(r.mass_error_m < 1e-10 && r.cfl <= 1.);
                    assert!(r.min_density >= 0. && r.max_density <= 1.);
                }
            }
        }
    }
}
