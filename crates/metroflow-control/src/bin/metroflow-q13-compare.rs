//! Compare two matched row streams, independently replay paths and reduce policy samples.
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveStatus, TripSolveResult};
use metroflow_control::q10_theory::{
    load_outward_cars, outward_mean_regret, trip_regret_interval, ExPostGraph, PathDomain,
    RegretInterval,
};
use metroflow_control::{file_sha, require, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

#[derive(Deserialize)]
struct Row {
    route: TripSolveResult,
    peak: bool,
    offer_bits: u64,
    capped_s: f64,
    censored: bool,
    regret_s: [Option<f64>; 2],
    unbounded: bool,
}

fn read(path: &str) -> Result<impl Iterator<Item = Result<Row>>> {
    Ok(BufReader::new(File::open(path).map_err(|e| e.to_string())?)
        .lines()
        .map(|s| serde_json::from_str(&s.map_err(|e| e.to_string())?).map_err(|e| e.to_string())))
}

fn mean(rows: &[RegretInterval]) -> Result<Value> {
    let ids: Vec<_> = rows.iter().map(|r| r.trip_id).collect();
    let (l, u, c) = outward_mean_regret(rows, &ids)?;
    Ok(json!({"n":rows.len(),"lower_s":l,"upper_s":u,"unbounded":u.is_infinite(),"censored":c}))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    println!("{}", evaluate(&args)?);
    Ok(())
}

pub fn evaluate(args: &[String]) -> Result<Value> {
    require(
        args.len() == 6,
        "usage: metroflow-q13-compare MANIFEST ARM FIXED_TRIPS LEGACY_JSONL CANDIDATE_JSONL Q09_FIXED",
    )?;
    let dir = Path::new(&args[1]);
    let trips = load_outward_cars(&dir.join("trips.csv"))?;
    let fixed = load_outward_cars(Path::new(&args[2]))?;
    let original = load_outward_cars(Path::new(&args[5]))?;
    require(original.len() == trips.len(), "frozen cohort")?;
    let mut od_from_q09 = vec![];
    let raw = ExPostGraph::load(Path::new(&args[0]), &dir.join("link_traj.json"))?;
    let graph = CertifiedTdspGraph::from_expost(&raw)?;
    require(
        trips.len() == 28613 && fixed.len() == trips.len(),
        "invalid sample",
    )?;
    let mut old = read(&args[3])?;
    let mut new = read(&args[4])?;
    let mut od_changes = Vec::new();
    let mut enroute_switches = 0usize;
    let mut counts = BTreeMap::new();
    let mut improved = vec![];
    let mut contradicted = vec![];
    let mut false_exact = vec![];
    let mut changed = 0;
    let mut all = vec![];
    let mut peak = vec![];
    let mut prior = vec![];
    let mut prior_peak = vec![];
    let mut costs = vec![];
    let mut costs_peak = vec![];
    for (i, t) in trips.iter().enumerate() {
        let a = old.next().ok_or("short legacy")??;
        let b = new.next().ok_or("short candidate")??;
        let c = t.road_cost_s();
        let p = fixed[i].peak_exposed();
        require(
            original[i].id == i && original[i].peak_exposed() == p,
            "frozen ID mismatch",
        )?;
        if (original[i].first, original[i].last) != (t.first, t.last) {
            od_from_q09.push(i);
        }
        if (fixed[i].first, fixed[i].last) != (t.first, t.last) {
            od_changes.push(i);
        }
        enroute_switches += t.enroute_switches;
        require(
            t.id == i && fixed[i].id == i && t.peak_exposed() == p,
            "sample ID mismatch",
        )?;
        for row in [&a, &b] {
            let r = &row.route;
            require(
                row.capped_s == c
                    && row.offer_bits == t.offer.to_bits()
                    && row.censored == t.is_horizon_censored()
                    && row.peak == p
                    && r.trip_id == i
                    && r.domain == PathDomain::SimpleCell,
                "row identity",
            )?;
            let replay =
                graph.replay_path(&r.incumbent_path, t.first, t.last, t.offer, r.domain)?;
            require(
                r.status != SolveStatus::Unreachable
                    && r.lower_s >= 0.
                    && r.lower_s <= r.upper_s
                    && replay == r.upper_s
                    && replay == r.replay_cost_s
                    && (!r.status.is_exact() || r.lower_s == r.upper_s),
                "invalid path or bound",
            )?;
        }
        let x = &a.route;
        let y = &b.route;
        if y.upper_s < x.upper_s {
            improved.push(i);
        }
        if y.lower_s > x.upper_s || y.upper_s < x.lower_s {
            contradicted.push(i);
        }
        if x.status.is_exact() && y.upper_s < x.upper_s {
            false_exact.push(i);
        }
        require(y.lower_s <= x.upper_s, "candidate excludes old legal path")?;
        if x.status != y.status || x.lower_s != y.lower_s || x.upper_s != y.upper_s {
            changed += 1;
        }
        *counts.entry(format!("{:?}", y.status)).or_insert(0usize) += 1;
        let r = trip_regret_interval(
            i,
            c,
            c,
            y.lower_s,
            y.upper_s,
            y.status.is_exact(),
            b.censored,
        )?;
        require(
            b.regret_s == [Some(r.lower_s), r.upper_s.is_finite().then_some(r.upper_s)]
                && b.unbounded == r.upper_s.is_infinite(),
            "regret mismatch",
        )?;
        let prev = trip_regret_interval(i, c, c, x.lower_s, x.upper_s, x.status.is_exact(), false)?;
        let cost = trip_regret_interval(i, c, c, 0., 0., true, b.censored)?;
        all.push(r);
        prior.push(prev);
        costs.push(cost);
        if p {
            peak.push(r);
            prior_peak.push(prev);
            costs_peak.push(cost);
        }
    }
    require(
        old.next().is_none() && new.next().is_none() && peak.len() == 8433,
        "extra rows or invalid peak",
    )?;
    let result = json!({"trips_sha256":file_sha(&dir.join("trips.csv"))?,"trajectory_sha256":file_sha(&dir.join("link_traj.json"))?,
        "all":mean(&all)?,"peak":mean(&peak)?,"prior_capped_all":mean(&prior)?,"prior_capped_peak":mean(&prior_peak)?,
        "realized_all":mean(&costs)?,"realized_peak":mean(&costs_peak)?,
        "od_changes_from_q09":od_from_q09,"od_changes_from_fixed":od_changes,"outward_enroute_switches":enroute_switches,
        "status":counts,"changed":changed,"faster_legal_ids":improved,"disjoint_ids":contradicted,
        "refuted_prior_exact_ids":false_exact});
    Ok(result)
}
