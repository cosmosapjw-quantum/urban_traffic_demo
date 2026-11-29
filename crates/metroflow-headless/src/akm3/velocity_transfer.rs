use super::super::marked_transport::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Limits {
    pub tau_s: f64,
    pub accel_mps2: f64,
    pub brake_mps2: f64,
}
pub const LIMITS: Limits = Limits {
    tau_s: 2.,
    accel_mps2: 2.,
    brake_mps2: 4.,
};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Motion {
    pub distance_m: f64,
    pub speed_mps: f64,
    pub accel_mps2: f64,
}

pub fn characteristic(l: Limits, v0: f64, w: f64, t: f64) -> Result<Motion> {
    if ![l.tau_s, l.accel_mps2, l.brake_mps2]
        .iter()
        .all(|x| x.is_finite() && *x > 0.)
        || ![v0, w, t].iter().all(|x| x.is_finite() && *x >= 0.)
    {
        return Err("invalid characteristic input".into());
    }
    let m = at(l, v0, w, t);
    if ![m.distance_m, m.speed_mps, m.accel_mps2]
        .iter()
        .all(|x| x.is_finite())
        || m.distance_m < 0.
        || m.speed_mps < 0.
    {
        return Err("nonfinite characteristic".into());
    }
    Ok(m)
}

// Positive distance decomposition, including the O(t²) rest limit.
fn at(l: Limits, v0: f64, w: f64, t: f64) -> Motion {
    let diff = w - v0;
    let cap = if diff >= 0. {
        l.accel_mps2
    } else {
        l.brake_mps2
    };
    let a = if diff >= 0. { cap } else { -cap };
    let sat = ((diff.abs() - cap * l.tau_s) / cap).max(0.);
    let s = t.min(sat);
    let vs = v0 + a * s;
    let mut d = 0.5 * (v0 + vs) * s;
    let r = t - s;
    let v = if r > 0. {
        let z = r / l.tau_s;
        let c = -(-z).exp_m1();
        let tail = if z < 1e-3 {
            r * z * (0.5 + z * (-1. / 6. + z * (1. / 24. + z * (-1. / 120. + z / 720.))))
        } else {
            r - l.tau_s * c
        };
        d += vs * l.tau_s * c + w * tail;
        vs * (-z).exp() + w * c
    } else {
        vs
    };
    Motion {
        distance_m: d,
        speed_mps: v,
        accel_mps2: ((w - v) / l.tau_s).clamp(-l.brake_mps2, l.accel_mps2),
    }
}

#[cfg(test)]
mod characteristic_tests {
    use super::*;
    #[test]
    fn rest_tiny_time_has_positive_distance_and_exact_scale() {
        let t = 1e-9;
        let m = characteristic(LIMITS, 0., 1., t).unwrap();
        assert!(m.distance_m > 0.);
        assert!((m.distance_m / (t * t / 4.) - 1.).abs() < 1e-8);
        assert!((m.speed_mps / (t / 2.) - 1.).abs() < 1e-8);
    }
    #[test]
    fn exact_flow_composition_and_historical_kinetics() {
        let k = crate::kinetics::Kinetics {
            preferred_mps: 15.,
            response_s: 2.,
            accel_mps2: 2.,
            brake_mps2: 4.,
            entry_mps: 0.,
        };
        for v in [0., 1., 5., 10., 20.] {
            for w in [0., 1., 5., 15.] {
                for t in [0., 0.1, 1., 10., 100.] {
                    let m = characteristic(LIMITS, v, w, t).unwrap();
                    let (x, u) = k.characteristic(v, w, t);
                    assert!((m.distance_m - x).abs() < 1e-10 * (1. + x));
                    assert!((m.speed_mps - u).abs() < 1e-10);
                    let a = characteristic(LIMITS, v, w, t / 3.).unwrap();
                    let b = characteristic(LIMITS, a.speed_mps, w, t - t / 3.).unwrap();
                    assert!((a.distance_m + b.distance_m - m.distance_m).abs() < 1e-10 * (1. + x));
                    assert!((b.speed_mps - m.speed_mps).abs() < 1e-10);
                    assert!(m.speed_mps >= 0. && m.accel_mps2 >= -4. && m.accel_mps2 <= 2.);
                }
            }
        }
    }
}
