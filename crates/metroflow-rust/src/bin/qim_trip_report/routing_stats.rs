//! Native counterpart of the car affected/unaffected, switch and link-mask
//! statistics in tools/research/qim_analyze_routing_exp.py.
//! Only exact duration quantiles retain values; all other fields stream once.
use super::{visit_csv, Res, V};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};
const BITS: [&str; 10] = [
    "c44",
    "c50",
    "c52",
    "c54",
    "added_link",
    "c46",
    "c48",
    "bridge",
    "c42",
    "c1582",
];
fn dist(xs: &mut [f64]) -> V {
    if xs.is_empty() {
        return V::Null;
    }
    xs.sort_by(f64::total_cmp);
    // Positive durations: compensated scalar sum, fixed order.
    let mut sum = 0.;
    let mut corr = 0.;
    for &x in xs.iter() {
        let t = sum + x;
        corr += if sum.abs() >= x.abs() {
            (sum - t) + x
        } else {
            (x - t) + sum
        };
        sum = t;
    }
    let pct = |q: f64| {
        let k = (xs.len() - 1) as f64 * q;
        let f = k.floor() as usize;
        let c = (f + 1).min(xs.len() - 1);
        xs[f] + (xs[c] - xs[f]) * (k - f as f64)
    };
    json!({"n":xs.len(),"mean":(sum+corr)/xs.len() as f64,"p50":pct(0.5),
        "p90":pct(0.9),"p95":pct(0.95),"max":xs[xs.len()-1]})
}
pub(super) fn run(path: &Path) -> Res<V> {
    let mut times: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    let mut affected = 0u64;
    let mut switched = [0u64; 5];
    let mut uses = [0u64; 10];
    let mut hours = [0u64; 24];
    visit_csv(
        path,
        [
            "mode",
            "dep_switch",
            "enroute_switches",
            "release",
            "complete",
            "orig_mask",
            "final_mask",
        ],
        |[mode, dep, enr, release, complete, om, fm]| {
            if mode.parse::<u32>()? != 0 {
                return Ok(());
            }
            let dep = dep.parse::<u64>()?;
            let enr = enr.parse::<u64>()?;
            let release = release.parse::<f64>()?;
            let complete = complete.parse::<f64>()?;
            let om = om.parse::<u64>()?;
            let fm = fm.parse::<u64>()?;
            if !release.is_finite()
                || release < 0.
                || (!complete.is_nan() && (!complete.is_finite() || complete < release))
            {
                return Err("invalid car release/completion".into());
            }
            let a = om & 1 != 0;
            affected += u64::from(a);
            let any = dep != 0 || enr != 0;
            switched[0] += u64::from(any);
            switched[1] += u64::from(dep != 0);
            switched[2] += u64::from(enr != 0);
            switched[3] = switched[3]
                .checked_add(enr)
                .ok_or("switch count overflow")?;
            switched[4] += u64::from(a && any);
            for (b, n) in uses.iter_mut().enumerate() {
                *n += ((fm >> b) & 1) as u64;
            }
            if fm & (1 << 4) != 0 {
                let h = (release / 3600.).floor() as usize;
                if h < 24 {
                    hours[h] += 1;
                }
            }
            if !complete.is_nan() {
                times[usize::from(!a)].push(complete - release);
            }
            Ok(())
        },
    )?;
    let final_use: BTreeMap<_, _> = BITS.into_iter().zip(uses).collect();
    let by_hour: Vec<_> = hours
        .into_iter()
        .enumerate()
        .filter(|(_, n)| *n > 0)
        .collect();
    Ok(
        json!({"trip_time_affected":dist(&mut times[0]),"trip_time_unaffected":dist(&mut times[1]),
        "affected_trips":affected,"switched":{"trips":switched[0],"departure":switched[1],
        "en_route":switched[2],"en_route_switches":switched[3],"affected_switched":switched[4]},
        "final_use":final_use,"added_link_users_by_hour":by_hour}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorted_quantiles_and_empty() {
        let mut x = [4., 1., 3., 2.];
        let v = dist(&mut x);
        assert_eq!(v["mean"].as_f64(), Some(2.5));
        assert_eq!(v["p50"].as_f64(), Some(2.5));
        assert!((v["p95"].as_f64().unwrap() - 3.85).abs() < 1e-14);
        assert!(dist(&mut []).is_null());
    }
}
