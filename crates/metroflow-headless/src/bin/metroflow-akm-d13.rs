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

use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};
const MANIFEST: &str = "artifacts/akm_d13_synthesis_20261129/S01_inputs.sha256";
fn pinned(root: &Path, rel: &str) -> Result<Value, String> {
    let raw = fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let manifest = fs::read_to_string(root.join(MANIFEST)).map_err(|e| e.to_string())?;
    let hash = format!("{:x}", Sha256::digest(&raw));
    let pins: Vec<_> = manifest
        .lines()
        .filter_map(|l| l.split_once("  "))
        .filter(|(_, p)| *p == rel)
        .map(|(h, _)| h)
        .collect();
    if pins.as_slice() != [hash.as_str()] {
        return Err(format!("unbound evidence: {rel}"));
    }
    serde_json::from_slice(&raw).map_err(|e| format!("{rel}: {e}"))
}
fn num(v: &Value, p: &str) -> Result<f64, String> {
    v.pointer(p)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("invalid metric {p}"))
}
fn rows<'a>(v: &'a Value, p: &str) -> Result<&'a [Value], String> {
    v.pointer(p)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("invalid array {p}"))
}
fn close(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.)
}
fn owner_times(
    v: &Value,
    gap: u64,
    flags: (bool, bool),
) -> Result<BTreeMap<u64, (f64, f64)>, String> {
    if v["schema"] != "akm_d07_causal_lab_v1"
        || v["status"] != "EXECUTED_FOR_REVIEW"
        || v["config"]["interarrival_s"] != gap
        || v["config"]["bypass"] != flags.0
        || v["config"]["reroute"] != flags.1
        || v["config"]["seed"] != 7
        || num(v, "/time_s")? != 1800.
        || num(v, "/last_sample/pending")? != 0.
        || num(v, "/last_sample/on_road")? != 0.
    {
        return Err("D07 incompatible scope".into());
    }
    let mut m = BTreeMap::new();
    for o in rows(v, "/owners")? {
        let id = o["id"].as_u64().ok_or("invalid owner id")?;
        let birth = num(o, "/birth")?;
        let done = num(o, "/done")?;
        if done < birth
            || done > 1800.
            || o["phase"] != 2
            || m.insert(id, (birth, done - birth)).is_some()
        {
            return Err("D07 invalid/duplicate owner".into());
        }
    }
    let age = m.values().map(|x| x.1).sum::<f64>();
    if m.len() != 600 / gap as usize
        || num(v, "/last_sample/completed")? != m.len() as f64
        || !close(age, num(v, "/last_sample/completed_age_s")?)
        || !close(age / m.len() as f64, num(v, "/mean_completed_s")?)
    {
        return Err("D07 age/owner ledger mismatch".into());
    }
    Ok(m)
}
fn pair(a: &BTreeMap<u64, (f64, f64)>, b: &BTreeMap<u64, (f64, f64)>) -> Result<Value, String> {
    if a.is_empty() || a.len() != b.len() {
        return Err("D07 unpaired cohort".into());
    }
    let (mut better, mut worse, mut same) = (0, 0, 0);
    let (mut gain, mut harm, mut max_harm, mut net) = (0., 0., 0f64, 0.);
    for (id, (birth, t)) in a {
        let (bb, tt) = b.get(id).ok_or("D07 missing owner")?;
        if birth != bb {
            return Err("D07 changed birth".into());
        }
        let delta = tt - t;
        net += delta;
        if delta > 0. {
            worse += 1;
            harm += delta;
            max_harm = max_harm.max(delta);
        } else if delta < 0. {
            better += 1;
            gain -= delta;
        } else {
            same += 1;
        }
    }
    if !close(net, harm - gain) {
        return Err("D07 contrast mismatch".into());
    }
    Ok(
        json!({"n":a.len(),"better":better,"worse":worse,"same":same,"harm_fraction":worse as f64/a.len() as f64,
        "harm_veh_s":harm,"gain_veh_s":gain,"net_veh_s":net,"mean_delta_s":net/a.len() as f64,"max_harm_s":max_harm}),
    )
}
fn routing(root: &Path) -> Result<Value, String> {
    let mut out = Vec::new();
    for gap in [2, 4, 8] {
        let arm = |name: &str, flags| -> Result<_, String> {
            owner_times(
                &pinned(
                    root,
                    &format!("artifacts/akm_d07_causal_routing_20261128/S06_{gap}_{name}.json"),
                )?,
                gap,
                flags,
            )
        };
        let a = arm("baseline", (false, false))?;
        let b = arm("bypass", (true, false))?;
        let c = arm("reroute", (true, true))?;
        out.push(
            json!({"gap_s":gap,"bypass_vs_baseline":pair(&a,&b)?,"reroute_vs_bypass":pair(&b,&c)?}),
        );
    }
    Ok(
        json!({"scope":"same owner id and birth, drained synthetic D07, not city welfare","comparisons":out}),
    )
}
#[cfg(test)]
mod route_tests {
    use super::*;
    #[test]
    fn actual_owner_distribution() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = routing(&root).unwrap();
        assert_eq!(r["comparisons"][0]["reroute_vs_bypass"]["worse"], 128);
        assert_eq!(r["comparisons"][1]["reroute_vs_bypass"]["worse"], 33);
        assert_eq!(r["comparisons"][2]["bypass_vs_baseline"]["worse"], 2);
        assert!(
            r["comparisons"][0]["reroute_vs_bypass"]["net_veh_s"]
                .as_f64()
                .unwrap()
                < 0.
        );
        let mut a = BTreeMap::new();
        let mut b = BTreeMap::new();
        a.insert(1, (0., 2.));
        b.insert(1, (1., 1.));
        assert!(pair(&a, &b).is_err());
    }
}
