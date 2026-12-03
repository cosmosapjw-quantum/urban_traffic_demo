//! Full native scientific comparison for the historical R1 report.
use super::{r1_bottleneck, r1_metrics, Res};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};
const CITIES: [&str; 3] = ["valley", "river", "coastal"];
const DT: [&str; 3] = ["10", "5", "2.5"];
const OBS: [&str; 8] = [
    "out_mean",
    "ret_mean",
    "road_mean",
    "out_p95",
    "source_wait_per_car_s",
    "stop_line_wait_per_car_s",
    "mean_on_road_06_22",
    "peak_on_road",
];
const IGNORE: [&str; 8] = [
    "sha256",
    "state_bytes",
    "wall_s",
    "executable_sha256",
    "model_identity",
    "run_spec",
    "timing_s",
    "peak_rss_bytes",
];
fn n(v: &Value) -> Res<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("finite R1 comparison field".into())
}
fn read(p: &Path) -> Res<Option<Value>> {
    if !p.is_file() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_reader(BufReader::new(File::open(
        p,
    )?))?))
}
fn py_eq(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (Value::Number(x), Value::Number(y)) if x.is_f64() || y.is_f64() => {
            let (Some(xf), Some(yf)) = (x.as_f64(), y.as_f64()) else {
                return false;
            };
            if xf != yf {
                return false;
            }
            // Do not silently equate rounded large integers and floats.
            if let Some(i) = x.as_u64().filter(|_| !x.is_f64()) {
                return yf >= 0.
                    && yf < 18446744073709551616.
                    && yf.fract() == 0.
                    && yf as u64 == i;
            }
            if let Some(i) = y.as_u64().filter(|_| !y.is_f64()) {
                return xf >= 0.
                    && xf < 18446744073709551616.
                    && xf.fract() == 0.
                    && xf as u64 == i;
            }
            if let Some(i) = x.as_i64().filter(|_| !x.is_f64()) {
                return yf >= -9223372036854775808.
                    && yf < 9223372036854775808.
                    && yf.fract() == 0.
                    && yf as i64 == i;
            }
            if let Some(i) = y.as_i64().filter(|_| !y.is_f64()) {
                return xf >= -9223372036854775808.
                    && xf < 9223372036854775808.
                    && xf.fract() == 0.
                    && xf as i64 == i;
            }
            true
        }
        (Value::Bool(a), Value::Number(b)) | (Value::Number(b), Value::Bool(a)) => {
            b.as_f64() == Some(if *a { 1. } else { 0. })
        }
        _ => false,
    }
}
fn diff(a: &Value, b: &Value, p: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for k in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                if IGNORE.contains(&k.as_str()) {
                    continue;
                }
                let path = format!("{p}/{k}");
                match (a.get(k), b.get(k)) {
                    (Some(x), Some(y)) => diff(x, y, &path, out),
                    _ => out.push(format!("{path} (missing)")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!("{p} (length {} vs {})", a.len(), b.len()));
            } else {
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    diff(x, y, &format!("{p}[{i}]"), out);
                }
            }
        }
        _ => {
            if !py_eq(a, b) {
                out.push(p.to_owned())
            }
        }
    }
}
fn link_diff(a: &Value, b: &Value) -> Res<Value> {
    if a["entered_noon"].is_null() || b["entered_noon"].is_null() {
        return Ok(Value::Null);
    }
    let x = a["entered_noon"].as_array().ok_or("link entries")?;
    let y = b["entered_noon"].as_array().ok_or("link entries")?;
    let total = y.iter().try_fold(0., |a, v| {
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(a + n(v)?)
    })?;
    let (mut s, mut max, mut count) = (0., 0.0_f64, 0usize);
    if x.is_empty() || y.is_empty() {
        return Err("empty historical link entries".into());
    }
    for (p, q) in x.iter().zip(y) {
        let p = n(p)?;
        let q = n(q)?;
        let d = (p - q).abs();
        s += d;
        max = max.max(d);
        if q >= 50. && d > 0.05 * q {
            count += 1;
        }
    }
    Ok(
        json!({"l1_over_total":if total!=0.{Some(s/total)}else{None},"max_abs":max,"cells_ge50_off_by_gt5pct":count}),
    )
}
fn curve(a: &Value, b: &Value, total: f64) -> Res<f64> {
    if total <= 0. {
        return Err("invalid completion curve denominator".into());
    }
    let mut hb = BTreeMap::new();
    for r in b["cum_hourly"].as_array().ok_or("hourly")? {
        hb.insert(r[0].as_u64().ok_or("hour key")?, n(&r[1])?);
    }
    let mut err = 0.0_f64;
    for r in a["cum_hourly"].as_array().ok_or("hourly")? {
        err = err.max(
            (n(&r[1])?
                - hb.get(&r[0].as_u64().ok_or("hour key")?)
                    .copied()
                    .unwrap_or(0.))
            .abs(),
        );
    }
    Ok(err / total)
}
fn event(ms: [&Value; 3]) -> Res<Value> {
    let total = ms[2]["offered"]
        .as_array()
        .ok_or("offered")?
        .iter()
        .try_fold(0., |a, v| {
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(a + n(v)?)
        })?;
    let mut rows = BTreeMap::new();
    let mut crit = BTreeMap::new();
    for key in OBS {
        let (a, b, c) = (n(&ms[0][key])?, n(&ms[1][key])?, n(&ms[2][key])?);
        let (e1, e2) = ((a - b).abs(), (b - c).abs());
        rows.insert(
            key,
            json!({"dt10":a,"dt5":b,"dt2.5":c,"err_10_vs_5":e1,"err_5_vs_2.5":e2,
            "observed_order":if e1>0.&&e2>0.{Some((e1/e2).log2())}else{None}}),
        );
    }
    for (i, j, k) in [(0, 1, "10_vs_5"), (1, 2, "5_vs_2.5"), (0, 2, "10_vs_2.5")] {
        let x = ms[i];
        let y = ms[j];
        let tol = (0.02 * n(&y["out_mean"])?).max(1.);
        let out = (n(&x["out_mean"])? - n(&y["out_mean"])?).abs();
        let ret = (n(&x["ret_mean"])? - n(&y["ret_mean"])?).abs();
        let f = curve(x, y, total)?;
        crit.insert(k,json!({"outward_mean_abs_err_s":out,"tolerance_s":tol,"outward_pass":out<=tol,
            "return_mean_abs_err_s":ret,"return_pass":ret<=(0.02*n(&y["ret_mean"])?).max(1.),
            "completion_curve_err_frac":f,"curve_pass":f<=0.02,"link_entries_noon":link_diff(x,y)?}));
    }
    let mut ans = json!({"observables":rows,"T04":crit,"identity":ms[0]["identity"]});
    for k in [
        "left_on_road",
        "completed",
        "stuck_end",
        "wall_s",
        "peak_rss_bytes",
    ] {
        ans[k] = json!(DT
            .into_iter()
            .enumerate()
            .map(|(i, d)| (d, ms[i][k].clone()))
            .collect::<BTreeMap<_, _>>());
    }
    Ok(ans)
}
fn key(p: &Path) -> Res<&str> {
    p.to_str().ok_or("non-UTF8 report path".into())
}
fn grid(dir: &Path, c: &str) -> [PathBuf; 3] {
    DT.map(|d| dir.join(format!("{c}_dt{d}_kw.json")))
}
pub fn run(r1: &Path, t04: &Path, g4c: &Path) -> Res<Value> {
    let mut paths = BTreeSet::new();
    for c in CITIES {
        for dir in [r1, t04] {
            let p = grid(dir, c);
            if p.iter().all(|x| x.is_file()) {
                paths.extend(p);
            }
        }
        let p = r1.join(format!("{c}_dt10_sq.json"));
        if p.is_file() {
            paths.insert(p);
        }
    }
    let ms = r1_metrics::run(&paths.into_iter().collect::<Vec<_>>())?;
    let mut legacy = BTreeMap::new();
    let mut events = BTreeMap::new();
    for c in CITIES {
        if let (Some(a), Some(b)) = (
            read(&r1.join(format!("{c}_dt10_kwlegacy.json")))?,
            read(&t04.join(format!("{c}_dt10_kw.json")))?,
        ) {
            let mut d = vec![];
            diff(&a, &b, "", &mut d);
            legacy.insert(c,json!({"equal":d.is_empty(),"differences":d.iter().take(20).collect::<Vec<_>>(),"n_differences":d.len(),"identity_new":a["model_identity"],"identity_old":b["model_identity"]}));
        }
        let mut city = json!({});
        for (lab, dir) in [("v4", r1), ("v3", t04)] {
            let p = grid(dir, c);
            if p.iter().all(|x| x.is_file()) {
                city[lab] = event([&ms[key(&p[0])?], &ms[key(&p[1])?], &ms[key(&p[2])?]])?;
            }
        }
        if city.get("v4").is_some() && city.get("v3").is_some() {
            let mut d = BTreeMap::new();
            for dt in DT {
                let mut x = BTreeMap::new();
                for k in [
                    "out_mean",
                    "road_mean",
                    "source_wait_per_car_s",
                    "stop_line_wait_per_car_s",
                ] {
                    let q = format!("dt{dt}");
                    x.insert(
                        k,
                        n(&city["v4"]["observables"][k][&q])?
                            - n(&city["v3"]["observables"][k][&q])?,
                    );
                }
                d.insert(dt, x);
            }
            city["v4_minus_v3"] = json!(d);
        }
        let p = r1.join(format!("{c}_dt10_sq.json"));
        if p.is_file() {
            let mut v = ms[key(&p)?].clone();
            let o = v.as_object_mut().ok_or("sq metrics")?;
            o.remove("cum_hourly");
            o.remove("entered_noon");
            city["sq_dt10_v4"] = v;
        }
        events.insert(c, city);
    }
    let bottleneck = r1_bottleneck::run(r1, t04, g4c)?;
    let mut restart = json!({});
    if let (Some(a), Some(b)) = (
        read(&r1.join("valley_dt10_kw.json"))?,
        read(&r1.join("restart_valley_resume.json"))?,
    ) {
        let end = |v: &Value| -> Res<Value> {
            Ok(v["state_digests"]
                .as_array()
                .and_then(|r| r.last())
                .ok_or("final state digest")?["sha256"]
                .clone())
        };
        let x = end(&a)?;
        let y = end(&b)?;
        let select = |v: &Value| {
            json!([
                "vehicles",
                "car_travel_time_s",
                "road_totals",
                "road_ledger_by_class"
            ]
            .into_iter()
            .map(|k| (k, v[k].clone()))
            .collect::<BTreeMap<_, _>>())
        };
        let mut d = vec![];
        diff(&select(&a), &select(&b), "", &mut d);
        restart = json!({"continuous_end_sha256":x,"resumed_end_sha256":y,"equal":x==y,"statistics_differences":d});
    }
    Ok(
        json!({"legacy_regression":legacy,"event_sources":events,"bottleneck":bottleneck,"restart":restart}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_diff_numeric_and_paths() {
        let a = json!({"sha256":"a","x":[1,2],"z":{"f":1,"y":0},"n":1});
        let b = json!({"sha256":"b","x":[1],"z":{"f":1.,"k":0},"n":true});
        let mut d = vec![];
        diff(&a, &b, "", &mut d);
        assert_eq!(
            d,
            vec!["/x (length 2 vs 1)", "/z/k (missing)", "/z/y (missing)"]
        );
        assert!(!py_eq(
            &json!(9007199254740993u64),
            &json!(9007199254740992.)
        ));
    }
    #[test]
    fn link_and_curve_legacy() {
        let a = json!({"entered_noon":[40.,60.],"cum_hourly":[[0,10.],[1,20.]]});
        let b = json!({"entered_noon":[50.,50.],"cum_hourly":[[0,8.],[1,22.]]});
        assert_eq!(curve(&a, &b, 100.).unwrap(), 0.02);
        assert_eq!(
            link_diff(&a, &b).unwrap(),
            json!({"l1_over_total":0.2,"max_abs":10.,"cells_ge50_off_by_gt5pct":2})
        );
    }
}
