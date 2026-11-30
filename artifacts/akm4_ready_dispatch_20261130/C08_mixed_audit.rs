use serde_json::{json, Value};
use std::fs;
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let v: Vec<Value> = a[1..]
        .iter()
        .map(|p| serde_json::from_slice(&fs::read(p).unwrap()).unwrap())
        .collect();
    let (f, g) = (&v[0], &v[1]);
    for k in [
        "background_sha",
        "background_runs",
        "background_car_cohorts",
        "census",
    ] {
        assert_eq!(f[k], g[k]);
    }
    for k in [
        "car",
        "cargo_g",
        "completed_leg_q",
        "selected_leg_q",
        "source_bus_q",
        "planned_added_run_distance_m",
    ] {
        assert_eq!(f["summary"][k], g["summary"][k]);
    }
    let x = f["bus_owners"].as_array().unwrap();
    let y = g["bus_owners"].as_array().unwrap();
    assert_eq!(x.len(), y.len());
    let mut q = 0u64;
    let mut t = [0u128; 2];
    let mut max_worse = 0i64;
    let mut max_gain = 0i64;
    let mut legs = 0;
    for (a, b) in x.iter().zip(y) {
        for k in ["id", "q", "releases"] {
            assert_eq!(a[k], b[k]);
        }
        let w = n(&a["q"]);
        let r = a["releases"].as_array().unwrap();
        let z = a["completed"].as_array().unwrap();
        let u = b["completed"].as_array().unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(z.len(), 2);
        assert_eq!(u.len(), 2);
        for k in 0..2 {
            let c = n(&z[k]);
            let d = n(&u[k]);
            let rel = n(&r[k]);
            assert!(c >= rel && d >= rel);
            q += w;
            legs += 1;
            t[0] += (c - rel) as u128 * w as u128;
            t[1] += (d - rel) as u128 * w as u128;
            max_worse = max_worse.max(d as i64 - c as i64);
            max_gain = max_gain.max(c as i64 - d as i64);
        }
    }
    assert_eq!(q, n(&f["summary"]["completed_leg_q"]));
    println!(
        "{}",
        json!({"background_sha":f["background_sha"],"owner_cohorts":x.len(),"matched_legs":legs,"matched_q":q,"matched_elapsed_s":t.map(|t|t as f64/q as f64/32.),"max_worse_s":max_worse as f64/32.,"max_gain_s":max_gain as f64/32.,"fixed_car_q":f["summary"]["car"]["completed_leg_q"],"causal_car_q":g["summary"]["car"]["completed_leg_q"],"cargo_g":f["summary"]["cargo_g"]["delivered"]})
    );
}
