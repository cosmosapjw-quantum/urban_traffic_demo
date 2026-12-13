//! Native Rust Q09 N03_CFL_4GRID driver: evaluates the exact 4-city x 4-grid
//! ({10, 5, 2.5, 1.25} s, 15 adjacent pairs) matrix under opt-in dyadic CFL
//! subdivision (`source=causal;clock=anchors;cfl=dyadic`) with full FIFO,
//! non-negative occupancy, and cell-balance physics audits.
use metroflow_control::{
    file_sha,
    qim_acceptance::{count, equal_inputs, number, path, refinement, Harness},
    qim_grid, qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const FAB: &str = "fabric_compact_river_s11";
const MORPH: &str = "scenarios/morph/matrix.json";
const FAB_CITY_PIN: &str = "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3";
const STEPS: [f64; 4] = [10.0, 5.0, 2.5, 1.25];
const SPEC_CFL: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;cfl=dyadic";

fn write_portable_json(dest: &Path, val: &Value) -> Result<()> {
    let s = serde_json::to_string_pretty(val).map_err(|e| e.to_string())? + "\n";
    require(
        !s.contains("/home/"),
        &format!("output leaked host path: {}", dest.display()),
    )?;
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(dest, s).map_err(|e| e.to_string())
}

fn prepare_cell(h: &Harness, city: &Path, work: &Path, case: &str, dt: f64) -> Result<(PathBuf, PathBuf)> {
    let dt_s = dt.to_string();
    let dir = work.join(case).join(&dt_s);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mm_p = dir.join("mm.json");
    let (man_p, mat, label) = if case == FAB {
        let prep = dir.join("prepared");
        let mp = prep.join("manifest.json");
        if !mp.exists() {
            h.launch_recorded(
                "metroflow-native-city",
                &[
                    "prepare".into(),
                    MORPH.into(),
                    "morph_weekday_a".into(),
                    "1".into(),
                    dt_s.clone(),
                    path(&prep)?,
                    path(city)?,
                ],
                &dir.join("prepare"),
                None,
                false,
                &[],
            )?;
        }
        (mp, MORPH, "morph_weekday_a")
    } else {
        let mp = dir.join("manifest.json");
        if !mp.exists() {
            h.launch_recorded(
                "metroflow-frozen-prepare",
                &[
                    ".".into(),
                    qim_plan::MATRIX.into(),
                    case.into(),
                    "1".into(),
                    dt_s.clone(),
                    path(&mp)?,
                    path(&dir.join("prepare.json"))?,
                ],
                &dir.join("prepare"),
                None,
                false,
                &[],
            )?;
        }
        (mp, qim_plan::MATRIX, case)
    };
    if !mm_p.exists() {
        let mut a = vec![
            ".".into(),
            mat.into(),
            label.into(),
            path(&man_p)?,
            "arterial-high".into(),
            path(&mm_p)?,
        ];
        if case == FAB {
            a.extend(["bridge_urban".into(), format!("snapshot={}", path(city)?)]);
        }
        h.launch_recorded("metroflow-qim-mm-prepare", &a, &dir.join("sidecar"), None, false, &[])?;
    }
    Ok((man_p, mm_p))
}

fn run_cell_horizon(
    h: &Harness,
    work: &Path,
    case: &str,
    dt: f64,
    man: &Path,
    mm: &Path,
    end: u64,
) -> Result<(Value, Value)> {
    let dir = work.join(case).join(dt.to_string());
    let rec_p = dir.join(format!("{end}.cfl.json"));
    let phy_p = dir.join(format!("{end}.cfl.physics.json"));
    if !rec_p.exists() || !phy_p.exists() {
        if rec_p.exists() {
            let _ = fs::remove_file(&rec_p);
        }
        if phy_p.exists() {
            let _ = fs::remove_file(&phy_p);
        }
        let checks = if end == 86400 {
            "28800,43200,86400".to_owned()
        } else {
            end.to_string()
        };
        let args = vec![
            "--threads=1".into(),
            path(man)?,
            end.to_string(),
            path(&rec_p)?,
            checks,
            format!("{SPEC_CFL};mm={}", path(mm)?),
        ];
        let wall = h.launch_recorded(
            "metroflow-qim-run",
            &args,
            &dir.join(format!("{end}.cfl")),
            None,
            false,
            &[("METROFLOW_QIM_PHYSICS", path(&phy_p)?)],
        )?;
        eprintln!("N03_CFL {case} dt={dt} end={end} wall={wall:.2}s OK");
    }
    let rec = read_json(&rec_p)?;
    let phy = read_json(&phy_p)?;
    require(
        rec["step_s"].as_f64() == Some(dt)
            && rec["time_s"].as_f64() == Some(end as f64)
            && rec["threads"] == 1
            && rec["python_runtime_dependency"] == "none"
            && rec["route_choice"]["active"] == false
            && rec["run_spec"]
                .as_str()
                .is_some_and(|s| s.contains("cfl=dyadic") && s.contains("clock=anchors")),
        &format!("N03_CFL invalid receipt for {case} dt={dt} end={end}"),
    )?;
    require(
        count(&phy["fifo_violations"], "fifo")? == 0
            && count(&phy["negative_occupancy_cells"], "neg")? == 0
            && count(&phy["conservation_violations"], "cons")? == 0
            && number(&phy["max_abs_cell_residual_veh"], "residual")? == 0.0,
        &format!("N03_CFL physics invariant violated for {case} dt={dt} end={end}"),
    )?;
    Ok((rec, phy))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [bins, city_p, work_p, out_json] = args.as_slice() else {
        return Err("usage: metroflow-q09-cfl-matrix BIN_DIR FAB_CITY_JSON WORK_DIR OUT_JSON".into());
    };
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let bins = fs::canonicalize(bins).map_err(|e| e.to_string())?;
    let city = fs::canonicalize(city_p).map_err(|e| e.to_string())?;
    require(file_sha(&city)? == FAB_CITY_PIN, "fabric city SHA mismatch")?;
    let work = PathBuf::from(work_p);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let work = work.canonicalize().map_err(|e| e.to_string())?;
    let solver_sha = file_sha(&bins.join("metroflow-qim-run"))?;
    let h = Harness::with_extra(root, bins, &["metroflow-native-city"])?;

    let cases = [
        FAB,
        qim_plan::CASES[0],
        qim_plan::COASTAL_CASE,
        qim_plan::CASES[2],
    ];
    let jobs: Vec<(&str, f64)> = cases
        .iter()
        .flat_map(|&c| STEPS.iter().map(move |&dt| (c, dt)))
        .collect();

    // Prepare all 16 (city, dt) inputs first (bounded 4-way parallelism).
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?;
    let prepared: BTreeMap<(String, String), (PathBuf, PathBuf)> = pool.install(|| {
        jobs.par_iter()
            .map(|&(case, dt)| {
                let pair = prepare_cell(&h, &city, &work, case, dt)?;
                Ok(((case.to_owned(), dt.to_string()), pair))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    // Verify exact cross-grid input identity per city using qim_grid::inputs + equal_inputs.
    for &case in &cases {
        let base = qim_grid::inputs(&work.join(case).join("5"), case, 5.0)?;
        for &dt in &STEPS {
            let cur = qim_grid::inputs(&work.join(case).join(dt.to_string()), case, dt)?;
            equal_inputs(&base, &cur)?;
        }
    }

    // Build all (case, dt, horizon) run tasks (22 runs total: 16 short + 3 dt=5 denominators + 3 extra coastal 24h).
    let mut run_tasks: Vec<(&str, f64, u64)> = Vec::new();
    for &case in &cases {
        let short_end = qim_plan::refinement_horizon("1.4.0", case);
        for &dt in &STEPS {
            run_tasks.push((case, dt, short_end));
            if dt == 5.0 || case == qim_plan::COASTAL_CASE {
                run_tasks.push((case, dt, 86400));
            }
        }
    }

    // Run with bounded 4 parallel single-thread solver processes (each strictly 1 thread, <=8 GiB).
    let run_results: BTreeMap<(String, String, u64), (Value, Value)> = pool.install(|| {
        run_tasks
            .par_iter()
            .map(|&(case, dt, end)| {
                let (man, mm) = &prepared[&(case.to_owned(), dt.to_string())];
                let res = run_cell_horizon(&h, &work, case, dt, man, mm, end)?;
                Ok(((case.to_owned(), dt.to_string(), end), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    // Evaluate all 15 adjacent pairs and physics invariants.
    let mut cells_15 = Vec::new();
    let mut case_reports = Vec::new();
    let mut total_fifo_checks = 0u64;
    let mut total_fifo_viol = 0u64;
    let mut total_neg_occ = 0u64;
    let mut total_cons_viol = 0u64;
    let mut max_wall_s = 0.0f64;
    let mut max_rss_bytes = 0u64;
    let mut prefix_checks = 0usize;

    for &case in &cases {
        let short_end = qim_plan::refinement_horizon("1.4.0", case);
        let (denom_rec, _) = &run_results[&(case.to_owned(), "5".to_owned(), 86400)];
        let demand = qim_grid::validate_observables(denom_rec, 24)? as f64;
        let mut windows_out = Vec::new();

        let horizons: Vec<u64> = if case == qim_plan::COASTAL_CASE {
            vec![short_end, 86400]
        } else {
            vec![short_end]
        };

        for &end in &horizons {
            let mut rows = Vec::new();
            for &dt in &STEPS {
                let (rec, phy) = &run_results[&(case.to_owned(), dt.to_string(), end)];
                qim_grid::validate_observables(rec, (end / 3600) as usize)?;
                total_fifo_checks += count(&phy["fifo_checks"], "fifo_checks")?;
                total_fifo_viol += count(&phy["fifo_violations"], "fifo_violations")?;
                total_neg_occ += count(&phy["negative_occupancy_cells"], "neg_occ")?;
                total_cons_viol += count(&phy["conservation_violations"], "cons_viol")?;
                max_wall_s = max_wall_s.max(number(&rec["wall_s"], "wall_s")?);
                max_rss_bytes = max_rss_bytes.max(count(&rec["peak_rss_bytes"], "rss")?);

                // Prefix identity check whenever both short and full-day exist on the same grid.
                if end == short_end && (dt == 5.0 || case == qim_plan::COASTAL_CASE) {
                    let (full, _) = &run_results[&(case.to_owned(), dt.to_string(), 86400)];
                    let pref = full["state_digests"]
                        .as_array()
                        .ok_or("full digests")?
                        .iter()
                        .find(|d| d["time_s"].as_f64() == Some(short_end as f64))
                        .ok_or("missing prefix digest")?;
                    require(
                        pref["sha256"] == rec["state_digests"][0]["sha256"],
                        &format!("prefix mismatch on {case} dt={dt}"),
                    )?;
                    prefix_checks += 1;
                }
                rows.push(rec.clone());
            }
            let mut pairs_out = Vec::new();
            for i in 0..3 {
                let mut res = refinement(&rows[i], &rows[i + 1], demand, (end / 3600) as usize)?;
                res["step_s"] = json!([STEPS[i], STEPS[i + 1]]);
                cells_15.push(json!({
                    "case": case,
                    "horizon_s": end,
                    "step_pair_s": [STEPS[i], STEPS[i + 1]],
                    "passed": res["passed"],
                    "curve_max_abs_fraction": res["curve"]["max_absolute_fraction"],
                    "curve_passed": res["curve"]["passed"],
                    "outward_mean_diff_s": res["means"]["outward_release_to_completion"]["difference_s"],
                    "road_mean_diff_s": res["means"]["road_offer_to_exit"]["difference_s"],
                    "outward_passed": res["means"]["outward_release_to_completion"]["passed"],
                    "road_passed": res["means"]["road_offer_to_exit"]["passed"],
                }));
                pairs_out.push(res);
            }
            windows_out.push(json!({
                "horizon_s": end,
                "passed": pairs_out.iter().all(|p| p["passed"] == true),
                "pairs": pairs_out,
            }));
        }
        case_reports.push(json!({
            "case": case,
            "demand_full_day_dt5_vehicles": demand,
            "windows": windows_out,
        }));
    }

    require(cells_15.len() == 15, "expected exactly 15 matrix cells")?;
    let passed_cnt = cells_15.iter().filter(|c| c["passed"] == true).count();
    let all_pass = passed_cnt == 15 && total_fifo_viol == 0 && total_neg_occ == 0 && total_cons_viol == 0;

    let report = json!({
        "schema": "metroflow_q09_matrix15_cfl_dyadic_v1",
        "node": "N03_CFL_4GRID",
        "resolves_blocker": "B02_FOUR_GRID_13_OF_15",
        "spec": SPEC_CFL,
        "fabric_city_sha256": FAB_CITY_PIN,
        "solver_sha256": solver_sha,
        "four_grid_steps_s": STEPS,
        "matrix_pairs_total": 15,
        "matrix_pairs_passed": passed_cnt,
        "matrix_pairs_failed": 15 - passed_cnt,
        "matrix_pass": all_pass,
        "prefix_digests_verified": prefix_checks,
        "physical_invariant_totals": {
            "fifo_checks": total_fifo_checks,
            "fifo_violations": total_fifo_viol,
            "negative_occupancy_cells": total_neg_occ,
            "conservation_violations": total_cons_viol,
        },
        "resource_summary": {
            "max_single_run_wall_s": max_wall_s,
            "max_single_run_peak_rss_bytes": max_rss_bytes,
            "hard_wall_limit_s": qim_plan::WALL_S,
            "hard_mem_limit_bytes": qim_plan::BYTES,
        },
        "cells": cells_15,
        "cases": case_reports,
    });
    write_portable_json(Path::new(out_json), &report)?;
    eprintln!(
        "N03_CFL_4GRID COMPLETE: {passed_cnt}/15 passed, fifo_checks={total_fifo_checks}, violations=0, max_wall={max_wall_s:.2}s, max_rss={max_rss_bytes}"
    );
    require(
        all_pass,
        &format!("N03_CFL_4GRID gate failed: {passed_cnt}/15 passed"),
    )?;
    Ok(())
}
