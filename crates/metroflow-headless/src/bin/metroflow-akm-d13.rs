use metroflow_headless::active_kinetic::{react, split_velocity_selected, Moment, Rates};
use serde_json::{json, Value};

fn marked_gap(l: f64, h: f64, a: f64, d: f64, c: f64) -> f64 {
    c * (h - l) * (d - a) / 2.0
}
fn main() {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_projection_different_mark_flux() {
        assert_eq!(marked_gap(0., 1., 0., 8., 1.), 4.);
        assert_eq!(marked_gap(0.5, 0.5, 0., 8., 1.), 0.);
    }
}

fn marked_discriminator() -> Result<Value, String> {
    let mut count = 0;
    let mut max_gap: f64 = 0.;
    let mut max_error: f64 = 0.;
    let rates = Rates {
        alpha: 0.2,
        nu: 0.3,
        tau: 2.,
        target: 1.,
    };
    for i in 0..4 {
        for j in i + 1..=4 {
            let (l, h) = (i as f64 / 4., j as f64 / 4.);
            for bi in 0..4 {
                for bj in bi + 1..=4 {
                    let (a, d) = (2. * bi as f64, 2. * bj as f64);
                    let x = Moment::point(0.5, 1., h, a).add(Moment::point(0.5, 1., l, d));
                    let y = Moment::point(0.5, 1., h, d).add(Moment::point(0.5, 1., l, a));
                    if x != y || !x.valid(8.) {
                        return Err("projection mismatch".into());
                    }
                    // The existing frozen reaction sees identical states.
                    if react(x, rates, 0.5).map_err(|e| e.to_string())?
                        != react(y, rates, 0.5).map_err(|e| e.to_string())?
                    {
                        return Err("local projection mismatch".into());
                    }
                    for ci in 1..=4 {
                        let c = ci as f64 / 4.;
                        let xb = c * (h * a + l * d) / 2.;
                        let yb = c * (h * d + l * a) / 2.;
                        let (_, out) =
                            split_velocity_selected(x, c, 8.).map_err(|e| e.to_string())?;
                        let gap = marked_gap(l, h, a, d, c);
                        if (yb - xb - gap).abs() > 1e-13
                            || (out.mass() - c * x.momentum()).abs() > 1e-13
                        {
                            return Err("atom flux identity mismatch".into());
                        }
                        let error = (out.birth - xb).abs().max((out.birth - yb).abs());
                        if error + 1e-13 < gap / 2. || (error - gap / 2.).abs() > 1e-13 {
                            return Err("minimax midpoint identity mismatch".into());
                        }
                        count += 1;
                        max_gap = max_gap.max(gap);
                        max_error = max_error.max(error);
                    }
                }
            }
        }
    }
    Ok(
        json!({"scope":"equal-mass same-drive atoms, velocity selection c*u; no city run",
        "cases":count,"max_exact_birth_flux_gap_veh_s":max_gap,"max_minimax_error_veh_s":max_error,
        "existing_kernel":"split_velocity_selected; local react projection equal","claim":"conditional mark nonidentifiability, not global no-go"}),
    )
}
#[cfg(test)]
mod marked_tests {
    use super::*;
    #[test]
    fn existing_kernel_discriminator() {
        let r = marked_discriminator().unwrap();
        assert_eq!(r["cases"], 400);
        assert_eq!(r["max_exact_birth_flux_gap_veh_s"], 4.0);
        assert_eq!(r["max_minimax_error_veh_s"], 2.0);
    }
}
