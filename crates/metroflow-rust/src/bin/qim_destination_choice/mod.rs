//! Lagged production-constrained origin/purpose destination weights.
//! Physical opportunity stocks remain in calendar.targets, unchanged.
use super::{n, Result, H};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type ChoiceRow = (u32, u32, Vec<(u32, f64)>);
type Target = (u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>);
const ALPHA: f64 = 0.5;

fn finite(v: &Value) -> Result<f64> {
    Ok(v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("invalid numeric value")?)
}
fn strval(v: &Value) -> Result<&str> {
    Ok(v.as_str().filter(|s| !s.is_empty()).ok_or("invalid key")?)
}
fn block(labels: &[String], idx: u32) -> Result<String> {
    let label: Value = serde_json::from_str(labels.get(idx as usize).ok_or("invalid label id")?)?;
    Ok(strval(&label["block_id"])?.to_owned())
}
fn close(a: f64, b: f64, rel: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= rel * a.abs().max(b.abs()).max(1.)
}
fn triple(r: &[Value], i: usize) -> Result<[f64; 3]> {
    let req = n(&r[i])?;
    let done = n(&r[i + 1])?;
    let s = finite(&r[i + 2])?;
    if req == 0 || done > req || s < 0. || s > done as f64 * H {
        return Err("invalid positive OD ledger".into());
    }
    Ok([req as f64, done as f64, s])
}
#[derive(Clone, Copy, Debug)]
struct Cell {
    dest: u32,
    stock: f64,
    prior: f64,
    cost: Option<f64>,
}
#[derive(Debug)]
struct Row {
    home: u32,
    purpose: u32,
    stock_sum: f64,
    demand: f64,
    cells: Vec<Cell>,
}
struct RowResult {
    row: ChoiceRow,
    tv: f64,
    moved: f64,
    decrease: f64,
    observed: usize,
    changed: usize,
    residual: f64,
}
#[derive(Clone, Copy)]
enum Blend {
    Scalar,
    Avx,
}
fn blend_backend() -> Result<Blend> {
    match std::env::var("METROFLOW_QIM_DEST_BLEND").as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("scalar") => Ok(Blend::Scalar),
        Ok("avx") => {
            #[cfg(target_arch = "x86_64")]
            if std::arch::is_x86_feature_detected!("avx") {
                return Ok(Blend::Avx);
            }
            Err("AVX destination blend requested on unsupported host".into())
        }
        _ => Err("METROFLOW_QIM_DEST_BLEND must be scalar or avx".into()),
    }
}
#[inline]
fn scalar_blend(p: f64, w: f64, mass: f64, z: f64) -> f64 {
    (1. - ALPHA) * p + ALPHA * mass * (w / z)
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn blend_avx(cells: &[Cell], weights: &mut [f64], mass: f64, z: f64) {
    use std::arch::x86_64::*;
    debug_assert_eq!(cells.len(), weights.len());
    let mut i = 0;
    let a = _mm256_set1_pd(1. - ALPHA);
    let b = _mm256_set1_pd(ALPHA * mass);
    let zz = _mm256_set1_pd(z);
    while i + 4 <= weights.len() {
        let p = _mm256_set_pd(
            cells[i + 3].prior,
            cells[i + 2].prior,
            cells[i + 1].prior,
            cells[i].prior,
        );
        // Loads/stores stay within the checked four-element chunk. No FMA or
        // reordered reduction: each lane uses precisely the scalar expression.
        let w = unsafe { _mm256_loadu_pd(weights.as_ptr().add(i)) };
        let q = _mm256_add_pd(_mm256_mul_pd(a, p), _mm256_mul_pd(b, _mm256_div_pd(w, zz)));
        unsafe {
            _mm256_storeu_pd(weights.as_mut_ptr().add(i), q);
        }
        i += 4;
    }
    for j in i..weights.len() {
        weights[j] = scalar_blend(cells[j].prior, weights[j], mass, z);
    }
}
#[cfg(test)]
fn update(row: &Row, theta: f64) -> std::result::Result<RowResult, String> {
    update_with_backend(row, theta, Blend::Scalar)
}
fn update_with_backend(
    row: &Row,
    theta: f64,
    backend: Blend,
) -> std::result::Result<RowResult, String> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut mass = 0.;
    let mut observed = 0usize;
    for c in &row.cells {
        if let Some(cost) = c.cost {
            min = min.min(cost);
            max = max.max(cost);
            mass += c.prior;
            observed += 1;
        }
    }
    // Each exponent is evaluated only once. Missing observations remain frozen.
    let mut tilted: Vec<f64> = if observed > 1 && min < max {
        row.cells
            .iter()
            .map(|c| c.cost.map_or(0., |v| c.prior * (-(v - min) / theta).exp()))
            .collect()
    } else {
        Vec::new()
    };
    let z: f64 = tilted.iter().sum();
    if !tilted.is_empty() && !(z > 0. && z.is_finite()) {
        return Err("invalid row normalization".into());
    }
    if !tilted.is_empty() && matches!(backend, Blend::Avx) {
        #[cfg(target_arch = "x86_64")]
        // Runtime feature detection is at blend_backend(), once per command.
        unsafe {
            blend_avx(&row.cells, &mut tilted, mass, z);
        }
        #[cfg(not(target_arch = "x86_64"))]
        return Err("AVX unavailable".into());
    }
    let mut out = Vec::new();
    let mut delta = 0.;
    let mut decrease = 0.;
    let mut changed = 0;
    let mut old_sum = 0.;
    let mut new_sum = 0.;
    for (i, c) in row.cells.iter().enumerate() {
        let q = if c.cost.is_some() && !tilted.is_empty() {
            match backend {
                Blend::Scalar => scalar_blend(c.prior, tilted[i], mass, z),
                Blend::Avx => tilted[i],
            }
        } else {
            c.prior
        };
        if !q.is_finite() || q <= 0. {
            return Err("nonpositive destination choice".into());
        }
        if q != c.stock {
            out.push((c.dest, q));
        }
        if q != c.prior {
            changed += 1;
        }
        delta += (q - c.prior).abs();
        decrease += (c.prior - q) * c.cost.unwrap_or(0.);
        old_sum += c.stock;
        new_sum += q;
    }
    let residual = (new_sum - old_sum).abs();
    if !close(old_sum, new_sum, 1e-12) || residual > 1e-12 * old_sum {
        return Err("destination choice row mass residual".into());
    }
    let tv = 0.5 * delta / row.stock_sum;
    if tv > ALPHA * mass / row.stock_sum + 1e-12 || decrease < -1e-8 * row.stock_sum {
        return Err("choice TV or frozen cost residual".into());
    }
    Ok(RowResult {
        row: (row.home, row.purpose, out),
        tv,
        moved: row.demand * tv,
        decrease: decrease / row.stock_sum * row.demand,
        observed,
        changed,
        residual,
    })
}

pub(super) fn revise(
    cal: &mut Value,
    ledger: &Value,
    od: &Value,
    theta: f64,
    expected_r: u64,
    expected_n: u64,
    expected_s: f64,
) -> Result<Value> {
    if !(theta > 0. && theta.is_finite()) {
        return Err("invalid destination theta".into());
    }
    let labels: Vec<String> = serde_json::from_value(cal["labels"].clone())?;
    let homes: Vec<(u32, f64, u32)> = serde_json::from_value(cal["homes"].clone())?;
    let targets: Vec<Target> = serde_json::from_value(cal["targets"].clone())?;
    let pop = finite(&cal["config"][0])?;
    if pop <= 0. {
        return Err("invalid population".into());
    }
    let mut hmap = BTreeMap::new();
    let mut hm = BTreeMap::new();
    for (id, m, _) in homes {
        if !m.is_finite()
            || m < 0.
            || hmap.insert(block(&labels, id)?, id).is_some()
            || hm.insert(id, m).is_some()
        {
            return Err("invalid duplicate home".into());
        }
    }
    if !close(hm.values().sum(), pop, 1e-12) {
        return Err("home mass mismatch".into());
    }
    let mut gmap = BTreeMap::new();
    let mut gt = BTreeMap::new();
    let mut dmap = BTreeMap::<u32, BTreeMap<String, (u32, f64)>>::new();
    let mut stock = BTreeMap::<(u32, u32), f64>::new();
    for t in targets {
        if t.5
            || !t.3.is_finite()
            || t.3 < 0.
            || !t.4.is_finite()
            || t.4 <= 0.
            || !close(t.6.iter().map(|x| x.1).sum(), t.4, 1e-12)
        {
            return Err("unsupported external or malformed target".into());
        }
        if gmap
            .insert(
                labels.get(t.0 as usize).ok_or("purpose label")?.clone(),
                t.0,
            )
            .is_some()
            || gt.insert(t.0, (t.3, t.4)).is_some()
        {
            return Err("duplicate purpose".into());
        }
        for (d, w) in t.6 {
            if !w.is_finite()
                || w < 0.
                || dmap
                    .entry(t.0)
                    .or_default()
                    .insert(block(&labels, d)?, (d, w))
                    .is_some()
                || stock.insert((t.0, d), w).is_some()
            {
                return Err("invalid destination stock".into());
            }
        }
    }
    // Canonical sparse union of the previous overrides and actually measured cells.
    let mut rows = BTreeMap::<(u32, u32), BTreeMap<u32, Cell>>::new();
    let mut prior_keys = BTreeSet::new();
    if let Some(v) = cal.get("destination_choice") {
        let prior: Vec<ChoiceRow> = serde_json::from_value(v.clone())?;
        for (h, g, ds) in prior {
            if !hm.contains_key(&h)
                || !gt.contains_key(&g)
                || ds.is_empty()
                || !prior_keys.insert((h, g))
            {
                return Err("invalid prior choice row".into());
            }
            let mut old = 0.;
            let mut new = 0.;
            let r = rows.entry((h, g)).or_default();
            for (d, w) in ds {
                let j = *stock.get(&(g, d)).ok_or("unknown prior destination")?;
                if j <= 0.
                    || !w.is_finite()
                    || w <= 0.
                    || r.insert(
                        d,
                        Cell {
                            dest: d,
                            stock: j,
                            prior: w,
                            cost: None,
                        },
                    )
                    .is_some()
                {
                    return Err("invalid prior weight".into());
                }
                old += j;
                new += w;
            }
            if !close(old, new, 1e-12) || (old - new).abs() > 1e-12 * old {
                return Err("prior choice not normalized".into());
            }
        }
    }
    let mut aggregate = BTreeMap::<(&str, &str), [f64; 3]>::new();
    let mut total = [0.; 3];
    let obs = ledger.as_array().ok_or("missing purpose OD rows")?;
    for r in obs {
        let r = r
            .as_array()
            .filter(|x| x.len() == 6)
            .ok_or("bad purpose OD row")?;
        let (o, d, g) = (strval(&r[0])?, strval(&r[1])?, strval(&r[2])?);
        let h = *hmap.get(o).ok_or("unregistered origin")?;
        let g = *gmap.get(g).ok_or("unregistered purpose")?;
        let (dest, j) = *dmap
            .get(&g)
            .and_then(|m| m.get(d))
            .ok_or("unregistered destination block")?;
        let v = triple(r, 3)?;
        if j <= 0. || gt[&g].0 <= 0. || hm[&h] <= 0. {
            return Err("observed zero-stock row".into());
        }
        let a = aggregate.entry((o, d)).or_default();
        for i in 0..3 {
            a[i] += v[i];
            total[i] += v[i];
        }
        let c = rows.entry((h, g)).or_default().entry(dest).or_insert(Cell {
            dest,
            stock: j,
            prior: j,
            cost: None,
        });
        if c.cost.is_some() {
            return Err("duplicate purpose OD row".into());
        }
        c.cost = Some((v[2] + (v[0] - v[1]) * H) / v[0]);
    }
    if total[0] != expected_r as f64
        || total[1] != expected_n as f64
        || !close(total[2], expected_s, 1e-9)
    {
        return Err("purpose OD census differs from modal totals".into());
    }
    for r in od.as_array().ok_or("missing OD census")? {
        let r = r
            .as_array()
            .filter(|x| x.len() == 8)
            .ok_or("invalid OD census row")?;
        let k = (strval(&r[0])?, strval(&r[1])?);
        let v = aggregate
            .remove(&k)
            .ok_or("missing or duplicate aggregate OD")?;
        if v[0] != n(&r[2])? as f64
            || v[1] != n(&r[3])? as f64
            || !close(v[2], finite(&r[6])?, 1e-9)
        {
            return Err("purpose OD census differs from aggregate OD".into());
        }
    }
    if !aggregate.is_empty() {
        return Err("extra OD rows".into());
    }
    let work: Vec<Row> = rows
        .into_iter()
        .map(|((home, purpose), r)| {
            let (demand, stock_sum) = gt[&purpose];
            Row {
                home,
                purpose,
                stock_sum,
                demand: demand * hm[&home] / pop,
                cells: r.into_values().collect(),
            }
        })
        .collect();
    let backend = blend_backend()?;
    let start = std::time::Instant::now();
    let results: Vec<_> = work
        .par_iter()
        .map(|r| update_with_backend(r, theta, backend))
        .collect();
    if std::env::var("METROFLOW_QIM_DEST_TIMING").as_deref() == Ok("1") {
        eprintln!(
            "destination_row_update_s={:.9}",
            start.elapsed().as_secs_f64()
        );
    }
    let mut overrides = Vec::new();
    let (mut peak_tv, mut moved, mut decrease, mut residual) = (0f64, 0., 0., 0f64);
    let (mut observed, mut changed, mut entries) = (0usize, 0usize, 0usize);
    for row in results {
        let r = row?;
        peak_tv = peak_tv.max(r.tv);
        moved += r.moved;
        decrease += r.decrease;
        residual = residual.max(r.residual);
        observed += r.observed;
        changed += r.changed;
        entries += r.row.2.len();
        if !r.row.2.is_empty() {
            overrides.push(r.row);
        }
    }
    let changed_rows = overrides.len();
    cal["destination_choice"] = json!(overrides);
    Ok(
        json!({"model":"qim_lagged_origin_purpose_destination_v1","theta_s":theta,"relaxation":ALPHA,
        "failure_cost_s":H,"requested":expected_r,"completed":expected_n,"observed_cells":observed,
        "updated_cells":changed,"override_rows":changed_rows,"override_entries":entries,
        "max_row_tv":peak_tv,"redistributed_fluid_persons":moved,"frozen_cost_decrease_person_s":decrease,
        "max_stock_weight_residual":residual}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avx_blend_matches_scalar_with_tails_and_unknowns() {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx") {
            for len in 1..65 {
                let cells = (0..len)
                    .map(|i| Cell {
                        dest: i as u32,
                        stock: 1. + i as f64,
                        prior: 1. + i as f64,
                        cost: if i % 7 == 0 {
                            None
                        } else {
                            Some(i as f64 * 123.)
                        },
                    })
                    .collect();
                let row = Row {
                    home: 1,
                    purpose: 3,
                    stock_sum: 40000.,
                    demand: 100.,
                    cells,
                };
                let a = update_with_backend(&row, 7200., Blend::Scalar).unwrap();
                let b = update_with_backend(&row, 7200., Blend::Avx).unwrap();
                assert_eq!(a.row, b.row);
                assert_eq!(a.tv.to_bits(), b.tv.to_bits());
                assert_eq!(a.decrease.to_bits(), b.decrease.to_bits());
            }
        }
    }
    #[test]
    fn conditional_logit_keeps_unknown_and_stock() {
        let r = Row {
            home: 1,
            purpose: 3,
            stock_sum: 10.,
            demand: 100.,
            cells: vec![
                Cell {
                    dest: 4,
                    stock: 2.,
                    prior: 2.,
                    cost: Some(0.),
                },
                Cell {
                    dest: 5,
                    stock: 3.,
                    prior: 3.,
                    cost: Some(1000. * 3f64.ln()),
                },
                Cell {
                    dest: 6,
                    stock: 5.,
                    prior: 5.,
                    cost: None,
                },
            ],
        };
        let x = update(&r, 1000.).unwrap();
        assert_eq!(x.row.2.len(), 2);
        assert!((x.row.2[0].1 - 8. / 3.).abs() < 1e-14);
        assert!((x.row.2[1].1 - 7. / 3.).abs() < 1e-14);
        assert!((x.moved - 100. / 15.).abs() < 1e-12);
    }
    #[test]
    fn single_measured_retains_prior_override() {
        let r = Row {
            home: 1,
            purpose: 3,
            stock_sum: 10.,
            demand: 100.,
            cells: vec![
                Cell {
                    dest: 4,
                    stock: 2.,
                    prior: 3.,
                    cost: Some(0.),
                },
                Cell {
                    dest: 5,
                    stock: 3.,
                    prior: 2.,
                    cost: None,
                },
            ],
        };
        let x = update(&r, 7200.).unwrap();
        assert_eq!(x.row.2, vec![(4, 3.), (5, 2.)]);
        assert_eq!(x.moved, 0.);
    }
}
