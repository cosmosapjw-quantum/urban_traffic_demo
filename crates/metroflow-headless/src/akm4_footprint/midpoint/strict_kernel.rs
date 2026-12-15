//! Opt-in strict lower response with an exact first bin.
//!
//! SI numerical units: relaxation 1 s, desired headway 4 s, acceleration [-4, 2].
//! Construction allocates the affine table; midpoint root calls allocate nothing.
//! Registered widths divide 4*u (gap) and u (speed), with zero denoting identity.

/// P_e on the nonnegative half-line, with negative inputs clipped to zero.
pub(crate) fn lower(z: f64, e: f64) -> f64 {
    let z = z.max(0.);
    if e == 0. || z <= e {
        return z;
    }
    let base = (z / e).floor() * e;
    let offset = z - base;
    z - 0.5 * offset.min(e - offset)
}

fn inverse(w: f64, e: f64) -> f64 {
    if e == 0. || w <= e {
        return w;
    }
    let base = (w / e).floor() * e;
    let offset = w - base;
    if offset <= e / 4. {
        base + 2. * offset
    } else {
        base + (2. * offset + e) / 3.
    }
}

fn affine(z: f64, e: f64) -> (f64, f64) {
    if e == 0. || z <= e {
        (1., 0.)
    } else {
        let base = (z / e).floor() * e;
        if z - base <= e / 2. {
            (0.5, 0.5 * base)
        } else {
            (1.5, -0.5 * (base + e))
        }
    }
}

fn target_direct(h: f64, u: f64, dx: f64, eta: f64) -> f64 {
    if h <= 0. || u == 0. {
        0.
    } else if h >= 4. * u {
        u
    } else {
        lower((lower(h, dx) / 4.).clamp(0., u), eta)
    }
}

fn grid_count(span: f64, width: f64) -> usize {
    let count = span / width;
    assert!(
        count.is_finite() && count >= 1. && count.fract() == 0. && count < (usize::MAX / 2) as f64,
        "strict response requires a registered aligned finite grid"
    );
    let count = count as usize;
    assert_eq!(
        count as f64 * width,
        span,
        "grid must align with saturation"
    );
    count
}

#[derive(Debug)]
struct Segment {
    slope: f64,
    intercept: f64,
}

#[derive(Debug)]
pub(crate) struct Kernel {
    u: f64,
    dx: f64,
    eta: f64,
    knots: Vec<f64>,
    values: Vec<f64>,
    segments: Vec<Segment>,
}

impl Kernel {
    pub(crate) fn new(u: f64, dx: f64, eta: f64) -> Self {
        assert!(u.is_finite() && (0. ..=4.).contains(&u));
        assert!(dx.is_finite() && dx >= 0.);
        assert!(eta.is_finite() && eta >= 0.);
        if u == 0. {
            return Self {
                u,
                dx,
                eta,
                knots: vec![0.],
                values: vec![0.],
                segments: Vec::new(),
            };
        }
        let end = 4. * u;
        let mut knots = vec![0., end];
        if dx > 0. {
            let n = grid_count(end, dx);
            // The first half-bin is exact, so its midpoint is not a breakpoint.
            for k in 2..2 * n {
                knots.push(k as f64 * dx / 2.);
            }
        }
        if eta > 0. {
            let n = grid_count(u, eta);
            for k in 2..2 * n {
                knots.push(inverse(4. * (k as f64 * eta / 2.), dx));
            }
        }
        knots.sort_by(f64::total_cmp);
        knots.dedup_by(|a, b| *a == *b);
        let values = knots
            .iter()
            .map(|&h| target_direct(h, u, dx, eta))
            .collect();
        let segments = knots
            .windows(2)
            .map(|pair| {
                let h = pair[0] + (pair[1] - pair[0]) / 2.;
                let (sa, ba) = affine(h, dx);
                let (sb, bb) = affine((sa * h + ba) / 4., eta);
                Segment {
                    slope: sa * sb / 4.,
                    intercept: ba * sb / 4. + bb,
                }
            })
            .collect();
        Self {
            u,
            dx,
            eta,
            knots,
            values,
            segments,
        }
    }

    /// Direct P composition, independent of the affine table.
    pub(crate) fn target(&self, h: f64) -> f64 {
        target_direct(h, self.u, self.dx, self.eta)
    }

    pub(crate) fn near_threshold(&self) -> f64 {
        let gap = if self.dx == 0. {
            f64::INFINITY
        } else {
            self.dx
        };
        let speed = if self.eta == 0. {
            f64::INFINITY
        } else {
            4. * self.eta
        };
        (4. * self.u).min(gap).min(speed)
    }

    /// Number of stored affine segments on [0, 4*u]; constant tails are implicit.
    pub(crate) fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Unique clipped midpoint speed for the registered invariant-cone domain.
    pub(crate) fn closed(&self, v: f64, h: f64, dr: f64, t: f64) -> f64 {
        debug_assert!(v.is_finite() && v >= 0. && v <= self.u);
        debug_assert!(h.is_finite() && dr.is_finite() && dr >= 0.);
        debug_assert!(t.is_finite() && (0. ..=0.25).contains(&t));
        if t == 0. || self.u == 0. {
            return v;
        }
        let z = 1. + t / 2.;
        let y0 = v / z;
        let yu = (v + t * self.u / 2.) / z;
        let c = h + dr / 2.;
        let b_at = |i: usize| self.knots[i] + t * (v + t * self.values[i] / 2.) / (2. * z);
        if c <= b_at(0) {
            return y0;
        }
        let mut lo = 0;
        let mut hi = self.knots.len() - 1;
        if c >= b_at(hi) {
            return yu.min(v + t);
        }
        // A knot tie belongs to its left interval. Continuity makes both valid.
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if b_at(mid) >= c {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let Segment {
            slope: s,
            intercept: b,
        } = &self.segments[lo];
        let y = (v + t * (s * c + b) / 2.) / (z + t * t * s / 4.);
        y.clamp(y0, yu).min(v + t)
    }

    /// Independent direct-formula bisection; deliberately unused by closed().
    pub(crate) fn audit_root(&self, v: f64, h: f64, dr: f64, t: f64) -> f64 {
        if t == 0. || self.u == 0. {
            return v;
        }
        let mut lo = v / 2.;
        let mut hi = (v + self.u) / 2.;
        for _ in 0..54 {
            let y = (lo + hi) / 2.;
            let w = self.target(h + dr / 2. - t * y / 2.);
            let residual = y - v - t * (w - y).clamp(-4., 2.) / 2.;
            if residual > 0. {
                hi = y;
            } else {
                lo = y;
            }
        }
        (lo + hi) / 2.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 2e-12;
    const BINS: [(f64, f64); 10] = [
        (1. / 32., 1. / 16.),
        (0.5, 0.),
        (0.125, 0.),
        (1. / 32., 0.),
        (1. / 128., 0.),
        (0., 1.),
        (0., 0.25),
        (0., 1. / 16.),
        (0., 1. / 64.),
        (0., 0.),
    ];

    fn exact(v: f64, u: f64, h: f64, dr: f64, t: f64) -> f64 {
        let z = 1. + t / 2.;
        ((v + t * (h + dr / 2.) / 8.) / (z + t * t / 16.))
            .clamp(v / z, (v + t * u / 2.) / z)
            .min(v + t)
    }

    #[test]
    fn first_bin_identity_and_triangular_values() {
        for (z, want) in [
            (0., 0.),
            (0.5, 0.5),
            (1., 1.),
            (1.25, 1.125),
            (1.5, 1.25),
            (1.75, 1.625),
            (2., 2.),
            (2.5, 2.25),
        ] {
            assert_eq!(lower(z, 1.), want);
            assert!((inverse(want, 1.) - z).abs() <= TOL);
        }
        assert_eq!(lower(-0.125, 0.5), 0.);
        for e in [0., 1., 0.25, 1. / 64.] {
            let mut previous = 0.;
            for k in 0..=4096 {
                let z = k as f64 / 1024.;
                let p = lower(z, e);
                assert!(p >= z / 2. && p <= z && z - p <= e / 4.);
                assert!(p >= previous && p - previous <= 1.5 / 1024.);
                assert!((inverse(p, e) - z).abs() <= TOL);
                previous = p;
            }
        }
    }

    #[test]
    fn old_plateau_witness_now_advances() {
        let speed = Kernel::new(4., 0., 1.);
        assert!((speed.closed(0., 2., 0., 0.25) - 16. / 289.).abs() <= TOL);
        let both = Kernel::new(4., 1., 1.);
        let y = both.closed(0., 2., 0., 0.25);
        assert!(y > 0.);
        assert!((y - 32. / 579.).abs() <= TOL);
    }

    #[test]
    fn exact_near_stop_zero_width_and_saturation() {
        for u in [3., 4.] {
            for (dx, eta) in BINS {
                let kernel = Kernel::new(u, dx, eta);
                assert!(kernel.segment_count() > 0);
                let hstar = kernel.near_threshold();
                for k in 0..=32 {
                    let h = hstar * k as f64 / 32.;
                    assert_eq!(kernel.target(h), h / 4.);
                    for fraction in [0., 0.25, 0.5] {
                        let v = (fraction * h).min(u);
                        for t in [0., 0.25, 0.125, 1. / 64.] {
                            let y = kernel.closed(v, h, 0., t);
                            assert!((y - exact(v, u, h, 0., t)).abs() <= TOL);
                        }
                    }
                }
                assert_eq!(kernel.target(-1.), 0.);
                assert_eq!(kernel.target(4. * u), u);
                assert_eq!(kernel.target(1e100), u);
            }
        }
        let zero = Kernel::new(0., 0.5, 1.);
        assert_eq!(zero.target(1.), 0.);
        assert_eq!(zero.closed(0., 1., 0., 0.25), 0.);
        assert_eq!(zero.audit_root(0., 1., 0., 0.25), 0.);
        assert_eq!(zero.near_threshold(), 0.);
        let identity = Kernel::new(4., 0., 0.);
        for h in [0., 1. / 128., 2., 8., 16., 100.] {
            assert_eq!(identity.target(h), (h / 4.).clamp(0., 4.));
        }
    }

    #[test]
    fn affine_roots_residual_speed_and_cone() {
        let mut count = 0;
        let mut max_root: f64 = 0.;
        let mut max_residual: f64 = 0.;
        for u in [3., 4.] {
            for (dx, eta) in BINS {
                let kernel = Kernel::new(u, dx, eta);
                for i in 0..=16 {
                    let v = u * i as f64 / 16.;
                    for extra in [0., 2f64.powi(-20), 1. / 256., 0.5, 1., 4., 16., 64.] {
                        let h = 2. * v + extra;
                        for dr in [0., 0.125, 1.] {
                            for t in [0., 0.25, 0.125, 1. / 64., 2f64.powi(-24)] {
                                let y = kernel.closed(v, h, dr, t);
                                let check = kernel.audit_root(v, h, dr, t);
                                let w = kernel.target(h + dr / 2. - t * y / 2.);
                                let residual = y - v - t * (w - y).clamp(-4., 2.) / 2.;
                                max_root = max_root.max((y - check).abs());
                                max_residual = max_residual.max(residual.abs());
                                assert!(
                                    (y - check).abs() <= TOL,
                                    "root {v} {u} {h} {dr} {t} {dx} {eta}: {y} {check}"
                                );
                                assert!(residual.abs() <= TOL, "residual {residual}");
                                let v1 = 2. * y - v;
                                let h1 = h + dr - t * y;
                                assert!(v1 >= -TOL && v1 <= u + TOL);
                                assert!(h1 - 2. * v1 >= -1e-9);
                                if t > 0. && v == 0. && h > 0. {
                                    assert!(y > 0.);
                                }
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
        println!(
            "independent roots={count}; max_root={max_root:.17e}; max_residual={max_residual:.17e}"
        );
    }

    #[test]
    fn every_affine_knot_and_acceleration_cap_tie() {
        for u in [3., 4.] {
            for (dx, eta) in BINS {
                let kernel = Kernel::new(u, dx, eta);
                let t = 0.25;
                for &hm in &kernel.knots {
                    let w = kernel.target(hm);
                    let v = w / 2.;
                    let want = (v + t * w / 2.) / (1. + t / 2.);
                    let h = hm + t * want / 2.;
                    for offset in [-2f64.powi(-30), 0., 2f64.powi(-30)] {
                        if h + offset < 0. {
                            continue;
                        }
                        let y = kernel.closed(v, h + offset, 0., t);
                        assert!((y - kernel.audit_root(v, h + offset, 0., t)).abs() <= TOL);
                        if offset == 0. {
                            assert!((y - want).abs() <= TOL);
                        }
                    }
                }
            }
        }
        for (eta, h) in [(0., 9.03125), (1., 10.03125)] {
            let kernel = Kernel::new(4., 0., eta);
            assert!((kernel.closed(0., h, 0., 0.25) - 0.25).abs() <= TOL);
            assert!(kernel.closed(0., h - 1. / 1024., 0., 0.25) < 0.25);
            assert_eq!(kernel.closed(0., h + 1. / 1024., 0., 0.25), 0.25);
        }
    }

    #[test]
    fn fixed_map_duration_trials_are_monotone() {
        for (dx, eta) in BINS {
            let kernel = Kernel::new(4., dx, eta);
            for (v, h) in [(0., 0.), (0., 1. / 128.), (0., 2.), (1., 2.), (4., 8.)] {
                let mut previous = 0.;
                for k in 0..=256 {
                    let t = k as f64 / 1024.;
                    let dr = 0.5 * t;
                    let d = t * kernel.closed(v, h, dr, t);
                    assert!(d + TOL >= previous);
                    previous = d;
                }
            }
        }
    }

    #[test]
    fn exact_terminal_midpoint_sequence_and_second_order() {
        let kernel = Kernel::new(4., 1. / 128., 1. / 64.);
        let h0 = 1. / 128.;
        let mut errors = Vec::new();
        for n in [32usize, 64, 128] {
            let t = 8. / n as f64;
            let rho = (1. - t / 4.) / (1. + t / 4.);
            let (mut h, mut v) = (h0, 0.);
            for k in 1..=n {
                let y = kernel.closed(v, h, 0., t);
                h -= t * y;
                v = 2. * y - v;
                let factor = rho.powi(k as i32);
                let denominator = 1. - t * t / 16.;
                let want_h = factor * (h0 + k as f64 * t * h0 / (2. * denominator));
                let want_v = factor * (k as f64 * t * h0 / (4. * denominator));
                assert!((h - want_h).abs() <= TOL);
                assert!((v - want_v).abs() <= TOL);
                assert!(h > 0. && v >= 0.);
            }
            let want_h = h0 * 5. * (-4f64).exp();
            let want_v = h0 * 2. * (-4f64).exp();
            errors.push((h - want_h).abs().max((v - want_v).abs()));
        }
        assert!(errors[0] > 3.9 * errors[1] && errors[1] > 3.9 * errors[2]);
        println!("terminal smooth dt convergence errors: {errors:?}");
    }

    #[test]
    #[should_panic(expected = "registered aligned")]
    fn unregistered_saturation_grid_is_rejected() {
        Kernel::new(3., 0.7, 0.);
    }
}
