//! Monotone lower target response; conditional midpoint root on piecewise affine branches.
pub(crate) fn response(w: f64, eta: f64) -> f64 {
    if eta == 0. {
        return w;
    }
    let k = (w / eta).floor() * eta;
    k + (2. * (w - k) - eta).max(0.)
}
pub(crate) fn closed(v: f64, u: f64, h: f64, dr: f64, t: f64, eta: f64) -> f64 {
    let z = 1. + t / 2.;
    let y0 = v / z;
    let yu = (v + t * u / 2.) / z;
    if eta == 0. {
        return ((v + t * (h + dr / 2.) / 8.) / (z + t * t / 16.))
            .clamp(y0, yu)
            .min(v + t);
    }
    let c = (h + dr / 2.) / 4.;
    let alpha = t / 8.;
    if c - alpha * y0 <= 0. {
        return y0;
    }
    if c - alpha * yu >= u {
        return yu.min(v + t);
    }
    // u/eta is an exact integer for registered dyadic bins.
    let n = (2. * u / eta) as u64;
    let mut lo = 0u64;
    let mut hi = n;
    while hi - lo > 1 {
        let mid = (hi + lo) / 2;
        let w = (mid as f64) * eta / 2.;
        if w + alpha * (v + t * response(w, eta) / 2.) / z >= c {
            hi = mid
        } else {
            lo = mid
        }
    }
    let (s, b) = if lo % 2 == 0 {
        (0., lo as f64 * eta / 2.)
    } else {
        (2., -((lo + 1) as f64) * eta / 2.)
    };
    let y = (v + t * (s * c + b) / 2.) / (z + t * s * alpha / 2.);
    y.clamp(y0, yu).min(v + t)
}
pub(crate) fn lower(r: f64, dx: f64) -> f64 {
    if dx == 0. {
        r
    } else {
        (r / dx).floor() * dx
    }
}
pub(crate) fn audit_root(v: f64, u: f64, h: f64, dr: f64, t: f64, eta: f64) -> f64 {
    let mut lo = v / 2.;
    let mut hi = (v + u) / 2.;
    for _ in 0..52 {
        let y = (lo + hi) / 2.;
        let w = response(((h + dr / 2. - t * y / 2.) / 4.).clamp(0., u), eta);
        if y - v - t * (w - y).clamp(-4., 2.) / 2. > 0. {
            hi = y
        } else {
            lo = y
        }
    }
    (lo + hi) / 2.
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_response_changes_implicit_root() {
        assert_eq!(closed(0., 4., 2., 0., 0.25, 1.), 0.);
    }
    #[test]
    fn affine_branch_matches_independent_root() {
        for u in [3., 4.] {
            for i in 0..=16 {
                let v = (i as f64 / 4.).min(u);
                for k in (2 * i..=128).step_by(3) {
                    let h = k as f64 / 4.;
                    for t in [0.25, 0.125, 1. / 64., 2f64.powi(-24)] {
                        for e in [0., 1., 0.25, 0.0625, 0.015625] {
                            for dr in [0., 0.125, 1.] {
                                let x = closed(v, u, h, dr, t, e);
                                let y = audit_root(v, u, h, dr, t, e);
                                assert!((x - y).abs() < 2e-13, "{x} {y} {v} {u} {h} {dr} {t} {e}");
                                assert!(x <= u && x >= 0.);
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn lower_negative_and_saturation() {
        assert_eq!(lower(-0.125, 0.5), -0.5);
        assert_eq!(response(3., 1.), 3.);
        for i in 0..=4096 {
            let x = i as f64 / 1024.;
            for e in [1., 0.25, 0.0625, 0.015625] {
                let y = response(x, e);
                assert!(y <= x && x - y <= e / 2.);
            }
        }
    }
}
