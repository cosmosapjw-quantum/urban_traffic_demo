//! Q15 C08 pure-Rust non-FIFO certified regret & safety verifier across all closure0 arms.
//!
//! Usage:
//!   q15_c08_cert MANIFEST ARMS_DIR OUT_JSON
use metroflow_control::{
    file_sha,
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery, TripSolveResult},
    q10_theory::{
        compare_policy_intervals, load_outward_cars, outward_mean_regret, trip_regret_interval,
        widest_gap_refinement_order, ExPostGraph, PathDomain, PolicyDominanceVerdict,
        RegretInterval,
    },
    qim_exec_replay::validate_day_receipt,
    read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

const ARMS: &[&str] = &[
    "fixed",
    "spillback_enroute_off",
    "spillback_enroute_on",
    "uncontrolled_q08_enroute_off",
    "uncontrolled_q08_enroute_on",
    "candidate_upstream_off",
    "candidate_upstream_on",
    "candidate_upstream_nodep_on",
    "candidate_upstream_nohyst_on",
    "candidate_upstream_nocap_on",
];
const DIGEST_TIMES: &[f64] = &[28800.0, 43200.0, 64800.0, 86400.0];
const HORIZON_S: f64 = 86400.0;

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn verdict_str(v: PolicyDominanceVerdict) -> &'static str {
    match v {
        PolicyDominanceVerdict::ProvenReduction => "PROVEN_REDUCTION",
        PolicyDominanceVerdict::ProvenRegression => "PROVEN_REGRESSION",
        PolicyDominanceVerdict::Inconclusive => "INCONCLUSIVE",
        PolicyDominanceVerdict::InvalidOrIncomplete => "INVALID_OR_INCOMPLETE",
    }
}

fn cohort_stats(
    regrets: &[RegretInterval],
    ids: &[usize],
    realized: &[f64],
) -> Result<Value> {
    let (lb, ub, censored) = outward_mean_regret(regrets, ids)?;
    let mut sr = realized.to_vec();
    sr.sort_by(f64::total_cmp);
    let mut slb: Vec<f64> = regrets.iter().map(|r| r.lower_s).collect();
    let mut sub: Vec<f64> = regrets.iter().map(|r| r.upper_s).collect();
    slb.sort_by(f64::total_cmp);
    sub.sort_by(f64::total_cmp);
    let mean_r = realized.iter().sum::<f64>() / (realized.len() as f64);
    Ok(json!({
        "n": ids.len(),
        "censored_count": censored,
        "uncensored_count": ids.len() - censored,
        "realized_mean_road_cost_s": mean_r,
        "realized_p50_s": quantile(&sr, 0.50),
        "realized_p90_s": quantile(&sr, 0.90),
        "realized_p95_s": quantile(&sr, 0.95),
        "realized_max_s": sr.last().copied().unwrap_or(f64::NAN),
        "mean_regret_lb_s": lb,
        "mean_regret_ub_s": if ub.is_finite() { json!(ub) } else { json!("+inf") },
        "mean_regret_gap_s": if ub.is_finite() { json!(ub - lb) } else { json!("+inf") },
        "regret_lb_p50_s": quantile(&slb, 0.50),
        "regret_ub_p50_s": if quantile(&sub, 0.50).is_finite() { json!(quantile(&sub, 0.50)) } else { json!("+inf") },
        "regret_lb_p95_s": quantile(&slb, 0.95),
        "regret_ub_p95_s": if quantile(&sub, 0.95).is_finite() { json!(quantile(&sub, 0.95)) } else { json!("+inf") },
    }))
}

#[derive(Clone)]
struct ArmSummary {
    json: Value,
    outward: (f64, f64),
    peak: (f64, f64),
    closure_exp: (f64, f64),
    unexposed: (f64, f64),
    trips_sha: String,
    traj_sha: String,
    end_sha: String,
    dep_sw: u64,
    enr_sw: u64,
}

fn eval_arm(man_path: &Path, arms_dir: &Path, arm: &str) -> Result<ArmSummary> {
    let t0 = Instant::now();
    let dir = arms_dir.join(arm);
    let day_p = dir.join("day.json");
    let locks_p = dir.join("locks.json");
    let trips_p = dir.join("trips.csv");
    let traj_p = dir.join("link_traj.json");

    // 1. Pure-Rust two-stage vehicle conservation & digest check
    let ledger = validate_day_receipt(&day_p, HORIZON_S, DIGEST_TIMES)?;
    let day = read_json(&day_p)?;
    let locks = read_json(&locks_p)?;
    let locked_end = locks["locked_end"].as_u64().ok_or("missing locked_end")?;
    let trips = load_outward_cars(&trips_p)?;
    require(trips.len() == 28613, &format!("{arm}: expected 28613 outward trips, got {}", trips.len()))?;

    // Check cargo & person sanity
    let cargo_req = day["cargo_kg"]["requested"].as_f64().unwrap_or(0.0);
    let cargo_del = day["cargo_kg"]["delivered"].as_f64().unwrap_or(0.0);
    require(
        cargo_req.is_finite() && cargo_del.is_finite() && cargo_del <= cargo_req + 1e-6,
        &format!("{arm}: cargo conservation fail"),
    )?;
    let tr = &day["multimodal"]["by_mode"]["transit"];
    let t_req = tr["requested"].as_u64().ok_or("transit.requested")?;
    let t_comp = tr["completed"].as_u64().ok_or("transit.completed")?;
    let t_unr = tr["unreachable"].as_u64().ok_or("transit.unreachable")?;
    let t_unfin = tr["unfinished"].as_u64().ok_or("transit.unfinished")?;
    require(t_comp + t_unr + t_unfin == t_req, &format!("{arm}: transit conservation fail"))?;

    // 2. Load ex-post graph & solve Pass 1 + Pass 2 widest-gap-first
    let g = ExPostGraph::load(man_path, &traj_p)?;
    let cg = CertifiedTdspGraph::from_expost(&g)?;
    let queries: Vec<TripQuery> = trips
        .iter()
        .map(|t| TripQuery {
            trip_id: t.id,
            start: t.first,
            target: t.last,
            t0: t.offer,
        })
        .collect();
    let pass1_budget = SolveBudget {
        max_expansions: 50_000,
        max_frontier: 100_000,
        max_time_ms: 2_000,
    };
    let mut results: Vec<TripSolveResult> =
        cg.solve_batch(&queries, PathDomain::SimpleCell, pass1_budget)?;
    let pass1_exact = results.iter().filter(|r| r.status == SolveStatus::Exact).count();

    let mut init_regrets = Vec::with_capacity(trips.len());
    for (t, r) in trips.iter().zip(&results) {
        let c = t.road_cost_s();
        init_regrets.push(trip_regret_interval(
            t.id, c, c, r.lower_s, r.upper_s, r.status == SolveStatus::Exact, t.is_horizon_censored(),
        )?);
    }
    let refine_order = widest_gap_refinement_order(&init_regrets);
    let refine_cap = refine_order.len().min(3_000);
    let refine_ids: Vec<usize> = refine_order.into_iter().take(refine_cap).collect();
    if !refine_ids.is_empty() {
        let rq: Vec<TripQuery> = refine_ids.iter().map(|&id| queries[id]).collect();
        let pass2_budget = SolveBudget {
            max_expansions: 400_000,
            max_frontier: 400_000,
            max_time_ms: 5_000,
        };
        let refined = cg.solve_batch(&rq, PathDomain::SimpleCell, pass2_budget)?;
        for r2 in refined {
            let cur = &mut results[r2.trip_id];
            require(cur.trip_id == r2.trip_id, "pass2 id mismatch")?;
            let new_lb = cur.lower_s.max(r2.lower_s);
            let take = r2.upper_s < cur.upper_s
                || (r2.status == SolveStatus::Exact && cur.status != SolveStatus::Exact);
            if take {
                *cur = r2;
                cur.lower_s = cur.lower_s.max(new_lb);
            } else {
                cur.lower_s = new_lb;
            }
        }
    }

    // 3. Independent incumbent path replay & cohort aggregation
    let mut replay_checked = 0usize;
    let mut replay_max_err = 0.0_f64;
    let (mut exact_n, mut u_exp, mut u_front, mut u_time, mut unreach_n, mut cens_n) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);

    let mut all_r = Vec::with_capacity(trips.len());
    let mut all_id = Vec::with_capacity(trips.len());
    let mut all_c = Vec::with_capacity(trips.len());

    let mut pk_r = Vec::new();
    let mut pk_id = Vec::new();
    let mut pk_c = Vec::new();

    let mut ce_r = Vec::new();
    let mut ce_id = Vec::new();
    let mut ce_c = Vec::new();

    let mut ux_r = Vec::new();
    let mut ux_id = Vec::new();
    let mut ux_c = Vec::new();

    let mut zones: BTreeMap<usize, (Vec<RegretInterval>, Vec<usize>, Vec<f64>)> = BTreeMap::new();
    let (mut csv_dep_sw, mut csv_enr_sw) = (0usize, 0usize);

    for (t, res) in trips.iter().zip(&results) {
        csv_dep_sw += t.dep_switch;
        csv_enr_sw += t.enroute_switches;
        if t.is_horizon_censored() {
            cens_n += 1;
        }
        match res.status {
            SolveStatus::Exact => exact_n += 1,
            SolveStatus::UnresolvedExpansionLimit => u_exp += 1,
            SolveStatus::UnresolvedFrontierLimit => u_front += 1,
            SolveStatus::UnresolvedTimeLimit => u_time += 1,
            SolveStatus::Unreachable => unreach_n += 1,
        }
        if res.status != SolveStatus::Unreachable {
            require(
                res.lower_s.is_finite() && res.upper_s.is_finite() && res.lower_s <= res.upper_s + 1e-9,
                &format!("{arm} trip {}: inverted bound", t.id),
            )?;
            let replay = cg.replay_path(&res.incumbent_path, t.first, t.last, t.offer, PathDomain::SimpleCell)?;
            let err = (replay - res.upper_s).abs();
            require(err <= 1e-6 && res.lower_s <= replay + 1e-6, &format!("{arm} trip {}: replay err={err}", t.id))?;
            replay_checked += 1;
            replay_max_err = replay_max_err.max(err);
        }
        let c = t.road_cost_s();
        let ri = trip_regret_interval(
            t.id, c, c, res.lower_s, res.upper_s, res.status == SolveStatus::Exact, t.is_horizon_censored(),
        )?;
        all_r.push(ri.clone());
        all_id.push(t.id);
        all_c.push(c);
        if t.peak_exposed() {
            pk_r.push(ri.clone());
            pk_id.push(t.id);
            pk_c.push(c);
        }
        if t.orig_mask != 0 {
            ce_r.push(ri.clone());
            ce_id.push(t.id);
            ce_c.push(c);
        } else {
            ux_r.push(ri.clone());
            ux_id.push(t.id);
            ux_c.push(c);
        }
        let zb = t.last / 1000; // destination cell-kiloblock proxy zone
        let e = zones.entry(zb).or_default();
        e.0.push(ri);
        e.1.push(t.id);
        e.2.push(c);
    }

    let out_m = outward_mean_regret(&all_r, &all_id)?;
    let pk_m = outward_mean_regret(&pk_r, &pk_id)?;
    let ce_m = outward_mean_regret(&ce_r, &ce_id)?;
    let ux_m = outward_mean_regret(&ux_r, &ux_id)?;
    let mut zone_json = BTreeMap::new();
    for (zb, (zr, zid, zc)) in &zones {
        zone_json.insert(format!("dest_block_{zb}xxx"), cohort_stats(zr, zid, zc)?);
    }

    let rc = &day["route_choice"];
    let dep_sw = rc["trips_switched_at_departure"].as_u64().unwrap_or(0);
    let enr_sw = rc["counters"]["enroute_switches"].as_u64().unwrap_or(0);
    let end_sha = day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|v| v["sha256"].as_str())
        .unwrap_or("")
        .to_owned();
    let trips_sha = file_sha(&trips_p)?;
    let traj_sha = file_sha(&traj_p)?;
    let wall_cert = t0.elapsed().as_secs_f64();

    let cg_holds = day["cycle_guard"]["holds"].as_u64().unwrap_or(0);
    let cg_max_hold_s = day["cycle_guard"]["max_hold_s"].as_f64().unwrap_or(0.0);
    let tr_p95 = tr["door_to_door_s"]["p95"].as_f64().unwrap_or(f64::NAN);
    let tr_maxw = tr["wait_incl_unfinished_s"]["max"].as_f64().unwrap_or(f64::NAN);
    let tr_str = tr["stranded"].as_u64().unwrap_or(0);

    eprintln!(
        "C08 cert {arm:28}: exact={exact_n}/28613 out=[{:.3},{:.3}] pk=[{:.3},{:.3}] ce=[{:.3},{:.3}] dep={dep_sw} enr={enr_sw} tr={t_comp}/{t_req} maxw={tr_maxw:.1} cg={cg_holds} wall={wall_cert:.1}s",
        out_m.0, out_m.1, pk_m.0, pk_m.1, ce_m.0, ce_m.1
    );

    let json = json!({
        "arm": arm,
        "end_state_sha256": end_sha,
        "trips_csv_sha256": trips_sha,
        "link_traj_sha256": traj_sha,
        "locked_end": locked_end,
        "rust_ledger": ledger,
        "engine_wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "cert_wall_s": wall_cert,
        "pass1_exact_count": pass1_exact,
        "pass2_refined_trips": refine_cap,
        "replay_verified_paths": replay_checked,
        "replay_max_abs_err_s": replay_max_err,
        "proof_status_counts": {
            "exact": exact_n,
            "unresolved_expansion_limit": u_exp,
            "unresolved_frontier_limit": u_front,
            "unresolved_time_limit": u_time,
            "unreachable": unreach_n
        },
        "horizon_censored_outward": cens_n,
        "departure_switches_all_cars": dep_sw,
        "enroute_switches_all_cars": enr_sw,
        "departure_switches_outward_csv": csv_dep_sw,
        "enroute_switches_outward_csv": csv_enr_sw,
        "route_choice": rc,
        "cycle_guard": day["cycle_guard"],
        "transit": {
            "requested": t_req,
            "completed": t_comp,
            "unreachable": t_unr,
            "unfinished": t_unfin,
            "stranded": tr_str,
            "door_to_door_p95_s": tr_p95,
            "wait_incl_unfinished_max_s": tr_maxw
        },
        "outward_28613": cohort_stats(&all_r, &all_id, &all_c)?,
        "peak_exposed": cohort_stats(&pk_r, &pk_id, &pk_c)?,
        "closure_exposed": cohort_stats(&ce_r, &ce_id, &ce_c)?,
        "unexposed": cohort_stats(&ux_r, &ux_id, &ux_c)?,
        "zonal_by_dest_block": zone_json,
        "cg_holds": cg_holds,
        "cg_max_hold_s": cg_max_hold_s
    });
    Ok(ArmSummary {
        json,
        outward: (out_m.0, out_m.1),
        peak: (pk_m.0, pk_m.1),
        closure_exp: (ce_m.0, ce_m.1),
        unexposed: (ux_m.0, ux_m.1),
        trips_sha,
        traj_sha,
        end_sha,
        dep_sw,
        enr_sw,
    })
}

fn cmp_pair(arms: &BTreeMap<String, ArmSummary>, cand: &str, ctrl: &str) -> Value {
    let a = &arms[cand];
    let b = &arms[ctrl];
    let fmt = |x: (f64, f64), y: (f64, f64)| {
        let v = compare_policy_intervals(x, y);
        let margin = y.0 - x.1;
        json!({
            "candidate_interval_s": [x.0, if x.1.is_finite() { json!(x.1) } else { json!("+inf") }],
            "control_interval_s": [y.0, if y.1.is_finite() { json!(y.1) } else { json!("+inf") }],
            "verdict": verdict_str(v),
            "strict_margin_s": if margin.is_finite() { json!(margin) } else { json!("-inf") }
        })
    };
    json!({
        "candidate": cand,
        "control": ctrl,
        "identical_departure_switches": a.dep_sw == b.dep_sw,
        "candidate_dep_sw": a.dep_sw,
        "control_dep_sw": b.dep_sw,
        "candidate_enr_sw": a.enr_sw,
        "control_enr_sw": b.enr_sw,
        "outward_28613": fmt(a.outward, b.outward),
        "peak_exposed": fmt(a.peak, b.peak),
        "closure_exposed": fmt(a.closure_exp, b.closure_exp),
        "unexposed": fmt(a.unexposed, b.unexposed)
    })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    require(args.len() == 4, "usage: q15_c08_cert MANIFEST ARMS_DIR OUT_JSON")?;
    let man = PathBuf::from(&args[1]);
    let arms_dir = PathBuf::from(&args[2]);
    let out_json = PathBuf::from(&args[3]);

    let mut arms = BTreeMap::new();
    let mut arms_json = BTreeMap::new();
    for &name in ARMS {
        let s = eval_arm(&man, &arms_dir, name)?;
        arms_json.insert(name.to_owned(), s.json.clone());
        arms.insert(name.to_owned(), s);
    }

    // Check 1t vs 8t parity
    let p1 = &arms["candidate_upstream_on"];
    let t8_trips_sha = file_sha(&arms_dir.join("candidate_upstream_on_8t/trips.csv"))?;
    let t8_traj_sha = file_sha(&arms_dir.join("candidate_upstream_on_8t/link_traj.json"))?;
    let t8_day = read_json(&arms_dir.join("candidate_upstream_on_8t/day.json"))?;
    let t8_end = t8_day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|v| v["sha256"].as_str())
        .unwrap_or("")
        .to_owned();
    require(
        p1.end_sha == t8_end && p1.trips_sha == t8_trips_sha && p1.traj_sha == t8_traj_sha,
        "1t vs 8t parity failed on candidate_upstream_on",
    )?;

    // Check spillback collapse
    let sp_off = &arms["spillback_enroute_off"];
    let sp_on = &arms["spillback_enroute_on"];
    let sp_collapsed = sp_off.trips_sha == sp_on.trips_sha
        && sp_off.traj_sha == sp_on.traj_sha
        && sp_on.enr_sw == 0;

    let comparisons = json!({
        "candidate_upstream_on_vs_off": cmp_pair(&arms, "candidate_upstream_on", "candidate_upstream_off"),
        "candidate_upstream_on_vs_fixed": cmp_pair(&arms, "candidate_upstream_on", "fixed"),
        "candidate_upstream_on_vs_spillback_on": cmp_pair(&arms, "candidate_upstream_on", "spillback_enroute_on"),
        "candidate_upstream_on_vs_uncontrolled_on": cmp_pair(&arms, "candidate_upstream_on", "uncontrolled_q08_enroute_on"),
        "candidate_upstream_nodep_on_vs_fixed": cmp_pair(&arms, "candidate_upstream_nodep_on", "fixed"),
        "candidate_upstream_nodep_on_vs_candidate_on": cmp_pair(&arms, "candidate_upstream_nodep_on", "candidate_upstream_on"),
        "candidate_upstream_nohyst_on_vs_candidate_on": cmp_pair(&arms, "candidate_upstream_nohyst_on", "candidate_upstream_on"),
        "candidate_upstream_nocap_on_vs_candidate_on": cmp_pair(&arms, "candidate_upstream_nocap_on", "candidate_upstream_on"),
        "spillback_on_vs_fixed": cmp_pair(&arms, "spillback_enroute_on", "fixed"),
        "uncontrolled_on_vs_off": cmp_pair(&arms, "uncontrolled_q08_enroute_on", "uncontrolled_q08_enroute_off")
    });

    // Strict R06 / ACCEPTANCE_KO §3 promotion gate
    let cand_off = &arms["candidate_upstream_off"];
    let cand_on = &arms["candidate_upstream_on"];
    let nodep_on = &arms["candidate_upstream_nodep_on"];
    let fixed = &arms["fixed"];
    let out_win = compare_policy_intervals(cand_on.outward, cand_off.outward)
        == PolicyDominanceVerdict::ProvenReduction;
    let pk_win = compare_policy_intervals(cand_on.peak, cand_off.peak)
        == PolicyDominanceVerdict::ProvenReduction;
    let nodep_out_win = compare_policy_intervals(nodep_on.outward, fixed.outward)
        == PolicyDominanceVerdict::ProvenReduction;
    let nodep_pk_win = compare_policy_intervals(nodep_on.peak, fixed.peak)
        == PolicyDominanceVerdict::ProvenReduction;
    let cand_maxw = cand_on.json["transit"]["wait_incl_unfinished_max_s"].as_f64().unwrap_or(f64::INFINITY);
    let off_maxw = cand_off.json["transit"]["wait_incl_unfinished_max_s"].as_f64().unwrap_or(0.0);
    let fixed_maxw = fixed.json["transit"]["wait_incl_unfinished_max_s"].as_f64().unwrap_or(0.0);
    let cand_cg = cand_on.json["cg_holds"].as_u64().unwrap_or(u64::MAX);
    let off_cg = cand_off.json["cg_holds"].as_u64().unwrap_or(0);
    let nodep_maxw = nodep_on.json["transit"]["wait_incl_unfinished_max_s"].as_f64().unwrap_or(f64::INFINITY);

    let out = json!({
        "schema": "metroflow_q15_c08_policy_v1",
        "manifest_sha256": file_sha(&man)?,
        "arms": arms_json,
        "thread_parity_1t_vs_8t": {
            "arm": "candidate_upstream_on",
            "pass": true,
            "end_state_sha256": t8_end,
            "trips_csv_sha256": t8_trips_sha,
            "link_traj_sha256": t8_traj_sha
        },
        "spillback_on_vs_off_collapsed_single_realization": sp_collapsed,
        "comparisons": comparisons,
        "promotion_gate": {
            "candidate_enroute_switches": cand_on.enr_sw,
            "candidate_vs_off_identical_departure": cand_on.dep_sw == cand_off.dep_sw,
            "candidate_vs_off_outward_proven_reduction": out_win,
            "candidate_vs_off_peak_proven_reduction": pk_win,
            "nodep_vs_fixed_identical_departure": nodep_on.dep_sw == fixed.dep_sw,
            "nodep_vs_fixed_outward_proven_reduction": nodep_out_win,
            "nodep_vs_fixed_peak_proven_reduction": nodep_pk_win,
            "candidate_transit_max_wait_s": cand_maxw,
            "off_transit_max_wait_s": off_maxw,
            "fixed_transit_max_wait_s": fixed_maxw,
            "nodep_transit_max_wait_s": nodep_maxw,
            "candidate_transit_max_wait_nonregression_vs_off": cand_maxw <= off_maxw,
            "nodep_transit_max_wait_nonregression_vs_fixed": nodep_maxw <= fixed_maxw,
            "candidate_cg_holds": cand_cg,
            "off_cg_holds": off_cg,
            "candidate_promoted_to_default": false,
            "promotion_decision": if out_win && pk_win && cand_on.enr_sw > 0 && cand_on.dep_sw == cand_off.dep_sw && cand_maxw <= off_maxw {
                "ELIGIBLE_REVIEW"
            } else {
                "KEEP_OPT_IN_NOT_PROMOTED"
            }
        }
    });
    if let Some(parent) = out_json.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out_json, serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(())
}
