//! Joint preparation checks; one complete prior day supplies all three factors.
mod certificate;
use super::{n, Result, H};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn compare(before: &Value, after: &Value) -> Result<Value> {
    certificate::compare(before, after)
}
#[derive(Clone, Copy, Default)]
struct Sum {
    r: u64,
    n: u64,
    s: f64,
}
impl Sum {
    fn add(&mut self, r: u64, done: u64, cost: f64) -> Result<()> {
        if done > r || !cost.is_finite() || cost < 0. || cost > done as f64 * H {
            return Err("invalid joint observation triple".into());
        }
        self.r = self.r.checked_add(r).ok_or("joint requested overflow")?;
        self.n = self.n.checked_add(done).ok_or("joint completed overflow")?;
        self.s += cost;
        if !self.s.is_finite() {
            return Err("joint cost overflow".into());
        }
        Ok(())
    }
}
pub(super) fn validate_purposes(hours: &Value, od: &Value) -> Result<Value> {
    let mut h = BTreeMap::<String, Sum>::new();
    for (purpose, value) in hours.as_object().ok_or("joint hours missing")? {
        let rows = value
            .as_array()
            .filter(|x| x.len() == 24)
            .ok_or("joint hours need 24 rows")?;
        let mut s = Sum::default();
        for row in rows {
            let t = row
                .as_array()
                .filter(|x| x.len() == 3)
                .ok_or("joint hourly triple")?;
            s.add(
                n(&t[0])?,
                n(&t[1])?,
                t[2].as_f64().ok_or("joint hourly cost")?,
            )?;
        }
        h.insert(purpose.clone(), s);
    }
    let mut d = BTreeMap::<String, Sum>::new();
    let mut seen = BTreeSet::new();
    for row in od.as_array().ok_or("joint OD missing")? {
        let t = row
            .as_array()
            .filter(|x| x.len() == 6)
            .ok_or("joint OD tuple")?;
        let key = (
            t[0].as_str().ok_or("joint origin")?,
            t[1].as_str().ok_or("joint destination")?,
            t[2].as_str().ok_or("joint purpose")?,
        );
        if !seen.insert(key) {
            return Err("joint duplicate OD observation".into());
        }
        let r = n(&t[3])?;
        if r == 0 {
            return Err("joint OD row must be observed".into());
        }
        d.entry(key.2.to_owned()).or_default().add(
            r,
            n(&t[4])?,
            t[5].as_f64().ok_or("joint OD cost")?,
        )?;
    }
    let keys: BTreeSet<_> = h.keys().chain(d.keys()).cloned().collect();
    let mut out = Vec::new();
    for key in keys {
        let a = h.get(&key).copied().unwrap_or_default();
        let b = d.get(&key).copied().unwrap_or_default();
        if a.r != b.r || a.n != b.n || (a.s - b.s).abs() > 1e-9 * a.s.abs().max(b.s.abs()).max(1.) {
            return Err(format!("joint purpose OD/hour mismatch for {key}").into());
        }
        out.push(json!({"purpose":key,"requested":a.r,"completed":a.n,"hour_cost_sum_s":a.s,"od_cost_sum_s":b.s}));
    }
    Ok(json!(out))
}
pub(super) fn validate_fates(t: &Value) -> Result<()> {
    let requested = n(&t["requested"])?;
    let mut sum = 0u64;
    for k in ["completed", "unreachable", "unfinished", "unsupported"] {
        sum = sum.checked_add(n(&t[k])?).ok_or("joint fate overflow")?;
    }
    if sum != requested || n(&t["stranded"])? > n(&t["unfinished"])? || n(&t["unsupported"])? != 0 {
        return Err("joint complete request fate closure failed".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_purpose_detects_balanced_global_substitution() {
        let mut a = vec![json!([0, 0, 0]); 24];
        a[8] = json!([2, 1, 10]);
        let mut b = vec![json!([0, 0, 0]); 24];
        b[8] = json!([1, 1, 20]);
        let h = json!({"a":a,"b":b});
        let good = json!([["o", "d", "a", 2, 1, 10], ["o", "d", "b", 1, 1, 20]]);
        assert!(validate_purposes(&h, &good).is_ok());
        let swapped = json!([["o", "d", "a", 1, 1, 20], ["o", "d", "b", 2, 1, 10]]);
        assert!(validate_purposes(&h, &swapped).is_err());
        let dup = json!([["o", "d", "a", 2, 1, 10], ["o", "d", "a", 2, 1, 10]]);
        assert!(validate_purposes(&h, &dup).is_err());
    }
    #[test]
    fn fate_closure_is_not_just_completed_count() {
        let mut t = json!({"requested":5,"completed":3,"unreachable":1,"unfinished":1,"unsupported":0,"stranded":1});
        assert!(validate_fates(&t).is_ok());
        t["stranded"] = json!(2);
        assert!(validate_fates(&t).is_err());
        t["stranded"] = json!(1);
        t["requested"] = json!(6);
        assert!(validate_fates(&t).is_err());
    }
}
