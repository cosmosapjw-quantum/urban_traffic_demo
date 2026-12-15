//! Native counterpart to the archival Decimal mode-response oracle.
//! Same scope: the six all-observed/all-served city-day mode updates.
use super::super::{n, Result};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{fs::File, io::BufReader, path::Path};

fn load(p: &Path) -> Result<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn finite(v: &Value) -> Result<f64> {
    Ok(v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("invalid numeric field")?)
}
fn array3(v: &Value) -> Result<[f64; 3]> {
    let a = v
        .as_array()
        .filter(|x| x.len() == 3)
        .ok_or("expected three modes")?;
    Ok([finite(&a[0])?, finite(&a[1])?, finite(&a[2])?])
}
fn task(root: &Path, city: &str, step: usize) -> Result<Value> {
    let case = root.join(city);
    let adaptive = case.join("adaptive");
    let arm = if adaptive.is_dir() {
        adaptive
    } else {
        case.clone()
    };
    let prev = if step == 1 {
        case.join("base-access.json")
    } else {
        arm.join("day_1-access.json")
    };
    let a = load(&prev)?;
    let report = load(&arm.join(format!("choice_{step}/update.json")))?;
    let p = &report["policy"];
    if p["physically_available"] != json!([true, true, true])
        || p["relaxation"].as_f64() != Some(0.5)
    {
        return Err("audit supports all-available half-relaxation mode trials only".into());
    }
    let prior = array3(&p["previous_shares"])?;
    let next = array3(&p["next_shares"])?;
    let reported = array3(&p["observed_cost_s"])?;
    let theta = finite(&p["theta_s"])?;
    let fail = finite(&p["failure_cost_s"])?;
    if theta <= 0.
        || fail <= 0.
        || prior.iter().chain(&next).any(|&x| !(0. ..=1.).contains(&x))
        || (prior.iter().sum::<f64>() - 1.).abs() > 1e-12
        || (next.iter().sum::<f64>() - 1.).abs() > 1e-12
    {
        return Err("invalid audit policy".into());
    }
    let mut costs = [0.; 3];
    let mut weights = [0.; 3];
    let groups: [&[&str]; 3] = [&["car"], &["transit"], &["walk", "bike"]];
    for (i, names) in groups.iter().enumerate() {
        let (mut r, mut c, mut s) = (0u64, 0u64, 0.);
        for name in *names {
            let hrs = a["full"]["requests_by_release_hour"][name]
                .as_array()
                .filter(|x| x.len() == 24)
                .ok_or("missing hourly census")?;
            for v in hrs {
                r = r.checked_add(n(v)?).ok_or("request overflow")?;
            }
            let m = &a["realized"]["outward_by_mode"][name];
            let count = n(&m["persons"])?;
            c = c.checked_add(count).ok_or("completion overflow")?;
            let mean = if count == 0 && m["mean_door_to_door_s"].is_null() {
                0.
            } else {
                finite(&m["mean_door_to_door_s"])?
            };
            if !(0. ..=fail).contains(&mean) {
                return Err("invalid mean".into());
            }
            s += count as f64 * mean;
        }
        if r == 0 || c > r {
            return Err("unobserved/invalid modal ledger".into());
        }
        costs[i] = (s + (r - c) as f64 * fail) / r as f64;
        if (costs[i] - reported[i]).abs() > 1e-10 {
            return Err("mode cost mismatch".into());
        }
        weights[i] = prior[i] * (-costs[i] / theta).exp();
    }
    let z = weights.iter().sum::<f64>();
    if !(z > 0. && z.is_finite()) {
        return Err("invalid mode normalization".into());
    }
    let error =
        std::array::from_fn::<_, 3, _>(|i| ((prior[i] + weights[i] / z) / 2. - next[i]).abs());
    if error.iter().any(|e| *e > 1e-14) {
        return Err("mode response mismatch".into());
    }
    Ok(
        json!({"city":city,"step":step,"costs":costs,"max_cost_error":(0..3).map(|i|(costs[i]-reported[i]).abs()).fold(0.,f64::max),"max_share_error":error.into_iter().fold(0.,f64::max),"shares_compared":3}),
    )
}
pub(in super::super) fn run(root: &Path) -> Result<()> {
    let jobs: Vec<_> = ["valley", "river", "coastal"]
        .into_iter()
        .flat_map(|city| [(city, 1), (city, 2)])
        .collect();
    // Indexed independent tasks; fixed local summation order, stable output order.
    let rows: Vec<_> = jobs
        .par_iter()
        .map(|&(c, s)| task(root, c, s).map_err(|e| format!("{c}/{s}: {e}")))
        .collect();
    let rows: Vec<Value> = rows.into_iter().collect::<std::result::Result<_, _>>()?;
    let peak = rows
        .iter()
        .map(|r| r["max_share_error"].as_f64().unwrap_or(f64::INFINITY))
        .fold(0., f64::max);
    println!(
        "{}",
        json!({"arithmetic":"binary64","shares_compared":18,"max_absolute_error":peak,"rows":rows})
    );
    Ok(())
}
