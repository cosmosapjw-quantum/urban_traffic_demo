//! Emit one replayable certificate per outward trip. Run once per input arm.
//! stdout is JSON Lines for streaming compression; metadata goes to stderr.
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery};
use metroflow_control::q10_theory::{
    load_outward_cars, trip_regret_interval, ExPostGraph, PathDomain,
};
use std::{io::Write, path::Path, time::Instant};

fn main() -> std::result::Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: metroflow-q13-rows MANIFEST ARM_DIR FIXED_TRIPS".into());
    }
    let arm = Path::new(&args[1]);
    let start = Instant::now();
    let trips = load_outward_cars(&arm.join("trips.csv"))?;
    let fixed = load_outward_cars(Path::new(&args[2]))?;
    if trips.len() != 28613
        || fixed.len() != trips.len()
        || fixed.iter().filter(|t| t.peak_exposed()).count() != 8433
    {
        return Err("invalid sample".into());
    }
    let raw = ExPostGraph::load(Path::new(&args[0]), &arm.join("link_traj.json"))?;
    let graph = CertifiedTdspGraph::from_expost(&raw)?;
    let mut queries = Vec::new();
    for (i, t) in trips.iter().enumerate() {
        if t.id != i || fixed[i].id != i || fixed[i].peak_exposed() != t.peak_exposed() {
            return Err(format!("sample mismatch {i}"));
        }
        queries.push(TripQuery {
            trip_id: i,
            start: t.first,
            target: t.last,
            t0: t.offer,
        });
    }
    let domain = PathDomain::SimpleCell;
    let budget = SolveBudget {
        max_expansions: 50000,
        max_frontier: 100000,
        max_time_ms: 0,
    };
    let prepared = start.elapsed();
    let mut results = graph.solve_batch(&queries, domain, budget)?;
    let pass1 = start.elapsed();
    // Rank by observed-window gaps even when completion regret is unbounded.
    // Preserve Q10 pass-2 order, including ties, for matched comparisons.
    let mut gaps = Vec::new();
    for (t, r) in trips.iter().zip(&results) {
        if t.id != r.trip_id || r.status == SolveStatus::Unreachable {
            return Err(format!("unmatched or unreachable {}", t.id));
        }
        let c = t.road_cost_s();
        let capped =
            trip_regret_interval(t.id, c, c, r.lower_s, r.upper_s, r.status.is_exact(), false)?;
        gaps.push((t.id, capped.upper_s - capped.lower_s));
    }
    gaps.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let refine: Vec<_> = gaps.iter().take(3000).map(|&(i, _)| queries[i]).collect();
    let mut refined = vec![false; trips.len()];
    for next in graph.solve_batch(
        &refine,
        domain,
        SolveBudget {
            max_expansions: 400000,
            max_frontier: 400000,
            max_time_ms: 0,
        },
    )? {
        let i = next.trip_id;
        refined[i] = true;
        let row = &mut results[i];
        let lo = row.lower_s.max(next.lower_s);
        if next.upper_s < row.upper_s
            || (next.status.is_exact() && !row.status.is_exact() && next.upper_s == row.upper_s)
        {
            *row = next;
        }
        row.lower_s = lo;
    }
    let pass2 = start.elapsed();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for (t, r) in trips.iter().zip(&results) {
        let upper = graph.replay_path(&r.incumbent_path, t.first, t.last, t.offer, domain)?;
        if !(r.lower_s >= 0.
            && r.lower_s <= upper
            && r.upper_s == upper
            && (!r.status.is_exact() || r.lower_s == upper))
        {
            return Err(format!("invalid certificate {}", t.id));
        }
        let c = t.road_cost_s();
        let regret = trip_regret_interval(
            t.id,
            c,
            c,
            r.lower_s,
            upper,
            r.status.is_exact(),
            t.is_horizon_censored(),
        )?;
        let row = serde_json::json!({"route":r,"peak":fixed[t.id].peak_exposed(),"refined":refined[t.id],
            "offer_bits":t.offer.to_bits(),"capped_s":c,"censored":t.is_horizon_censored(),
            "regret_s":[regret.lower_s,regret.upper_s],"unbounded":regret.upper_s.is_infinite()});
        writeln!(out, "{row}").map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())?;
    eprintln!(
        "rows={} threads={} prep={prepared:?} pass1={:?} pass2={:?} replay_write={:?}",
        trips.len(),
        rayon::current_num_threads(),
        pass1 - prepared,
        pass2 - pass1,
        start.elapsed() - pass2
    );
    Ok(())
}
