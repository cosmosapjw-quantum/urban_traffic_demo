//! Resident-weighted policy summaries and terminal growth allocation distances.
//! Arguments: campaign parent, reference campaign, comparison campaigns. JSON on stdout.
use _metroflow_rust::qim_access_audit::count;
use _metroflow_rust::qim_luti::{spec_without_mm, Stock};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{json, Number, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path};

type R<T> = Result<T, String>;
const EXACT: u64 = 1 << 53;
#[derive(Deserialize)]
struct Config {
    case: String,
}
#[derive(Deserialize)]
struct Prior {
    city_identity: String,
    next_city_identity: String,
    access_record_sha256: String,
}
#[derive(Deserialize)]
struct State {
    schema: String,
    config: Config,
    epoch: usize,
    stocks: Vec<Stock>,
    pending: u64,
    requested_inmigrants: u64,
    city_identity: String,
    run_city_identity: String,
    manifest_static_identity: String,
    #[serde(default)]
    mm_identity: String,
    #[serde(default)]
    run_spec: String,
    chain: Vec<Prior>,
}
#[derive(Deserialize)]
struct Access {
    binding: Binding,
    full: Full,
}
#[derive(Deserialize)]
struct Binding {
    city_identity: String,
    manifest_static_identity: String,
    run_spec: String,
    end_s: f64,
}
#[derive(Deserialize)]
struct Full {
    schema: String,
    rows: Vec<Row>,
    totals: Counts,
    tau_s: f64,
    end_s: f64,
}
#[derive(Deserialize)]
struct Row {
    block: String,
    requested: Number,
    residents: Number,
    no_observation: bool,
    impedance_mean: Option<f64>,
}
#[derive(Deserialize)]
struct Counts {
    requested: Number,
    completed: Number,
    unreachable: Number,
    unfinished: Number,
    stranded: Number,
    unsupported: Number,
}
impl Counts {
    fn validate(&self, requests: u64) -> R<[u64; 4]> {
        let (requested, completed, unreachable, unfinished) = (
            count(&self.requested)?,
            count(&self.completed)?,
            count(&self.unreachable)?,
            count(&self.unfinished)?,
        );
        if requests != requested
            || count(&self.stranded)? > unfinished
            || sum_counts([
                completed,
                unreachable,
                unfinished,
                count(&self.unsupported)?,
            ])? != requested
        {
            return Err("inconsistent request ledger".into());
        }
        Ok([requested, completed, unreachable, unfinished])
    }
}
struct Day {
    state: State,
    scores: BTreeMap<String, f64>,
    access_hash: String,
    access_bytes: Vec<u8>,
    tau: f64,
    summary: Value,
}
fn sum_counts<I: IntoIterator<Item = u64>>(iter: I) -> R<u64> {
    let n: u128 = iter.into_iter().map(u128::from).sum();
    if n > EXACT as u128 {
        return Err("total count exceeds exact double range".into());
    }
    Ok(n as u64)
}
fn read_day(dir: &Path, i: usize) -> R<Day> {
    let read = |stem: &str| {
        fs::read(dir.join(format!("{stem}_{i}.json")))
            .map_err(|e| format!("{} {stem}_{i}: {e}", dir.display()))
    };
    let mut s: State = serde_json::from_slice(&read("state")?).map_err(|e| e.to_string())?;
    let bytes = read("access")?;
    let a: Access = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if s.schema != "qim_luti_state_v1"
        || s.epoch != i
        || s.chain.len() != i
        || s.city_identity.is_empty()
        || a.full.schema != "qim_access_full_v1"
        || a.binding.city_identity != s.run_city_identity
        || s.run_city_identity.is_empty()
        || a.binding.manifest_static_identity != s.manifest_static_identity
        || s.manifest_static_identity.is_empty()
        || a.binding.end_s != 86400.
        || a.full.end_s != 86400.
        || !(a.full.tau_s > 0.)
        || !s.run_spec.is_empty() && spec_without_mm(&a.binding.run_spec) != s.run_spec
        || !s.mm_identity.is_empty()
            && !a
                .binding
                .run_spec
                .split(';')
                .filter_map(|v| v.strip_prefix("mm="))
                .eq(std::iter::once(s.mm_identity.as_str()))
    {
        return Err(format!("incompatible state or daily record at epoch {i}"));
    }
    s.stocks.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    if s.stocks.is_empty()
        || s.stocks[0].id.is_empty()
        || s.stocks.windows(2).any(|w| w[0].id == w[1].id)
    {
        return Err("duplicate or missing stock key".into());
    }
    let placed = sum_counts(s.stocks.iter().map(|s| s.inmigrants))?;
    if sum_counts([placed, s.pending])? != s.requested_inmigrants {
        return Err("growth ledger does not balance".into());
    }
    let population = sum_counts(s.stocks.iter().flat_map(|s| [s.original, s.inmigrants]))?;
    if population == 0 {
        return Err("empty population".into());
    }
    let mut seen = BTreeSet::new();
    let mut scores = BTreeMap::new();
    let mut weighted = 0.;
    let mut coverage = 0u64;
    let mut requests = 0u64;
    for row in a.full.rows {
        let j = s
            .stocks
            .binary_search_by(|s| s.id.cmp(&row.block))
            .map_err(|_| "unknown origin")?;
        let stock = &s.stocks[j];
        let residents = count(&row.residents)?;
        let requested = count(&row.requested)?;
        if !seen.insert(row.block.clone())
            || residents != stock.original + stock.inmigrants
            || row.no_observation != (requested == 0)
            || row.no_observation != row.impedance_mean.is_none()
        {
            return Err("invalid origin ledger".into());
        }
        requests = sum_counts([requests, requested])?;
        if let Some(score) = row.impedance_mean {
            if !(0.0..=1.).contains(&score) {
                return Err("invalid score".into());
            }
            scores.insert(row.block, score);
            weighted += residents as f64 * score;
            coverage += residents;
        }
    }
    let [requested, completed, unreachable, unfinished] = a.full.totals.validate(requests)?;
    if s.stocks
        .iter()
        .any(|v| (v.original != 0 || v.inmigrants != 0) && !seen.contains(&v.id))
    {
        return Err("missing resident origin row".into());
    }
    let city = (coverage > 0).then(|| weighted / coverage as f64);
    let summary = json!({"epoch":i,"population":population,"requested":requested,"completed":completed,"unreachable":unreachable,"unfinished":unfinished,"requested_per_resident":requested as f64/population as f64,"city_impedance":city,"resident_score_coverage":coverage});
    Ok(Day {
        state: s,
        scores,
        access_hash: format!("{:x}", Sha256::digest(&bytes)),
        access_bytes: bytes,
        tau: a.full.tau_s,
        summary,
    })
}
fn compatible(a: &State, b: &State) -> bool {
    a.config.case == b.config.case
        && a.stocks.len() == b.stocks.len()
        && a.stocks.iter().zip(&b.stocks).all(|(a, b)| {
            a.id == b.id && a.original == b.original && a.base_capacity == b.base_capacity
        })
}
fn transition(a: &mut Day, b: &Day) -> R<()> {
    let link = b.state.chain.last().ok_or("missing growth transition")?;
    if link.access_record_sha256 != a.access_hash {
        let value: Value = serde_json::from_slice(&a.access_bytes).map_err(|e| e.to_string())?;
        let canonical = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
        if link.access_record_sha256 != format!("{:x}", Sha256::digest(canonical)) {
            return Err("growth step consumed a different access record".into());
        }
    }
    if !compatible(&a.state, &b.state)
        || a.tau != b.tau
        || link.city_identity != a.state.city_identity
        || link.next_city_identity != b.state.city_identity
    {
        return Err("unmatched transition or consumed access bytes".into());
    }
    let mut projects = Vec::new();
    let mut placed = 0;
    let mut covered = 0;
    let mut wt = 0.;
    let (mut pd, mut pc, mut rd, mut rc) = (0., 0usize, 0., 0usize);
    for (old, new) in a.state.stocks.iter().zip(&b.state.stocks) {
        let d = new
            .inmigrants
            .checked_sub(old.inmigrants)
            .ok_or("declining migrant stock")?;
        if new.added < old.added {
            return Err("declining development".into());
        }
        placed += d;
        if let Some(x) = a.scores.get(&old.id) {
            wt += d as f64 * x;
            covered += d;
        }
        let p = new.added > old.added;
        if p {
            projects.push(old.id.clone());
        }
        if let (Some(x), Some(y)) = (a.scores.get(&old.id), b.scores.get(&old.id)) {
            if p {
                pd += y - x;
                pc += 1;
            } else {
                rd += y - x;
                rc += 1;
            }
        }
    }
    projects.sort_by(|a, b| match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y).then_with(|| a.cmp(b)),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    });
    if placed > 0 {
        a.summary["inmigrant_impedance"] = json!((placed == covered).then(|| wt / placed as f64));
        a.summary["placed_score_coverage"] = json!(covered);
    }
    if !projects.is_empty() {
        a.summary["feedback_impedance_change"] = json!({"project_blocks":(pc==projects.len()).then(||pd/pc as f64),"other_blocks":(rc>0).then(||rd/rc as f64)});
    }
    a.summary["project_blocks"] = json!(projects);
    Ok(())
}
fn campaign(dir: &Path) -> R<(Vec<Value>, State)> {
    let mut ids = BTreeSet::new();
    let mut state_ids = BTreeSet::new();
    for f in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let name = f.map_err(|e| e.to_string())?.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(stem) = name.strip_suffix(".json") else {
            continue;
        };
        let (set, index) = if let Some(s) = stem.strip_prefix("state_") {
            (&mut state_ids, s)
        } else if let Some(s) = stem.strip_prefix("access_") {
            (&mut ids, s)
        } else {
            continue;
        };
        let i: usize = index.parse().map_err(|_| "invalid epoch filename")?;
        if i.to_string() != index {
            return Err("noncanonical epoch filename".into());
        }
        set.insert(i);
    }
    if ids.is_empty() || ids != state_ids || ids.iter().copied().ne(0..ids.len()) {
        return Err("incomplete campaign".into());
    }
    let mut a = read_day(dir, 0)?;
    let mut eps = Vec::new();
    for i in 1..ids.len() {
        let b = read_day(dir, i)?;
        transition(&mut a, &b)?;
        eps.push(a.summary);
        a = b;
    }
    eps.push(a.summary);
    Ok((eps, a.state))
}
// Each aggregate is <= 2^53, so sum |a-b| <= sum(a)+sum(b) <= 2^54.
#[inline(never)]
fn allocation_l1(a: &[u64], b: &[u64]) -> u64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(&x, &y)| x.abs_diff(y)).sum()
}
fn comparison(a: &State, b: &State) -> R<Value> {
    if a.epoch != b.epoch || !compatible(a, b) {
        return Err("endpoints differ in city, epoch or initial stock".into());
    }
    let av: Vec<_> = a.stocks.iter().map(|s| s.inmigrants).collect();
    let bv: Vec<_> = b.stocks.iter().map(|s| s.inmigrants).collect();
    let l1 = allocation_l1(&av, &bv);
    let n = sum_counts(bv)?;
    let projects = b.stocks.iter().filter(|s| s.added > 0).count();
    let shared = b
        .stocks
        .iter()
        .zip(&a.stocks)
        .filter(|(x, y)| x.added > 0 && y.added > 0)
        .count();
    let moved = l1 as f64 / 2.;
    let with_pending = if a.requested_inmigrants == b.requested_inmigrants {
        Some((l1 + a.pending.abs_diff(b.pending)) / 2)
    } else {
        None
    };
    Ok(
        json!({"inmigrants":n,"inmigrants_placed_differently":moved,"share":moved/n.max(1) as f64,"project_blocks":projects,"project_blocks_shared_with_ref":shared,"placed_l1_exact":l1,"relocations_including_pending":with_pending}),
    )
}
fn main() -> R<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [dir, reference, ..] = args.as_slice() else {
        return Err("usage: metroflow-qim-policy-compare LUTI_DIR REF [CAMPAIGN...]".into());
    };
    let names = &args[1..];
    let mut unique = BTreeSet::new();
    for n in names {
        if !matches!(
            Path::new(n).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        ) || Path::new(n).file_name() != Some(n.as_ref())
            || !unique.insert(fs::canonicalize(Path::new(dir).join(n)).map_err(|e| e.to_string())?)
        {
            return Err("invalid or duplicate campaign name".into());
        }
    }
    let campaigns: Vec<_> = names
        .par_iter()
        .map(|n| campaign(&Path::new(dir).join(n)).map_err(|e| format!("{n}: {e}")))
        .collect::<R<_>>()?;
    let mut epochs = BTreeMap::new();
    let mut cmp = BTreeMap::new();
    for (i, (name, (eps, s))) in names.iter().zip(&campaigns).enumerate() {
        epochs.insert(name, eps);
        if i > 0 {
            cmp.insert(name, comparison(&campaigns[0].1, s)?);
        }
    }
    let out = json!({"epochs":epochs,"vs_reference":cmp,"reference":reference});
    serde_json::to_writer(std::io::stdout().lock(), &out).map_err(|e| e.to_string())?;
    println!();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn example(counts: [u64; 2], pending: u64, epoch: usize) -> State {
        let stocks = counts
            .into_iter()
            .enumerate()
            .map(|(i, n)| Stock {
                id: i.to_string(),
                original: 20,
                base_capacity: 30,
                added: 0,
                inmigrants: n,
            })
            .collect();
        State {
            schema: "qim_luti_state_v1".into(),
            config: Config {
                case: "fixture".into(),
            },
            epoch,
            stocks,
            pending,
            requested_inmigrants: counts.iter().sum::<u64>() + pending,
            city_identity: "city".into(),
            run_city_identity: "day".into(),
            manifest_static_identity: "manifest".into(),
            mm_identity: String::new(),
            run_spec: String::new(),
            chain: vec![],
        }
    }
    #[test]
    fn stranded_are_already_in_unfinished() {
        let mut t: Counts =
            serde_json::from_value(json!({"requested":5,"completed":2,"unreachable":1,
           "unfinished":2,"stranded":2,"unsupported":0}))
            .unwrap();
        assert_eq!(t.validate(5).unwrap(), [5, 2, 1, 2]);
        t.stranded = Number::from(3);
        assert!(t.validate(5).is_err());
    }
    #[test]
    fn symmetric_pending_coordinate() {
        let a = example([0, 5], 2, 1);
        let b = example([4, 0], 3, 1);
        let c = comparison(&a, &b).unwrap();
        assert_eq!(c["placed_l1_exact"], 9);
        assert_eq!(c["inmigrants_placed_differently"], 4.5);
        assert_eq!(c["relocations_including_pending"], 5);
        assert_eq!(
            comparison(&b, &a).unwrap()["relocations_including_pending"],
            5
        );
        assert!(comparison(&a, &example([0, 5], 0, 2)).is_err());
        assert!(
            comparison(&a, &example([0, 5], 0, 1)).unwrap()["relocations_including_pending"]
                .is_null()
        );
        assert_eq!(allocation_l1(&[EXACT, 0], &[0, EXACT]), 2 * EXACT);
    }
    #[test]
    fn undefined_project_score_is_explicit() {
        let mut a = Day {
            state: example([0, 0], 0, 0),
            scores: BTreeMap::from([("1".into(), 0.5)]),
            tau: 1.,
            access_hash: "abc".into(),
            access_bytes: vec![],
            summary: json!({}),
        };
        let mut b = Day {
            state: example([1, 0], 0, 1),
            scores: BTreeMap::from([("0".into(), 0.7), ("1".into(), 0.5)]),
            tau: 1.,
            access_hash: "def".into(),
            access_bytes: vec![],
            summary: json!({}),
        };
        b.state.stocks[0].added = 1;
        b.state.chain.push(Prior {
            city_identity: "city".into(),
            next_city_identity: "city".into(),
            access_record_sha256: "abc".into(),
        });
        transition(&mut a, &b).unwrap();
        assert!(a.summary["inmigrant_impedance"].is_null());
        assert_eq!(a.summary["placed_score_coverage"], 0);
        assert!(a.summary["feedback_impedance_change"]["project_blocks"].is_null());
        assert_eq!(a.summary["feedback_impedance_change"]["other_blocks"], 0.);
    }
}
