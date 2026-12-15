//! Bounded lagged outward departure-time choice; physical stocks and OD masses are fixed.
pub(super) mod mode_audit;
use super::{n, Result, H};
use serde_json::{json, Value};
use std::collections::BTreeSet;

type Window = [f64; 3];
type Hours = [[f64; 3]; 24];
const HOUR: f64 = 3600.;
const ALPHA: f64 = 0.5;

fn index(v: &Value) -> Result<usize> {
    Ok(usize::try_from(
        v.as_u64().ok_or("invalid profile/label index")?,
    )?)
}

fn validated_hours(v: &Value) -> Result<Hours> {
    let rows = v
        .as_array()
        .filter(|r| r.len() == 24)
        .ok_or("expected 24 hourly rows")?;
    let mut result = [[0.; 3]; 24];
    for (h, row) in rows.iter().enumerate() {
        let r = row
            .as_array()
            .filter(|r| r.len() == 3)
            .ok_or("invalid hourly triple")?;
        let a = n(&r[0])? as f64;
        let b = n(&r[1])? as f64;
        let s = r[2].as_f64().ok_or("invalid completed cost sum")?;
        if b > a || !s.is_finite() || s < 0. || s > b * H {
            return Err("invalid time-choice person ledger".into());
        }
        result[h] = [a, b, s];
    }
    Ok(result)
}

fn update_profile(
    windows: &[Window],
    hours: &Hours,
    theta: f64,
) -> Result<(Vec<Window>, f64, f64)> {
    if !theta.is_finite() || theta <= 0. || windows.is_empty() {
        return Err("invalid choice temperature or profile".into());
    }
    let mut segments = Vec::new();
    let mut support = [false; 24];
    let mut total = 0.;
    let mut ordered = windows.to_vec();
    ordered.sort_by(|a, b| a[0].total_cmp(&b[0]));
    if ordered.windows(2).any(|w| w[0][1] > w[1][0]) {
        return Err("overlapping departure windows".into());
    }
    for &[a, b, p] in windows {
        if !a.is_finite()
            || !b.is_finite()
            || a < 0.
            || b > H
            || a >= b
            || !p.is_finite()
            || p <= 0.
        {
            return Err("invalid departure window".into());
        }
        total += p;
        for (h, flag) in support.iter_mut().enumerate() {
            let x = a.max(h as f64 * HOUR);
            let y = b.min((h + 1) as f64 * HOUR);
            if y > x {
                *flag = true;
                let mass = p * ((y - x) / (b - a));
                if mass <= 0. || !mass.is_finite() {
                    return Err("partition underflow".into());
                }
                segments.push(([x, y, mass], h));
            }
        }
    }
    if (total - 1.).abs() > 1e-12 || (0..24).any(|h| hours[h][0] > 0. && !support[h]) {
        return Err("profile normalization or observed support mismatch".into());
    }
    let costs: [Option<f64>; 24] = hours.map(|[r, n, s]| (r > 0.).then(|| (s + (r - n) * H) / r));
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut mass = 0.;
    for (w, h) in &segments {
        if let Some(c) = costs[*h] {
            min = min.min(c);
            max = max.max(c);
            mass += w[2];
        }
    }
    if mass == 0. || min == max {
        return Ok((windows.to_vec(), 0., mass));
    }
    // Cache the Boltzmann factor once per observed hour (at most 24 exponentials).
    let factors = costs.map(|c| c.map(|v| (-(v - min) / theta).exp()));
    let z: f64 = segments
        .iter()
        .filter_map(|(w, h)| factors[*h].map(|f| w[2] * f))
        .sum();
    if !(z > 0. && z.is_finite()) {
        return Err("invalid logit normalization".into());
    }
    let mut tv = 0.;
    let mut next = Vec::with_capacity(segments.len());
    for (mut w, h) in segments {
        if let Some(f) = factors[h] {
            let q = (1. - ALPHA) * w[2] + ALPHA * mass * (w[2] * f / z);
            if !(q > 0. && q.is_finite()) {
                return Err("choice share underflow".into());
            }
            tv += (q - w[2]).abs() / 2.;
            w[2] = q;
        }
        next.push(w);
    }
    if (next.iter().map(|w| w[2]).sum::<f64>() - 1.).abs() > 1e-12 || tv > ALPHA * mass + 1e-12 {
        return Err("departure mass or TV residual".into());
    }
    Ok((next, tv, mass))
}

pub(super) fn revise(
    cal: &mut Value,
    ledger: &Value,
    hour_by_mode: &Value,
    theta: f64,
    expected_r: u64,
    expected_n: u64,
    expected_s: f64,
) -> Result<Value> {
    if !(theta.is_finite() && theta > 0.) {
        return Err("invalid theta".into());
    }
    let ledger = ledger.as_object().ok_or("missing time-choice observer")?;
    let mut hourly = [0.; 24];
    let mut totals = [0.; 2];
    let mut cost_total = 0.;
    for v in ledger.values() {
        for (h, [r, n, s]) in validated_hours(v)?.into_iter().enumerate() {
            cost_total += s;
            hourly[h] += r;
            totals[0] += r;
            totals[1] += n;
        }
    }
    if totals != [expected_r as f64, expected_n as f64] {
        return Err("time ledger total mismatch".into());
    }
    // Modal mean reconstruction and purpose sums use different addition order.
    if !expected_s.is_finite()
        || expected_s < 0.
        || (cost_total - expected_s).abs() > 1e-9 * expected_s.max(1.)
    {
        return Err("purpose/hour completed cost sum differs from modal census".into());
    }
    let mut mode_hourly = [0.; 24];
    for k in ["car", "intrazonal", "transit", "walk", "bike"] {
        let rows = hour_by_mode[k]
            .as_array()
            .filter(|r| r.len() == 24)
            .ok_or("missing modal hours")?;
        for (h, v) in rows.iter().enumerate() {
            mode_hourly[h] += n(v)? as f64;
        }
    }
    if hourly != mode_hourly {
        return Err("purpose/hour census differs from modal census".into());
    }
    let labels = cal["labels"].as_array().ok_or("calendar labels")?.clone();
    let targets = cal["targets"].as_array().ok_or("calendar targets")?.clone();
    let mut profiles: Vec<Vec<Window>> = serde_json::from_value(cal["profiles"].clone())?;
    let mut revised = targets;
    let mut keys = BTreeSet::new();
    let mut details = Vec::new();
    for target in &mut revised {
        let row = target
            .as_array_mut()
            .filter(|r| r.len() == 7)
            .ok_or("invalid target tuple")?;
        let g = labels
            .get(index(&row[0])?)
            .and_then(Value::as_str)
            .ok_or("purpose label")?;
        if !keys.insert(g.to_owned()) {
            return Err("duplicate target purpose".into());
        }
        if row[5].as_bool() != Some(false) {
            return Err("external purpose not supported in choice".into());
        }
        let amount = row[3]
            .as_f64()
            .filter(|x| x.is_finite() && *x >= 0.)
            .ok_or("invalid purpose total")?;
        let hours = match ledger.get(g) {
            Some(v) => validated_hours(v)?,
            None if amount == 0. => [[0.; 3]; 24],
            None => return Err(format!("missing purpose {g}").into()),
        };
        let old_id = index(&row[1])?;
        let old = profiles
            .get(old_id)
            .ok_or("invalid outward profile")?
            .clone();
        let (new, tv, mass) = update_profile(&old, &hours, theta)?;
        let new_id = if let Some(i) = profiles.iter().position(|p| p == &new) {
            i
        } else {
            profiles.push(new.clone());
            profiles.len() - 1
        };
        row[1] = json!(new_id);
        details.push(json!({"purpose":g,"old_profile":old_id,"new_profile":new_id,"prior_windows":old,"next_windows":new,"tv":tv,"measured_mass":mass,"hours":hours}));
    }
    for (g, v) in ledger {
        if !keys.contains(g) && validated_hours(v)?.iter().any(|r| r[0] != 0.) {
            return Err(format!("unregistered positive purpose {g}").into());
        }
    }
    cal["profiles"] = json!(profiles);
    cal["targets"] = json!(revised);
    Ok(
        json!({"model":"qim_lagged_purpose_hour_logit_v1","theta_s":theta,"relaxation":ALPHA,"failure_cost_s":H,"purposes":details,"requested":expected_r,"completed":expected_n}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partition_and_weighted_logit() {
        let mut h = [[0.; 3]; 24];
        h[0] = [1., 1., 0.];
        h[1] = [1., 1., 3f64.ln() * 1000.];
        let (p, tv, m) = update_profile(&[[0., 7200., 1.]], &h, 1000.).unwrap();
        assert_eq!(p.len(), 2);
        assert!((p[0][2] - 0.625).abs() < 1e-14);
        assert!((p[1][2] - 0.375).abs() < 1e-14);
        assert!((tv - 0.125).abs() < 1e-14);
        assert_eq!(m, 1.);
    }
    #[test]
    fn unobserved_and_equal_cost_frozen() {
        let p = [[0., 10800., 1.]];
        let mut h = [[0.; 3]; 24];
        h[0] = [1., 1., 100.];
        h[1] = [1., 1., 100.];
        assert_eq!(update_profile(&p, &h, 1.).unwrap().0, p);
        h[1] = [1., 0., 0.];
        let (out, _, _) = update_profile(&p, &h, 1.).unwrap();
        assert_eq!(out[2][2], 1. / 3.);
        assert!(out[1][2] >= 1. / 6.);
        h[3] = [1., 1., 0.];
        assert!(update_profile(&p, &h, 1.).is_err());
    }
    #[test]
    fn rejects_inconsistent_ledger() {
        let mut rows = vec![json!([0, 0, 0]); 24];
        rows[0] = json!([1, 2, 0]);
        assert!(validated_hours(&json!(rows)).is_err());
        rows[0] = json!([1, 0, 1]);
        assert!(validated_hours(&json!(rows)).is_err());
    }
}
