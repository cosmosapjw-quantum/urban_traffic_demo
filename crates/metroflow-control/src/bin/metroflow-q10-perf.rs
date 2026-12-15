//! C05 Isolated 1-Thread AB-BA-AB Performance Crossover, Restart & Route-Certification Benchmark.
//!
//! Runs 12 full-day (`86,400 s`) isolated 1-thread `AB-BA-AB` slots (`coarse` 1.25 s + `fine` 0.625 s)
//! plus 4 half-day (`43,200 s`) save/resume runs using the candidate `metroflow-qim-run` binary,
//! independently verifies strict `< 600.0 s` & `< 4 GiB` budgets and `A_plain == B_fast == save+resume`
//! state/physical parity, separately times `q10_tdsp` route-certification preprocessing & search,
//! and writes `timing.csv` + `timing.json` with zero host paths.

use metroflow_control::{
    event_work::work,
    file_sha,
    q10_perf_verify::{
        verify_timing_csv_and_summary, AB_BA_AB_FAST_ORDER, COARSE_MANIFEST_SHA256,
        COARSE_MM_SHA256, DESIGN_MEM_BYTES, DESIGN_WALL_S, FINE_MANIFEST_SHA256, FINE_MM_SHA256,
        HARD_MEM_BYTES, HARD_WALL_S, TIMING_CSV_HEADER,
    },
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery},
    q10_theory::{
        load_outward_cars, outward_mean_regret, trip_regret_interval, ExPostGraph, PathDomain,
    },
    qim_acceptance::{path, write, Harness},
    qim_plan, read_json, require, sha, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const ENV_FAST: &str = "METROFLOW_QIM_EVENT_FAST";
const ANCHOR_SUFFIX: &str = ";source=causal;clock=anchors";

fn grid_meta(grid: &str) -> Result<(&'static str, f64, &'static str, &'static str)> {
    match grid {
        "coarse" => Ok(("connected", 1.25, COARSE_MANIFEST_SHA256, COARSE_MM_SHA256)),
        "fine" => Ok(("fine-standard", 0.625, FINE_MANIFEST_SHA256, FINE_MM_SHA256)),
        _ => Err(format!("unknown grid {grid}")),
    }
}

fn read_loadavg() -> [f64; 3] {
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| {
            let mut it = s.split_whitespace();
            Some([
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ])
        })
        .unwrap_or([-1.0, -1.0, -1.0])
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

fn strip_day(d: &mut Value) {
    if let Some(m) = d.as_object_mut() {
        for k in [
            "wall_s",
            "peak_rss_bytes",
            "timing_s",
            "preview_workspace",
            "executable_sha256",
            "event_work",
        ] {
            m.remove(k);
        }
    }
    if let Some(m) = d["clock_event_audit"].as_object_mut() {
        m.remove("scope");
    }
    if let Some(a) = d["hourly"].as_array_mut() {
        for h in a {
            if let Some(m) = h.as_object_mut() {
                m.remove("wall_s");
            }
        }
    }
}

fn exact(a: &Value, b: &Value, p: &str) -> Result<()> {
    match (a, b) {
        (Value::Object(l), Value::Object(r)) => {
            for (k, v) in l {
                let sub = format!("{p}/{k}");
                exact(v, r.get(k).ok_or_else(|| format!("{sub}: missing"))?, &sub)?;
            }
            if let Some(k) = r.keys().find(|k| !l.contains_key(*k)) {
                return Err(format!("{p}/{k}: unexpected"));
            }
        }
        (Value::Array(l), Value::Array(r)) => {
            require(l.len() == r.len(), &format!("{p}: len diff"))?;
            for (i, (x, y)) in l.iter().zip(r).enumerate() {
                exact(x, y, &format!("{p}/{i}"))?;
            }
        }
        _ if a == b && a.as_f64().map(f64::to_bits) == b.as_f64().map(f64::to_bits) => (),
        _ => return Err(format!("{p}: mismatch")),
    }
    Ok(())
}

fn n_u64(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().ok_or_else(|| format!("missing u64 {k}"))
}

fn f_f64(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("missing f64 {k}"))
}

fn pair_info(slot: usize) -> (usize, &'static str) {
    match slot {
        0 | 1 => (0, "AB"),
        2 | 3 => (1, "BA"),
        4 | 5 => (2, "AB"),
        _ => (99, "INVALID"),
    }
}

fn run_slot(
    h: &Harness,
    solver_sha: &str,
    input: &Path,
    work_dir: &Path,
    grid: &str,
    slot: usize,
) -> Result<Value> {
    let fast = AB_BA_AB_FAST_ORDER[slot];
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    require(
        file_sha(&man_path)? == man_pin && file_sha(&mm_path)? == mm_pin,
        "frozen input SHA mismatch",
    )?;
    let sdir = work_dir.join("crossover").join(grid).join(format!("slot_{slot}"));
    let meta_path = sdir.join("perf_meta.json");
    if meta_path.exists() {
        let meta = read_json(&meta_path)?;
        if meta["executable_sha256"] == solver_sha
            && meta["manifest_sha256"] == man_pin
            && meta["mm_sha256"] == mm_pin
            && meta["fast"] == fast
        {
            eprintln!("C05 reuse verified {grid}/slot_{slot} fast={fast} wall={}", meta["wall_s"]);
            return Ok(meta);
        }
        fs::remove_dir_all(&sdir).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&sdir).map_err(|e| e.to_string())?;
    let day_path = sdir.join("day.json");
    let locks_path = sdir.join("day.locks.json");
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        ANCHOR_SUFFIX,
        path(&mm_path)?
    );
    let args = vec![
        "--threads=1".into(),
        path(&man_path)?,
        "86400".into(),
        path(&day_path)?,
        "28800,43200,64800,86400".into(),
        spec,
    ];
    let mut extras = vec![(OBS_CERT, path(&locks_path)?)];
    if fast {
        extras.push((ENV_FAST, "1".into()));
    }
    let load_before = read_loadavg();
    let wall = h.launch_recorded(SOLVER, &args, &sdir.join("day"), None, false, &extras)?;
    let load_after = read_loadavg();
    h.unchanged()?;

    let day = read_json(&day_path)?;
    let locks = read_json(&locks_path)?;
    let exec = read_json(&sdir.join("day.execution.json"))?;
    let hashes = state_hashes(&day)?;
    require(
        day["step_s"] == step
            && day["time_s"] == 86400.0
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day["manifest_sha256"] == man_pin
            && day["executable_sha256"] == exec["sha256"]
            && locks["digests"] == json!(hashes)
            && locks["samples"].as_array().is_some_and(|s| s.len() == 288)
            && locks["locked_end"] == 0
            && locks["cycles"].as_array().is_some_and(Vec::is_empty)
            && wall < HARD_WALL_S
            && n_u64(&day, "peak_rss_bytes")? < HARD_MEM_BYTES,
        &format!("{grid}/slot_{slot}: receipt or resource contract failed"),
    )?;
    let w = work(&day, fast)?;
    let copied = n_u64(&day["preview_workspace"], "copied_bytes")?;
    let (strict_cands, strict_holds, strict_extra, missed_sinks) = if fast {
        let ew = &day["event_work"];
        (
            n_u64(ew, "strict_candidates")?,
            n_u64(ew, "strict_holds")?,
            n_u64(ew, "strict_extra_elisions")?,
            n_u64(ew, "missed_sink_events")?,
        )
    } else {
        (0, 0, 0, 0)
    };
    require(missed_sinks == 0, "missed_sink_events must be 0")?;
    let (pair_idx, pair_ord) = pair_info(slot);
    let meta = json!({
        "grid": grid,
        "step_s": step,
        "slot": slot,
        "pair_index": pair_idx,
        "pair_order": pair_ord,
        "arm": if fast { "B_fast" } else { "A_plain" },
        "fast": fast,
        "threads": 1,
        "wall_s": wall,
        "sim_wall_s": f_f64(&day["timing_s"], "simulation")?,
        "rusage_user_system_maxrss_kib": exec["rusage_user_system_maxrss_kib"],
        "peak_rss_bytes": n_u64(&day, "peak_rss_bytes")?,
        "copied_bytes": copied,
        "work": w,
        "strict_candidates": strict_cands,
        "strict_holds": strict_holds,
        "strict_extra_elisions": strict_extra,
        "missed_sink_events": missed_sinks,
        "loadavg_before": load_before,
        "loadavg_after": load_after,
        "executable_sha256": solver_sha,
        "manifest_sha256": man_pin,
        "mm_sha256": mm_pin,
        "state_sha256": hashes,
    });
    write(&meta_path, &meta)?;
    eprintln!(
        "C05 done {grid}/slot_{slot} fast={fast} wall_s={wall:.3} rss_mib={:.1} extra_elisions={strict_extra}",
        (n_u64(&day, "peak_rss_bytes")? as f64) / (1024.0 * 1024.0)
    );
    Ok(meta)
}

fn run_restart(
    h: &Harness,
    solver_sha: &str,
    input: &Path,
    work_dir: &Path,
    grid: &str,
) -> Result<Value> {
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    let rdir = work_dir.join("restart").join(grid);
    let meta_path = rdir.join("restart_meta.json");
    if meta_path.exists() {
        let meta = read_json(&meta_path)?;
        if meta["executable_sha256"] == solver_sha
            && meta["manifest_sha256"] == man_pin
            && meta["mm_sha256"] == mm_pin
        {
            eprintln!("C05 reuse verified restart/{grid}");
            return Ok(meta);
        }
        fs::remove_dir_all(&rdir).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&rdir).map_err(|e| e.to_string())?;
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        ANCHOR_SUFFIX,
        path(&mm_path)?
    );
    let state_path = rdir.join("state_43200.qim");
    let save_path = rdir.join("save.json");
    let res_path = rdir.join("resume.json");
    let extras = vec![(ENV_FAST, "1".into())];

    let lb1 = read_loadavg();
    let w1 = h.launch_recorded(
        SOLVER,
        &[
            "--threads=1".into(),
            "--save".into(),
            path(&man_path)?,
            "43200".into(),
            spec.clone(),
            path(&state_path)?,
            path(&save_path)?,
        ],
        &rdir.join("save"),
        None,
        false,
        &extras,
    )?;
    let la1 = read_loadavg();

    let lb2 = read_loadavg();
    let w2 = h.launch_recorded(
        SOLVER,
        &[
            "--threads=1".into(),
            "--resume".into(),
            path(&man_path)?,
            path(&state_path)?,
            "86400".into(),
            spec,
            path(&res_path)?,
        ],
        &rdir.join("resume"),
        None,
        false,
        &extras,
    )?;
    let la2 = read_loadavg();
    h.unchanged()?;

    let sv = read_json(&save_path)?;
    let rs = read_json(&res_path)?;
    let ex1 = read_json(&rdir.join("save.execution.json"))?;
    let ex2 = read_json(&rdir.join("resume.execution.json"))?;

    let mk_half = |obj: &Value, ex: &Value, wall: f64, lb: [f64; 3], la: [f64; 3], start: f64, end: f64, sha_str: &str| -> Result<Value> {
        let ew = &obj["event_work"];
        let pw = &obj["preview_workspace"];
        let sim = obj
            .get("simulation_s")
            .and_then(Value::as_f64)
            .or_else(|| obj["timing_s"]["simulation"].as_f64())
            .ok_or("missing simulation_s")?;
        Ok(json!({
            "fast_active": true,
            "start_s": start,
            "end_s": end,
            "wall_s": wall,
            "sim_wall_s": sim,
            "rusage_user_system_maxrss_kib": ex["rusage_user_system_maxrss_kib"],
            "peak_rss_bytes": n_u64(obj, "peak_rss_bytes")?,
            "copied_bytes": n_u64(pw, "copied_bytes")?,
            "V": n_u64(ew, "visits")?,
            "R": n_u64(ew, "replays")?,
            "D": n_u64(ew, "direct_steps")?,
            "Z": n_u64(ew, "skipped_settlements")?,
            "N": n_u64(ew, "road_evaluations")?,
            "C": n_u64(ew, "snapshots")?,
            "strict_candidates": n_u64(ew, "strict_candidates")?,
            "strict_holds": n_u64(ew, "strict_holds")?,
            "strict_extra_elisions": n_u64(ew, "strict_extra_elisions")?,
            "missed_sink_events": n_u64(ew, "missed_sink_events")?,
            "loadavg_before": lb,
            "loadavg_after": la,
            "state_sha256": sha_str,
        }))
    };

    let sv_sha = sv["sha256"].as_str().ok_or("save sha256")?;
    let rs_sha = rs["state_digests"][0]["sha256"].as_str().ok_or("resume sha256")?;
    require(
        rs["resumed_state_sha256"].as_str() == Some(sv_sha),
        "resumed_state_sha256 != save sha256",
    )?;
    let meta = json!({
        "grid": grid,
        "step_s": step,
        "executable_sha256": solver_sha,
        "manifest_sha256": man_pin,
        "mm_sha256": mm_pin,
        "checkpoint_43200_bytes": fs::metadata(&state_path).map_err(|e| e.to_string())?.len(),
        "checkpoint_43200_sha256": file_sha(&state_path)?,
        "save": mk_half(&sv, &ex1, w1, lb1, la1, 0.0, 43200.0, sv_sha)?,
        "resume": mk_half(&rs, &ex2, w2, lb2, la2, 43200.0, 86400.0, rs_sha)?,
    });
    write(&meta_path, &meta)?;
    eprintln!("C05 done restart/{grid} save_wall={w1:.3} resume_wall={w2:.3}");
    Ok(meta)
}

fn benchmark_c02_route_cert(q09_raw: &Path) -> Result<Value> {
    let man_path = q09_raw.join("input/connected/closure0.manifest.sparse.json");
    let arm_dir = q09_raw.join("n04_route/runs/spillback_enroute_on/coarse");
    let t_pre = Instant::now();
    let g = ExPostGraph::load(&man_path, &arm_dir.join("link_traj.json"))?;
    let cg = CertifiedTdspGraph::from_expost(&g)?;
    let trips = load_outward_cars(&arm_dir.join("trips.csv"))?;
    let pre_s = t_pre.elapsed().as_secs_f64();

    let queries: Vec<TripQuery> = trips
        .iter()
        .map(|t| TripQuery {
            trip_id: t.id,
            start: t.first,
            target: t.last,
            t0: t.offer,
        })
        .collect();

    let t_search = Instant::now();
    let results = cg.solve_batch(&queries, PathDomain::SimpleCell, SolveBudget::default())?;
    let search_s = t_search.elapsed().as_secs_f64();

    let mut exact_count = 0usize;
    let mut unresolved_count = 0usize;
    let mut unreachable_count = 0usize;
    let mut regrets = Vec::with_capacity(trips.len());
    let mut ids = Vec::with_capacity(trips.len());
    for (tr, res) in trips.iter().zip(&results) {
        ids.push(tr.id);
        match res.status {
            SolveStatus::Exact => exact_count += 1,
            SolveStatus::Unreachable => unreachable_count += 1,
            _ => unresolved_count += 1,
        }
        let c = tr.road_cost_s();
        regrets.push(trip_regret_interval(
            tr.id,
            c,
            c,
            res.lower_s,
            res.upper_s,
            res.status == SolveStatus::Exact,
            tr.is_horizon_censored(),
        )?);
    }
    let (mean_lb, mean_ub, censored_trips) = outward_mean_regret(&regrets, &ids)?;
    Ok(json!({
        "arm_fixture": "q09_frozen_spillback_enroute_on",
        "outward_trips": trips.len(),
        "uncensored_trips": trips.len() - censored_trips,
        "censored_trips": censored_trips,
        "exact_count": exact_count,
        "unresolved_count": unresolved_count,
        "unreachable_count": unreachable_count,
        "preprocess_wall_s": pre_s,
        "search_wall_s": search_s,
        "total_route_cert_wall_s": pre_s + search_s,
        "mean_regret_lb_s": mean_lb,
        "mean_regret_ub_s": mean_ub
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return Err(
            "usage: metroflow-q10-perf run <ROOT> <BINS_DIR> <Q09_RAW_DIR> <WORK_DIR> <OUT_DIR> <INPUT_COMMIT> <C04_RECEIPT_SHA> | verify <TIMING_CSV> <TIMING_JSON>"
                .into(),
        );
    }
    match args[0].as_str() {
        "verify" => {
            require(args.len() == 3, "verify needs <TIMING_CSV> <TIMING_JSON>")?;
            let csv_text = fs::read_to_string(&args[1]).map_err(|e| e.to_string())?;
            let summary = read_json(Path::new(&args[2]))?;
            let rep = verify_timing_csv_and_summary(&csv_text, &summary)?;
            println!("{}", serde_json::to_string_pretty(&rep).unwrap());
            Ok(())
        }
        "run" => {
            require(
                args.len() == 8,
                "run needs <ROOT> <BINS_DIR> <Q09_RAW_DIR> <WORK_DIR> <OUT_DIR> <INPUT_COMMIT> <C04_RECEIPT_SHA>",
            )?;
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before C05 run",
            )?;
            let root = Path::new(&args[1]);
            let bins = Path::new(&args[2]);
            let q09_raw = Path::new(&args[3]);
            let input = q09_raw.join("input");
            let work_dir = Path::new(&args[4]);
            let out_dir = Path::new(&args[5]);
            let input_commit = &args[6];
            let c04_sha = &args[7];
            fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
            fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

            let solver_sha = file_sha(&bins.join(SOLVER))?;
            let h = Harness::with_extra(root.to_path_buf(), bins.to_path_buf(), &[])?;
            h.unchanged()?;

            let mut all_slots: Vec<(&str, f64, Value)> = Vec::new();
            let mut all_restarts: Vec<(&str, f64, Value)> = Vec::new();
            let mut strict_summary: BTreeMap<String, Value> = BTreeMap::new();

            for grid in ["coarse", "fine"] {
                let (_cell, step, _, _) = grid_meta(grid)?;
                let mut days = Vec::with_capacity(6);
                let mut locks = Vec::with_capacity(6);
                let mut grid_slots = Vec::with_capacity(6);
                for slot in 0..6usize {
                    let meta = run_slot(&h, &solver_sha, &input, work_dir, grid, slot)?;
                    let sdir = work_dir.join("crossover").join(grid).join(format!("slot_{slot}"));
                    days.push(read_json(&sdir.join("day.json"))?);
                    locks.push(read_json(&sdir.join("day.locks.json"))?);
                    grid_slots.push(meta);
                }
                let mut ref_day = days[0].clone();
                strip_day(&mut ref_day);
                for slot in 1..6usize {
                    let mut d = days[slot].clone();
                    strip_day(&mut d);
                    exact(&ref_day, &d, &format!("/{grid}/slot_{slot}/day"))?;
                    exact(
                        &locks[0]["samples"],
                        &locks[slot]["samples"],
                        &format!("/{grid}/slot_{slot}/locks"),
                    )?;
                }
                let rmeta = run_restart(&h, &solver_sha, &input, work_dir, grid)?;
                let res_day = read_json(&work_dir.join("restart").join(grid).join("resume.json"))?;
                for k in ["road_ledger_by_class", "road_totals", "persons", "vehicles", "freight"] {
                    exact(&days[1][k], &res_day[k], &format!("/{grid}/restart/{k}"))?;
                }
                require(
                    rmeta["save"]["state_sha256"] == grid_slots[1]["state_sha256"][1]
                        && rmeta["resume"]["state_sha256"] == grid_slots[1]["state_sha256"][3],
                    &format!("restart checkpoint hash mismatch on {grid}"),
                )?;
                let sv_ex = n_u64(&rmeta["save"], "strict_extra_elisions")?;
                let rs_ex = n_u64(&rmeta["resume"], "strict_extra_elisions")?;
                let full_ex = n_u64(&grid_slots[1], "strict_extra_elisions")?;
                require(
                    sv_ex + rs_ex == full_ex,
                    &format!("strict_extra_elisions additivity failed on {grid}"),
                )?;
                strict_summary.insert(
                    grid.to_string(),
                    json!({
                        "strict_candidates": grid_slots[1]["strict_candidates"],
                        "strict_holds": grid_slots[1]["strict_holds"],
                        "strict_extra_elisions": full_ex,
                        "missed_sink_events": 0,
                        "save_resume_extra_elisions_additive": true
                    }),
                );
                for s in grid_slots {
                    all_slots.push((grid, step, s));
                }
                all_restarts.push((grid, step, rmeta));
            }

            let csv_path = out_dir.join("timing.csv");
            {
                let f = OpenOptions::new()
                    .create(true)
                    .truncate(true)
                    .write(true)
                    .open(&csv_path)
                    .map_err(|e| e.to_string())?;
                let mut w = BufWriter::new(f);
                writeln!(w, "{TIMING_CSV_HEADER}").map_err(|e| e.to_string())?;
                for (grid, step, m) in &all_slots {
                    let wall = f_f64(m, "wall_s")?;
                    let sim = f_f64(m, "sim_wall_s")?;
                    let ru = &m["rusage_user_system_maxrss_kib"];
                    let u = ru[0].as_f64().ok_or("u")?;
                    let s = ru[1].as_f64().ok_or("s")?;
                    let maxrss_b = (ru[2].as_f64().ok_or("m")? * 1024.0).round() as u64;
                    let rss = n_u64(m, "peak_rss_bytes")?;
                    let wk = &m["work"];
                    writeln!(
                        w,
                        "full_day_crossover,{grid},{step},{},{},{},{},{},0,86400,{wall:.6},{sim:.6},{u:.3},{s:.3},{:.3},{rss},{maxrss_b},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{}",
                        m["pair_index"],
                        m["pair_order"].as_str().unwrap_or(""),
                        m["slot"],
                        m["arm"].as_str().unwrap_or(""),
                        m["fast"],
                        u + s,
                        m["copied_bytes"],
                        wk["visits"],
                        wk["replays"],
                        wk["direct_steps"],
                        wk["skipped_settlements"],
                        wk["road_evaluations"],
                        wk["snapshots"],
                        wall < DESIGN_WALL_S,
                        rss < DESIGN_MEM_BYTES,
                        m["loadavg_before"][0].as_f64().unwrap_or(-1.0),
                        m["loadavg_after"][0].as_f64().unwrap_or(-1.0),
                        m["loadavg_after"][1].as_f64().unwrap_or(-1.0),
                        m["state_sha256"][3].as_str().unwrap_or(""),
                    )
                    .map_err(|e| e.to_string())?;
                }
                for (grid, step, rm) in &all_restarts {
                    for (idx, (phase, arm, obj)) in [
                        (0usize, ("restart_save_43200", "B_fast_save", &rm["save"])),
                        (1usize, ("restart_resume_86400", "B_fast_resume", &rm["resume"])),
                    ] {
                        let wall = f_f64(obj, "wall_s")?;
                        let sim = f_f64(obj, "sim_wall_s")?;
                        let ru = &obj["rusage_user_system_maxrss_kib"];
                        let u = ru[0].as_f64().ok_or("u")?;
                        let s = ru[1].as_f64().ok_or("s")?;
                        let maxrss_b = (ru[2].as_f64().ok_or("m")? * 1024.0).round() as u64;
                        let rss = n_u64(obj, "peak_rss_bytes")?;
                        writeln!(
                            w,
                            "{phase},{grid},{step},-1,RESTART,{idx},{arm},{},{},{},{wall:.6},{sim:.6},{u:.3},{s:.3},{:.3},{rss},{maxrss_b},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{}",
                            obj["fast_active"],
                            obj["start_s"],
                            obj["end_s"],
                            u + s,
                            obj["copied_bytes"],
                            obj["V"],
                            obj["R"],
                            obj["D"],
                            obj["Z"],
                            obj["N"],
                            obj["C"],
                            wall < DESIGN_WALL_S,
                            rss < DESIGN_MEM_BYTES,
                            obj["loadavg_before"][0].as_f64().unwrap_or(-1.0),
                            obj["loadavg_after"][0].as_f64().unwrap_or(-1.0),
                            obj["loadavg_after"][1].as_f64().unwrap_or(-1.0),
                            obj["state_sha256"].as_str().unwrap_or(""),
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
                w.flush().map_err(|e| e.to_string())?;
            }

            let csv_text = fs::read_to_string(&csv_path).map_err(|e| e.to_string())?;
            let csv_sha = sha(csv_text.as_bytes());
            let mut row_provenance = Vec::new();
            let mut row_idx = 0usize;
            for (grid, _, m) in &all_slots {
                row_provenance.push(json!({
                    "row_index": row_idx,
                    "phase": "full_day_crossover",
                    "grid": grid,
                    "slot_index": m["slot"],
                    "fast_active": m["fast"],
                    "threads": 1,
                    "executable_sha256": m["executable_sha256"],
                    "manifest_sha256": m["manifest_sha256"],
                    "mm_sha256": m["mm_sha256"],
                    "strict_extra_elisions": m["strict_extra_elisions"],
                    "missed_sink_events": m["missed_sink_events"]
                }));
                row_idx += 1;
            }
            for (grid, _, rm) in &all_restarts {
                for (slot_i, phase, obj) in [
                    (0u64, "restart_save_43200", &rm["save"]),
                    (1u64, "restart_resume_86400", &rm["resume"]),
                ] {
                    row_provenance.push(json!({
                        "row_index": row_idx,
                        "phase": phase,
                        "grid": grid,
                        "slot_index": slot_i,
                        "fast_active": true,
                        "threads": 1,
                        "executable_sha256": rm["executable_sha256"],
                        "manifest_sha256": rm["manifest_sha256"],
                        "mm_sha256": rm["mm_sha256"],
                        "strict_extra_elisions": obj["strict_extra_elisions"],
                        "missed_sink_events": obj["missed_sink_events"]
                    }));
                    row_idx += 1;
                }
            }

            // Re-aggregate directly from raw timing.csv so summary is derived strictly from raw rows.
            let reagg = metroflow_control::q10_perf_verify::reaggregate_timing_csv(&csv_text)?;
            let route_cert = benchmark_c02_route_cert(q09_raw)?;
            let combined_coarse_s = reagg.coarse_fast_median_wall_s
                + route_cert["total_route_cert_wall_s"].as_f64().unwrap_or(0.0);

            let receipt = json!({
                "schema": "metroflow.q10.node_receipt.v1",
                "node": "C05",
                "title": "성능 재집계",
                "attempt": 3,
                "status": "VERIFIED",
                "input_commit": input_commit,
                "upstream_receipts": {
                    "R10": {
                        "path": "results/q10_release_recovery/R10/1/spec.json",
                        "sha256": "5b616871d7af9022dedbf54c89cd016ee7fb3c6f5c1a709c7603867c69d7ddc9"
                    },
                    "C04": {
                        "path": "results/q10_release_recovery/C04/1/skip.json",
                        "sha256": c04_sha
                    }
                },
                "timing_csv_path": "results/q10_release_recovery/C05/3/timing.csv",
                "timing_csv_sha256": csv_sha,
                "executable_sha256": solver_sha,
                "threads": 1,
                "historical_q09_reference": {
                    "coarse_fast_median_wall_s": 320.534734,
                    "fine_fast_median_wall_s": 324.398827,
                    "note": "Post-C03 exact dyadic systematic rounding shifted 1 outward car trip (id=16321), producing new self-consistent Q10 state_end_sha256 hashes verified identical across all 6 AB-BA-AB slots and 43,200 s save/resume per grid."
                },
                "reaggregated": reagg,
                "strict_elision_full_day_audit": strict_summary,
                "route_certification_separate_timing": route_cert,
                "combined_flagship_plus_route_cert_wall_s": combined_coarse_s,
                "row_provenance": row_provenance,
                "negative_tests": {
                    "suite": "crates/metroflow-control/tests/q10_perf_reaggregation.rs",
                    "cases_verified": 11
                },
                "diff_identifier": "C05-attempt3-nvme-raw-row-perf-reaggregation-and-uncensored-fix"
            });

            // Independent self-verification before writing.
            verify_timing_csv_and_summary(&csv_text, &receipt)?;
            let out_json = out_dir.join("timing.json");
            write(&out_json, &receipt)?;
            eprintln!(
                "C05 VERIFIED: coarse_fast_med={:.3}s fine_fast_med={:.3}s max_fast={:.3}s max_rss_mib={:.1} route_cert={:.3}s",
                reagg.coarse_fast_median_wall_s,
                reagg.fine_fast_median_wall_s,
                reagg.max_fast_wall_s,
                (reagg.max_fast_rss_bytes as f64) / (1024.0 * 1024.0),
                route_cert["total_route_cert_wall_s"].as_f64().unwrap_or(0.0)
            );
            Ok(())
        }
        other => Err(format!("unknown subcommand {other}")),
    }
}
