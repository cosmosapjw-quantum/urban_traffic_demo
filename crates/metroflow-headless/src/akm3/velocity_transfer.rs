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

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Mode {
    Free,
    Stop,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub mode: Mode,
    pub limits: Limits,
    pub length_m: f64,
    pub initial_v_mps: f64,
    pub target_mps: f64,
    pub root_lo_s: f64,
    pub free_s: f64,
    pub brake_s: f64,
    pub arrival_s: f64,
    pub brake_start_v_mps: f64,
    pub exit_v_mps: f64,
    pub distance_residual_m: f64,
    pub probes: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind")]
pub enum Outcome {
    Reached { plan: Plan },
    Unreachable { limit_m: f64 },
    Infeasible { min_stop_m: f64 },
}
impl Outcome {
    pub fn reached(self) -> Result<Plan> {
        match self {
            Self::Reached { plan } => Ok(plan),
            _ => Err("typed nonarrival".into()),
        }
    }
}
pub fn passage(l: Limits, v0: f64, w: f64, length: f64, mode: Mode) -> Result<Outcome> {
    characteristic(l, v0, w, 0.)?;
    if !length.is_finite() || length < 0. {
        return Err("invalid length".into());
    }
    let stop = mode == Mode::Stop;
    let initial = v0 * v0 / (2. * l.brake_mps2);
    if !initial.is_finite() {
        return Err("stop distance overflow".into());
    }
    if stop && length < initial {
        return Ok(Outcome::Infeasible {
            min_stop_m: initial,
        });
    }
    let sat = ((v0 - l.brake_mps2 * l.tau_s) / l.brake_mps2).max(0.);
    if w == 0. && length > 0. && !(stop && length == initial) {
        let m = characteristic(l, v0, 0., sat)?;
        let limit = m.distance_m + l.tau_s * m.speed_mps;
        if !limit.is_finite() {
            return Err("limit overflow".into());
        }
        if length >= limit {
            return Ok(Outcome::Unreachable { limit_m: limit });
        }
    }
    let mut probes = 0;
    let val = |t: f64| -> Result<(f64, Motion)> {
        let m = characteristic(l, v0, w, t)?;
        let d = m.distance_m
            + if stop {
                m.speed_mps * m.speed_mps / (2. * l.brake_mps2)
            } else {
                0.
            };
        if !d.is_finite() {
            return Err("root overflow".into());
        }
        Ok((d, m))
    };
    let (mut lo, mut hi) = (0., 0.);
    if length != 0. && !(stop && length == initial) {
        hi = (length / v0.max(w)).max(1.);
        let mut bracketed = false;
        for _ in 0..256 {
            probes += 1;
            if val(hi)?.0 >= length {
                bracketed = true;
                break;
            }
            lo = hi;
            hi *= 2.;
            if !hi.is_finite() {
                break;
            }
        }
        if !bracketed {
            return Err("root not bracketed".into());
        }
        for _ in 0..128 {
            if hi - lo <= 1e-12 * hi.max(1.) {
                break;
            }
            let m = lo + (hi - lo) / 2.;
            if m == lo || m == hi {
                break;
            }
            probes += 1;
            if val(m)?.0 >= length {
                hi = m
            } else {
                lo = m
            }
        }
        if hi - lo > 1e-12 * hi.max(1.) {
            return Err("root tolerance unresolved".into());
        }
    }
    let (d, m) = val(hi)?;
    probes += 1;
    let bt = if stop { m.speed_mps / l.brake_mps2 } else { 0. };
    let residual = d - length;
    if residual.abs() > 1e-8 * length.max(1.) || !(hi + bt).is_finite() {
        return Err("passage residual".into());
    }
    Ok(Outcome::Reached {
        plan: Plan {
            mode,
            limits: l,
            length_m: length,
            initial_v_mps: v0,
            target_mps: w,
            root_lo_s: lo,
            free_s: hi,
            brake_s: bt,
            arrival_s: hi + bt,
            brake_start_v_mps: m.speed_mps,
            exit_v_mps: if stop { 0. } else { m.speed_mps },
            distance_residual_m: residual,
            probes,
        },
    })
}
impl Plan {
    /// Reconstruct the analytic trajectory, including finite braking and physical hold.
    /// For Stop, final position retains measured root residual (no hidden teleport).
    pub fn state(self, t: f64) -> Result<Motion> {
        if !t.is_finite() || t < 0. {
            return Err("invalid time".into());
        }
        if self.mode == Mode::Free && t > self.arrival_s {
            return Err("past free boundary".into());
        }
        if t <= self.free_s {
            return characteristic(self.limits, self.initial_v_mps, self.target_mps, t);
        }
        let m = characteristic(
            self.limits,
            self.initial_v_mps,
            self.target_mps,
            self.free_s,
        )?;
        let s = (t - self.free_s).min(self.brake_s);
        let v = if t >= self.arrival_s {
            0.
        } else {
            (m.speed_mps - self.limits.brake_mps2 * s).max(0.)
        };
        Ok(Motion {
            distance_m: m.distance_m + s * (m.speed_mps + v) * 0.5,
            speed_mps: v,
            accel_mps2: if t >= self.arrival_s {
                0.
            } else {
                -self.limits.brake_mps2
            },
        })
    }
}
#[cfg(test)]
mod root_tests {
    use super::*;
    #[test]
    fn finite_stop_and_degenerate_reach() {
        let p = passage(LIMITS, 0., 10., 100., Mode::Stop)
            .unwrap()
            .reached()
            .unwrap();
        assert!(p.brake_s > 0. && p.exit_v_mps == 0.);
        let before = p.state(p.free_s).unwrap();
        assert_eq!(before.speed_mps, p.brake_start_v_mps);
        let after = p.state(p.arrival_s + 12.).unwrap();
        assert_eq!(after.speed_mps, 0.);
        assert!((after.distance_m - 100.).abs() < 1e-8);
        assert!(matches!(
            passage(LIMITS, 5., 0., 10., Mode::Free).unwrap(),
            Outcome::Unreachable { limit_m: 10. }
        ));
        assert!(matches!(
            passage(LIMITS, 5., 0., 20., Mode::Stop).unwrap(),
            Outcome::Unreachable { limit_m: 10. }
        ));
        assert!(matches!(
            passage(LIMITS, 10., 0., 5., Mode::Stop).unwrap(),
            Outcome::Infeasible { .. }
        ));
        let x = passage(LIMITS, 10., 0., 12.5, Mode::Stop)
            .unwrap()
            .reached()
            .unwrap();
        assert_eq!(x.free_s, 0.);
        assert_eq!(x.arrival_s, 2.5);
        assert_eq!(
            passage(LIMITS, 0., 0., 0., Mode::Stop)
                .unwrap()
                .reached()
                .unwrap()
                .arrival_s,
            0.
        );
        assert!(matches!(
            passage(LIMITS, 0., 0., 1., Mode::Free).unwrap(),
            Outcome::Unreachable { .. }
        ));
    }
    #[test]
    fn root_bound_and_braking_envelope() {
        for v in [0., 1., 5., 10., 20.] {
            for w in [0., 1., 5., 15.] {
                for l in [0., 1., 5., 20., 100.] {
                    for mode in [Mode::Free, Mode::Stop] {
                        if let Outcome::Reached { plan: p } =
                            passage(LIMITS, v, w, l, mode).unwrap()
                        {
                            assert!(p.distance_residual_m.abs() <= 1e-8 * l.max(1.));
                            assert!(p.state(p.arrival_s).unwrap().speed_mps >= 0.);
                            if mode == Mode::Stop {
                                for i in 0..=32 {
                                    let t = p.arrival_s * i as f64 / 32.;
                                    let m = p.state(t).unwrap();
                                    assert!(
                                        m.distance_m + m.speed_mps * m.speed_mps / 8.
                                            <= l + 1e-8 * l.max(1.)
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

use crate::marked_transport::Mark;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Leg {
    pub plan: Plan,
    pub entry_s: f64,
    pub exit_s: f64,
    pub hold_s: f64,
    pub parent_leg: Option<usize>,
    pub velocity_jump_mps: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Route {
    pub scenario: String,
    pub owner: usize,
    pub mark: Mark,
    pub mass: u64,
    pub initial_v_mps: f64,
    pub split: usize,
    pub reset: bool,
    pub legs: Vec<Leg>,
    pub arrival_s: f64,
    pub travel_s: f64,
    pub exit_v_mps: f64,
}
fn route(
    name: &str,
    owner: usize,
    mark: Mark,
    v0: f64,
    reset: bool,
    segments: &[(f64, f64, Mode, f64)],
) -> Result<Route> {
    let mut legs = vec![];
    let mut t = mark.birth as f64 / 16.;
    let mut v = v0;
    for (i, &(len, w, mode, hold)) in segments.iter().enumerate() {
        let input = if reset && i > 0 { w } else { v };
        let p = passage(LIMITS, input, w, len, mode)?.reached()?;
        let exit = t + p.arrival_s;
        if hold > 0. && mode != Mode::Stop {
            return Err("hold requires physical stop".into());
        }
        legs.push(Leg {
            plan: p,
            entry_s: t,
            exit_s: exit,
            hold_s: hold,
            parent_leg: i.checked_sub(1),
            velocity_jump_mps: (input - v).abs(),
        });
        t = exit + hold;
        v = p.exit_v_mps;
    }
    Ok(Route {
        scenario: name.into(),
        owner,
        mark,
        mass: 40,
        initial_v_mps: v0,
        split: segments.len(),
        reset,
        legs,
        arrival_s: t,
        travel_s: t - mark.birth as f64 / 16.,
        exit_v_mps: v,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LimitCase {
    pub name: String,
    pub mode: Mode,
    pub v0: f64,
    pub target: f64,
    pub length: f64,
    pub outcome: Outcome,
}
pub fn local_matrix() -> Result<(Vec<Route>, Vec<LimitCase>)> {
    let mut out = vec![];
    for (i, u) in [5, 7, 13, 15].into_iter().enumerate() {
        let m = Mark {
            birth: 16 * i as u64,
            route: (i % 2) as u8,
            class: if i == 1 || i == 2 { 1 } else { 0 },
            speed: u,
        };
        let u = u as f64;
        for v in [0., 0.9 * u] {
            for k in [1, 2, 4, 8] {
                for reset in [false, true] {
                    out.push(route(
                        "homogeneous",
                        i,
                        m,
                        v,
                        reset,
                        &vec![(100. / k as f64, 0.6 * u, Mode::Free, 0.); k],
                    )?);
                }
            }
        }
        for reset in [false, true] {
            out.push(route(
                "discontinuous",
                i,
                m,
                0.,
                reset,
                &[
                    (60., 0.8 * u, Mode::Free, 0.),
                    (40., 0.3 * u, Mode::Free, 0.),
                ],
            )?);
        }
        out.push(route(
            "parent_stop_hold_restart",
            i,
            m,
            0.,
            false,
            &[
                (60., 0.8 * u, Mode::Stop, 12.),
                (40., 0.3 * u, Mode::Free, 0.),
            ],
        )?);
    }
    let mut limits = vec![];
    for (name, mode, v, w, len) in [
        ("unreachable", Mode::Free, 5., 0., 20.),
        ("asymptote", Mode::Free, 5., 0., 10.),
        ("stop_asymptote", Mode::Stop, 5., 0., 10.),
        ("infeasible_stop", Mode::Stop, 10., 0., 5.),
        ("immediate_brake", Mode::Stop, 10., 0., 12.5),
        ("zero_length", Mode::Stop, 0., 0., 0.),
        ("finite_coast", Mode::Free, 5., 0., 5.),
        ("stationary_residual", Mode::Free, 0., 0., 1.),
    ] {
        limits.push(LimitCase {
            name: name.into(),
            mode,
            v0: v,
            target: w,
            length: len,
            outcome: passage(LIMITS, v, w, len, mode)?,
        })
    }
    Ok((out, limits))
}
#[cfg(test)]
mod route_tests {
    use super::*;
    #[test]
    fn local_transfer_and_parent_hold() {
        let (rows, _) = local_matrix().unwrap();
        assert_eq!(rows.len(), 76);
        for r in &rows {
            if !r.reset {
                assert!(r.legs.iter().all(|l| l.velocity_jump_mps == 0.));
                if r.scenario == "homogeneous" {
                    let a = rows
                        .iter()
                        .find(|x| {
                            x.scenario == r.scenario
                                && x.owner == r.owner
                                && x.initial_v_mps == r.initial_v_mps
                                && x.split == 1
                                && !x.reset
                        })
                        .unwrap();
                    assert!((a.travel_s - r.travel_s).abs() < 1e-8);
                    assert!((a.exit_v_mps - r.exit_v_mps).abs() < 1e-8);
                }
                if r.scenario == "parent_stop_hold_restart" {
                    assert_eq!(r.legs[0].plan.exit_v_mps, r.legs[1].plan.initial_v_mps);
                    assert_eq!(r.legs[1].entry_s, r.legs[0].exit_s + 12.);
                    assert_eq!(r.legs[1].parent_leg, Some(0));
                }
            }
        }
        assert!(rows
            .iter()
            .any(|r| r.reset && r.legs.iter().any(|l| l.velocity_jump_mps > 0.)));
    }
}
