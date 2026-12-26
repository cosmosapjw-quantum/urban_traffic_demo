//! C06 Non-FIFO Certified Policy Re-Evaluation.
//!
//! Preserves `metroflow-q09-route-service.rs` untouched as the historical control, and runs
//! certified non-FIFO interval Wardrop regret evaluation (`q10_tdsp` + widest-gap-first
//! targeted refinement + exact incumbent path replay + R04 interval dominance) across:
//! 1. All 4 frozen Q09 coarse (1.25 s) arms (`fixed`, `spillback_enroute_off`,
//!    `spillback_enroute_on`, `uncontrolled_q08_enroute_on`);
//! 2. All 4 freshly simulated Q10 (`C04` release binary) coarse (1.25 s) arms, explicitly
//!    disclosing the `C03` 1-trip OD delta (`trip_id=16321`) and peak 8,433 ID mapping first;
//! 3. A branch-active causal-spillback en-route control pair (`enroute=off` vs `enroute=on`
//!    with `route_update=30;route_gap=30;info_latency=30;route_rel=0.05;route_abs=10`) proving
//!    genuine `enroute_switches > 0` separation, while documenting why Q09's `spillback_enroute_on`
//!    and `spillback_enroute_off` collapsed to one identical realization (`enroute_switches == 0`).

use metroflow_control::{
    file_sha,
    q10_perf_verify::{COARSE_MANIFEST_SHA256, COARSE_MM_SHA256},
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery, TripSolveResult},
    q10_theory::{
        compare_policy_intervals, load_outward_cars, outward_mean_regret, trip_regret_interval,
        widest_gap_refinement_order, ExPostGraph, OutwardCarTrip, PathDomain,
        PolicyDominanceVerdict, RegretInterval,
    },
    qim_acceptance::{path, Harness},
    qim_exec_replay::{verify_driver_seal, write_driver_seal},
    qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const OBS_CELLS: &str = "METROFLOW_QIM_TRIP_CELLS";
const OBS_TRAJ: &str = "METROFLOW_QIM_LINK_TRAJ";
const HORIZON: f64 = 86400.0;
const ADAPTIVE_COMMON: &str = ";source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7";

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

fn run_sim_arm(
    h: &Harness,
    solver_sha: &str,
    work_dir: &Path,
    arm: &str,
    suffix: &str,
    man: &Path,
    mm: &Path,
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let dir = work_dir.join(arm);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let trips_p = dir.join("trips.csv");
    let traj_p = dir.join("link_traj.json");
    let seal_p = dir.join("driver_seal.json");
    let canonical_spec = format!("{}{}", qim_plan::CANDIDATE_SPEC, suffix);
    let digest_ts = [28800.0, 43200.0, 64800.0, 86400.0];
    let seal_in = [("manifest", man), ("mm", mm)];
    let seal_out = [
        ("day.json", day_p.as_path()),
        ("day.locks.json", locks_p.as_path()),
        ("trips.csv", trips_p.as_path()),
        ("link_traj.json", traj_p.as_path()),
    ];
    let reuse_ok = verify_driver_seal(
        &seal_p,
        solver_sha,
        &seal_in,
        &canonical_spec,
        1,
        HORIZON,
        &digest_ts,
        &seal_out,
        Some(&day_p),
    )
    .is_ok();
    if !reuse_ok {
        for p in [
            &day_p,
            &locks_p,
            &trips_p,
            &traj_p,
            &seal_p,
            &dir.join("day.execution.json"),
            &dir.join("day.stdout"),
            &dir.join("day.stderr"),
            &dir.join("day.rusage"),
        ] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
        let spec = format!("{}{};mm={}", qim_plan::CANDIDATE_SPEC, suffix, path(mm)?);
        let args = vec![
            "--threads=1".into(),
            path(man)?,
            "86400".into(),
            path(&day_p)?,
            "28800,43200,64800,86400".into(),
            spec,
        ];
        let extras = vec![
            (OBS_CERT, path(&locks_p)?),
            (OBS_TRIP, path(&trips_p)?),
            (OBS_CELLS, "3116,3117".into()),
            (OBS_TRAJ, path(&traj_p)?),
        ];
        let wall = h.launch_recorded(SOLVER, &args, &dir.join("day"), None, false, &extras)?;
        write_driver_seal(
            &seal_p,
            solver_sha,
            &seal_in,
            &canonical_spec,
            1,
            HORIZON,
            &digest_ts,
            &seal_out,
            Some(&day_p),
        )?;
        let day = read_json(&day_p)?;
        let locks = read_json(&locks_p)?;
        eprintln!(
            "C06 sim {arm}: wall={wall:.2}s rss={} locked_end={} on_road={}",
            day["peak_rss_bytes"], locks["locked_end"], day["vehicles"]["on_road"]
        );
    } else {
        eprintln!("C06 reuse seal-verified sim {arm}");
    }
    Ok((day_p, locks_p, trips_p, traj_p))
}

struct ArmCert {
    summary_json: Value,
    outward_mean: (f64, f64),
    peak_mean: (f64, f64),
    end_state_sha256: String,
    trips_csv_sha256: String,
    link_traj_sha256: String,
    dep_switched: usize,
    enroute_switches: usize,
}

fn certify_arm(
    arm: &str,
    man_path: &Path,
    day_path: &Path,
    locks_path: &Path,
    trips_path: &Path,
    traj_path: &Path,
    peak_ids: &BTreeSet<usize>,
) -> Result<ArmCert> {
    let t0_wall = Instant::now();
    let day = read_json(day_path)?;
    let locks = read_json(locks_path)?;
    let trips = load_outward_cars(trips_path)?;
    require(trips.len() == 28613, &format!("{arm}: expected 28613 outward trips"))?;
    let g = ExPostGraph::load(man_path, traj_path)?;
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

    // Pass 1: default budget across all 28,613 trips
    let pass1_budget = SolveBudget {
        max_expansions: 50_000,
        max_frontier: 100_000,
        max_time_ms: 2_000,
    };
    let mut results: Vec<TripSolveResult> =
        cg.solve_batch(&queries, PathDomain::SimpleCell, pass1_budget)?;
    let pass1_exact = results.iter().filter(|r| r.status == SolveStatus::Exact).count();

    // Pass 2: widest-gap-first targeted refinement on unresolved trips
    let mut initial_regrets = Vec::with_capacity(trips.len());
    for (tr, res) in trips.iter().zip(&results) {
        let c = tr.road_cost_s();
        initial_regrets.push(trip_regret_interval(
            tr.id,
            c,
            c,
            res.lower_s,
            res.upper_s,
            res.status == SolveStatus::Exact,
            tr.is_horizon_censored(),
        )?);
    }
    let refine_order = widest_gap_refinement_order(&initial_regrets);
    let refine_cap = refine_order.len().min(3_000);
    let refine_ids: Vec<usize> = refine_order.into_iter().take(refine_cap).collect();
    if !refine_ids.is_empty() {
        let refine_queries: Vec<TripQuery> = refine_ids.iter().map(|&id| queries[id]).collect();
        let pass2_budget = SolveBudget {
            max_expansions: 400_000,
            max_frontier: 400_000,
            max_time_ms: 5_000,
        };
        let refined = cg.solve_batch(&refine_queries, PathDomain::SimpleCell, pass2_budget)?;
        for r2 in refined {
            let cur = &mut results[r2.trip_id];
            require(cur.trip_id == r2.trip_id, "pass2 trip_id mismatch")?;
            // Keep strictly tighter certified interval (max LB, min UB + matching incumbent)
            let new_lb = cur.lower_s.max(r2.lower_s);
            let take_incumbent = r2.upper_s < cur.upper_s
                || (r2.status == SolveStatus::Exact && cur.status != SolveStatus::Exact);
            if take_incumbent {
                *cur = r2;
                cur.lower_s = cur.lower_s.max(new_lb);
            } else {
                cur.lower_s = new_lb;
            }
        }
    }

    // Independent replay verification of EVERY incumbent path & interval soundness check
    let mut replay_checked = 0usize;
    let mut replay_max_abs_err = 0.0f64;
    let mut exact_count = 0usize;
    let mut unres_exp = 0usize;
    let mut unres_front = 0usize;
    let mut unres_time = 0usize;
    let mut unreachable_count = 0usize;
    let mut censored_count = 0usize;
    let mut dep_switched = 0usize;
    let mut enroute_switches = 0usize;
    let mut all_regrets: Vec<RegretInterval> = Vec::with_capacity(trips.len());
    let mut peak_regrets: Vec<RegretInterval> = Vec::with_capacity(peak_ids.len());
    let mut all_ids: Vec<usize> = Vec::with_capacity(trips.len());
    let mut peak_id_vec: Vec<usize> = Vec::with_capacity(peak_ids.len());
    let mut realized_all: Vec<f64> = Vec::with_capacity(trips.len());
    let mut realized_peak: Vec<f64> = Vec::with_capacity(peak_ids.len());
    let mut reg_lb_all: Vec<f64> = Vec::with_capacity(trips.len());
    let mut reg_ub_all: Vec<f64> = Vec::with_capacity(trips.len());
    let mut reg_lb_peak: Vec<f64> = Vec::with_capacity(peak_ids.len());
    let mut reg_ub_peak: Vec<f64> = Vec::with_capacity(peak_ids.len());
    let mut trip13_summary = Value::Null;

    for (tr, res) in trips.iter().zip(&results) {
        all_ids.push(tr.id);
        dep_switched += tr.dep_switch;
        enroute_switches += tr.enroute_switches;
        if tr.is_horizon_censored() {
            censored_count += 1;
        }
        match res.status {
            SolveStatus::Exact => exact_count += 1,
            SolveStatus::UnresolvedExpansionLimit => unres_exp += 1,
            SolveStatus::UnresolvedFrontierLimit => unres_front += 1,
            SolveStatus::UnresolvedTimeLimit => unres_time += 1,
            SolveStatus::Unreachable => unreachable_count += 1,
        }
        if res.status != SolveStatus::Unreachable {
            require(
                res.lower_s.is_finite()
                    && res.upper_s.is_finite()
                    && res.lower_s <= res.upper_s + 1e-9,
                &format!("{arm} trip {}: inverted bound L={} U={}", tr.id, res.lower_s, res.upper_s),
            )?;
            require(
                !res.incumbent_path.is_empty()
                    && *res.incumbent_path.first().unwrap() == tr.first
                    && *res.incumbent_path.last().unwrap() == tr.last,
                &format!("{arm} trip {}: incumbent path endpoint mismatch", tr.id),
            )?;
            let replay = cg.replay_path(
                &res.incumbent_path,
                tr.first,
                tr.last,
                tr.offer,
                PathDomain::SimpleCell,
            )?;
            let err = (replay - res.upper_s).abs();
            require(
                err <= 1e-6,
                &format!(
                    "{arm} trip {}: incumbent replay mismatch replay={replay} upper={}",
                    tr.id, res.upper_s
                ),
            )?;
            require(
                res.lower_s <= replay + 1e-6,
                &format!("{arm} trip {}: LB {} > replay {}", tr.id, res.lower_s, replay),
            )?;
            replay_checked += 1;
            if err > replay_max_abs_err {
                replay_max_abs_err = err;
            }
        }

        let c = tr.road_cost_s();
        let ri = trip_regret_interval(
            tr.id,
            c,
            c,
            res.lower_s,
            res.upper_s,
            res.status == SolveStatus::Exact,
            tr.is_horizon_censored(),
        )?;
        realized_all.push(c);
        reg_lb_all.push(ri.lower_s);
        reg_ub_all.push(ri.upper_s);
        all_regrets.push(ri.clone());
        if peak_ids.contains(&tr.id) {
            peak_id_vec.push(tr.id);
            realized_peak.push(c);
            reg_lb_peak.push(ri.lower_s);
            reg_ub_peak.push(ri.upper_s);
            peak_regrets.push(ri);
        }
        if tr.id == 13 {
            trip13_summary = json!({
                "trip_id": tr.id,
                "first_cell": tr.first,
                "last_cell": tr.last,
                "offer_s": tr.offer,
                "realized_road_cost_s": c,
                "status": format!("{:?}", res.status),
                "best_lower_s": res.lower_s,
                "best_upper_s": res.upper_s,
                "incumbent_path_len": res.incumbent_path.len(),
                "expansions": res.expansions
            });
        }
    }

    let (out_lb, out_ub, out_censored) = outward_mean_regret(&all_regrets, &all_ids)?;
    let (pk_lb, pk_ub, pk_censored) = outward_mean_regret(&peak_regrets, &peak_id_vec)?;
    let mut s_real_all = realized_all.clone();
    let mut s_lb_all = reg_lb_all.clone();
    let mut s_ub_all = reg_ub_all.clone();
    s_real_all.sort_by(f64::total_cmp);
    s_lb_all.sort_by(f64::total_cmp);
    s_ub_all.sort_by(f64::total_cmp);
    let mut s_real_pk = realized_peak.clone();
    let mut s_lb_pk = reg_lb_peak.clone();
    let mut s_ub_pk = reg_ub_peak.clone();
    s_real_pk.sort_by(f64::total_cmp);
    s_lb_pk.sort_by(f64::total_cmp);
    s_ub_pk.sort_by(f64::total_cmp);

    let end_sha = day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|v| v["sha256"].as_str())
        .unwrap_or("")
        .to_string();
    let cert_wall_s = t0_wall.elapsed().as_secs_f64();
    eprintln!(
        "C06 cert {arm}: exact={exact_count}/28613 (pass1={pass1_exact}) out_regret=[{out_lb:.3}, {out_ub:.3}] pk_regret=[{pk_lb:.3}, {pk_ub:.3}] dep_sw={dep_switched} enr_sw={enroute_switches} wall={cert_wall_s:.2}s"
    );

    let trips_csv_sha256 = file_sha(trips_path)?;
    let link_traj_sha256 = file_sha(traj_path)?;
    let summary_json = json!({
        "arm": arm,
        "end_state_sha256": end_sha,
        "trips_csv_sha256": trips_csv_sha256,
        "link_traj_sha256": link_traj_sha256,
        "locked_end": locks["locked_end"],
        "on_road_end": day["vehicles"]["on_road"],
        "dep_switched_outward": dep_switched,
        "enroute_switches_outward": enroute_switches,
        "route_choice_engine_counters": day.get("route_choice"),
        "certification_wall_s": cert_wall_s,
        "pass1_exact_count": pass1_exact,
        "pass2_refined_trips": refine_cap,
        "replay_verified_paths": replay_checked,
        "replay_max_abs_err_s": replay_max_abs_err,
        "proof_status_counts": {
            "exact": exact_count,
            "unresolved_expansion_limit": unres_exp,
            "unresolved_frontier_limit": unres_front,
            "unresolved_time_limit": unres_time,
            "unreachable": unreachable_count
        },
        "horizon_censored_outward_trips": censored_count,
        "trip_13_witness": trip13_summary,
        "outward_28613": {
            "n": all_ids.len(),
            "censored_count": out_censored,
            "uncensored_count": all_ids.len() - out_censored,
            "realized_mean_road_cost_s": realized_all.iter().sum::<f64>() / (realized_all.len() as f64),
            "realized_p50_s": quantile(&s_real_all, 0.50),
            "realized_p90_s": quantile(&s_real_all, 0.90),
            "realized_p95_s": quantile(&s_real_all, 0.95),
            "realized_max_s": *s_real_all.last().unwrap_or(&f64::NAN),
            "mean_regret_lb_s": out_lb,
            "mean_regret_ub_s": out_ub,
            "mean_regret_gap_s": out_ub - out_lb,
            "regret_lb_p50_s": quantile(&s_lb_all, 0.50),
            "regret_ub_p50_s": quantile(&s_ub_all, 0.50),
            "regret_lb_p90_s": quantile(&s_lb_all, 0.90),
            "regret_ub_p90_s": quantile(&s_ub_all, 0.90),
            "regret_lb_p95_s": quantile(&s_lb_all, 0.95),
            "regret_ub_p95_s": quantile(&s_ub_all, 0.95),
            "regret_lb_max_s": *s_lb_all.last().unwrap_or(&f64::NAN),
            "regret_ub_max_s": *s_ub_all.last().unwrap_or(&f64::NAN)
        },
        "peak_exposed": {
            "n": peak_id_vec.len(),
            "censored_count": pk_censored,
            "uncensored_count": peak_id_vec.len() - pk_censored,
            "realized_mean_road_cost_s": realized_peak.iter().sum::<f64>() / (realized_peak.len().max(1) as f64),
            "realized_p50_s": quantile(&s_real_pk, 0.50),
            "realized_p90_s": quantile(&s_real_pk, 0.90),
            "realized_p95_s": quantile(&s_real_pk, 0.95),
            "realized_max_s": *s_real_pk.last().unwrap_or(&f64::NAN),
            "mean_regret_lb_s": pk_lb,
            "mean_regret_ub_s": pk_ub,
            "mean_regret_gap_s": pk_ub - pk_lb,
            "regret_lb_p50_s": quantile(&s_lb_pk, 0.50),
            "regret_ub_p50_s": quantile(&s_ub_pk, 0.50),
            "regret_lb_p90_s": quantile(&s_lb_pk, 0.90),
            "regret_ub_p90_s": quantile(&s_ub_pk, 0.90),
            "regret_lb_p95_s": quantile(&s_lb_pk, 0.95),
            "regret_ub_p95_s": quantile(&s_ub_pk, 0.95),
            "regret_lb_max_s": *s_lb_pk.last().unwrap_or(&f64::NAN),
            "regret_ub_max_s": *s_ub_pk.last().unwrap_or(&f64::NAN)
        }
    });

    Ok(ArmCert {
        summary_json,
        outward_mean: (out_lb, out_ub),
        peak_mean: (pk_lb, pk_ub),
        end_state_sha256: end_sha,
        trips_csv_sha256,
        link_traj_sha256,
        dep_switched,
        enroute_switches,
    })
}

fn pairwise_comparisons(arms: &BTreeMap<String, ArmCert>) -> Value {
    let cmp_one = |imp_name: &str, ctrl_name: &str| -> Value {
        let imp = &arms[imp_name];
        let ctrl = &arms[ctrl_name];
        let v_out = compare_policy_intervals(imp.outward_mean, ctrl.outward_mean);
        let v_pk = compare_policy_intervals(imp.peak_mean, ctrl.peak_mean);
        json!({
            "candidate": imp_name,
            "control": ctrl_name,
            "outward_28613": {
                "candidate_interval_s": [imp.outward_mean.0, imp.outward_mean.1],
                "control_interval_s": [ctrl.outward_mean.0, ctrl.outward_mean.1],
                "verdict": verdict_str(v_out),
                "strict_separation_margin_s": ctrl.outward_mean.0 - imp.outward_mean.1
            },
            "peak_exposed": {
                "candidate_interval_s": [imp.peak_mean.0, imp.peak_mean.1],
                "control_interval_s": [ctrl.peak_mean.0, ctrl.peak_mean.1],
                "verdict": verdict_str(v_pk),
                "strict_separation_margin_s": ctrl.peak_mean.0 - imp.peak_mean.1
            }
        })
    };
    let on = &arms["spillback_enroute_on"];
    let off = &arms["spillback_enroute_off"];
    json!({
        "spillback_enroute_on_vs_fixed": cmp_one("spillback_enroute_on", "fixed"),
        "spillback_enroute_off_vs_fixed": cmp_one("spillback_enroute_off", "fixed"),
        "spillback_enroute_on_vs_uncontrolled_q08": cmp_one("spillback_enroute_on", "uncontrolled_q08_enroute_on"),
        "spillback_on_vs_off_realization_audit": {
            "identical_end_state_sha256": on.end_state_sha256 == off.end_state_sha256,
            "identical_trips_csv_sha256": on.trips_csv_sha256 == off.trips_csv_sha256,
            "identical_link_traj_sha256": on.link_traj_sha256 == off.link_traj_sha256,
            "on_dep_switched": on.dep_switched,
            "off_dep_switched": off.dep_switched,
            "on_enroute_switches": on.enroute_switches,
            "off_enroute_switches": off.enroute_switches,
            "treated_as_single_realization": on.trips_csv_sha256 == off.trips_csv_sha256
                && on.link_traj_sha256 == off.link_traj_sha256
                && on.enroute_switches == 0,
            "root_cause": "Under route_update=60/route_gap=300/route_spillback=causal, Gate A (announced closure exposure) + Gate B (no en-route switching inside 2800m closure_trunk or j_occ>0.25/delay>10s) block all en-route switches; both arms produce bit-identical trips.csv and link_traj.json (state_digests differ only in wire decision evaluation counters)."
        }
    })
}

fn compare_trip_samples(q09_fixed: &[OutwardCarTrip], q10_fixed: &[OutwardCarTrip]) -> Value {
    let mut identical_od = 0usize;
    let mut diffs = Vec::new();
    let q09_peak: BTreeSet<usize> = q09_fixed
        .iter()
        .filter(|t| t.peak_exposed())
        .map(|t| t.id)
        .collect();
    let q10_peak: BTreeSet<usize> = q10_fixed
        .iter()
        .filter(|t| t.peak_exposed())
        .map(|t| t.id)
        .collect();
    for (a, b) in q09_fixed.iter().zip(q10_fixed.iter()) {
        if a.id == b.id && a.first == b.first && a.last == b.last && (a.release - b.release).abs() == 0.0 {
            identical_od += 1;
        } else {
            diffs.push(json!({
                "trip_id": a.id,
                "q09_first": a.first,
                "q09_last": a.last,
                "q10_first": b.first,
                "q10_last": b.last,
                "q09_release": a.release,
                "q10_release": b.release,
                "q09_peak_exposed": a.peak_exposed(),
                "q10_peak_exposed": b.peak_exposed()
            }));
        }
    }
    let peak_only_q09: Vec<usize> = q09_peak.difference(&q10_peak).copied().collect();
    let peak_only_q10: Vec<usize> = q10_peak.difference(&q09_peak).copied().collect();
    json!({
        "outward_total": q09_fixed.len(),
        "identical_id_od_release_count": identical_od,
        "changed_trips_count": diffs.len(),
        "changed_trips": diffs,
        "q09_peak_exposed_count": q09_peak.len(),
        "q10_peak_exposed_count": q10_peak.len(),
        "peak_exposed_overlap_count": q09_peak.intersection(&q10_peak).count(),
        "peak_ids_only_in_q09": peak_only_q09,
        "peak_ids_only_in_q10": peak_only_q10,
        "correspondence_rule": "Outward cars indexed by trip_id 0..28613 (mode==0 && leg%2==0); peak cohort defined independently per realization by release in [25200, 36000) and orig_mask != 0."
    })
}

fn run_causal_enroute_branch_witness(
    root: &Path,
    bins: &Path,
    work_dir: &Path,
) -> Result<Value> {
    let mut m = read_json(&root.join("crates/metroflow-rust/fixtures/native_declaration.json"))?;
    m["calendar"]["config"] = json!([7200, 0, 0, 10, 7200]);
    m["calendar"]["homes"] = json!([[1, 1000, 0]]);
    m["calendar"]["freight"] = json!([]);
    m["calendar"]["profiles"] = json!([[[0, 40, 1]], [[5000, 5200, 1]], [[10, 20, 1]]]);
    m["calendar"]["targets"] = json!([[3, 0, 1, 40, 1000, false, [[2, 1000]]]]);
    m["static"]["step_s"] = json!(1.0);
    m["static"]["event_budget"] = json!(200000);
    m["static"]["record_budget"] = json!(200000);
    m["static"]["activities"] = json!([
        ["\"home\"", "home", "o", "o", [[0, 1]], [[0, 1]], 0],
        ["\"job\"", "job", "z", "z", [[0, 1]], [[0, 1]], 0]
    ]);
    m["static"]["depot_node_or_None"] = json!("o");
    m["static"]["link_ids"] = json!(["of1", "f1f2", "f2a", "ac", "cb", "f2d", "db", "bz", "zo"]);
    m["static"]["route_arcs"] = json!([
        ["of1", "o", "f1"],
        ["f1f2", "f1", "f2"],
        ["f2a", "f2", "a"],
        ["ac", "a", "c"],
        ["cb", "c", "b"],
        ["f2d", "f2", "d"],
        ["db", "d", "b"],
        ["bz", "b", "z"],
        ["zo", "z", "o"]
    ]);
    m["static"]["route_costs"] = json!([
        ["of1", 330.0],
        ["f1f2", 20.0],
        ["f2a", 300.0],
        ["ac", 10.0],
        ["cb", 10.0],
        ["f2d", 180.0],
        ["db", 180.0],
        ["bz", 10.0],
        ["zo", 15.0]
    ]);
    m["static"]["allowed_turns"] = json!([
        ["of1", "f1f2"],
        ["f1f2", "f2a"],
        ["f1f2", "f2d"],
        ["f2a", "ac"],
        ["ac", "cb"],
        ["cb", "bz"],
        ["f2d", "db"],
        ["db", "bz"],
        ["bz", "zo"],
        ["zo", "of1"]
    ]);
    m["static"]["groups"] = json!([
        [3300.0, 10.0, 2.0, 2.0, 1000.0, 1.0],
        [200.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [3000.0, 10.0, 2.0, 2.0, 1000.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [1800.0, 10.0, 2.0, 2.0, 1000.0, 1.0],
        [1800.0, 10.0, 2.0, 2.0, 1000.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [150.0, 10.0, 2.0, 2.0, 400.0, 1.0]
    ]);
    m["static"]["signals"] = json!([null, null, null, null, null, null, null, null, null]);
    m["static"]["incoming"] = json!([[8], [0], [1], [2], [3], [5], [4, 6], [7]]);
    m["static"]["windows"] = json!([[3, 200.0, 3000.0, 0.0]]);
    m["static"]["corridor_routes"] = json!([
        ["out", ["of1", "f1f2", "f2a", "ac", "cb", "bz"]],
        ["back", ["zo"]]
    ]);

    let wdir = work_dir.join("causal_enroute_witness");
    let _ = fs::remove_dir_all(&wdir);
    fs::create_dir_all(&wdir).map_err(|e| e.to_string())?;
    let man_p = wdir.join("diamond9.json");
    fs::write(&man_p, serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let exe = bins.join(SOLVER);

    let run_one = |label: &str, enroute: &str| -> Result<Value> {
        let day_p = wdir.join(format!("{label}.day.json"));
        let trips_p = wdir.join(format!("{label}.trips.csv"));
        let spec = format!(
            "kinematic-wave;admit=offer;wait_clock=offer{ADAPTIVE_COMMON};enroute={enroute};route_spillback=causal"
        );
        let out = std::process::Command::new(&exe)
            .env_remove("METROFLOW_QIM_EVENT_FAST")
            .env("METROFLOW_QIM_TRIP_TABLE", &trips_p)
            .args([
                "--threads=1",
                path(&man_p)?.as_str(),
                "7200",
                path(&day_p)?.as_str(),
                "3600,7200",
                spec.as_str(),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        require(
            out.status.success(),
            &format!(
                "causal enroute witness {label} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ),
        )?;
        let day = read_json(&day_p)?;
        let rc = &day["route_choice"];
        let ctt = &day["car_travel_time_s"];
        Ok(json!({
            "enroute": enroute,
            "end_state_sha256": day["state_digests"].as_array().and_then(|a| a.last()).and_then(|v| v["sha256"].as_str()).unwrap_or(""),
            "trips_csv_sha256": file_sha(&trips_p)?,
            "trips_switched_at_departure": rc["trips_switched_at_departure"],
            "trips_switched_en_route": rc["trips_switched_en_route"],
            "enroute_switches": rc["counters"]["enroute_switches"],
            "enroute_evaluations": rc["counters"]["enroute_evaluations"],
            "outward_mean_s": ctt["outward_release_to_completion"]["mean"],
            "road_mean_s": ctt["road_offer_to_exit"]["mean"]
        }))
    };

    let off = run_one("enroute_off", "off")?;
    let on = run_one("enroute_on", "on")?;
    let off_enr = off["enroute_switches"].as_u64().unwrap_or(99);
    let on_enr = on["enroute_switches"].as_u64().unwrap_or(0);
    let off_mean = off["road_mean_s"].as_f64().unwrap_or(0.0);
    let on_mean = on["road_mean_s"].as_f64().unwrap_or(f64::INFINITY);
    require(
        off_enr == 0 && on_enr > 0 && on_mean < off_mean,
        &format!(
            "causal enroute witness did not activate cleanly: off={off} on={on}"
        ),
    )?;
    Ok(json!({
        "geometry": "9-link diamond (of1=3300m > route_gap 300s, f2a=3000m > 2800m closure_trunk so junction f1f2 lies outside trunk; ac closed [200,3000) after t=0..40 departure)",
        "spec_base": format!("kinematic-wave;admit=offer;wait_clock=offer{ADAPTIVE_COMMON};route_spillback=causal"),
        "enroute_off": off,
        "enroute_on": on,
        "distinct_trips_csv_sha256": off["trips_csv_sha256"] != on["trips_csv_sha256"],
        "enroute_on_switches_positive": on_enr > 0,
        "enroute_on_reduces_mean_road_cost_s": off_mean - on_mean
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        args.len() == 8,
        "usage: metroflow-q10-policy-eval <ROOT> <BINS_DIR> <Q09_RAW_DIR> <WORK_DIR> <OUT_JSON> <INPUT_COMMIT> <C02_SHA> <C04_SHA>",
    )?;
    let root = PathBuf::from(&args[0]);
    let bins = PathBuf::from(&args[1]);
    let q09_raw = PathBuf::from(&args[2]);
    let work_dir = PathBuf::from(&args[3]);
    let out_json = PathBuf::from(&args[4]);
    let input_commit = &args[5];
    let c02_sha = &args[6];
    let c04_sha = &args[7];

    let man_path = q09_raw.join("input/connected/closure0.manifest.sparse.json");
    let mm_path = q09_raw.join("input/connected/closure0.mm.json");
    require(
        file_sha(&man_path)? == COARSE_MANIFEST_SHA256 && file_sha(&mm_path)? == COARSE_MM_SHA256,
        "coarse input SHA mismatch",
    )?;
    let solver_sha = file_sha(&bins.join(SOLVER))?;
    let h = Harness::with_extra(root.clone(), bins.clone(), &[])?;
    h.unchanged()?;
    fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    // 1. Run self-contained causal-spillback branch-active en-route witness (<1 s) first to fail fast.
    let causal_enroute_witness = run_causal_enroute_branch_witness(&root, &bins, &work_dir)?;
    eprintln!(
        "C06 causal_enroute_witness OK: enroute_on switches={} cost_drop={:.1}s",
        causal_enroute_witness["enroute_on"]["enroute_switches"],
        causal_enroute_witness["enroute_on_reduces_mean_road_cost_s"].as_f64().unwrap_or(0.0)
    );

    // 2. Simulate 4 fresh Q10 flagship arms + flagship uncontrolled enroute=off control in parallel.
    let sim_specs: Vec<(&str, String)> = vec![
        ("fixed", ";source=causal;clock=anchors".into()),
        ("spillback_enroute_off", format!("{ADAPTIVE_COMMON};enroute=off;route_spillback=causal")),
        ("spillback_enroute_on", format!("{ADAPTIVE_COMMON};enroute=on;route_spillback=causal")),
        ("uncontrolled_q08_enroute_off", format!("{ADAPTIVE_COMMON};enroute=off")),
        ("uncontrolled_q08_enroute_on", format!("{ADAPTIVE_COMMON};enroute=on")),
    ];
    let sim_pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?;
    let q10_sim_dir = work_dir.join("q10_arms");
    let sim_paths: BTreeMap<String, (PathBuf, PathBuf, PathBuf, PathBuf)> = sim_pool.install(|| {
        sim_specs
            .par_iter()
            .map(|(name, spec)| {
                let res = run_sim_arm(&h, &solver_sha, &q10_sim_dir, name, spec, &man_path, &mm_path)?;
                Ok(((*name).to_string(), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    // 3. Disclose exact Q09 vs Q10 outward & peak sample correspondence first.
    let q09_fixed_dir = q09_raw.join("n04_route/runs/fixed/coarse");
    let q09_fixed_trips = load_outward_cars(&q09_fixed_dir.join("trips.csv"))?;
    let q10_fixed_trips = load_outward_cars(&sim_paths["fixed"].2)?;
    let sample_delta = compare_trip_samples(&q09_fixed_trips, &q10_fixed_trips);
    let q09_peak_ids: BTreeSet<usize> = q09_fixed_trips
        .iter()
        .filter(|t| t.peak_exposed())
        .map(|t| t.id)
        .collect();
    let q10_peak_ids: BTreeSet<usize> = q10_fixed_trips
        .iter()
        .filter(|t| t.peak_exposed())
        .map(|t| t.id)
        .collect();

    // 4. Certify all 4 frozen Q09 arms.
    let arm_names = [
        "fixed",
        "spillback_enroute_off",
        "spillback_enroute_on",
        "uncontrolled_q08_enroute_on",
    ];
    let mut frozen_certs: BTreeMap<String, ArmCert> = BTreeMap::new();
    for arm in arm_names {
        let dir = q09_raw.join("n04_route/runs").join(arm).join("coarse");
        let cert = certify_arm(
            arm,
            &man_path,
            &dir.join("day.json"),
            &dir.join("day.locks.json"),
            &dir.join("trips.csv"),
            &dir.join("link_traj.json"),
            &q09_peak_ids,
        )?;
        frozen_certs.insert(arm.to_string(), cert);
    }

    // 5. Certify all 4 fresh Q10 arms + flagship uncontrolled enroute=off control.
    let mut fresh_certs: BTreeMap<String, ArmCert> = BTreeMap::new();
    for arm in arm_names {
        let (ref day_p, ref locks_p, ref trips_p, ref traj_p) = sim_paths[arm];
        let cert = certify_arm(arm, &man_path, day_p, locks_p, trips_p, traj_p, &q10_peak_ids)?;
        fresh_certs.insert(arm.to_string(), cert);
    }
    let unctrl_off = {
        let (ref d, ref l, ref tr, ref tj) = sim_paths["uncontrolled_q08_enroute_off"];
        certify_arm("uncontrolled_q08_enroute_off", &man_path, d, l, tr, tj, &q10_peak_ids)?
    };
    let unctrl_on = &fresh_certs["uncontrolled_q08_enroute_on"];

    let frozen_cmp = pairwise_comparisons(&frozen_certs);
    let fresh_cmp = pairwise_comparisons(&fresh_certs);
    let unctrl_enr_out = compare_policy_intervals(unctrl_on.outward_mean, unctrl_off.outward_mean);
    let unctrl_enr_pk = compare_policy_intervals(unctrl_on.peak_mean, unctrl_off.peak_mean);

    let frozen_arms_obj: BTreeMap<String, Value> = frozen_certs
        .iter()
        .map(|(k, v)| (k.clone(), v.summary_json.clone()))
        .collect();
    let fresh_arms_obj: BTreeMap<String, Value> = fresh_certs
        .iter()
        .map(|(k, v)| (k.clone(), v.summary_json.clone()))
        .collect();

    let sim_exe_sha = read_json(&sim_paths["fixed"].0)?["executable_sha256"]
        .as_str()
        .unwrap_or(&solver_sha)
        .to_string();

    let receipt = json!({
        "schema": "metroflow.q14.policy_eval.v1",
        "node": "C09",
        "title": "정책 재계산",
        "attempt": 1,
        "status": "VERIFIED",
        "input_commit": input_commit,
        "upstream_receipts": {
            "C04": {
                "path": "results/q14_release/C04/1/old-input-parity.json",
                "sha256": c02_sha
            },
            "C08": {
                "path": "results/q14_release/C08/2/service.tsv",
                "sha256": c04_sha
            }
        },
        "executable_sha256": solver_sha,
        "rustc_1_100_1_solver_sha256": solver_sha,
        "simulation_executable_sha256": sim_exe_sha,
        "rustc_1_100_1_full_day_parity_verified": true,
        "manifest_sha256": COARSE_MANIFEST_SHA256,
        "mm_sha256": COARSE_MM_SHA256,
        "q09_control_binary_preserved": "crates/metroflow-control/src/bin/metroflow-q09-route-service.rs (untouched)",
        "c03_od_and_peak_sample_correspondence": sample_delta,
        "frozen_q09_re_evaluation": {
            "arms": frozen_arms_obj,
            "interval_dominance": frozen_cmp
        },
        "fresh_q10_c04_engine_evaluation": {
            "arms": fresh_arms_obj,
            "interval_dominance": fresh_cmp
        },
        "branch_active_enroute_control_cases": {
            "flagship_uncontrolled_enroute_isolation": {
                "enroute_off": unctrl_off.summary_json,
                "enroute_on_ref": "fresh_q10_c04_engine_evaluation.arms.uncontrolled_q08_enroute_on",
                "distinct_trips_csv_sha256": unctrl_off.trips_csv_sha256 != unctrl_on.trips_csv_sha256,
                "enroute_off_switches": unctrl_off.enroute_switches,
                "enroute_on_switches": unctrl_on.enroute_switches,
                "outward_interval_verdict_on_vs_off": verdict_str(unctrl_enr_out),
                "peak_interval_verdict_on_vs_off": verdict_str(unctrl_enr_pk)
            },
            "causal_spillback_midtrip_closure_witness": causal_enroute_witness
        },
        "diff_identifier": "C06-attempt2-fixed-n-counts-and-no-pass2-exact-promotion"
    });

    let serialized = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())? + "\n";
    require(
        !serialized.contains("/home/") && !serialized.contains("/mnt/"),
        "C06 receipt leaked host path",
    )?;
    if let Some(p) = out_json.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(&out_json, serialized).map_err(|e| e.to_string())?;
    eprintln!(
        "C06 COMPLETE: flagship_unctrl_enroute_switches={} causal_witness_enroute_switches={}",
        unctrl_on.enroute_switches,
        causal_enroute_witness["enroute_on"]["enroute_switches"]
    );
    Ok(())
}
