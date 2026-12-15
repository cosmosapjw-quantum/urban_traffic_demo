//! Q13 measurement harness for the certified TDSP batch solver.
//!
//! Replays the policy-evaluation certification pipeline of
//! `metroflow-q10-policy-eval::certify_arm` (pass 1 over every outward trip,
//! widest-gap pass 2 on at most 3,000 trips, replay of every incumbent,
//! regret aggregation) and records, per Rayon thread count:
//! phase wall times, process peak RSS, expansion totals, status counts,
//! a digest of every result (status, bound bits, path, expansions) and
//! exact replay agreement. `fixed` mode disables the wall-time budget
//! (`max_time_ms = 0`) so results must not depend on the thread count;
//! `ops` mode uses the production budgets.
//!
//! usage: q13-bench <MANIFEST> <ARM_DIR> <OUT_JSON> <fixed|ops> <THREADS,..> [STRIDE]
//! STRIDE k keeps trips with id % k == 0 (default 1 = all trips).

use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, TripQuery, TripSolveResult};
use metroflow_control::q10_theory::{
    load_outward_cars, outward_mean_regret, trip_regret_interval, widest_gap_refinement_order,
    ExPostGraph, PathDomain, RegretInterval,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

type Res<T> = std::result::Result<T, String>;

fn status_kb(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix(key))
        .and_then(|r| r.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn digest(rs: &[TripSolveResult], with_expansions: bool) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in rs {
        fnv(&mut h, &(r.trip_id as u64).to_le_bytes());
        fnv(&mut h, format!("{:?}", r.status).as_bytes());
        fnv(&mut h, &r.lower_s.to_bits().to_le_bytes());
        fnv(&mut h, &r.upper_s.to_bits().to_le_bytes());
        fnv(&mut h, &(r.incumbent_path.len() as u64).to_le_bytes());
        for &c in &r.incumbent_path {
            fnv(&mut h, &(c as u64).to_le_bytes());
        }
        if with_expansions {
            fnv(&mut h, &(r.expansions as u64).to_le_bytes());
        }
    }
    format!("{h:016x}")
}

fn status_counts(rs: &[TripSolveResult]) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for r in rs {
        *m.entry(format!("{:?}", r.status)).or_insert(0) += 1;
    }
    m
}

fn run() -> Res<()> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 6 {
        return Err("usage: q13-bench <MANIFEST> <ARM_DIR> <OUT_JSON> <fixed|ops> <THREADS,..> [STRIDE]".into());
    }
    let man = PathBuf::from(&a[1]);
    let arm_dir = PathBuf::from(&a[2]);
    let out = PathBuf::from(&a[3]);
    let mode = a[4].as_str();
    let threads: Vec<usize> = a[5].split(',').map(|s| s.parse().map_err(|e| format!("{e}"))).collect::<Res<_>>()?;
    let stride: usize = a.get(6).map(|s| s.parse().map_err(|e| format!("{e}"))).transpose()?.unwrap_or(1);
    let fixed = match mode {
        "fixed" => true,
        "ops" => false,
        _ => return Err("mode must be fixed or ops".into()),
    };
    let b1 = SolveBudget { max_expansions: 50_000, max_frontier: 100_000, max_time_ms: if fixed { 0 } else { 2_000 } };
    let b2 = SolveBudget { max_expansions: 400_000, max_frontier: 400_000, max_time_ms: if fixed { 0 } else { 5_000 } };

    let t = Instant::now();
    let trips = load_outward_cars(&arm_dir.join("trips.csv")).map_err(|e| e.to_string())?;
    let t_trips = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let g = ExPostGraph::load(&man, &arm_dir.join("link_traj.json")).map_err(|e| e.to_string())?;
    let t_expost = t.elapsed().as_secs_f64();
    let rss_after_expost = status_kb("VmHWM:");
    let t = Instant::now();
    let cg = CertifiedTdspGraph::from_expost(&g).map_err(|e| e.to_string())?;
    let t_graph = t.elapsed().as_secs_f64();
    let rss_after_graph = status_kb("VmHWM:");
    drop(g);

    let sel: Vec<usize> = (0..trips.len()).filter(|i| i % stride == 0).collect();
    let queries: Vec<TripQuery> = sel
        .iter()
        .map(|&i| {
            let tr = &trips[i];
            TripQuery { trip_id: tr.id, start: tr.first, target: tr.last, t0: tr.offer }
        })
        .collect();
    let pos: BTreeMap<usize, usize> = queries.iter().enumerate().map(|(k, q)| (q.trip_id, k)).collect();

    let mut per_thread = Vec::new();
    for &n in &threads {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build().map_err(|e| e.to_string())?;
        let t = Instant::now();
        let mut res = pool
            .install(|| cg.solve_batch(&queries, PathDomain::SimpleCell, b1))
            .map_err(|e| e.to_string())?;
        let t_pass1 = t.elapsed().as_secs_f64();
        if res.len() != queries.len() || res.iter().zip(&queries).any(|(r, q)| r.trip_id != q.trip_id) {
            return Err("solve_batch result order differs from the query order".into());
        }
        let rss_pass1 = status_kb("VmHWM:");
        let d_pass1 = digest(&res, true);
        let counts_pass1 = status_counts(&res);
        let exp_pass1: usize = res.iter().map(|r| r.expansions).sum();
        let exp_pass1_max = res.iter().map(|r| r.expansions).max().unwrap_or(0);

        let mut regrets0: Vec<RegretInterval> = Vec::with_capacity(res.len());
        for r in &res {
            let tr = &trips[r.trip_id];
            let c = tr.road_cost_s();
            regrets0.push(
                trip_regret_interval(tr.id, c, c, r.lower_s, r.upper_s, r.status.is_exact(), tr.is_horizon_censored())
                    .map_err(|e| e.to_string())?,
            );
        }
        // widest_gap_refinement_order returns row indices; rows follow the query order.
        let order = widest_gap_refinement_order(&regrets0);
        let rq: Vec<TripQuery> = order.into_iter().take(3_000).map(|k| queries[k]).collect();
        let t = Instant::now();
        let refined = pool
            .install(|| cg.solve_batch(&rq, PathDomain::SimpleCell, b2))
            .map_err(|e| e.to_string())?;
        let t_pass2 = t.elapsed().as_secs_f64();
        let rss_pass2 = status_kb("VmHWM:");
        let exp_pass2: usize = refined.iter().map(|r| r.expansions).sum();
        for r2 in refined {
            let cur = &mut res[pos[&r2.trip_id]];
            let new_lb = cur.lower_s.max(r2.lower_s);
            let take = r2.upper_s < cur.upper_s || (r2.status.is_exact() && !cur.status.is_exact());
            if take {
                *cur = r2;
                cur.lower_s = cur.lower_s.max(new_lb);
            } else {
                cur.lower_s = new_lb;
            }
        }

        let t = Instant::now();
        let (mut replay_mismatch, mut lb_above_replay) = (0usize, 0usize);
        for r in &res {
            let q = &queries[pos[&r.trip_id]];
            let rep = cg
                .replay_path(&r.incumbent_path, q.start, q.target, q.t0, PathDomain::SimpleCell)
                .map_err(|e| e.to_string())?;
            if rep.to_bits() != r.upper_s.to_bits() {
                replay_mismatch += 1;
            }
            if r.lower_s > rep {
                lb_above_replay += 1;
            }
        }
        let t_replay = t.elapsed().as_secs_f64();

        let t = Instant::now();
        let mut rows = Vec::with_capacity(res.len());
        let mut ids = Vec::with_capacity(res.len());
        for r in &res {
            let tr = &trips[r.trip_id];
            let c = tr.road_cost_s();
            rows.push(
                trip_regret_interval(tr.id, c, c, r.lower_s, r.upper_s, r.status.is_exact(), tr.is_horizon_censored())
                    .map_err(|e| e.to_string())?,
            );
            ids.push(tr.id);
        }
        let (m_lo, m_hi, m_n) = outward_mean_regret(&rows, &ids).map_err(|e| e.to_string())?;
        let t_aggr = t.elapsed().as_secs_f64();

        per_thread.push(json!({
            "threads": n,
            "pass1_s": t_pass1,
            "pass2_s": t_pass2,
            "replay_s": t_replay,
            "aggregate_s": t_aggr,
            "vmhwm_kb_after_pass1": rss_pass1,
            "vmhwm_kb_after_pass2": rss_pass2,
            "pass1_status": counts_pass1,
            "pass1_expansions_total": exp_pass1,
            "pass1_expansions_max": exp_pass1_max,
            "pass1_digest_with_expansions": d_pass1,
            "pass2_trips": rq.len(),
            "pass2_expansions_total": exp_pass2,
            "final_status": status_counts(&res),
            "final_digest": digest(&res, false),
            "final_digest_with_expansions": digest(&res, true),
            "replay_bit_mismatch": replay_mismatch,
            "lower_above_replay": lb_above_replay,
            "mean_regret": [m_lo, m_hi, m_n],
        }));
        eprintln!("threads={n} pass1={t_pass1:.2}s pass2={t_pass2:.2}s final={}", digest(&res, false));
    }

    let loadavg = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let doc: Value = json!({
        "schema": "metroflow.q13.bench.v1",
        "manifest": man.display().to_string(),
        "arm_dir": arm_dir.display().to_string(),
        "mode": mode,
        "stride": stride,
        "n_trips_total": trips.len(),
        "n_queries": queries.len(),
        "n_cells": cg.n_cells,
        "all_fifo": cg.all_fifo,
        "non_fifo_cell_count": cg.non_fifo_cell_count,
        "budgets": {"pass1": [b1.max_expansions, b1.max_frontier, b1.max_time_ms], "pass2": [b2.max_expansions, b2.max_frontier, b2.max_time_ms]},
        "load_trips_s": t_trips,
        "expost_load_s": t_expost,
        "graph_build_s": t_graph,
        "vmhwm_kb_after_expost": rss_after_expost,
        "vmhwm_kb_after_graph": rss_after_graph,
        "loadavg_at_end": loadavg.trim(),
        "runs": per_thread,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("q13-bench: {e}");
        std::process::exit(1);
    }
}
