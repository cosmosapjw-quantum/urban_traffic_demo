//! Exact-profile-factorized requested amount integration over a native manifest.
//! This audits requests, not released/arrived traffic; no city state mutation.
use crate::{
    core_error::{CoreError, CoreResult},
    v1_calendar::FactorizedDeclaration,
};
use serde_json::{json, Value};
use std::time::Instant;
const DAY: u64 = 86400;
#[derive(Clone, Copy, Default)]
struct Sum {
    sum: f64,
    correction: f64,
}
impl Sum {
    fn add(&mut self, x: f64) {
        let t = self.sum + x;
        self.correction += if self.sum.abs() >= x.abs() {
            (self.sum - t) + x
        } else {
            (x - t) + self.sum
        };
        self.sum = t;
    }
    fn value(self) -> f64 {
        self.sum + self.correction
    }
}
type Profile = Vec<(f64, f64, f64)>;
fn fraction(p: &Profile, start: f64, end: f64) -> f64 {
    let mut s = Sum::default();
    for &(a, b, w) in p {
        s.add(w * (end.min(b) - start.max(a)).max(0.) / (b - a));
    }
    s.value()
}
fn eval(profiles: &[Profile], amounts: &[[f64; 3]], start: f64, end: f64) -> [f64; 3] {
    let mut s = [Sum::default(); 3];
    for (p, a) in profiles.iter().zip(amounts) {
        let f = fraction(p, start, end);
        for k in 0..3 {
            s[k].add(a[k] * f);
        }
    }
    s.map(Sum::value)
}
fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| {
        a[k].is_finite() && b[k].is_finite() && (a[k] - b[k]).abs() <= 1e-9 * b[k].abs().max(1.)
    })
}
fn obj(x: [f64; 3]) -> Value {
    json!({"persons":x[0],"vehicle_equivalent":x[1],"cargo_kg":x[2]})
}
pub fn audit(manifest: &Value) -> CoreResult<Value> {
    let limit = manifest["byte_budget"]
        .as_u64()
        .ok_or_else(|| CoreError::value("manifest byte budget missing"))?;
    if manifest["schema"] != "metroflow_native_declaration_v1"
        || limit == 0
        || limit > 6 * 1024u64.pow(3)
    {
        return Err(CoreError::value("native manifest identity/budget"));
    }
    let decl: FactorizedDeclaration = serde_json::from_value(manifest["calendar"].clone())
        .map_err(|e| CoreError::value(e.to_string()))?;
    let t = Instant::now();
    let cal = decl.compile(limit as usize)?;
    let compile_wall = t.elapsed().as_secs_f64();
    let profiles = cal.owned_profiles();
    let legs = cal.owned_legs();
    // Group amounts by the exact immutable profile index, not by overlapping
    // time bins or a lossy average. Linearity in amounts preserves every requested
    // interval integral in real arithmetic. Compensated sums control roundoff.
    let aggregate = || {
        let mut a = vec![[Sum::default(); 3]; profiles.len()];
        for l in legs {
            for k in 0..3 {
                a[l.metadata[5] as usize][k].add(l.amounts[k]);
            }
        }
        a.into_iter().map(|x| x.map(Sum::value)).collect::<Vec<_>>()
    };
    let t = Instant::now();
    let amounts = aggregate();
    let grouping_wall = t.elapsed().as_secs_f64();
    let (p, v, c) = cal.totals();
    let total = [p, v, c];
    if !close(eval(profiles, &amounts, 0., DAY as f64), total) {
        return Err(CoreError::value("profile totals differ"));
    }
    let mut bins = vec![];
    for step in [900u64, 300, 60] {
        let mut acc = [Sum::default(); 3];
        let mut rows = vec![];
        for a in (0..DAY).step_by(step as usize) {
            let b = (a + step).min(DAY);
            let m = eval(profiles, &amounts, a as f64, b as f64);
            for k in 0..3 {
                acc[k].add(m[k]);
            }
            rows.push(json!({"start_s":a,"end_s":b,"requested":obj(m)}));
        }
        let integrated = acc.map(Sum::value);
        if !close(integrated, total) {
            return Err(CoreError::value("departure integration conservation"));
        }
        bins.push(json!({"step_s":step,"integrated":obj(integrated),"residual":obj(std::array::from_fn(|k|integrated[k]-total[k])),"bins":rows}));
    }
    // Fixed common workload, three runs. Include grouping cost in optimized
    // timing. The native direct reference independently scans all legs.
    let intervals = [
        (0., 86400.),
        (0., 21600.),
        (21600., 36000.),
        (36000., 57600.),
        (57600., 72000.),
        (72000., 86400.),
        (25199., 25201.),
        (32400., 32460.),
        (43199., 43201.),
        (61200., 61201.),
        (86399., 86400.),
        (100., 100.),
    ];
    let direct = |start: f64, end: f64| {
        let fs = profiles
            .iter()
            .map(|p| fraction(p, start, end))
            .collect::<Vec<_>>();
        let mut s = [Sum::default(); 3];
        for l in legs {
            let f = fs[l.metadata[5] as usize];
            for k in 0..3 {
                s[k].add(l.amounts[k] * f);
            }
        }
        s.map(Sum::value)
    };
    let mut trials = vec![];
    let mut refs = vec![];
    let mut max_abs = 0f64;
    for rep in 0..3 {
        let t = Instant::now();
        let d: Vec<_> = intervals.iter().map(|&(a, b)| direct(a, b)).collect();
        let dt = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let grouped = aggregate();
        let g: Vec<_> = intervals
            .iter()
            .map(|&(a, b)| eval(profiles, &grouped, a, b))
            .collect();
        let gt = t.elapsed().as_secs_f64();
        for (i, (x, y)) in d.iter().zip(&g).enumerate() {
            if !close(*x, *y) {
                return Err(CoreError::value(
                    "same-input profile optimization disagrees",
                ));
            }
            for k in 0..3 {
                max_abs = max_abs.max((x[k] - y[k]).abs());
            }
            if rep == 0 {
                refs.push(json!({"start_s":intervals[i].0,"end_s":intervals[i].1,"scalar":obj(*x),"grouped":obj(*y)}));
            }
        }
        trials
            .push(json!({"repetition":rep,"scalar_wall_s":dt,"grouped_including_build_wall_s":gt}));
    }
    let (city, schedule) = cal.owned_binding();
    Ok(
        json!({"schema":"metroflow_akm3_calendar_audit_v1","status":"VERIFIED_SCOPED","scope":"native manifest request measure; no actual transport completion; not old synthetic Python fixture identity",
        "city_identity":city,"schedule_identity":schedule,"calendar_legs":legs.len(),"profile_count":profiles.len(),"calendar_accounted_bytes":cal.owned_bytes(),
        "requested":obj(total),"released":obj([0.;3]),"completed":obj([0.;3]),
        "profiles":profiles.iter().zip(amounts.iter()).enumerate().map(|(i,(p,a))|json!({"profile":i,"windows":p,"amounts":obj(*a)})).collect::<Vec<_>>(),
        "morning_requested":obj(eval(profiles,&amounts,21600.,36000.)),"evening_requested":obj(eval(profiles,&amounts,57600.,72000.)),
        "departure_integration":bins,"paired_reference_intervals":refs,"max_abs_paired_delta":max_abs,"tolerance":"abs <= 1e-9 max(1, reference magnitude) per unit",
        "compile_wall_s":compile_wall,"grouping_wall_s":grouping_wall,"matched_workload_trials":trials,
        "optimization":"profile-factorized O(N+P*B) versus direct O(N*B) after profile fractions; actual same-interval measured comparisons; no SIMD/parallel claim",
        "python_runtime_dependency":"none","original_v03":"BLOCKED_UNCHANGED"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_native_fixture_exact_interval_and_compensated_grouping() {
        let m: Value =
            serde_json::from_str(include_str!("../fixtures/native_declaration.json")).unwrap();
        let r = audit(&m).unwrap();
        assert_eq!(r["status"], "VERIFIED_SCOPED");
        assert_eq!(r["departure_integration"].as_array().unwrap().len(), 3);
        assert_eq!(r["completed"]["persons"], 0.);
        assert_eq!(
            r["paired_reference_intervals"].as_array().unwrap().len(),
            12
        );
        assert!(r["max_abs_paired_delta"].as_f64().unwrap() < 1e-8);
    }
    #[test]
    fn interval_split_identity() {
        let p = vec![(0., 10., 0.5), (20., 30., 0.5)];
        assert_eq!(fraction(&p, 0., 30.), 1.);
        assert_eq!(fraction(&p, 0., 5.) + fraction(&p, 5., 30.), 1.);
        assert_eq!(fraction(&p, 10., 20.), 0.);
    }
}
