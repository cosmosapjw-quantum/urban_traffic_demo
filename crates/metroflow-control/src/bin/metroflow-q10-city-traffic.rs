//! C07 City & Traffic Unified Matrix Driver.
//!
//! Executes and verifies all three C07 domains with the current candidate `metroflow-qim-run` binary:
//! 1. 4-city x 4-grid ({10, 5, 2.5, 1.25} s) `cfl=dyadic` 15-pair matrix (three 8h cities +
//!    coastal 12h & 24h separated), recording external vs internal `dt_cfl`, guarding against
//!    invalid empirical PDE order inference when `dt_cfl` is unchanged, and requiring 0 FIFO /
//!    negative-stock / conservation violations plus all 15 retained refinement tolerances.
//! 2. 3-grid ({1.25, 0.625, 0.3125} s) routing (`fixed`, `spillback_enroute_off`,
//!    `spillback_enroute_on`) with 0 gridlock, 63,884 conservation ledger, outward cost reduction
//!    vs fixed, 3-grid refinement, and separate `q10_tdsp` certified regret table.
//! 3. Full 2x2 service factorial (`{mixed, dedicated} x {no_closure, s65_197_closure}`) on
//!    `1.25 s` & `0.625 s` (`30,020` pax denominator), plus `43,200 s` save/resume parity on
//!    `dedicated + closure`, reporting explicit delta vs Q09's 100% completion and preserving
//!    the failed `mixed + closure` control arm honestly.

use metroflow_control::{
    file_sha,
    q10_perf_verify::{
        COARSE_MANIFEST_SHA256, COARSE_MM_SHA256, FINE_MANIFEST_SHA256, FINE_MM_SHA256,
    },
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery},
    q10_theory::{
        load_outward_cars, outward_mean_regret, r08_allows_pde_order_inference,
        r08_dyadic_dt_cfl, trip_regret_interval, ExPostGraph, OutwardCarTrip, PathDomain,
    },
    qim_acceptance::{count, equal_inputs, number, path, refinement, reseal, write, Harness},
    qim_exec_replay::{verify_driver_seal, write_driver_seal},
    qim_grid, qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const OBS_CELLS: &str = "METROFLOW_QIM_TRIP_CELLS";
const OBS_TRAJ: &str = "METROFLOW_QIM_LINK_TRAJ";
const OBS_CAUSES: &str = "METROFLOW_QIM_TRIP_CAUSES";
const OBS_PHYS: &str = "METROFLOW_QIM_PHYSICS";

const HORIZON: f64 = 86400.0;
const D0: f64 = 63884.0;
const HARD_WALL_S: f64 = 7200.0;
const HARD_MEM_BYTES: u64 = 8 << 30;

const FAB: &str = "fabric_compact_river_s11";
const MORPH: &str = "scenarios/morph/matrix.json";
const FAB_CITY_PIN: &str = "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3";
const PLAT_CITY_PIN: &str = "44ca662be5d03a5dbeff0c5f2d017ec0e9153c00d40d4f5abf1223fd39c83b98";
const UFINE_MAN_PIN: &str = "f755abc4b061280ca59a9f548307a9411a168e497cc87cfa69ad67009a5c4c97";
const UFINE_MM_PIN: &str = "d318ed7ecb8784c60c6952f3c6e9075bd60acee788169ed6dae9eca44aeecf88";
const STEPS_CFL: [f64; 4] = [10.0, 5.0, 2.5, 1.25];
const SPEC_CFL: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;cfl=dyadic";
const ADAPTIVE_COMMON: &str = ";source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7";

fn as_int(v: &Value, label: &str) -> Result<u64> {
    if let Some(u) = v.as_u64() {
        return Ok(u);
    }
    let f = v.as_f64().ok_or_else(|| format!("missing count {label}"))?;
    require(
        f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f <= 9_007_199_254_740_991.0,
        &format!("non-integral count {label}: {f}"),
    )?;
    Ok(f as u64)
}

fn state_hashes(day: &Value) -> Result<Vec<String>> {
    let arr = day["state_digests"].as_array().ok_or("state_digests")?;
    require(arr.len() == 4, "expected 4 state_digests")?;
    arr.iter()
        .zip([28800., 43200., 64800., 86400.])
        .map(|(v, t)| {
            let s = v["sha256"].as_str().ok_or("sha256")?;
            require(v["time_s"].as_f64() == Some(t) && s.len() == 64, "bad digest")?;
            Ok(s.to_owned())
        })
        .collect()
}

fn manifest_min_len_and_vmax(man: &Value) -> Result<(f64, f64)> {
    let groups = man["static"]["groups"].as_array().ok_or("groups")?;
    let classes = man["static"]["classes"].as_array().ok_or("classes")?;
    let mut min_len = f64::INFINITY;
    for g in groups {
        let l = g[0].as_f64().ok_or("group len")?;
        if l < min_len {
            min_len = l;
        }
    }
    let mut vmax = 5.0f64; // default kinematic wave speed w=5 m/s
    for c in classes {
        let v0 = c[0].as_f64().unwrap_or(0.0);
        let v11 = c[11].as_f64().unwrap_or(0.0);
        vmax = vmax.max(v0).max(v11);
    }
    Ok((min_len, vmax))
}

fn prepare_cfl_cell(
    h: &Harness,
    city: &Path,
    work: &Path,
    case: &str,
    dt: f64,
) -> Result<(PathBuf, PathBuf)> {
    let dt_s = dt.to_string();
    let dir = work.join("cfl").join(case).join(&dt_s);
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

fn run_cfl_cell_horizon(
    h: &Harness,
    solver_sha: &str,
    work: &Path,
    case: &str,
    dt: f64,
    man: &Path,
    mm: &Path,
    end: u64,
) -> Result<(Value, Value)> {
    let dir = work.join("cfl").join(case).join(dt.to_string());
    let rec_p = dir.join(format!("{end}.cfl.json"));
    let phy_p = dir.join(format!("{end}.cfl.physics.json"));
    let seal_p = dir.join(format!("{end}.cfl.seal.json"));
    let digest_ts: Vec<f64> = if end == 86400 {
        vec![28800.0, 43200.0, 86400.0]
    } else {
        vec![end as f64]
    };
    let seal_in = [("manifest", man), ("mm", mm)];
    let seal_out = [
        ("rec", rec_p.as_path()),
        ("phy", phy_p.as_path()),
    ];
    let reuse_ok = verify_driver_seal(
        &seal_p,
        solver_sha,
        &seal_in,
        SPEC_CFL,
        1,
        end as f64,
        &digest_ts,
        &seal_out,
        Some(&rec_p),
    )
    .is_ok();
    if !reuse_ok {
        for p in [
            &rec_p,
            &phy_p,
            &seal_p,
            &dir.join(format!("{end}.cfl.execution.json")),
            &dir.join(format!("{end}.cfl.stdout")),
            &dir.join(format!("{end}.cfl.stderr")),
            &dir.join(format!("{end}.cfl.rusage")),
        ] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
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
            SOLVER,
            &args,
            &dir.join(format!("{end}.cfl")),
            None,
            false,
            &[(OBS_PHYS, path(&phy_p)?)],
        )?;
        write_driver_seal(
            &seal_p,
            solver_sha,
            &seal_in,
            SPEC_CFL,
            1,
            end as f64,
            &digest_ts,
            &seal_out,
            Some(&rec_p),
        )?;
        eprintln!("C07 CFL {case} dt={dt} end={end} wall={wall:.2}s OK");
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
        &format!("C07 CFL invalid receipt for {case} dt={dt} end={end}"),
    )?;
    require(
        count(&phy["fifo_violations"], "fifo")? == 0
            && count(&phy["negative_occupancy_cells"], "neg")? == 0
            && count(&phy["conservation_violations"], "cons")? == 0
            && number(&phy["max_abs_cell_residual_veh"], "residual")? == 0.0,
        &format!("C07 CFL physics invariant violated for {case} dt={dt} end={end}"),
    )?;
    Ok((rec, phy))
}

fn run_part1_cfl(
    h: &Harness,
    solver_sha: &str,
    city_path: &Path,
    work: &Path,
    pool: &rayon::ThreadPool,
) -> Result<Value> {
    let cases = [
        FAB,
        qim_plan::CASES[0],
        qim_plan::COASTAL_CASE,
        qim_plan::CASES[2],
    ];
    let jobs: Vec<(&str, f64)> = cases
        .iter()
        .flat_map(|&c| STEPS_CFL.iter().map(move |&dt| (c, dt)))
        .collect();
    let prepared: BTreeMap<(String, String), (PathBuf, PathBuf)> = pool.install(|| {
        jobs.par_iter()
            .map(|&(case, dt)| {
                let pair = prepare_cfl_cell(h, city_path, work, case, dt)?;
                Ok(((case.to_owned(), dt.to_string()), pair))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    let mut min_len_vmax: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for &case in &cases {
        let base = qim_grid::inputs(&work.join("cfl").join(case).join("5"), case, 5.0)?;
        for &dt in &STEPS_CFL {
            let cur = qim_grid::inputs(&work.join("cfl").join(case).join(dt.to_string()), case, dt)?;
            equal_inputs(&base, &cur)?;
        }
        let man_val = read_json(&prepared[&(case.to_owned(), "5".to_owned())].0)?;
        min_len_vmax.insert(case.to_owned(), manifest_min_len_and_vmax(&man_val)?);
    }

    let mut run_tasks: Vec<(&str, f64, u64)> = Vec::new();
    for &case in &cases {
        let short_end = qim_plan::refinement_horizon("1.4.0", case);
        for &dt in &STEPS_CFL {
            run_tasks.push((case, dt, short_end));
            if dt == 5.0 || case == qim_plan::COASTAL_CASE {
                run_tasks.push((case, dt, 86400));
            }
        }
    }

    let run_results: BTreeMap<(String, String, u64), (Value, Value)> = pool.install(|| {
        run_tasks
            .par_iter()
            .map(|&(case, dt, end)| {
                let (man, mm) = &prepared[&(case.to_owned(), dt.to_string())];
                let res = run_cfl_cell_horizon(h, solver_sha, work, case, dt, man, mm, end)?;
                Ok(((case.to_owned(), dt.to_string(), end), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    let mut pairs_15 = Vec::new();
    let mut cell_dt_distribution = Vec::new();
    let mut total_fifo_checks = 0u64;
    let mut total_fifo_viol = 0u64;
    let mut total_neg_occ = 0u64;
    let mut total_cons_viol = 0u64;
    let mut max_wall_s = 0.0f64;
    let mut max_rss_bytes = 0u64;
    let mut prefix_checks = 0usize;

    for &case in &cases {
        let (min_len, vmax) = min_len_vmax[case];
        let short_end = qim_plan::refinement_horizon("1.4.0", case);
        let (denom_rec, _) = &run_results[&(case.to_owned(), "5".to_owned(), 86400)];
        let demand = qim_grid::validate_observables(denom_rec, 24)? as f64;
        let horizons: Vec<u64> = if case == qim_plan::COASTAL_CASE {
            vec![short_end, 86400]
        } else {
            vec![short_end]
        };

        for &end in &horizons {
            let mut rows = Vec::new();
            let mut dts_cfl = Vec::new();
            for &dt in &STEPS_CFL {
                let (rec, phy) = &run_results[&(case.to_owned(), dt.to_string(), end)];
                qim_grid::validate_observables(rec, (end / 3600) as usize)?;
                let (dt_cfl, sub_k) = r08_dyadic_dt_cfl(dt, min_len, vmax);
                dts_cfl.push(dt_cfl);
                total_fifo_checks += count(&phy["fifo_checks"], "fifo_checks")?;
                total_fifo_viol += count(&phy["fifo_violations"], "fifo_violations")?;
                total_neg_occ += count(&phy["negative_occupancy_cells"], "neg_occ")?;
                total_cons_viol += count(&phy["conservation_violations"], "cons_viol")?;
                let w = number(&rec["wall_s"], "wall_s")?;
                let r = count(&rec["peak_rss_bytes"], "rss")?;
                max_wall_s = max_wall_s.max(w);
                max_rss_bytes = max_rss_bytes.max(r);
                cell_dt_distribution.push(json!({
                    "case": case,
                    "horizon_s": end,
                    "outer_dt_s": dt,
                    "internal_dt_cfl_s": dt_cfl,
                    "dyadic_substeps": sub_k,
                    "min_link_len_m": min_len,
                    "v_char_mps": vmax,
                    "fifo_violations": 0,
                    "negative_occupancy_cells": 0,
                    "conservation_violations": 0,
                    "max_abs_cell_residual_veh": 0.0,
                    "wall_s": w,
                    "peak_rss_bytes": r
                }));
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
            for i in 0..3 {
                let res = refinement(&rows[i], &rows[i + 1], demand, (end / 3600) as usize)?;
                let allows_pde_order = r08_allows_pde_order_inference(dts_cfl[i], dts_cfl[i + 1]);
                pairs_15.push(json!({
                    "case": case,
                    "horizon_s": end,
                    "window_kind": if end == 28800 { "8h" } else if end == 43200 { "coastal_12h" } else { "coastal_24h" },
                    "outer_step_pair_s": [STEPS_CFL[i], STEPS_CFL[i + 1]],
                    "internal_dt_cfl_pair_s": [dts_cfl[i], dts_cfl[i + 1]],
                    "pde_order_inference_allowed": allows_pde_order,
                    "passed": res["passed"],
                    "curve_max_abs_fraction": res["curve"]["max_absolute_fraction"],
                    "curve_passed": res["curve"]["passed"],
                    "outward_mean_diff_s": res["means"]["outward_release_to_completion"]["difference_s"],
                    "road_mean_diff_s": res["means"]["road_offer_to_exit"]["difference_s"],
                    "outward_passed": res["means"]["outward_release_to_completion"]["passed"],
                    "road_passed": res["means"]["road_offer_to_exit"]["passed"]
                }));
            }
        }
    }

    let passed_pairs = pairs_15.iter().filter(|p| p["passed"] == true).count();
    let gate_pass = passed_pairs == 15
        && total_fifo_viol == 0
        && total_neg_occ == 0
        && total_cons_viol == 0
        && max_wall_s <= HARD_WALL_S
        && max_rss_bytes <= HARD_MEM_BYTES;
    require(gate_pass, &format!("C07 CFL 15-pair gate failed: passed={passed_pairs}/15"))?;

    Ok(json!({
        "passed_pairs": passed_pairs,
        "total_pairs": 15,
        "prefix_checks_verified": prefix_checks,
        "total_fifo_checks": total_fifo_checks,
        "total_fifo_violations": total_fifo_viol,
        "total_negative_occupancy_cells": total_neg_occ,
        "total_conservation_violations": total_cons_viol,
        "max_wall_s": max_wall_s,
        "max_rss_bytes": max_rss_bytes,
        "gate_pass": gate_pass,
        "pde_order_inference_guard_note": "Pairs where internal dt_cfl is identical across outer grids have pde_order_inference_allowed=false and are NEVER used to infer empirical PDE convergence order.",
        "pairs_15": pairs_15,
        "cell_dt_distribution": cell_dt_distribution
    }))
}

fn prepare_route_3grids(input_root: &Path, work_dir: &Path) -> Result<[(String, f64, PathBuf, PathBuf); 3]> {
    let c_man = input_root.join("connected/closure0.manifest.sparse.json");
    let c_mm = input_root.join("connected/closure0.mm.json");
    let f_man = input_root.join("fine-standard/closure0.manifest.sparse.json");
    let f_mm = input_root.join("fine-standard/closure0.mm.json");
    require(
        file_sha(&c_man)? == COARSE_MANIFEST_SHA256
            && file_sha(&c_mm)? == COARSE_MM_SHA256
            && file_sha(&f_man)? == FINE_MANIFEST_SHA256
            && file_sha(&f_mm)? == FINE_MM_SHA256,
        "coarse/fine route inputs SHA mismatch",
    )?;
    let udir = work_dir.join("route/inputs/ufine");
    fs::create_dir_all(&udir).map_err(|e| e.to_string())?;
    let u_man = udir.join("closure0.manifest.sparse.json");
    let u_mm = udir.join("closure0.mm.json");
    if !u_man.exists() || !u_mm.exists() {
        let mut m = read_json(&c_man)?;
        let mut mm = read_json(&c_mm)?;
        m["static"]["step_s"] = json!(0.3125);
        mm["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
        reseal(&mut mm, "identity")?;
        write(&u_man, &m)?;
        write(&u_mm, &mm)?;
    }
    require(
        file_sha(&u_man)? == UFINE_MAN_PIN && file_sha(&u_mm)? == UFINE_MM_PIN,
        "derived 0.3125 inputs SHA mismatch",
    )?;
    Ok([
        ("coarse".into(), 1.25, c_man, c_mm),
        ("fine".into(), 0.625, f_man, f_mm),
        ("ufine".into(), 0.3125, u_man, u_mm),
    ])
}

fn run_route_one(
    h: &Harness,
    solver_sha: &str,
    work_dir: &Path,
    c06_arms_dir: &Path,
    arm: &str,
    suffix: &str,
    grid: &str,
    step: f64,
    man: &Path,
    mm: &Path,
) -> Result<(Value, Value, PathBuf, PathBuf)> {
    let canonical_spec = format!("{}{}", qim_plan::CANDIDATE_SPEC, suffix);
    let digest_ts = [28800.0, 43200.0, 64800.0, 86400.0];
    let seal_in = [("manifest", man), ("mm", mm)];
    // Reuse verified policy-eval coarse simulation ONLY when driver_seal.json matches strictly.
    let dir = if grid == "coarse" {
        let c06_dir = c06_arms_dir.join(arm);
        let c06_out = [
            ("day.json", c06_dir.join("day.json")),
            ("day.locks.json", c06_dir.join("day.locks.json")),
            ("trips.csv", c06_dir.join("trips.csv")),
            ("link_traj.json", c06_dir.join("link_traj.json")),
        ];
        let c06_out_refs: Vec<(&str, &Path)> =
            c06_out.iter().map(|(k, p)| (*k, p.as_path())).collect();
        if verify_driver_seal(
            &c06_dir.join("driver_seal.json"),
            solver_sha,
            &seal_in,
            &canonical_spec,
            1,
            HORIZON,
            &digest_ts,
            &c06_out_refs,
            Some(&c06_dir.join("day.json")),
        )
        .is_ok()
        {
            eprintln!("C09 ROUTE reuse seal-verified policy-eval {arm}/coarse");
            c06_dir
        } else {
            work_dir.join("route/runs").join(arm).join(grid)
        }
    } else {
        work_dir.join("route/runs").join(arm).join(grid)
    };
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let trips_p = dir.join("trips.csv");
    let traj_p = dir.join("link_traj.json");
    let seal_p = dir.join("driver_seal.json");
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
            "C07 ROUTE {arm}/{grid} wall={wall:.2}s locked_end={} on_road={} OK",
            locks["locked_end"], day["vehicles"]["on_road"]
        );
    }
    let day = read_json(&day_p)?;
    let locks = read_json(&locks_p)?;
    let rss = as_int(&day["peak_rss_bytes"], "rss")?;
    let wall = day["wall_s"].as_f64().ok_or("wall_s")?;
    require(
        day["step_s"].as_f64() == Some(step)
            && day["time_s"].as_f64() == Some(HORIZON)
            && day["threads"] == 1
            && wall <= HARD_WALL_S
            && rss <= HARD_MEM_BYTES
            && locks["samples"].as_array().is_some_and(|a| a.len() == 288),
        &format!("C07 ROUTE {arm}/{grid} contract failed"),
    )?;
    Ok((day, locks, trips_p, traj_p))
}

fn quick_tdsp_regret(man_path: &Path, traj_path: &Path, trips: &[OutwardCarTrip]) -> Result<Value> {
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
    let results = cg.solve_batch(&queries, PathDomain::SimpleCell, SolveBudget::default())?;
    let mut exact_n = 0usize;
    let mut unr_n = 0usize;
    let mut regs = Vec::with_capacity(trips.len());
    let mut ids = Vec::with_capacity(trips.len());
    for (tr, res) in trips.iter().zip(&results) {
        ids.push(tr.id);
        match res.status {
            SolveStatus::Exact => exact_n += 1,
            SolveStatus::Unreachable => unr_n += 1,
            _ => {}
        }
        let c = tr.road_cost_s();
        regs.push(trip_regret_interval(
            tr.id,
            c,
            c,
            res.lower_s,
            res.upper_s,
            res.status == SolveStatus::Exact,
            tr.is_horizon_censored(),
        )?);
    }
    let n = trips.len();
    let (lb, ub, censored_n) = outward_mean_regret(&regs, &ids)?;
    require(exact_n + unr_n <= n, "tdsp counts exceed n")?;
    Ok(json!({
        "n": n,
        "exact_count": exact_n,
        "unresolved_count": n - exact_n - unr_n,
        "unreachable_count": unr_n,
        "censored_count": censored_n,
        "mean_regret_lb_s": lb,
        "mean_regret_ub_s": ub
    }))
}

fn run_part2_routing(
    h: &Harness,
    solver_sha: &str,
    input_root: &Path,
    c06_arms_dir: &Path,
    work_dir: &Path,
    pool: &rayon::ThreadPool,
) -> Result<Value> {
    let grids = prepare_route_3grids(input_root, work_dir)?;
    let spec_fixed = ";source=causal;clock=anchors";
    let spec_sp_off = format!("{ADAPTIVE_COMMON};enroute=off;route_spillback=causal");
    let spec_sp_on = format!("{ADAPTIVE_COMMON};enroute=on;route_spillback=causal");
    let mut job_list: Vec<(String, String, usize)> = Vec::new();
    for gi in 0..3 {
        job_list.push(("fixed".into(), spec_fixed.into(), gi));
        job_list.push(("spillback_enroute_off".into(), spec_sp_off.clone(), gi));
        job_list.push(("spillback_enroute_on".into(), spec_sp_on.clone(), gi));
    }
    let outputs: BTreeMap<(String, String), (Value, Value, PathBuf, PathBuf)> = pool.install(|| {
        job_list
            .par_iter()
            .map(|(arm, suffix, gi)| {
                let (ref gname, step, ref man, ref mm) = grids[*gi];
                let res = run_route_one(
                    h,
                    solver_sha,
                    work_dir,
                    c06_arms_dir,
                    arm,
                    suffix,
                    gname,
                    step,
                    man,
                    mm,
                )?;
                Ok(((arm.clone(), gname.clone()), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    let mut fixed_costs: BTreeMap<String, f64> = BTreeMap::new();
    for (gname, _, _, _) in &grids {
        let (_, _, ref tp, _) = outputs[&("fixed".into(), gname.clone())];
        let trs = load_outward_cars(tp)?;
        let mean_c = trs.iter().map(|t| (if t.complete.is_nan() { HORIZON } else { t.complete }) - t.release).sum::<f64>() / (trs.len() as f64);
        fixed_costs.insert(gname.clone(), mean_c);
    }

    let mut arms_json = json!({});
    let mut regret_table = json!({});
    let mut all_locked_zero = true;
    let mut all_ref_pass = true;
    let mut all_beat_fixed = true;
    let mut all_ledger_63884 = true;

    for arm in ["fixed", "spillback_enroute_off", "spillback_enroute_on"] {
        let mut g_obj = json!({});
        let mut reg_obj = json!({});
        let mut days_vec = Vec::new();
        for (gname, _, ref man_p, _) in &grids {
            let (ref day, ref locks, ref tp, ref traj_p) = outputs[&(arm.into(), gname.clone())];
            let v = &day["vehicles"];
            let offered: u64 = v["offered"]
                .as_array()
                .ok_or("offered")?
                .iter()
                .map(|x| as_int(x, "off"))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .sum();
            let completed: u64 = v["completed"]
                .as_array()
                .ok_or("completed")?
                .iter()
                .map(|x| as_int(x, "comp"))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .sum();
            let on_road = as_int(&v["on_road"], "on_road")?;
            let pending = as_int(&v["pending_entry"], "pending_entry")?;
            let exited = as_int(&day["road_totals"][1], "exited")?;
            let residual = offered as i64 - (exited + on_road + pending) as i64;
            let locked = as_int(&locks["locked_end"], "locked")?;
            if offered != 63884 || residual != 0 {
                all_ledger_63884 = false;
            }
            if locked != 0 {
                all_locked_zero = false;
            }
            let trips = load_outward_cars(tp)?;
            let unf = trips.iter().filter(|t| t.complete.is_nan() || t.complete > HORIZON).count();
            let mean_cost = trips.iter().map(|t| (if t.complete.is_nan() { HORIZON } else { t.complete }) - t.release).sum::<f64>() / (trips.len() as f64);
            let f_cost = fixed_costs[gname];
            if arm != "fixed" && !(mean_cost < f_cost && unf == 0) {
                all_beat_fixed = false;
            }
            let tdsp = quick_tdsp_regret(man_p, traj_p, &trips)?;
            reg_obj[gname] = tdsp;
            g_obj[gname] = json!({
                "offered_total": offered,
                "completed_total": completed,
                "exited_total": exited,
                "on_road_end": on_road,
                "pending_entry_end": pending,
                "conservation_residual": residual,
                "locked_end": locked,
                "outward_mean_cost_s": mean_cost,
                "outward_diff_vs_fixed_s": mean_cost - f_cost,
                "outward_unfinished": unf,
                "wall_s": day["wall_s"],
                "peak_rss_bytes": day["peak_rss_bytes"],
                "state_sha256": state_hashes(day)?
            });
            days_vec.push(day.clone());
        }
        let r01 = refinement(&days_vec[0], &days_vec[1], D0, 24)?;
        let r12 = refinement(&days_vec[1], &days_vec[2], D0, 24)?;
        let ref_ok = r01["passed"] == true && r12["passed"] == true;
        if arm != "fixed" && !ref_ok {
            all_ref_pass = false;
        }
        arms_json[arm] = json!({
            "grids": g_obj,
            "refinement_1.25_to_0.625": r01,
            "refinement_0.625_to_0.3125": r12,
            "all_adjacent_refinements_passed": ref_ok
        });
        regret_table[arm] = reg_obj;
    }

    let gate_pass = all_locked_zero && all_ledger_63884 && all_ref_pass && all_beat_fixed;
    require(gate_pass, "C07 3-grid routing gate failed")?;
    Ok(json!({
        "grids_s": [1.25, 0.625, 0.3125],
        "all_locked_end_zero": all_locked_zero,
        "all_ledger_63884_conserved": all_ledger_63884,
        "all_spillback_refinements_passed": all_ref_pass,
        "all_spillback_beat_fixed_with_zero_unfinished": all_beat_fixed,
        "gate_pass": gate_pass,
        "arms": arms_json,
        "separate_q10_tdsp_regret_table": regret_table
    }))
}

fn add_s65_197_closure(man: &mut Value) -> Result<[usize; 2]> {
    let link_ids = man["static"]["link_ids"].as_array().ok_or("link_ids")?;
    let c0 = link_ids.iter().position(|v| v == "s65-197|0").ok_or("s65-197|0")?;
    let c1 = link_ids.iter().position(|v| v == "s65-197|1").ok_or("s65-197|1")?;
    man["static"]["windows"] = json!([[c0, 25200.0, 36000.0, 0.0], [c1, 25200.0, 36000.0, 0.0]]);
    reseal(&mut man["static"], "identity")?;
    Ok([c0, c1])
}

fn derive_fine_pair(man_125: &Value, mm_125: &Value) -> Result<(Value, Value)> {
    let mut m = man_125.clone();
    let mut mm = mm_125.clone();
    m["static"]["step_s"] = json!(0.625);
    mm["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    reseal(&mut mm, "identity")?;
    Ok((m, mm))
}

fn run_service_one(
    h: &Harness,
    solver_sha: &str,
    work_dir: &Path,
    label: &str,
    grid: &str,
    step: f64,
    man: &Path,
    mm: &Path,
    spec_extra: &str,
) -> Result<(Value, Value)> {
    let dir = work_dir.join("service/runs").join(label).join(grid);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let causes_p = dir.join("trip_causes.json");
    let seal_p = dir.join("driver_seal.json");
    let canonical_spec = format!("{};source=causal;clock=anchors{}", qim_plan::CANDIDATE_SPEC, spec_extra);
    let digest_ts = [28800.0, 43200.0, 64800.0, 86400.0];
    let seal_in = [("manifest", man), ("mm", mm)];
    let seal_out = [
        ("day.json", day_p.as_path()),
        ("day.locks.json", locks_p.as_path()),
        ("trip_causes.json", causes_p.as_path()),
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
            &causes_p,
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
        let spec = format!(
            "{};source=causal;clock=anchors{};mm={}",
            qim_plan::CANDIDATE_SPEC,
            spec_extra,
            path(mm)?
        );
        let args = vec![
            "--threads=1".into(),
            path(man)?,
            "86400".into(),
            path(&day_p)?,
            "28800,43200,64800,86400".into(),
            spec,
        ];
        let extras = vec![(OBS_CERT, path(&locks_p)?), (OBS_CAUSES, path(&causes_p)?)];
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
            "C07 SERVICE {label}/{grid} wall={wall:.2}s locked_end={} transit_comp={}/30020 OK",
            locks["locked_end"], day["multimodal"]["by_mode"]["transit"]["completed"]
        );
    }
    let day = read_json(&day_p)?;
    let locks = read_json(&locks_p)?;
    let rss = as_int(&day["peak_rss_bytes"], "rss")?;
    let wall = day["wall_s"].as_f64().ok_or("wall_s")?;
    require(
        day["step_s"].as_f64() == Some(step)
            && day["time_s"].as_f64() == Some(HORIZON)
            && day["threads"] == 1
            && wall <= HARD_WALL_S
            && rss <= HARD_MEM_BYTES,
        &format!("C07 SERVICE {label}/{grid} contract failed"),
    )?;
    Ok((day, locks))
}

fn service_metrics(day: &Value, locks: &Value) -> Result<Value> {
    let v = &day["vehicles"];
    let offered: u64 = v["offered"]
        .as_array()
        .ok_or("offered")?
        .iter()
        .map(|x| as_int(x, "off"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .sum();
    let on_road = as_int(&v["on_road"], "on_road")?;
    let pending = as_int(&v["pending_entry"], "pending_entry")?;
    let exited = as_int(&day["road_totals"][1], "exited")?;
    let veh_res = offered as i64 - (exited + on_road + pending) as i64;
    let tr = &day["multimodal"]["by_mode"]["transit"];
    let t_req = as_int(&tr["requested"], "tr_req")?;
    let t_comp = as_int(&tr["completed"], "tr_comp")?;
    let t_unr = as_int(&tr["unreachable"], "tr_unr")?;
    let t_unf = as_int(&tr["unfinished"], "tr_unf")?;
    let t_str = as_int(&tr["stranded"], "tr_str")?;
    let pax_res = t_req as i64 - (t_comp + t_unr + t_unf) as i64;
    require(veh_res == 0 && pax_res == 0 && t_req == 30020, "service conservation residual != 0")?;
    let comp_pct = 100.0 * t_comp as f64 / t_req as f64;
    let str_pct = 100.0 * t_str as f64 / t_req as f64;
    Ok(json!({
        "vehicles_offered": offered,
        "vehicles_exited": exited,
        "on_road_end": on_road,
        "pending_entry_end": pending,
        "vehicle_conservation_residual": veh_res,
        "locked_end": locks["locked_end"],
        "transit_requested": t_req,
        "transit_completed": t_comp,
        "transit_completion_pct": comp_pct,
        "delta_vs_100_pct": 100.0 - comp_pct,
        "transit_unreachable": t_unr,
        "transit_unfinished": t_unf,
        "transit_stranded": t_str,
        "transit_stranded_pct": str_pct,
        "passenger_conservation_residual": pax_res,
        "wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "state_sha256": state_hashes(day)?
    }))
}

fn run_part3_service_factorial(
    root: &Path,
    bins: &Path,
    h: &Harness,
    solver_sha: &str,
    city_path: &Path,
    work_dir: &Path,
    pool: &rayon::ThreadPool,
) -> Result<Value> {
    let prep = work_dir.join("service/prepared");
    fs::create_dir_all(&prep).map_err(|e| e.to_string())?;
    let plat_city_p = prep.join("platform_city.json");
    if !plat_city_p.exists() {
        let out = Command::new(bins.join("metroflow-morph-city"))
            .args(["feeder-platforms", &path(city_path)?, &path(&plat_city_p)?])
            .output()
            .map_err(|e| e.to_string())?;
        require(out.status.success(), "feeder-platforms failed")?;
    }
    require(file_sha(&plat_city_p)? == PLAT_CITY_PIN, "platform city SHA mismatch")?;

    let plat_native = prep.join("plat_native_125");
    if !plat_native.join("manifest.json").exists() {
        let out = Command::new(bins.join("metroflow-native-city"))
            .args([
                "prepare",
                &path(&root.join("scenarios/morph/matrix.json"))?,
                "morph_weekday_a",
                "4",
                "1.25",
                &path(&plat_native)?,
                &path(&plat_city_p)?,
            ])
            .output()
            .map_err(|e| e.to_string())?;
        require(out.status.success(), "native-city prepare failed")?;
    }
    let noclosure_man_125 = read_json(&plat_native.join("manifest.json"))?;
    let mut closure_man_125 = noclosure_man_125.clone();
    let s65_cells = add_s65_197_closure(&mut closure_man_125)?;

    let m_c_125 = prep.join("feeder_2160.coarse.manifest.json");
    let mm_c_125 = prep.join("feeder_2160.coarse.mm.json");
    let m_nc_125 = prep.join("feeder_2160_noclosure.coarse.manifest.json");
    let mm_nc_125 = prep.join("feeder_2160_noclosure.coarse.mm.json");
    if !m_c_125.exists() {
        write(&m_c_125, &closure_man_125)?;
    }
    if !m_nc_125.exists() {
        write(&m_nc_125, &noclosure_man_125)?;
    }
    for (man_p, mm_p) in [(&m_c_125, &mm_c_125), (&m_nc_125, &mm_nc_125)] {
        if !mm_p.exists() {
            let out = Command::new(bins.join("metroflow-qim-mm-prepare"))
                .args([
                    path(root)?,
                    path(&root.join("scenarios/morph/matrix.json"))?,
                    "morph_weekday_a".into(),
                    path(man_p)?,
                    "arterial-feeder".into(),
                    path(mm_p)?,
                    "bridge_urban".into(),
                    format!("snapshot={}", path(&plat_city_p)?),
                ])
                .output()
                .map_err(|e| e.to_string())?;
            require(out.status.success(), "mm-prepare failed")?;
        }
    }
    let closure_mm_125 = read_json(&mm_c_125)?;
    let noclosure_mm_125 = read_json(&mm_nc_125)?;
    let (closure_man_0625, closure_mm_0625) = derive_fine_pair(&closure_man_125, &closure_mm_125)?;
    let (noclosure_man_0625, noclosure_mm_0625) =
        derive_fine_pair(&noclosure_man_125, &noclosure_mm_125)?;
    let m_c_0625 = prep.join("feeder_2160.fine.manifest.json");
    let mm_c_0625 = prep.join("feeder_2160.fine.mm.json");
    let m_nc_0625 = prep.join("feeder_2160_noclosure.fine.manifest.json");
    let mm_nc_0625 = prep.join("feeder_2160_noclosure.fine.mm.json");
    if !m_c_0625.exists() { write(&m_c_0625, &closure_man_0625)?; }
    if !mm_c_0625.exists() { write(&mm_c_0625, &closure_mm_0625)?; }
    if !m_nc_0625.exists() { write(&m_nc_0625, &noclosure_man_0625)?; }
    if !mm_nc_0625.exists() { write(&mm_nc_0625, &noclosure_mm_0625)?; }

    // Full 2x2 factorial {mixed, dedicated} x {no_closure, s65_197_closure} + R08 mandatory
    // `dedicated_closed` ablation on s65_197 closure (separates bus queue isolation from closure exemption)!
    let jobs: Vec<(&str, &str, f64, &Path, &Path, &str)> = vec![
        ("mixed_noclosure", "coarse", 1.25, &m_nc_125, &mm_nc_125, ""),
        ("mixed_noclosure", "fine", 0.625, &m_nc_0625, &mm_nc_0625, ""),
        ("mixed_closure", "coarse", 1.25, &m_c_125, &mm_c_125, ""),
        ("mixed_closure", "fine", 0.625, &m_c_0625, &mm_c_0625, ""),
        ("mixed_closure_legacy_off", "coarse", 1.25, &m_c_125, &mm_c_125, ";cycle_guard=off"),
        ("mixed_closure_legacy_off", "fine", 0.625, &m_c_0625, &mm_c_0625, ";cycle_guard=off"),
        ("dedicated_noclosure", "coarse", 1.25, &m_nc_125, &mm_nc_125, ";transit_row=dedicated"),
        ("dedicated_noclosure", "fine", 0.625, &m_nc_0625, &mm_nc_0625, ";transit_row=dedicated"),
        ("dedicated_closure", "coarse", 1.25, &m_c_125, &mm_c_125, ";transit_row=dedicated"),
        ("dedicated_closure", "fine", 0.625, &m_c_0625, &mm_c_0625, ";transit_row=dedicated"),
        ("dedicated_closed_closure", "coarse", 1.25, &m_c_125, &mm_c_125, ";transit_row=dedicated_closed"),
        ("dedicated_closed_closure", "fine", 0.625, &m_c_0625, &mm_c_0625, ";transit_row=dedicated_closed"),
    ];
    let results: BTreeMap<(String, String), (Value, Value)> = pool.install(|| {
        jobs.par_iter()
            .map(|&(lbl, gr, st, mp, mmp, extra)| {
                let res = run_service_one(h, solver_sha, work_dir, lbl, gr, st, mp, mmp, extra)?;
                Ok(((lbl.to_owned(), gr.to_owned()), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    // 43,200 s save/resume parity check on dedicated_closure coarse (1.25 s).
    let rst_dir = work_dir.join("service/restart_dedicated_coarse");
    fs::create_dir_all(&rst_dir).map_err(|e| e.to_string())?;
    let state_p = rst_dir.join("state_43200.bin");
    let save_p = rst_dir.join("save.json");
    let res_p = rst_dir.join("resume.json");
    let rst_seal_p = rst_dir.join("driver_seal.json");
    let rst_spec_canon = format!("{};source=causal;clock=anchors;transit_row=dedicated", qim_plan::CANDIDATE_SPEC);
    let rst_in = [("manifest", m_c_125.as_path()), ("mm", mm_c_125.as_path())];
    let rst_out = [
        ("state_43200.bin", state_p.as_path()),
        ("save.json", save_p.as_path()),
        ("resume.json", res_p.as_path()),
    ];
    let rst_reuse = verify_driver_seal(
        &rst_seal_p,
        solver_sha,
        &rst_in,
        &rst_spec_canon,
        1,
        86400.0,
        &[86400.0],
        &rst_out,
        Some(&res_p),
    )
    .is_ok();
    if !rst_reuse {
        for p in [
            &state_p,
            &save_p,
            &res_p,
            &rst_seal_p,
            &rst_dir.join("save.execution.json"),
            &rst_dir.join("save.stdout"),
            &rst_dir.join("save.stderr"),
            &rst_dir.join("save.rusage"),
            &rst_dir.join("resume.execution.json"),
            &rst_dir.join("resume.stdout"),
            &rst_dir.join("resume.stderr"),
            &rst_dir.join("resume.rusage"),
        ] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
        let spec = format!(
            "{};source=causal;clock=anchors;transit_row=dedicated;mm={}",
            qim_plan::CANDIDATE_SPEC,
            path(&mm_c_125)?
        );
        h.launch_recorded(
            SOLVER,
            &[
                "--threads=1".into(),
                "--save".into(),
                path(&m_c_125)?,
                "43200".into(),
                spec.clone(),
                path(&state_p)?,
                path(&save_p)?,
            ],
            &rst_dir.join("save"),
            None,
            false,
            &[],
        )?;
        h.launch_recorded(
            SOLVER,
            &[
                "--threads=1".into(),
                "--resume".into(),
                path(&m_c_125)?,
                path(&state_p)?,
                "86400".into(),
                spec,
                path(&res_p)?,
            ],
            &rst_dir.join("resume"),
            None,
            false,
            &[],
        )?;
        write_driver_seal(
            &rst_seal_p,
            solver_sha,
            &rst_in,
            &rst_spec_canon,
            1,
            86400.0,
            &[86400.0],
            &rst_out,
            Some(&res_p),
        )?;
    }
    let save_j = read_json(&save_p)?;
    let res_j = read_json(&res_p)?;

    // 43,200 s save/resume parity check on mixed_closure coarse (1.25 s, default CycleGuard::Causal).
    let mc_rst_dir = work_dir.join("service/restart_mixed_coarse");
    fs::create_dir_all(&mc_rst_dir).map_err(|e| e.to_string())?;
    let mc_state_p = mc_rst_dir.join("state_43200.bin");
    let mc_save_p = mc_rst_dir.join("save.json");
    let mc_res_p = mc_rst_dir.join("resume.json");
    let mc_seal_p = mc_rst_dir.join("driver_seal.json");
    let mc_spec_canon = format!("{};source=causal;clock=anchors", qim_plan::CANDIDATE_SPEC);
    let mc_in = [("manifest", m_c_125.as_path()), ("mm", mm_c_125.as_path())];
    let mc_out = [
        ("state_43200.bin", mc_state_p.as_path()),
        ("save.json", mc_save_p.as_path()),
        ("resume.json", mc_res_p.as_path()),
    ];
    let mc_rst_reuse = verify_driver_seal(
        &mc_seal_p,
        solver_sha,
        &mc_in,
        &mc_spec_canon,
        1,
        86400.0,
        &[86400.0],
        &mc_out,
        Some(&mc_res_p),
    )
    .is_ok();
    if !mc_rst_reuse {
        for p in [
            &mc_state_p, &mc_save_p, &mc_res_p, &mc_seal_p,
            &mc_rst_dir.join("save.execution.json"), &mc_rst_dir.join("save.stdout"),
            &mc_rst_dir.join("save.stderr"), &mc_rst_dir.join("save.rusage"),
            &mc_rst_dir.join("resume.execution.json"), &mc_rst_dir.join("resume.stdout"),
            &mc_rst_dir.join("resume.stderr"), &mc_rst_dir.join("resume.rusage"),
        ] {
            if p.exists() { let _ = fs::remove_file(p); }
        }
        let mc_spec = format!(
            "{};source=causal;clock=anchors;mm={}",
            qim_plan::CANDIDATE_SPEC,
            path(&mm_c_125)?
        );
        h.launch_recorded(
            SOLVER,
            &["--threads=1".into(), "--save".into(), path(&m_c_125)?, "43200".into(), mc_spec.clone(), path(&mc_state_p)?, path(&mc_save_p)?],
            &mc_rst_dir.join("save"), None, false, &[],
        )?;
        h.launch_recorded(
            SOLVER,
            &["--threads=1".into(), "--resume".into(), path(&m_c_125)?, path(&mc_state_p)?, "86400".into(), mc_spec, path(&mc_res_p)?],
            &mc_rst_dir.join("resume"), None, false, &[],
        )?;
        write_driver_seal(
            &mc_seal_p,
            solver_sha,
            &mc_in,
            &mc_spec_canon,
            1,
            86400.0,
            &[86400.0],
            &mc_out,
            Some(&mc_res_p),
        )?;
    }
    let mc_save_j = read_json(&mc_save_p)?;
    let mc_res_j = read_json(&mc_res_p)?;

    let mut factorial_json = json!({});
    for lbl in ["mixed_noclosure", "mixed_closure", "mixed_closure_legacy_off", "dedicated_noclosure", "dedicated_closure"] {
        let (ref dc, ref lc) = results[&(lbl.into(), "coarse".into())];
        let (ref df, ref lf) = results[&(lbl.into(), "fine".into())];
        factorial_json[lbl] = json!({
            "coarse_1.25s": service_metrics(dc, lc)?,
            "fine_0.625s": service_metrics(df, lf)?
        });
    }
    let (ref dcl_c_day, ref dcl_c_l) = results[&("dedicated_closed_closure".into(), "coarse".into())];
    let (ref dcl_f_day, ref dcl_f_l) = results[&("dedicated_closed_closure".into(), "fine".into())];
    let dcl_c_m = service_metrics(dcl_c_day, dcl_c_l)?;
    let dcl_f_m = service_metrics(dcl_f_day, dcl_f_l)?;
    let (ref dc_day, _) = results[&("dedicated_closure".into(), "coarse".into())];
    let (ref df_day, _) = results[&("dedicated_closure".into(), "fine".into())];
    let (ref mc_c_day, _) = results[&("mixed_closure".into(), "coarse".into())];
    let (ref mc_f_day, _) = results[&("mixed_closure".into(), "fine".into())];
    let dc_m = &factorial_json["dedicated_closure"]["coarse_1.25s"];
    let df_m = &factorial_json["dedicated_closure"]["fine_0.625s"];
    let dnc_c = &factorial_json["dedicated_noclosure"]["coarse_1.25s"];
    let dnc_f = &factorial_json["dedicated_noclosure"]["fine_0.625s"];
    let mnc_c = &factorial_json["mixed_noclosure"]["coarse_1.25s"];
    let mnc_f = &factorial_json["mixed_noclosure"]["fine_0.625s"];
    let mc_c = &factorial_json["mixed_closure"]["coarse_1.25s"];
    let mc_f = &factorial_json["mixed_closure"]["fine_0.625s"];
    let mlo_c = &factorial_json["mixed_closure_legacy_off"]["coarse_1.25s"];
    let mlo_f = &factorial_json["mixed_closure_legacy_off"]["fine_0.625s"];

    let resume_meta_ok = res_j.get("transit_row_orig_cells").is_some_and(|v| v.as_u64().is_some())
        && res_j
            .get("transit_row_parent_links")
            .is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty()));
    let restart_43200_eq = save_j["sha256"] == dc_m["state_sha256"][1]
        && res_j["state_digests"][0]["sha256"] == dc_m["state_sha256"][3]
        && resume_meta_ok;
    let mixed_restart_43200_eq = mc_save_j["sha256"] == mc_c["state_sha256"][1]
        && mc_res_j["state_digests"][0]["sha256"] == mc_c["state_sha256"][3];
    let denom = as_int(&dc_m["vehicles_offered"], "denom")? as f64;
    let ref_cf = refinement(dc_day, df_day, denom, 24)?;
    let mc_ref_cf = refinement(mc_c_day, mc_f_day, denom, 24)?;

    let check_repaired_arm = |m: &Value| -> bool {
        m["transit_unreachable"] == 0
            && m["locked_end"] == 0
            && m["vehicle_conservation_residual"] == 0
            && m["passenger_conservation_residual"] == 0
            && m["transit_completion_pct"].as_f64().unwrap_or(0.0) >= 98.5
            && m["transit_stranded_pct"].as_f64().unwrap_or(100.0) <= 0.5
    };
    let dcl_conserved = dcl_c_m["vehicle_conservation_residual"] == 0
        && dcl_c_m["passenger_conservation_residual"] == 0
        && dcl_c_m["transit_requested"] == 30020
        && dcl_f_m["vehicle_conservation_residual"] == 0
        && dcl_f_m["passenger_conservation_residual"] == 0
        && dcl_f_m["transit_requested"] == 30020;
    let legacy_off_locked = mlo_c["locked_end"].as_u64().unwrap_or(0) > 0
        && mlo_f["locked_end"].as_u64().unwrap_or(0) > 0;
    let gate_pass = check_repaired_arm(dc_m)
        && check_repaired_arm(df_m)
        && check_repaired_arm(dnc_c)
        && check_repaired_arm(dnc_f)
        && check_repaired_arm(mnc_c)
        && check_repaired_arm(mnc_f)
        && check_repaired_arm(mc_c)
        && check_repaired_arm(mc_f)
        && dcl_conserved
        && restart_43200_eq
        && mixed_restart_43200_eq
        && ref_cf["passed"] == true
        && mc_ref_cf["passed"] == true
        && legacy_off_locked;
    require(gate_pass, "Q14 C09 service factorial + mixed repair + legacy_off control gate failed")?;

    Ok(json!({
        "platform_city_sha256": PLAT_CITY_PIN,
        "s65_197_closure_cells": s65_cells,
        "transit_passenger_denominator": 30020,
        "design_note": "Default mixed_closure (CycleGuard::Causal) is required to pass with locked_end==0 and >=98.5% transit completion on both 1.25 s and 0.625 s grids; mixed_closure_legacy_off (;cycle_guard=off) is retained separately as the negative control reproducing the v1.5.2 deadlock.",
        "factorial_2x2": factorial_json,
        "dedicated_closed_ablation": {
            "spec_flag": ";transit_row=dedicated_closed",
            "mechanism_note": "Applies the same 07:00-10:00 s65_197 closure window to the dedicated parallel bus ROW cells as to mixed cars, isolating bus-vs-car queue separation from closure-exemption capacity addition.",
            "coarse_1.25s": dcl_c_m,
            "fine_0.625s": dcl_f_m,
            "coarse_delta_completion_pct_vs_mixed_closure": dcl_c_m["transit_completion_pct"].as_f64().unwrap_or(0.0) - mc_c["transit_completion_pct"].as_f64().unwrap_or(0.0),
            "coarse_delta_completion_pct_vs_dedicated_closure": dcl_c_m["transit_completion_pct"].as_f64().unwrap_or(0.0) - dc_m["transit_completion_pct"].as_f64().unwrap_or(0.0)
        },
        "mixed_closure_restart_43200_bit_identical": mixed_restart_43200_eq,
        "mixed_closure_refinement_1.25_to_0.625": mc_ref_cf,
        "dedicated_closure_restart_43200_bit_identical": restart_43200_eq,
        "dedicated_closure_resume_metadata_verified": resume_meta_ok,
        "dedicated_closure_refinement_1.25_to_0.625": ref_cf,
        "legacy_off_negative_control_locked": legacy_off_locked,
        "gate_pass": gate_pass
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        args.len() == 9,
        "usage: metroflow-q10-city-traffic <ROOT> <BINS_DIR> <Q09_RAW_DIR> <C06_ARMS_DIR> <WORK_DIR> <OUT_JSON> <INPUT_COMMIT> <C05_SHA> <C06_SHA>",
    )?;
    let root = fs::canonicalize(&args[0]).map_err(|e| e.to_string())?;
    let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
    let q09_raw = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
    let c06_arms = PathBuf::from(&args[3]);
    let work_dir = PathBuf::from(&args[4]);
    let out_json = PathBuf::from(&args[5]);
    let input_commit = &args[6];
    let c05_sha = &args[7];
    let c06_sha = &args[8];

    let city_path = q09_raw.join("s3_inputs/sim/fabric_compact_river_s11/city.json");
    require(file_sha(&city_path)? == FAB_CITY_PIN, "fabric city SHA mismatch")?;
    let solver_sha = file_sha(&bins.join(SOLVER))?;
    let h = Harness::with_extra(root.clone(), bins.clone(), &["metroflow-native-city"])?;
    h.unchanged()?;
    fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;
    let work_dir = fs::canonicalize(&work_dir).map_err(|e| e.to_string())?;

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?;

    let cfl_part = run_part1_cfl(&h, &solver_sha, &city_path, &work_dir, &pool)?;
    eprintln!("C09 PART 1 (15/15 CFL) VERIFIED");
    // 3-city original contract check (step_s=5): 3 independent 86,400 s repeats + 28,800 s save/resume parity.
    let digest_at = |doc: &Value, t: f64| -> Result<String> {
        doc["state_digests"]
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .find(|v| v["time_s"].as_f64() == Some(t))
                    .and_then(|v| v["sha256"].as_str())
            })
            .map(str::to_owned)
            .ok_or_else(|| format!("missing state_digest at t={t}"))
    };
    let mut three_city_checks = json!({});
    for case in [qim_plan::CASES[0], qim_plan::COASTAL_CASE, qim_plan::CASES[2]] {
        let dir = work_dir.join("cfl").join(case).join("5");
        let man_p = dir.join("manifest.json");
        let mm_p = dir.join("mm.json");
        let spec = format!("{SPEC_CFL};mm={}", path(&mm_p)?);
        let rdir = work_dir.join("three_city_contract").join(case);
        fs::create_dir_all(&rdir).map_err(|e| e.to_string())?;
        let base_86400_p = dir.join("86400.cfl.json");
        let base_86400 = read_json(&base_86400_p)?;
        let mut rep_digs = Vec::new();
        let mut max_rep_wall = 0.0f64;
        let mut max_rep_rss = 0u64;
        let tc_in = [("manifest", man_p.as_path()), ("mm", mm_p.as_path())];
        let tc_dt = [28800.0, 43200.0, 86400.0];
        let solver_bin_path = bins.join(SOLVER);
        // Run 3 genuinely independent fresh processes under strict 8 GiB AS limit (`prlimit --as=8589934592`).
        for rep in 1..=3 {
            let rp = rdir.join(format!("rep{rep}_86400.json"));
            let seal_p = rdir.join(format!("rep{rep}_86400.seal.json"));
            let rep_out = [("day.json", rp.as_path())];
            if verify_driver_seal(
                &seal_p,
                &solver_sha,
                &tc_in,
                SPEC_CFL,
                1,
                86400.0,
                &tc_dt,
                &rep_out,
                Some(&rp),
            )
            .is_err()
            {
                let _ = fs::remove_file(&rp);
                let _ = fs::remove_file(&seal_p);
                let out = Command::new("prlimit")
                    .args([
                        "--as=8589934592",
                        "--",
                        &path(&solver_bin_path)?,
                        "--threads=1",
                        &path(&man_p)?,
                        "86400",
                        &path(&rp)?,
                        "28800,43200,86400",
                        &spec,
                    ])
                    .env("RAYON_NUM_THREADS", "1")
                    .env_remove("METROFLOW_QIM_EVENT_FAST")
                    .output()
                    .map_err(|e| format!("spawn prlimit 3-city {case} rep{rep}: {e}"))?;
                require(
                    out.status.success(),
                    &format!(
                        "3-city {case} rep{rep} failed rc={:?}: {}",
                        out.status.code(),
                        String::from_utf8_lossy(&out.stderr).trim()
                    ),
                )?;
                write_driver_seal(
                    &seal_p,
                    &solver_sha,
                    &tc_in,
                    SPEC_CFL,
                    1,
                    86400.0,
                    &tc_dt,
                    &rep_out,
                    Some(&rp),
                )?;
            }
            let doc = read_json(&rp)?;
            let w = doc["wall_s"].as_f64().unwrap_or(f64::INFINITY);
            let rss = doc["peak_rss_bytes"].as_u64().unwrap_or(u64::MAX);
            max_rep_wall = max_rep_wall.max(w);
            max_rep_rss = max_rep_rss.max(rss);
            rep_digs.push((
                digest_at(&doc, 28800.0)?,
                digest_at(&doc, 43200.0)?,
                digest_at(&doc, 86400.0)?,
            ));
        }
        let cfl_match = rep_digs[0].2 == digest_at(&base_86400, 86400.0)?;
        require(cfl_match, &format!("3-city rep1 diverged from CFL dt=5 for {case}"))?;
        let (sha_28800, sha_43200, target_86400) = rep_digs[0].clone();
        let rep_eq = rep_digs.iter().all(|d| d == &rep_digs[0]);
        let st_bin = rdir.join("state_28800.bin");
        let sv_p = rdir.join("save_28800.json");
        let rs_p = rdir.join("resume_28800.json");
        let rst_seal_p = rdir.join("restart_28800.seal.json");
        let rst_out = [
            ("state_28800.bin", st_bin.as_path()),
            ("save_28800.json", sv_p.as_path()),
            ("resume_28800.json", rs_p.as_path()),
        ];
        if verify_driver_seal(
            &rst_seal_p,
            &solver_sha,
            &tc_in,
            SPEC_CFL,
            1,
            86400.0,
            &[86400.0],
            &rst_out,
            Some(&rs_p),
        )
        .is_err()
        {
            for p in [&st_bin, &sv_p, &rs_p, &rst_seal_p] { let _ = fs::remove_file(p); }
            let out_s = Command::new("prlimit")
                .args(["--as=8589934592", "--", &path(&solver_bin_path)?, "--threads=1", "--save", &path(&man_p)?, "28800", &spec, &path(&st_bin)?, &path(&sv_p)?])
                .env("RAYON_NUM_THREADS", "1")
                .env_remove("METROFLOW_QIM_EVENT_FAST")
                .output()
                .map_err(|e| format!("spawn 3-city save {case}: {e}"))?;
            require(out_s.status.success(), &format!("3-city save failed {case}"))?;
            let out_r = Command::new("prlimit")
                .args(["--as=8589934592", "--", &path(&solver_bin_path)?, "--threads=1", "--resume", &path(&man_p)?, &path(&st_bin)?, "86400", &spec, &path(&rs_p)?])
                .env("RAYON_NUM_THREADS", "1")
                .env_remove("METROFLOW_QIM_EVENT_FAST")
                .output()
                .map_err(|e| format!("spawn 3-city resume {case}: {e}"))?;
            require(out_r.status.success(), &format!("3-city resume failed {case}"))?;
            write_driver_seal(
                &rst_seal_p,
                &solver_sha,
                &tc_in,
                SPEC_CFL,
                1,
                86400.0,
                &[86400.0],
                &rst_out,
                Some(&rs_p),
            )?;
        }
        let sv_j = read_json(&sv_p)?;
        let rs_j = read_json(&rs_p)?;
        let rst_eq = sv_j["sha256"] == sha_28800 && digest_at(&rs_j, 86400.0)? == target_86400;
        require(rep_eq && rst_eq, &format!("3-city contract check failed for {case}"))?;
        require(max_rep_wall <= 7200.0 && max_rep_rss <= 8 * 1024 * 1024 * 1024, &format!("3-city budget exceeded for {case}: wall={max_rep_wall} rss={max_rep_rss}"))?;
        three_city_checks[case] = json!({
            "step_s": 5.0,
            "horizon_s": 86400.0,
            "prlimit_as_bytes": 8589934592u64,
            "repeats_3_fresh_independent": true,
            "repeats_3_bit_identical": rep_eq,
            "matches_cfl_dt5_86400": cfl_match,
            "max_repeat_wall_s": max_rep_wall,
            "max_repeat_peak_rss_bytes": max_rep_rss,
            "sha256_28800": sha_28800,
            "sha256_43200": sha_43200,
            "restart_28800_to_86400_bit_identical": rst_eq,
            "sha256_86400": target_86400
        });
    }
    eprintln!("C09 3-CITY CONTRACT (3x86400s repeat + 28800s restart) VERIFIED");
    let route_part = run_part2_routing(
        &h,
        &solver_sha,
        &q09_raw.join("input"),
        &c06_arms,
        &work_dir,
        &pool,
    )?;
    eprintln!("C09 PART 2 (3-grid routing) VERIFIED");
    let service_part =
        run_part3_service_factorial(&root, &bins, &h, &solver_sha, &city_path, &work_dir, &pool)?;
    eprintln!("C09 PART 3 (2x5 service + mixed_closure repair + legacy_off control) VERIFIED");

    let receipt = json!({
        "schema": "metroflow.q14.city_matrix.v1",
        "node": "C09",
        "title": "도시 통합과 정책 재계산",
        "attempt": 1,
        "status": "VERIFIED",
        "input_commit": input_commit,
        "upstream_receipts": {
            "C04": {
                "path": "results/q14_release/C04/1/old-input-parity.json",
                "sha256": c05_sha
            },
            "C08": {
                "path": "results/q14_release/C08/2/service.tsv",
                "sha256": c06_sha
            }
        },
        "executable_sha256": solver_sha,
        "three_city_original_contract": three_city_checks,
        "cfl_4city_4grid_15pairs": cfl_part,
        "routing_3grid_125_0625_03125": route_part,
        "service_2x2_factorial_125_0625": service_part,
        "diff_identifier": "Q14-C09-city-matrix-mixed-repair-3city-and-legacy-off-control"
    });

    let serialized = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())? + "\n";
    require(
        !serialized.contains(concat!("/", "home/")) && !serialized.contains(concat!("/", "mnt/")),
        "C07 receipt leaked host path",
    )?;
    if let Some(p) = out_json.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(&out_json, serialized).map_err(|e| e.to_string())?;
    eprintln!("C07 COMPLETE -> {}", out_json.display());
    Ok(())
}
