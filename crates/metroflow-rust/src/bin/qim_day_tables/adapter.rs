use super::{read, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Deserialize)]
struct Access {
    full: Full,
    realized: Realized,
    snapshots: Vec<Snapshot>,
}
#[derive(Deserialize)]
struct Full {
    rows: Vec<Origin>,
}
#[derive(Deserialize)]
struct Origin {
    block: String,
    #[serde(default)]
    no_observation: bool,
    median_full_s: Option<f64>,
    conditional_mean_s: Option<f64>,
    completion_probability: Option<f64>,
    impedance_mean: Option<f64>,
}
#[derive(Deserialize)]
struct Realized {
    d08_rows: Vec<Survivors>,
}
#[derive(Deserialize)]
struct Survivors {
    block: String,
    mean_s: f64,
}
#[derive(Deserialize)]
struct Snapshot {
    t: f64,
    blocks: Vec<Expected>,
}
#[derive(Deserialize)]
struct Expected {
    block: String,
    composite: [f64; 3],
}

fn unique<T>(rows: impl IntoIterator<Item = (String, T)>) -> Result<BTreeMap<String, T>> {
    let mut map = BTreeMap::new();
    for (key, value) in rows {
        if map.insert(key.clone(), value).is_some() {
            return Err(format!("duplicate block {key}").into());
        }
    }
    Ok(map)
}

fn ranks(values: &[f64]) -> Vec<f64> {
    let mut indices: Vec<_> = (0..values.len()).collect();
    indices.sort_by(|&i, &j| values[i].total_cmp(&values[j]));
    let mut ranks = vec![0.0; values.len()];
    let mut i = 0;
    while i < indices.len() {
        let mut j = i + 1;
        while j < indices.len() && values[indices[i]] == values[indices[j]] {
            j += 1;
        }
        let rank = (i + j - 1) as f64 / 2.0;
        for &idx in &indices[i..j] {
            ranks[idx] = rank;
        }
        i = j;
    }
    ranks
}

fn spearman(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() < 2 {
        return None;
    }
    let center = (a.len() - 1) as f64 / 2.0;
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for (x, y) in ranks(a).into_iter().zip(ranks(b)) {
        let (dx, dy) = (x - center, y - center);
        xx += dx * dx;
        yy += dy * dy;
        xy += dx * dy;
    }
    let den = (xx * yy).sqrt();
    (den > 0.0).then(|| xy / den)
}

fn top(values: &[f64]) -> BTreeSet<usize> {
    let mut ids: Vec<_> = (0..values.len()).collect();
    // Historical secondary key is descending lexical block ID: ids index sorted block names.
    ids.sort_by(|&i, &j| values[j].partial_cmp(&values[i]).unwrap().then(j.cmp(&i)));
    ids.into_iter().take(10).collect()
}

fn range(values: &[f64]) -> [Option<f64>; 2] {
    [
        values.iter().copied().reduce(f64::min),
        values.iter().copied().reduce(f64::max),
    ]
}

pub(super) fn compare(p: &Path) -> Result<Value> {
    let a: Access = read(p)?;
    let expected = a
        .snapshots
        .into_iter()
        .find(|s| (s.t - 28800.0).abs() < 1e-6)
        .ok_or("missing 08:00 accessibility snapshot")?;
    let ex = unique(
        expected
            .blocks
            .into_iter()
            .map(|r| (r.block, r.composite[2])),
    )?;
    let d08 = unique(a.realized.d08_rows.into_iter().map(|r| (r.block, r.mean_s)))?;
    let all = unique(a.full.rows.into_iter().map(|r| (r.block.clone(), r)))?;
    let mut blocks = Vec::new();
    let (mut survivors, mut probability, mut impedance, mut expected) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut legacy_only, mut full_only) = (Vec::new(), Vec::new());
    let (mut nleg, mut nfull) = (0, 0);
    for (id, row) in &all {
        if row.no_observation {
            continue;
        }
        let (Some(&mean), Some(&score)) = (d08.get(id), ex.get(id)) else {
            continue;
        };
        let legacy = mean <= 1800.0;
        let full = row.median_full_s.is_some_and(|x| x <= 1800.0);
        nleg += usize::from(legacy);
        nfull += usize::from(full);
        if legacy && !full {
            legacy_only.push(id);
        }
        if full && !legacy {
            full_only.push(id);
        }
        blocks.push(row);
        expected.push(score);
        survivors.push(
            row.conditional_mean_s
                .ok_or("missing survivor mean on shared support")?,
        );
        probability.push(
            row.completion_probability
                .ok_or("missing completion probability")?,
        );
        impedance.push(row.impedance_mean.ok_or("missing impedance mean")?);
    }
    let mut lowest: Vec<_> = (0..blocks.len()).collect();
    lowest.sort_by(|&i, &j| probability[i].partial_cmp(&probability[j]).unwrap());
    let rows: Vec<_> = lowest
        .into_iter()
        .take(10)
        .map(|i| {
            let b = blocks[i];
            json!([
                b.block,
                format!("{:.3}", probability[i]).parse::<f64>().unwrap(),
                survivors[i].round_ties_even() as i64,
                b.median_full_s.map(|x| x.round_ties_even() as i64)
            ])
        })
        .collect();
    Ok(
        json!({"access":p,"blocks":blocks.len(), "eligible_legacy":nleg,"eligible_full":nfull,
        "legacy_only":legacy_only,"full_only":full_only,
        "spearman_expected_vs_realized_impedance":spearman(&expected,&impedance),
        "spearman_survivor_mean_vs_completion":spearman(&survivors,&probability),
        "top10_overlap_expected_vs_realized":top(&expected).intersection(&top(&impedance)).count(),
        "completion_probability_range":range(&probability),"survivor_mean_range_s":range(&survivors),
        "lowest_completion_blocks":rows}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tied_ranks_and_undefined_correlation() {
        assert_eq!(
            ranks(&[2.0, 1.0, 1.0, -0.0, 0.0]),
            [4.0, 2.5, 2.5, 0.5, 0.5]
        );
        assert_eq!(spearman(&[1.0, 1.0], &[2.0, 3.0]), None);
        assert_eq!(spearman(&[1.0, 1.0, 2.0], &[4.0, 4.0, 3.0]), Some(-1.0));
    }
}
