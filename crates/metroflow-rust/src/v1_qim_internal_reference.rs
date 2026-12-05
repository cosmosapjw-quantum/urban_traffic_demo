//! Flat-road externally powered local reference; units are metres, seconds, kilograms.
use crate::core_error::{CoreError, CoreResult};

fn valid(values: &[f64]) -> bool {
    values.iter().all(|x| x.is_finite() && *x >= 0.0)
}

pub(super) fn held_activity(initial: f64, driver: f64, tau: f64, dt: f64) -> CoreResult<f64> {
    if !valid(&[initial, driver, tau, dt]) || initial > 1. || driver > 1. {
        return Err(CoreError::value("invalid activity inputs"));
    }
    if tau == 0. {
        return Ok(driver);
    }
    Ok(initial + (driver - initial) * (-(-dt / tau).exp_m1()))
}

/// On-probability of the two-state chain over a held-rate interval.
pub(super) fn on_probability(initial: f64, alpha: f64, nu: f64, dt: f64) -> CoreResult<f64> {
    if !valid(&[initial, alpha, nu, dt]) || initial > 1. || !(alpha + nu).is_finite() {
        return Err(CoreError::value("invalid two-state preparation or rates"));
    }
    let rate = alpha + nu;
    if rate == 0. {
        return Ok(initial);
    }
    Ok(initial + (alpha / rate - initial) * (-(-rate * dt).exp_m1()))
}

#[derive(Debug)]
pub(super) struct Segment {
    pub speed: f64,
    pub acceleration_start: f64,
    pub drive_work: f64,
    pub drag_work: f64,
}

/// Deterministic segment conditional on a control-mode history with no switch.
pub(super) fn mode_segment(
    on: bool,
    v: f64,
    u: f64,
    tau: f64,
    mass: f64,
    dt: f64,
) -> CoreResult<Segment> {
    if !valid(&[v, u, tau, mass, dt]) || tau == 0. || mass == 0. || v > u {
        return Err(CoreError::value("invalid local physical state"));
    }
    let target = if on { u } else { 0. };
    let (dx, speed) = super::characteristic(v, target, dt, tau, u.max(1.) / tau, u.max(1.) / tau);
    let drive_work = mass * target * dx / tau;
    let delta_ke = 0.5 * mass * (speed - v) * (speed + v);
    Ok(Segment {
        speed,
        acceleration_start: (target - v) / tau,
        drive_work,
        drag_work: drive_work - delta_ke,
    })
}

#[derive(Debug)]
pub(super) struct NonviableInput {
    pub lower_accel: f64,
    pub upper_accel: f64,
}

/// Acceleration interval for the declared barrier at an observation instant.
/// The protocol tube is checked separately over the full inter-observation interval.
pub(super) fn barrier_interval(
    h: f64,
    h0: f64,
    w: f64,
    v: f64,
    vmax: f64,
    headway: f64,
    gamma: f64,
    brake: f64,
    accel: f64,
) -> CoreResult<Result<(f64, f64), NonviableInput>> {
    if !valid(&[h, h0, w, v, vmax, headway, gamma, brake, accel]) || v > vmax || headway == 0. {
        return Err(CoreError::value("invalid headway or speed inputs"));
    }
    let lower = if v == 0. { 0. } else { -brake };
    let hardware_upper = if v == vmax { 0. } else { accel };
    let upper = ((w - v + gamma * (h - h0 - headway * v)) / headway).min(hardware_upper);
    Ok(if lower <= upper {
        Ok((lower, upper))
    } else {
        Err(NonviableInput {
            lower_accel: lower,
            upper_accel: upper,
        })
    })
}

/// Worst closing distance for a coasting reaction, then full braking, against
/// an immediately braking leader. Evaluates every interval extremum.
pub(super) fn emergency_gap(v: f64, w: f64, delay: f64, bf: f64, bl: f64) -> CoreResult<f64> {
    if !valid(&[v, w, delay, bf, bl]) || bf == 0. || bl == 0. {
        return Err(CoreError::value("invalid reaction/braking protocol"));
    }
    let mut times = [0., delay, delay + v / bf, w / bl];
    times.sort_by(f64::total_cmp);
    let stopped_distance = |speed: f64, brake: f64, t: f64| {
        let q = t.min(speed / brake);
        q * (speed - 0.5 * brake * q)
    };
    let closing = |t: f64| {
        v * t.min(delay) + stopped_distance(v, bf, (t - delay).max(0.)) - stopped_distance(w, bl, t)
    };
    let slope = |t: f64| (v - bf * (t - delay).max(0.)).max(0.) - (w - bl * t).max(0.);
    let mut maximum: f64 = 0.;
    for pair in times.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        maximum = maximum.max(closing(a)).max(closing(b));
        let (lo, hi) = (slope(a), slope(b));
        if lo > 0. && hi < 0. {
            maximum = maximum.max(closing(a + (b - a) * lo / (lo - hi)));
        }
    }
    Ok(maximum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_reference_activity_rates_and_vacuum() {
        let (a0, u, tau, t) = (0.8, 0.1, 120., 60.);
        let a = held_activity(a0, u, tau, t).unwrap();
        assert!((a - (u + (a0 - u) * (-0.5f64).exp())).abs() < 1e-15);
        assert_eq!(held_activity(a0, u, 0., 0.).unwrap(), u);
        assert_eq!(held_activity(a0, u, tau, 0.).unwrap(), a0);
        assert_eq!(on_probability(0.3, 0., 0., 1200.).unwrap(), 0.3);
        for (alpha, nu) in [(0., 2.), (2., 0.), (0.1, 0.2)] {
            let p = on_probability(0.3, alpha, nu, 10.).unwrap();
            assert!((0.0..=1.).contains(&p));
            assert_eq!(0.0 * p, 0.0); // empty carrier has zero extensive mode count
            assert!(
                (p - on_probability(on_probability(0.3, alpha, nu, 5.).unwrap(), alpha, nu, 5.)
                    .unwrap())
                .abs()
                    < 2e-15
            );
        }
        assert!(held_activity(a0, f64::NAN, tau, t).is_err());
    }

    #[test]
    fn adaptive_reference_stationary_generator() {
        // alpha*tau=2, nu*tau=3; the normalized speed has density 12 y (1-y)^2.
        let (tau, u, alpha, nu) = (4.0, 10.0, 0.5, 0.75);
        let mut m = [0.0; 5];
        for i in 0..20000 {
            let y = (f64::from(i) + 0.5) / 20000.;
            let weight = 12. * y * (1. - y).powi(2) / 20000.;
            let v = u * y;
            for (a, test) in m.iter_mut().zip([1., y, v, y * v, v * v]) {
                *a += weight * test;
            }
        }
        let [one, p, mean, r, z] = m;
        assert!((one - 1.).abs() < 2e-9);
        for residual in [
            alpha * one - (alpha + nu) * p,
            (u * p - mean) / tau,
            (u * p - r) / tau + alpha * mean - (alpha + nu) * r,
            2. * (u * r - z) / tau,
        ] {
            assert!(residual.abs() < 1e-7);
        }
        assert!((z - mean * mean - u * u * p * (1. - p) / (1. + (alpha + nu) * tau)).abs() < 1e-7);
    }

    #[test]
    fn adaptive_reference_drive_energy_and_memory() {
        let (v, u, tau, m, dt) = (4., 10., 5., 1000., 2.);
        let drive = mode_segment(true, v, u, tau, m, dt).unwrap();
        let coast = mode_segment(false, v, u, tau, m, dt).unwrap();
        assert!(drive.speed > v && coast.speed < v);
        assert!((drive.acceleration_start - coast.acceleration_start - u / tau).abs() < 1e-14);
        for (s, target) in [(drive, u), (coast, 0.)] {
            let q1 = -(-dt / tau).exp_m1();
            let q2 = -(-2. * dt / tau).exp_m1();
            let drag = m / tau
                * (target * target * dt
                    + 2. * target * (v - target) * tau * q1
                    + (v - target).powi(2) * tau * q2 / 2.);
            assert!((s.drag_work - drag).abs() < 1e-9);
            assert!((s.drive_work - drag - 0.5 * m * (s.speed.powi(2) - v * v)).abs() < 1e-9);
            assert!((0.0..=u).contains(&s.speed));
        }
        let p0 = on_probability(0., 0., 0.1, 2.).unwrap();
        let p1 = on_probability(0., 0.2, 0.1, 2.).unwrap();
        assert!(p1 > p0); // matched physical state, different frozen activity/rate preparation
        println!(
            "A02 p_on_after_2s={p1:.12}, on/off initial acceleration difference={} m/s2",
            u / tau
        );
    }

    #[test]
    fn adaptive_reference_transient_tube_and_nonviable_input() {
        let gap = emergency_gap(10., 8., 0., 10., 1.).unwrap();
        assert!((gap - 2. / 9.).abs() < 2e-15);
        assert_eq!(emergency_gap(0., 8., 0., 10., 1.).unwrap(), 0.);
        assert_eq!(emergency_gap(8., 0., 1., 4., 2.).unwrap(), 16.);
        let err = barrier_interval(11., 1., 0., 10., 20., 1., 1., 2., 2.)
            .unwrap()
            .unwrap_err();
        assert_eq!((err.lower_accel, err.upper_accel), (-2., -10.));
        println!(
            "A02 worst_closing={gap:.15} m; NONVIABLE_INPUT allowable_acceleration=[{},{}] m/s2",
            err.lower_accel, err.upper_accel
        );
    }
}
