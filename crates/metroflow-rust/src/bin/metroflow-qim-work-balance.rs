//! Q03 candidate: minimal-L1 correction of continuous work destination assignment.
//! The physical stocks and every non-work choice are unchanged.
use _metroflow_rust::qim_mm_prepare::verify_identity;
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Home = (u32, f64, u32);
type Target = (u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>);
type Choice = (u32, u32, Vec<(u32, f64)>);
type Sparse = BTreeMap<usize, f64>;
const MODEL: &str = "qim_sparse_work_capacity_l1_v1";

fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn read(p: &str) -> Result<(Value, String)> {
    let b = fs::read(p)?;
    Ok((serde_json::from_slice(&b)?, sha(&b)))
}
fn seal(v: &mut Value, key: &str) -> Result<String> {
    v[key] = json!("");
    let id = sha(&serde_json::to_vec(v)?);
    v[key] = json!(id);
    Ok(id)
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("missing {key}").into())
}
fn rel_ok(a: f64, b: f64, scale: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-12 * scale
}
fn block(labels: &[Value], id: u32) -> Result<&str> {
    labels
        .get(id as usize)
        .and_then(|v| v["block_id"].as_str())
        .filter(|v| !v.is_empty())
        .ok_or("unknown block label".into())
}
struct Input {
    homes: Vec<Home>,
    targets: Vec<Target>,
    work: usize,
    choices: Vec<Choice>,
    pop: f64,
    census: Value,
}
fn parse(cal: &Value) -> Result<Input> {
    let raw_labels: Vec<String> = serde_json::from_value(cal["labels"].clone())?;
    let labels: Vec<Value> = raw_labels
        .iter()
        .map(|s| serde_json::from_str(s))
        .collect::<std::result::Result<_, _>>()?;
    let mut homes: Vec<Home> = serde_json::from_value(cal["homes"].clone())?;
    let targets: Vec<Target> = serde_json::from_value(cal["targets"].clone())?;
    let choices: Vec<Choice> = match cal.get("destination_choice") {
        Some(v) => serde_json::from_value(v.clone())?,
        None => Vec::new(),
    };
    let pop = cal["config"][0].as_f64().ok_or("population")?;
    if !pop.is_finite() || pop <= 0. || homes.is_empty() {
        return Err("invalid population".into());
    }
    homes.sort_unstable_by_key(|h| h.0);
    let mut home_blocks = BTreeSet::new();
    let mut home_ids = BTreeSet::new();
    for h in &homes {
        if !h.1.is_finite()
            || h.1 <= 0.
            || !home_blocks.insert(block(&labels, h.0)?)
            || !home_ids.insert(h.0)
        {
            return Err("invalid or duplicate positive home".into());
        }
    }
    if !rel_ok(homes.iter().map(|h| h.1).sum(), pop, pop) {
        return Err("home mass differs".into());
    }
    let mut work = None;
    let mut purpose_names = BTreeSet::new();
    let mut stocks = BTreeMap::new();
    let mut census = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        let name = labels
            .get(t.0 as usize)
            .and_then(Value::as_str)
            .ok_or("unknown purpose")?;
        if !purpose_names.insert(name)
            || t.5
            || !t.3.is_finite()
            || t.3 < 0.
            || !t.4.is_finite()
            || t.4 <= 0.
        {
            return Err("invalid purpose or external target".into());
        }
        if name == "work" {
            work = Some(i);
        }
        let mut seen = BTreeSet::new();
        let mut stock = BTreeMap::new();
        for &(id, w) in &t.6 {
            if !w.is_finite()
                || w < 0.
                || !seen.insert(block(&labels, id)?)
                || stock.insert(id, w).is_some()
            {
                return Err("invalid stock support".into());
            }
        }
        if !rel_ok(t.6.iter().map(|v| v.1).sum(), t.4, t.4) || stocks.insert(t.0, stock).is_some() {
            return Err("stock sum or purpose identity mismatch".into());
        }
        census.push(json!([name, t.6.len(), t.4, t.3]));
    }
    let mut seen_rows = BTreeSet::new();
    for (h, g, ds) in &choices {
        if !home_ids.contains(h) || !seen_rows.insert((*h, *g)) || ds.is_empty() {
            return Err("invalid choice row".into());
        }
        let stock = stocks.get(g).ok_or("unknown choice purpose")?;
        let mut seen = BTreeSet::new();
        let (mut old, mut new) = (0., 0.);
        for &(id, w) in ds {
            let s = *stock.get(&id).ok_or("unknown choice destination")?;
            if s <= 0. || !w.is_finite() || w <= 0. || !seen.insert(id) {
                return Err("invalid choice weight".into());
            }
            old += s;
            new += w;
        }
        if !rel_ok(old, new, old) {
            return Err("choice row not normalized".into());
        }
    }
    let work = work.ok_or("missing work purpose")?;
    Ok(Input {
        census: json!({"homes":homes.len(),"population":pop,"targets":census}),
        homes,
        targets,
        work,
        choices,
        pop,
    })
}

// Vectorize independent column residuals only; all sums and refill ordering remain scalar.
fn margin_parts_scalar(before: &[f64], caps: &[f64]) -> (Vec<f64>, Vec<f64>) {
    before
        .iter()
        .zip(caps)
        .map(|(&b, &c)| ((b - c).max(0.), (c - b).max(0.)))
        .unzip()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn margin_parts_avx(before: &[f64], caps: &[f64]) -> (Vec<f64>, Vec<f64>) {
    use std::arch::x86_64::*;
    let mut excess = vec![0.; before.len()];
    let mut slack = vec![0.; before.len()];
    let zero = _mm256_setzero_pd();
    let n = before.len() / 4 * 4;
    // The caller checks equal lengths and finite nonnegative operands.
    // Each unaligned load/store covers exactly four in-bounds f64 values.
    for i in (0..n).step_by(4) {
        let b = _mm256_loadu_pd(before.as_ptr().add(i));
        let c = _mm256_loadu_pd(caps.as_ptr().add(i));
        _mm256_storeu_pd(
            excess.as_mut_ptr().add(i),
            _mm256_max_pd(_mm256_sub_pd(b, c), zero),
        );
        _mm256_storeu_pd(
            slack.as_mut_ptr().add(i),
            _mm256_max_pd(_mm256_sub_pd(c, b), zero),
        );
    }
    for i in n..before.len() {
        excess[i] = (before[i] - caps[i]).max(0.);
        slack[i] = (caps[i] - before[i]).max(0.);
    }
    (excess, slack)
}

fn margin_parts(before: &[f64], caps: &[f64]) -> std::result::Result<(Vec<f64>, Vec<f64>), String> {
    if before.len() != caps.len() || before.iter().chain(caps).any(|x| !x.is_finite() || *x < 0.) {
        return Err("invalid column marginal".into());
    }
    match std::env::var("METROFLOW_QIM_BALANCE_SIMD").as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("scalar") => Ok(margin_parts_scalar(before, caps)),
        Ok("avx") => {
            #[cfg(target_arch = "x86_64")]
            if std::is_x86_feature_detected!("avx") {
                // Runtime CPU feature detection; bounds and finite operands checked above.
                return Ok(unsafe { margin_parts_avx(before, caps) });
            }
            Err("AVX requested but unavailable".into())
        }
        _ => Err("METROFLOW_QIM_BALANCE_SIMD must be scalar or avx".into()),
    }
}
struct Projection {
    rows: Vec<Sparse>,
    before: Vec<f64>,
    moved: f64,
    additions: usize,
    bound: usize,
}
/// All rows are deviations from an implicit positive stock-proportional base.
/// base[j] <= caps[j]. Inputs are already validated finite and row-balanced.
fn project(
    mut rows: Vec<Sparse>,
    base: &[f64],
    caps: &[f64],
    tol: f64,
) -> std::result::Result<Projection, String> {
    if base.len() != caps.len() {
        return Err("marginal shape".into());
    }
    let n = rows.len();
    let m = caps.len();
    let mut before = base.to_vec();
    let mut positives = vec![Vec::<usize>::new(); m];
    for (i, r) in rows.iter().enumerate() {
        for (&j, &e) in r {
            if j >= m || !e.is_finite() {
                return Err("invalid sparse deviation".into());
            }
            before[j] += e;
            if e > 0. {
                positives[j].push(i);
            }
        }
    }
    let mut freed = vec![0.; n];
    let (excess, mut slack) = margin_parts(&before, caps)?;
    let moved: f64 = excess.iter().sum();
    for j in 0..m {
        let mut u = excess[j];
        if u == 0. {
            continue;
        }
        for &i in &positives[j] {
            if u <= 0. {
                break;
            }
            let e = rows[i].get_mut(&j).ok_or("positive index mismatch")?;
            let q = u.min(*e);
            *e -= q;
            u -= q;
            freed[i] += q;
        }
        if u > tol {
            return Err("insufficient positive deviations".into());
        }
    }
    let r = freed.iter().filter(|v| **v > 0.).count();
    let l = slack.iter().filter(|v| **v > 0.).count();
    let bound = if r == 0 || l == 0 { 0 } else { r + l - 1 };
    let mut j = 0;
    let mut additions = 0;
    for i in 0..n {
        while freed[i] > 0. {
            while j < m && slack[j] <= 0. {
                j += 1;
            }
            if j == m {
                break;
            }
            let q = freed[i].min(slack[j]);
            if q <= 0. {
                return Err("nonpositive refill".into());
            }
            *rows[i].entry(j).or_default() += q;
            freed[i] -= q;
            slack[j] -= q;
            additions += 1;
        }
    }
    if freed.iter().sum::<f64>() > tol || additions > bound {
        return Err("refill residual or support bound".into());
    }
    Ok(Projection {
        rows,
        before,
        moved,
        additions,
        bound,
    })
}
struct RowOut {
    choice: Choice,
    after: Vec<(usize, f64)>,
    l1: f64,
    residual: f64,
}
fn balance(inp: Input) -> Result<(Vec<Choice>, Value)> {
    let t = &inp.targets[inp.work];
    let (d, s) = (t.3, t.4);
    if !(d > 0. && d <= s) {
        return Err("work demand exceeds capacity or is zero".into());
    }
    let tol = 1e-10 * d.max(1.);
    // Keep physical target order immutable; use sorted positive IDs for deterministic refill.
    let mut dest: Vec<(u32, f64)> = t.6.iter().copied().filter(|p| p.1 > 0.).collect();
    dest.sort_unstable_by_key(|p| p.0);
    let ids: BTreeMap<_, _> = dest.iter().enumerate().map(|(i, p)| (p.0, i)).collect();
    let hs: BTreeMap<_, _> = inp
        .homes
        .iter()
        .enumerate()
        .map(|(i, h)| (h.0, i))
        .collect();
    let scales: Vec<f64> = inp.homes.iter().map(|h| d * (h.1 / inp.pop) / s).collect();
    if scales.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err("work scale underflow".into());
    }
    let mut weights = vec![Sparse::new(); inp.homes.len()];
    let mut other = Vec::new();
    for row in inp.choices {
        if row.1 != t.0 {
            other.push(row);
            continue;
        }
        let i = hs[&row.0];
        for (id, w) in row.2 {
            let j = *ids.get(&id).ok_or("unknown positive work support")?;
            if w != dest[j].1 {
                weights[i].insert(j, w);
            }
        }
    }
    let k = weights.iter().map(Sparse::len).sum::<usize>();
    let prior: Vec<Sparse> = weights
        .par_iter()
        .zip(scales.par_iter())
        .map(|(r, f)| r.iter().map(|(&j, &w)| (j, f * (w - dest[j].1))).collect())
        .collect();
    let cap: Vec<f64> = dest.iter().map(|p| p.1).collect();
    let base: Vec<f64> = cap.iter().map(|v| (d / s) * v).collect();
    let start = std::time::Instant::now();
    let projected = project(prior.clone(), &base, &cap, tol)
        .map_err(|e| format!("capacity projection: {e}"))?;
    // Revalidate serialized absolute weights, not just mathematical deviations.
    let out: Vec<std::result::Result<RowOut, String>> = projected
        .rows
        .par_iter()
        .enumerate()
        .map(|(i, row)| {
            let f = scales[i];
            let mut wout = Vec::new();
            let mut after = Vec::with_capacity(row.len());
            let (mut baseline, mut actual, mut l1) = (0., 0., 0.);
            for (&j, &e) in row {
                let stock = dest[j].1;
                let old = weights[i].get(&j).copied().unwrap_or(stock);
                let w = if prior[i].get(&j).copied().unwrap_or(0.) == e {
                    old
                } else {
                    stock + e / f
                };
                if !w.is_finite() || w <= 0. {
                    return Err("nonpositive serialized weight".into());
                }
                l1 += f * (w - old).abs();
                if w != stock {
                    wout.push((dest[j].0, w));
                    baseline += stock;
                    actual += w;
                    after.push((j, f * (w - stock)));
                }
            }
            if !rel_ok(actual, baseline, baseline) {
                return Err(format!(
                    "serialized row residual: home {} base {} actual {}",
                    inp.homes[i].0, baseline, actual
                ));
            }
            Ok(RowOut {
                choice: (inp.homes[i].0, t.0, wout),
                after,
                l1,
                residual: f * (actual - baseline).abs(),
            })
        })
        .collect();
    let mut after_col = base;
    let (mut l1, mut row_residual, mut entries) = (0., 0f64, 0usize);
    for r in out {
        let r = r?;
        l1 += r.l1;
        row_residual = row_residual.max(r.residual);
        entries += r.after.len();
        for (j, e) in r.after {
            after_col[j] += e;
        }
        if !r.choice.2.is_empty() {
            other.push(r.choice);
        }
    }
    let excess = |v: &[f64]| {
        v.iter()
            .zip(&cap)
            .map(|(b, c)| (b - c).max(0.))
            .sum::<f64>()
    };
    let max_excess = after_col
        .iter()
        .zip(&cap)
        .map(|(b, c)| (b - c).max(0.))
        .fold(0f64, f64::max);
    let total_residual = (after_col.iter().sum::<f64>() - d).abs();
    if entries > k + projected.bound
        || excess(&after_col) > tol
        || total_residual > tol
        || (l1 - 2. * projected.moved).abs() > tol
    {
        return Err(format!("serialized projection certificate failed: l1={l1}, moved={}, excess={}, residual={total_residual}, entries={entries}",projected.moved,excess(&after_col)).into());
    }
    other.sort_unstable_by_key(|r| (r.0, r.1));
    if std::env::var("METROFLOW_QIM_BALANCE_TIMING").as_deref() == Ok("1") {
        eprintln!(
            "projection_and_revalidate_s={:.9}",
            start.elapsed().as_secs_f64()
        );
    }
    let columns: Vec<Value> = dest
        .iter()
        .enumerate()
        .map(|(j, p)| json!([p.0, p.1, projected.before[j], after_col[j]]))
        .collect();
    Ok((
        other,
        json!({"model":MODEL,"scope":"continuous_daily_work_capacity_only","demand":d,"capacity":s,
       "homes":inp.homes.len(),"positive_destinations":dest.len(),"dense_cells":inp.homes.len()*dest.len(),
       "prior_overrides":k,"next_overrides":entries,"new_support_upper":k+projected.bound,
       "refill_allocations":projected.additions,"refill_bound":projected.bound,
       "before_excess_persons":excess(&projected.before),"after_excess_persons":excess(&after_col),"max_after_excess":max_excess,
       "minimum_moved_persons":projected.moved,"measured_l1_persons":l1,"max_row_residual_persons":row_residual,
       "column_total_residual_persons":total_residual,"absolute_tolerance_persons":tol,
       "frozen_cost_change_bound_person_s":86400.*projected.moved,"stock_census":inp.census,"columns":columns}),
    ))
}

#[path = "qim_work_balance/day_audit.rs"]
mod day_audit;

fn run(args: &[String]) -> Result<()> {
    match args {
        [cmd, p] if cmd == "audit-run" => {
            println!("{}", serde_json::to_string_pretty(&day_audit::audit_root(Path::new(p))?)?);
        }
        [cmd, p] if cmd == "audit" => {
            let (m, hash) = read(p)?;
            let c = parse(&m["calendar"])?;
            println!(
                "{}",
                json!({"manifest_sha256":hash,"stock_census":c.census})
            );
        }
        [cmd, p, q, out] if cmd == "balance" => {
            let (mut m, hash) = read(p)?;
            let (mut mm, mm_sha) = read(q)?;
            let old_schedule = field(&m["calendar"], "schedule_identity")?.to_owned();
            let old_static = field(&m["static"], "identity")?.to_owned();
            let city = field(&m["calendar"], "city_identity")?.to_owned();
            let old_mm = verify_identity(&mm).map_err(|e| e.to_string())?;
            if m["schema"] != "metroflow_native_declaration_v1"
                || mm["city_identity"] != city
                || m["static"]["city_identity"] != city
                || mm["manifest_static_identity"] != old_static
                || m["static"]["schedule_identity"] != old_schedule
                || seal(&mut m["calendar"], "schedule_identity")? != old_schedule
                || seal(&mut m["static"], "identity")? != old_static
            {
                return Err("manifest/sidecar identity mismatch".into());
            }
            let (choices, mut policy) = balance(parse(&m["calendar"])?)?;
            m["calendar"]["destination_choice"] = json!(choices);
            let schedule = seal(&mut m["calendar"], "schedule_identity")?;
            m["static"]["schedule_identity"] = json!(schedule);
            let static_id = seal(&mut m["static"], "identity")?;
            mm["manifest_static_identity"] = json!(static_id);
            policy["prior_manifest_sha256"] = json!(hash);
            policy["prior_sidecar_sha256"] = json!(mm_sha);
            policy["prior_schedule_identity"] = json!(old_schedule);
            policy["prior_mm_identity"] = json!(old_mm);
            mm["work_capacity_choice"] = policy.clone();
            let new_mm = seal(&mut mm, "identity")?;
            verify_identity(&mm).map_err(|e| e.to_string())?;
            let out = Path::new(out);
            fs::create_dir(out)?;
            for (name, v) in [
                ("manifest.json", m),
                ("mm.json", mm),
                (
                    "update.json",
                    json!({"policy":policy,"next_schedule_identity":schedule,"next_static_identity":static_id,"next_mm_identity":new_mm}),
                ),
            ] {
                if let Err(e) = serde_json::to_vec(&v)
                    .map_err(std::io::Error::other)
                    .and_then(|b| fs::write(out.join(name), b))
                {
                    for name in ["manifest.json", "mm.json", "update.json"] {
                        let _ = fs::remove_file(out.join(name));
                    }
                    let _ = fs::remove_dir(out);
                    return Err(e.into());
                }
            }
            println!(
                "{}",
                json!({"next_static_identity":static_id,"next_mm_identity":new_mm})
            );
        }
        _ => {
            return Err(
                "usage: metroflow-qim-work-balance audit MANIFEST | balance MANIFEST MM NEW_DIR | audit-run RAW_ROOT"
                    .into(),
            )
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    run(&std::env::args().skip(1).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scalar_avx_lane_parity() {
        let b = [0., 2., 8., 6., 5.5, 100., 0.25, 1000., 2.];
        let c = [0., 3., 2., 6., 5., 0., 10., 999., 2.];
        let reference = margin_parts_scalar(&b, &c);
        assert_eq!(reference.0, vec![0., 0., 6., 0., 0.5, 100., 0., 1., 0.]);
        assert_eq!(reference.1, vec![0., 1., 0., 0., 0., 0., 9.75, 0., 0.]);
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx") {
            let got = unsafe { margin_parts_avx(&b, &c) };
            for (x, y) in reference
                .0
                .iter()
                .chain(&reference.1)
                .zip(got.0.iter().chain(&got.1))
            {
                assert_eq!(x.to_bits(), y.to_bits());
            }
        }
        assert!(margin_parts(&[f64::NAN], &[0.]).is_err());
        assert!(margin_parts(&[1.], &[]).is_err());
    }

    #[test]
    fn exact_integer_grid() {
        let valid: Vec<Vec<f64>> = (1..5)
            .flat_map(|i| {
                (1..5).flat_map(move |j| {
                    (1..5).filter_map(move |k| {
                        (i + j + k == 6).then_some(vec![i as f64, j as f64, k as f64])
                    })
                })
            })
            .collect();
        let mut count = 0;
        for a in &valid {
            for b in &valid {
                let old = [a, b];
                let rows = old
                    .iter()
                    .map(|r| {
                        r.iter()
                            .enumerate()
                            .filter_map(|(j, w)| (*w != 2.).then_some((j, *w - 2.)))
                            .collect()
                    })
                    .collect();
                let p = project(rows, &[4.; 3], &[4.; 3], 0.).unwrap();
                let mut cols = [0.; 3];
                let mut l1 = 0.;
                for i in 0..2 {
                    let mut r = 0.;
                    for j in 0..3 {
                        let w = 2. + p.rows[i].get(&j).copied().unwrap_or(0.);
                        assert!(w > 0.);
                        cols[j] += w;
                        r += w;
                        l1 += (w - old[i][j]).abs();
                    }
                    assert_eq!(r, 6.);
                }
                assert_eq!(cols, [4.; 3]);
                assert_eq!(l1, 2. * p.moved);
                assert!(p.additions <= p.bound);
                count += 1;
            }
        }
        assert_eq!(count, 100);
    }
    #[test]
    fn slack_cap_not_saturation() {
        let rows = vec![
            BTreeMap::from([(0, 2.), (1, -2.)]),
            BTreeMap::from([(0, 2.), (1, -2.)]),
        ];
        let p = project(rows, &[6., 6.], &[8., 8.], 0.).unwrap();
        assert_eq!(p.moved, 2.);
        assert_eq!(p.rows[0][&0], 0.);
        assert_eq!(p.rows[0][&1], 0.);
        let p = project(p.rows, &[6., 6.], &[8., 8.], 0.).unwrap();
        assert_eq!(p.moved, 0.);
        assert_eq!(p.additions, 0);
    }
    #[test]
    fn invalid_deviation_and_insufficient_positive_fail() {
        assert!(project(vec![BTreeMap::from([(3, 1.)])], &[1.], &[1.], 0.).is_err());
        assert!(project(vec![BTreeMap::new()], &[2.], &[1.], 0.).is_err());
    }
}
