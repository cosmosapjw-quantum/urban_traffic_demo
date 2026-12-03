//! Streaming OD accessibility summaries. Retain only ratios and origin counts.
use super::{visit_csv, Res};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
#[derive(Default)]
struct Sum {
    sum: f64,
    comp: f64,
}
impl Sum {
    fn add(&mut self, x: f64) {
        let t = self.sum + x;
        self.comp += if self.sum.abs() >= x.abs() {
            (self.sum - t) + x
        } else {
            (x - t) + self.sum
        };
        self.sum = t;
    }
    fn value(&self) -> f64 {
        self.sum + self.comp
    }
}
#[derive(Default)]
struct Bin {
    n: u64,
    ratios: Vec<f64>,
    sum: Sum,
    max: f64,
    origins: BTreeMap<u64, [u64; 2]>,
}
fn percentile(x: &mut [f64], p: f64) -> Option<f64> {
    if x.is_empty() {
        return None;
    }
    let rank = (x.len() - 1) as f64 * p;
    let i = rank.floor() as usize;
    let (_, v, rest) = x.select_nth_unstable_by(i, f64::total_cmp);
    let a = *v;
    let b = if rank.fract() == 0. {
        a
    } else {
        rest.iter().copied().min_by(f64::total_cmp).unwrap_or(a)
    };
    Some(a + (b - a) * rank.fract())
}
pub fn run(p: &Path) -> Res<Value> {
    let mut bins: BTreeMap<u64, Bin> = BTreeMap::new();
    visit_csv(
        p,
        ["t", "origin_cell", "dest_cell", "cost_s", "free_s"],
        |[t, o, d, c, f]| {
            let t: f64 = t.parse()?;
            let o: u64 = o.parse()?;
            let _: u64 = d.parse()?;
            let c: f64 = c.parse()?;
            let f: f64 = f.parse()?;
            if !t.is_finite()
                || t < 0.
                || t.fract() != 0.
                || t > u64::MAX as f64
                || !c.is_finite()
                || c < 0.
                || !f.is_finite()
                || f < 0.
            {
                return Err("invalid OD record".into());
            }
            let b = bins.entry(t as u64).or_default();
            b.n += 1;
            if f > 0. {
                let ratio = c / f;
                if !ratio.is_finite() {
                    return Err("nonfinite OD ratio".into());
                }
                b.sum.add(ratio);
                b.max = b.max.max(ratio);
                b.ratios.push(ratio);
            }
            let counts = b.origins.entry(o).or_default();
            counts[0] += u64::from(c <= 900.);
            counts[1] += u64::from(f <= 900.);
            Ok(())
        },
    )?;
    let mut out = BTreeMap::new();
    for (t, mut b) in bins {
        let n = b.ratios.len();
        let means = [0, 1]
            .map(|i| b.origins.values().map(|x| x[i]).sum::<u64>() as f64 / b.origins.len() as f64);
        let p95 = percentile(&mut b.ratios, 0.95);
        out.insert(t.to_string(),json!({"od_pairs":b.n,"mean_cost_over_free":(n>0).then(||b.sum.value()/n as f64),"p95_cost_over_free":p95,"max_cost_over_free":(n>0).then_some(b.max),"mean_destinations_within_15min":means[0],"mean_destinations_within_15min_free":means[1]}));
    }
    Ok(json!(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rank() {
        assert_eq!(percentile(&mut [5., 1., 3.], 0.5), Some(3.));
        assert!((percentile(&mut [5., 1., 3.], 0.95).unwrap() - 4.8).abs() < 1e-12);
        assert_eq!(percentile(&mut [], 0.95), None);
        assert_eq!(percentile(&mut [1.], 0.95), Some(1.));
    }
}
