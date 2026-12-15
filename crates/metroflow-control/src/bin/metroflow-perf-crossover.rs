//! Native Rust PERF crossover and restart verifier:
//! Runs isolated 1-thread AB-BA-AB full-day pairs (plain vs METROFLOW_QIM_EVENT_FAST=1)
//! on 1.25 s and 0.625 s anchors plus 43,200 s fresh-process save/resume checks, verifying
//! state hashes, physical reports, copied bytes, interval work additivity, host load, and
//! median paired wall-time reduction.
use metroflow_control::{
    event_work::work,
    file_sha,
    qim_acceptance::{path, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

const COMPARE_REF: &str =
    include_str!("../../../../results/q08_queue_research_20261212/comparison.json");
const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const ENV_FAST: &str = "METROFLOW_QIM_EVENT_FAST";
const ANCHOR_SUFFIX: &str = ";source=causal;clock=anchors";

const ORDER: [bool; 6] = [false, true, true, false, false, true];
const HORIZON: f64 = 86400.0;
const MIDPOINT: f64 = 43200.0;
const HARD_WALL_S: f64 = 7200.0;
const DESIGN_WALL_S: f64 = 600.0;
const HARD_MEM_BYTES: u64 = 8 << 30;
const DESIGN_MEM_BYTES: u64 = 4 << 30;

fn grid_meta(grid: &str) -> Result<(&'static str, f64, &'static str, &'static str)> {
    match grid {
        "coarse" => Ok((
            "connected",
            1.25,
            "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e",
            "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff",
        )),
        "fine" => Ok((
            "fine-standard",
            0.625,
            "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf",
            "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01",
        )),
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

fn pinned_hashes(published: &Value, grid: &str) -> Result<Vec<String>> {
    let arr = published["anchors"][grid]["receipt"]["state_sha256"]
        .as_array()
        .ok_or("published state_sha256")?;
    require(arr.len() == 4, "expected 4 published hashes")?;
    arr.iter()
        .map(|v| v.as_str().map(str::to_owned).ok_or_else(|| "bad hash".into()))
        .collect()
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

fn check_work_interval(w: &Value, p: &Value) -> Result<(u64, u64, u64, u64, u64, u64, u64)> {
    let v = n_u64(w, "visits")?;
    let r = n_u64(w, "replays")?;
    let z = n_u64(w, "skipped_settlements")?;
    let d = n_u64(w, "direct_steps")?;
    let n = n_u64(w, "road_evaluations")?;
    let c = n_u64(w, "snapshots")?;
    let copied = n_u64(p, "copied_bytes")?;
    require(
        v > 0
            && r <= v
            && z <= v
            && d <= v - r
            && n == 3 * v + r - z
            && c == v - d
            && n_u64(p, "snapshots")? == c
            && n_u64(p, "rejected")? == r
            && n_u64(p, "accepted")? == c - r
            && copied > 0,
        "interval work or copied_bytes identity failed",
    )?;
    Ok((v, r, d, z, n, c, copied))
}

fn run_slot(
    h: &Harness,
    solver_sha: &str,
    input: &Path,
    run_dir: &Path,
    grid: &str,
    slot: usize,
    published: &Value,
) -> Result<()> {
    let fast = ORDER[slot];
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    require(
        file_sha(&man_path)? == man_pin && file_sha(&mm_path)? == mm_pin,
        "frozen input SHA mismatch",
    )?;
    let sdir = run_dir.join("crossover").join(grid).join(format!("slot_{slot}"));
    let meta_path = sdir.join("perf_meta.json");
    if meta_path.exists() {
        let meta = read_json(&meta_path)?;
        require(
            meta["grid"] == grid
                && meta["slot"] == slot
                && meta["fast"] == fast
                && meta["executable_sha256"] == solver_sha
                && meta["manifest_sha256"] == man_pin
                && meta["mm_sha256"] == mm_pin
                && meta["state_sha256"] == json!(pinned_hashes(published, grid)?),
            &format!("{grid}/slot_{slot}: cached slot metadata mismatch"),
        )?;
        eprintln!("PERF skip already-verified {grid}/slot_{slot} fast={fast}");
        return Ok(());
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
    let expected = pinned_hashes(published, grid)?;
    require(
        hashes == expected,
        &format!("{grid}/slot_{slot} fast={fast}: state_sha256 diverged from comparison.json"),
    )?;
    require(
        day["step_s"] == step
            && day["time_s"] == HORIZON
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day["manifest_sha256"] == man_pin
            && day["executable_sha256"] == exec["sha256"]
            && locks["digests"] == json!(expected)
            && locks["samples"].as_array().is_some_and(|s| s.len() == 288)
            && locks["locked_end"] == 0
            && locks["cycles"].as_array().is_some_and(Vec::is_empty)
            && wall <= HARD_WALL_S
            && n_u64(&day, "peak_rss_bytes")? <= HARD_MEM_BYTES,
        &format!("{grid}/slot_{slot}: receipt or resource contract failed"),
    )?;
    let w = work(&day, fast)?;
    let copied = n_u64(&day["preview_workspace"], "copied_bytes")?;
    require(copied > 0, "copied_bytes must be positive")?;
    let (pair_idx, pair_ord) = pair_info(slot);
    write(
        &meta_path,
        &json!({
            "phase": "full_day_crossover",
            "grid": grid,
            "step_s": step,
            "slot": slot,
            "pair_index": pair_idx,
            "pair_order": pair_ord,
            "arm": if fast { "B_fast" } else { "A_plain" },
            "fast": fast,
            "wall_s": wall,
            "sim_wall_s": day["timing_s"]["simulation"],
            "rusage_user_system_maxrss_kib": exec["rusage_user_system_maxrss_kib"],
            "peak_rss_bytes": day["peak_rss_bytes"],
            "copied_bytes": copied,
            "work": w,
            "loadavg_before": load_before,
            "loadavg_after": load_after,
            "executable_sha256": day["executable_sha256"],
            "manifest_sha256": man_pin,
            "mm_sha256": mm_pin,
            "state_sha256": hashes,
            "day_sha256": file_sha(&day_path)?,
            "locks_sha256": file_sha(&locks_path)?,
            "exec_sha256": file_sha(&sdir.join("day.execution.json"))?,
        }),
    )?;
    eprintln!(
        "PERF {grid}/slot_{slot} ({pair_ord} {}) wall={wall:.3}s rss={} copied_bytes={copied} load1={:.2}->{:.2} OK",
        if fast { "B_fast" } else { "A_plain" },
        day["peak_rss_bytes"],
        load_before[0],
        load_after[0],
    );
    Ok(())
}

fn run_restart_grid(
    h: &Harness,
    solver_sha: &str,
    input: &Path,
    run_dir: &Path,
    grid: &str,
    published: &Value,
) -> Result<()> {
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    require(
        file_sha(&man_path)? == man_pin && file_sha(&mm_path)? == mm_pin,
        "frozen input SHA mismatch",
    )?;
    let expected = pinned_hashes(published, grid)?;
    let rdir = run_dir.join("restart").join(grid);
    let meta_path = rdir.join("restart_meta.json");
    if meta_path.exists() {
        let meta = read_json(&meta_path)?;
        require(
            meta["grid"] == grid
                && meta["executable_sha256"] == solver_sha
                && meta["manifest_sha256"] == man_pin
                && meta["mm_sha256"] == mm_pin
                && meta["save"]["state_sha256"] == expected[1]
                && meta["resume"]["state_sha256"] == expected[3],
            &format!("restart/{grid}: cached metadata mismatch"),
        )?;
        eprintln!("PERF skip already-verified restart/{grid}");
        return Ok(());
    }
    fs::create_dir_all(&rdir).map_err(|e| e.to_string())?;
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        ANCHOR_SUFFIX,
        path(&mm_path)?
    );
    let ckpt_path = rdir.join("state_43200.qim");
    let save_path = rdir.join("save.json");
    let resume_path = rdir.join("resume.json");

    // Half-day 1: --save at 43,200 s with METROFLOW_QIM_EVENT_FAST=1.
    let save_args = vec![
        "--threads=1".into(),
        "--save".into(),
        path(&man_path)?,
        "43200".into(),
        spec.clone(),
        path(&ckpt_path)?,
        path(&save_path)?,
    ];
    let save_load_before = read_loadavg();
    let save_wall = h.launch_recorded(
        SOLVER,
        &save_args,
        &rdir.join("save"),
        None,
        false,
        &[(ENV_FAST, "1".into())],
    )?;
    let save_load_after = read_loadavg();
    h.unchanged()?;

    let save = read_json(&save_path)?;
    let save_exec = read_json(&rdir.join("save.execution.json"))?;
    let ckpt_sha = file_sha(&ckpt_path)?;
    require(
        save["schema"] == "metroflow_qim_restart_receipt_v1"
            && save["mode"] == "--save"
            && save["time_s"] == MIDPOINT
            && save["sha256"] == ckpt_sha
            && ckpt_sha == expected[1]
            && save["event_fast_active"] == true
            && save["manifest_sha256"] == man_pin
            && save["executable_sha256"] == save_exec["sha256"]
            && save_wall <= HARD_WALL_S
            && n_u64(&save, "peak_rss_bytes")? <= HARD_MEM_BYTES,
        &format!("restart/{grid}: --save 43200s contract or hash mismatch"),
    )?;
    let (sv, sr, sd, sz, sn, sc, scopied) =
        check_work_interval(&save["event_work"], &save["preview_workspace"])?;

    // Half-day 2: --resume 43,200 -> 86,400 s in a fresh process with METROFLOW_QIM_EVENT_FAST=1.
    let res_args = vec![
        "--threads=1".into(),
        "--resume".into(),
        path(&man_path)?,
        path(&ckpt_path)?,
        "86400".into(),
        spec,
        path(&resume_path)?,
    ];
    let res_load_before = read_loadavg();
    let res_wall = h.launch_recorded(
        SOLVER,
        &res_args,
        &rdir.join("resume"),
        None,
        false,
        &[(ENV_FAST, "1".into())],
    )?;
    let res_load_after = read_loadavg();
    h.unchanged()?;

    let res = read_json(&resume_path)?;
    let res_exec = read_json(&rdir.join("resume.execution.json"))?;
    let res_sha = res["state_digests"][0]["sha256"]
        .as_str()
        .ok_or("resume digest")?;
    require(
        res["schema"] == "metroflow_qim_restart_receipt_v1"
            && res["mode"] == "--resume"
            && res["resumed_from_s"] == MIDPOINT
            && res["resumed_state_sha256"] == ckpt_sha
            && res["state_digests"][0]["time_s"] == HORIZON
            && res_sha == expected[3]
            && res["event_work"].is_object()
            && res["manifest_sha256"] == man_pin
            && res["executable_sha256"] == res_exec["sha256"]
            && res["executable_sha256"] == save["executable_sha256"]
            && res_wall <= HARD_WALL_S
            && n_u64(&res, "peak_rss_bytes")? <= HARD_MEM_BYTES,
        &format!("restart/{grid}: --resume 86400s contract or hash mismatch"),
    )?;
    let (rv, rr, rd, rz, rn, rc, rcopied) =
        check_work_interval(&res["event_work"], &res["preview_workspace"])?;

    write(
        &meta_path,
        &json!({
            "grid": grid,
            "step_s": step,
            "executable_sha256": save["executable_sha256"],
            "manifest_sha256": man_pin,
            "mm_sha256": mm_pin,
            "checkpoint_43200_bytes": save["state_bytes"],
            "checkpoint_43200_sha256": ckpt_sha,
            "save": {
                "start_s": 0.0,
                "end_s": MIDPOINT,
                "fast_active": true,
                "wall_s": save_wall,
                "sim_wall_s": save["simulation_s"],
                "rusage_user_system_maxrss_kib": save_exec["rusage_user_system_maxrss_kib"],
                "peak_rss_bytes": save["peak_rss_bytes"],
                "copied_bytes": scopied,
                "V": sv, "R": sr, "D": sd, "Z": sz, "N": sn, "C": sc,
                "loadavg_before": save_load_before,
                "loadavg_after": save_load_after,
                "state_sha256": ckpt_sha,
            },
            "resume": {
                "start_s": MIDPOINT,
                "end_s": HORIZON,
                "fast_active": true,
                "wall_s": res_wall,
                "sim_wall_s": res["timing_s"]["simulation"],
                "rusage_user_system_maxrss_kib": res_exec["rusage_user_system_maxrss_kib"],
                "peak_rss_bytes": res["peak_rss_bytes"],
                "copied_bytes": rcopied,
                "V": rv, "R": rr, "D": rd, "Z": rz, "N": rn, "C": rc,
                "loadavg_before": res_load_before,
                "loadavg_after": res_load_after,
                "state_sha256": res_sha,
            },
        }),
    )?;
    eprintln!(
        "PERF restart/{grid} save={save_wall:.3}s(43200 OK) resume={res_wall:.3}s(86400 OK) V={sv}+{rv} copied={scopied}+{rcopied}"
    );
    Ok(())
}

fn median3(mut a: [f64; 3]) -> f64 {
    a.sort_by(f64::total_cmp);
    a[1]
}

fn evaluate_grid_pairs(
    grid: &str,
    step: f64,
    slots: &[Value],
    expected_hashes: &[String],
) -> Result<Value> {
    require(slots.len() == 6, "expected 6 crossover slots")?;
    let exe = slots[0]["executable_sha256"]
        .as_str()
        .ok_or("exe")?
        .to_owned();
    for (i, s) in slots.iter().enumerate() {
        require(
            s["grid"] == grid
                && s["slot"] == i
                && s["fast"] == ORDER[i]
                && s["executable_sha256"] == exe
                && s["state_sha256"] == json!(expected_hashes),
            &format!("{grid}/slot_{i}: order, binary, or state digest mismatch"),
        )?;
    }

    let pairs_idx = [(0usize, 1usize, "AB"), (3usize, 2usize, "BA"), (4usize, 5usize, "AB")];
    let mut pair_reports = Vec::with_capacity(3);
    let mut wall_diffs = [0.0; 3];
    let mut wall_ratios = [0.0; 3];
    let mut sim_diffs = [0.0; 3];
    let mut cpu_diffs = [0.0; 3];
    let mut fast_walls = [0.0; 3];
    let mut plain_walls = [0.0; 3];
    let mut max_rss = 0u64;

    for (p, &(ia, ib, ord)) in pairs_idx.iter().enumerate() {
        let a = &slots[ia];
        let b = &slots[ib];
        require(a["fast"] == false && b["fast"] == true, "bad pair arms")?;
        let wa = f_f64(a, "wall_s")?;
        let wb = f_f64(b, "wall_s")?;
        let sa = f_f64(a, "sim_wall_s")?;
        let sb = f_f64(b, "sim_wall_s")?;
        let ua = a["rusage_user_system_maxrss_kib"][0].as_f64().ok_or("ua")?
            + a["rusage_user_system_maxrss_kib"][1].as_f64().ok_or("sa")?;
        let ub = b["rusage_user_system_maxrss_kib"][0].as_f64().ok_or("ub")?
            + b["rusage_user_system_maxrss_kib"][1].as_f64().ok_or("sb")?;
        let ra = n_u64(a, "peak_rss_bytes")?;
        let rb = n_u64(b, "peak_rss_bytes")?;
        let ca = n_u64(a, "copied_bytes")?;
        let cb = n_u64(b, "copied_bytes")?;
        require(ca > cb && cb > 0, "expected strict copied_bytes reduction in B_fast")?;
        max_rss = max_rss.max(ra).max(rb);

        plain_walls[p] = wa;
        fast_walls[p] = wb;
        wall_diffs[p] = wa - wb;
        wall_ratios[p] = wa / wb;
        sim_diffs[p] = sa - sb;
        cpu_diffs[p] = ua - ub;

        pair_reports.push(json!({
            "pair_index": p,
            "order": ord,
            "plain_slot": ia,
            "fast_slot": ib,
            "plain_wall_s": wa,
            "fast_wall_s": wb,
            "wall_diff_plain_minus_fast_s": wa - wb,
            "wall_ratio_plain_over_fast": wa / wb,
            "plain_sim_wall_s": sa,
            "fast_sim_wall_s": sb,
            "sim_wall_diff_plain_minus_fast_s": sa - sb,
            "plain_cpu_s": ua,
            "fast_cpu_s": ub,
            "cpu_diff_plain_minus_fast_s": ua - ub,
            "plain_peak_rss_bytes": ra,
            "fast_peak_rss_bytes": rb,
            "peak_rss_diff_plain_minus_fast_bytes": ra as i64 - rb as i64,
            "plain_copied_bytes": ca,
            "fast_copied_bytes": cb,
            "copied_bytes_saved": ca - cb,
            "copied_bytes_saved_fraction": (ca - cb) as f64 / ca as f64,
            "plain_load1": [a["loadavg_before"][0], a["loadavg_after"][0]],
            "fast_load1": [b["loadavg_before"][0], b["loadavg_after"][0]],
        }));
    }

    let med_wall_diff = median3(wall_diffs);
    let med_wall_ratio = median3(wall_ratios);
    let med_sim_diff = median3(sim_diffs);
    let med_cpu_diff = median3(cpu_diffs);
    let med_plain_wall = median3(plain_walls);
    let med_fast_wall = median3(fast_walls);
    let max_plain_wall = plain_walls.into_iter().fold(0.0f64, f64::max);
    let max_fast_wall = fast_walls.into_iter().fold(0.0f64, f64::max);
    let speedup_supported = med_wall_diff > 0.0;
    let all_pairs_reduced = wall_diffs.iter().all(|&d| d > 0.0);

    let work_a = &slots[0]["work"];
    let work_b = &slots[1]["work"];
    let ca = n_u64(&slots[0], "copied_bytes")?;
    let cb = n_u64(&slots[1], "copied_bytes")?;
    for s in slots {
        if s["fast"] == false {
            require(s["work"] == *work_a && n_u64(s, "copied_bytes")? == ca, "plain work drift")?;
        } else {
            require(s["work"] == *work_b && n_u64(s, "copied_bytes")? == cb, "fast work drift")?;
        }
    }

    Ok(json!({
        "grid": grid,
        "step_s": step,
        "executable_sha256": exe,
        "pairs": pair_reports,
        "summary": {
            "median_plain_wall_s": med_plain_wall,
            "median_fast_wall_s": med_fast_wall,
            "median_wall_diff_plain_minus_fast_s": med_wall_diff,
            "median_wall_ratio_plain_over_fast": med_wall_ratio,
            "median_sim_wall_diff_plain_minus_fast_s": med_sim_diff,
            "median_cpu_diff_plain_minus_fast_s": med_cpu_diff,
            "all_3_pairs_wall_reduced": all_pairs_reduced,
            "speedup_supported_on_grid": speedup_supported,
            "meets_hard_limits_7200s_8gib": max_plain_wall <= HARD_WALL_S && max_fast_wall <= HARD_WALL_S && max_rss <= HARD_MEM_BYTES,
            "meets_600s_design_target_median": med_fast_wall <= DESIGN_WALL_S,
            "meets_600s_design_target_all": max_fast_wall <= DESIGN_WALL_S,
            "meets_4gib_design_target_all": max_rss <= DESIGN_MEM_BYTES,
            "max_peak_rss_bytes": max_rss,
            "work_plain": work_a,
            "work_fast": work_b,
            "copied_bytes_plain": ca,
            "copied_bytes_fast": cb,
            "copied_bytes_saved": ca - cb,
            "copied_bytes_saved_fraction": (ca - cb) as f64 / ca as f64,
        }
    }))
}

fn verify_restart_additivity(restart_meta: &Value, full_fast_meta: &Value) -> Result<Value> {
    let s = &restart_meta["save"];
    let r = &restart_meta["resume"];
    let fw = &full_fast_meta["work"];
    let full_copied = n_u64(full_fast_meta, "copied_bytes")?;

    let checks = [
        ("V", n_u64(s, "V")?, n_u64(r, "V")?, n_u64(fw, "visits")?),
        ("R", n_u64(s, "R")?, n_u64(r, "R")?, n_u64(fw, "replays")?),
        ("D", n_u64(s, "D")?, n_u64(r, "D")?, n_u64(fw, "direct_steps")?),
        ("Z", n_u64(s, "Z")?, n_u64(r, "Z")?, n_u64(fw, "skipped_settlements")?),
        ("N", n_u64(s, "N")?, n_u64(r, "N")?, n_u64(fw, "road_evaluations")?),
        ("C", n_u64(s, "C")?, n_u64(r, "C")?, n_u64(fw, "snapshots")?),
        ("copied_bytes", n_u64(s, "copied_bytes")?, n_u64(r, "copied_bytes")?, full_copied),
    ];
    let mut table = json!({});
    for (name, a, b, full) in checks {
        require(
            a.checked_add(b) == Some(full),
            &format!("restart interval additivity failed for {name}: {a} + {b} != {full}"),
        )?;
        table[name] = json!({"interval_0_43200": a, "interval_43200_86400": b, "sum": a + b, "uninterrupted_0_86400": full, "exact_match": true});
    }
    Ok(table)
}

fn verify_retained_science_parity(full_day: &Value, resumed: &Value) -> Result<()> {
    const RETAINED: [&str; 10] = [
        "vehicles",
        "persons",
        "cargo_kg",
        "freight",
        "multimodal",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
        "causal_event_audit",
    ];
    for k in RETAINED {
        exact(&full_day[k], &resumed[k], &format!("/restart/{k}"))?;
    }
    for k in ["boundary_visits", "prefix_replays", "preview_steps", "zero_settlements"] {
        exact(
            &full_day["clock_event_audit"][k],
            &resumed["clock_event_audit"][k],
            &format!("/restart/clock_event_audit/{k}"),
        )?;
    }
    Ok(())
}

fn write_timing_csv(
    csv_path: &Path,
    crossover_slots: &[(&str, f64, &Value)],
    restart_rows: &[(&str, f64, &Value)],
) -> Result<String> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(csv_path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    writeln!(
        w,
        "phase,grid,step_s,pair_index,pair_order,slot_index,arm,fast_active,start_s,end_s,wall_s,sim_wall_s,user_cpu_s,sys_cpu_s,total_cpu_s,peak_rss_bytes,rusage_maxrss_bytes,copied_bytes,V,R,D,Z,N_road_evals,C_snapshots,meets_600s_target,meets_4gib_target,load1_before,load1_after,load5_after,state_end_sha256"
    )
    .map_err(|e| e.to_string())?;

    for (grid, step, m) in crossover_slots {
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
            wall <= DESIGN_WALL_S,
            rss <= DESIGN_MEM_BYTES,
            m["loadavg_before"][0].as_f64().unwrap_or(-1.0),
            m["loadavg_after"][0].as_f64().unwrap_or(-1.0),
            m["loadavg_after"][1].as_f64().unwrap_or(-1.0),
            m["state_sha256"][3].as_str().unwrap_or(""),
        )
        .map_err(|e| e.to_string())?;
    }

    for (grid, step, rm) in restart_rows {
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
                wall <= DESIGN_WALL_S,
                rss <= DESIGN_MEM_BYTES,
                obj["loadavg_before"][0].as_f64().unwrap_or(-1.0),
                obj["loadavg_after"][0].as_f64().unwrap_or(-1.0),
                obj["loadavg_after"][1].as_f64().unwrap_or(-1.0),
                obj["state_sha256"].as_str().unwrap_or(""),
            )
            .map_err(|e| e.to_string())?;
        }
    }

    w.flush().map_err(|e| e.to_string())?;
    drop(w);
    file_sha(csv_path)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        !args.is_empty(),
        "usage: metroflow-perf-crossover <pilot BINS INPUT RUN | restart BINS INPUT RUN | crossover BINS INPUT RUN --grid coarse|fine [--end-slot N] | analyze RUN OUT>",
    )?;
    let published: Value = serde_json::from_str(COMPARE_REF).map_err(|e| e.to_string())?;

    match args[0].as_str() {
        "pilot" => {
            require(args.len() == 4, "pilot needs BINS INPUT RUN_DIR")?;
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST in parent shell before PERF pilot",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let run_dir = PathBuf::from(&args[3]);
            fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;
            let run_dir = fs::canonicalize(&run_dir).map_err(|e| e.to_string())?;
            let solver_sha = file_sha(&bins.join(SOLVER))?;
            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;
            run_slot(&h, &solver_sha, &input, &run_dir, "coarse", 0, &published)?;
            run_slot(&h, &solver_sha, &input, &run_dir, "coarse", 1, &published)?;
            // Immediate physical report parity check after initial 2 runs.
            let mut d0 = read_json(&run_dir.join("crossover/coarse/slot_0/day.json"))?;
            let mut d1 = read_json(&run_dir.join("crossover/coarse/slot_1/day.json"))?;
            strip_day(&mut d0);
            strip_day(&mut d1);
            exact(&d0, &d1, "/pilot/coarse/day")?;
            let l0 = read_json(&run_dir.join("crossover/coarse/slot_0/day.locks.json"))?;
            let l1 = read_json(&run_dir.join("crossover/coarse/slot_1/day.locks.json"))?;
            exact(&l0["samples"], &l1["samples"], "/pilot/coarse/locks")?;
            eprintln!("PERF pilot OK: coarse pair 0 resource + bit-exact state/report/locks verified");
            Ok(())
        }
        "restart" => {
            require(args.len() == 4, "restart needs BINS INPUT RUN_DIR")?;
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST in parent shell before PERF restart",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let run_dir = PathBuf::from(&args[3]);
            fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;
            let run_dir = fs::canonicalize(&run_dir).map_err(|e| e.to_string())?;
            let solver_sha = file_sha(&bins.join(SOLVER))?;
            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;
            for grid in ["coarse", "fine"] {
                run_restart_grid(&h, &solver_sha, &input, &run_dir, grid, &published)?;
            }
            eprintln!("PERF restart OK: coarse + fine 43,200 s save/resume verified");
            Ok(())
        }
        "crossover" => {
            require(args.len() >= 6, "crossover needs BINS INPUT RUN_DIR --grid coarse|fine [--end-slot N]")?;
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST in parent shell before PERF crossover",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let run_dir = PathBuf::from(&args[3]);
            fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;
            let run_dir = fs::canonicalize(&run_dir).map_err(|e| e.to_string())?;
            let mut grid = None;
            let mut end_slot = 6usize;
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--grid" => {
                        i += 1;
                        grid = args.get(i).cloned();
                    }
                    "--end-slot" => {
                        i += 1;
                        end_slot = args
                            .get(i)
                            .ok_or("missing --end-slot")?
                            .parse()
                            .map_err(|_| "bad --end-slot")?;
                    }
                    other => return Err(format!("unknown option {other}")),
                }
                i += 1;
            }
            let grid = grid.ok_or("missing --grid")?;
            require((1..=6).contains(&end_slot), "end-slot must be in 1..=6")?;
            let solver_sha = file_sha(&bins.join(SOLVER))?;
            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;
            for slot in 0..end_slot {
                run_slot(&h, &solver_sha, &input, &run_dir, &grid, slot, &published)?;
            }
            Ok(())
        }
        "analyze" => {
            require(args.len() == 3, "analyze needs RUN_DIR OUT_DIR")?;
            let run_dir = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let out_dir = PathBuf::from(&args[2]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;

            let mut exe_sha: Option<String> = None;
            let mut grid_eval = json!({});
            let mut restart_eval = json!({});
            let mut all_slots_loaded: Vec<(&str, f64, Value)> = Vec::new();
            let mut all_restarts_loaded: Vec<(&str, f64, Value)> = Vec::new();

            for grid in ["coarse", "fine"] {
                let (_cell, step, man_pin, mm_pin) = grid_meta(grid)?;
                let expected = pinned_hashes(&published, grid)?;
                let mut slots = Vec::with_capacity(6);
                let mut days = Vec::with_capacity(6);
                let mut locks = Vec::with_capacity(6);
                for slot in 0..6 {
                    let sdir = run_dir.join("crossover").join(grid).join(format!("slot_{slot}"));
                    let meta = read_json(&sdir.join("perf_meta.json"))?;
                    let day = read_json(&sdir.join("day.json"))?;
                    let lck = read_json(&sdir.join("day.locks.json"))?;
                    let ex = meta["executable_sha256"].as_str().ok_or("exe")?.to_owned();
                    require(exe_sha.get_or_insert(ex.clone()) == &ex, "mixed executable_sha256")?;
                    require(
                        meta["manifest_sha256"] == man_pin && meta["mm_sha256"] == mm_pin,
                        "input pin mismatch",
                    )?;
                    // Re-verify event_work and copied_bytes directly from raw day.json.
                    let w = work(&day, ORDER[slot])?;
                    require(w == meta["work"], "work meta mismatch")?;
                    require(
                        n_u64(&day["preview_workspace"], "copied_bytes")?
                            == n_u64(&meta, "copied_bytes")?,
                        "copied_bytes meta mismatch",
                    )?;
                    slots.push(meta);
                    days.push(day);
                    locks.push(lck);
                }
                // Check physical report + 288-sample lock parity across all 6 slots vs slot 0.
                let mut ref_day = days[0].clone();
                strip_day(&mut ref_day);
                for slot in 1..6 {
                    let mut d = days[slot].clone();
                    strip_day(&mut d);
                    exact(&ref_day, &d, &format!("/{grid}/slot_{slot}/day"))?;
                    exact(
                        &locks[0]["samples"],
                        &locks[slot]["samples"],
                        &format!("/{grid}/slot_{slot}/locks"),
                    )?;
                }
                let eval = evaluate_grid_pairs(grid, step, &slots, &expected)?;
                grid_eval[grid] = eval;

                // Restart audit & interval work additivity.
                let rdir = run_dir.join("restart").join(grid);
                let rmeta = read_json(&rdir.join("restart_meta.json"))?;
                let save_day = read_json(&rdir.join("save.json"))?;
                let res_day = read_json(&rdir.join("resume.json"))?;
                let rex = rmeta["executable_sha256"].as_str().ok_or("rexe")?.to_owned();
                require(exe_sha.as_deref() == Some(rex.as_str()), "restart binary mismatch")?;
                require(
                    rmeta["manifest_sha256"] == man_pin && rmeta["mm_sha256"] == mm_pin,
                    "restart input pin mismatch",
                )?;
                require(
                    n_u64(&save_day["preview_workspace"], "copied_bytes")?
                        == n_u64(&rmeta["save"], "copied_bytes")?
                        && n_u64(&res_day["preview_workspace"], "copied_bytes")?
                            == n_u64(&rmeta["resume"], "copied_bytes")?,
                    "restart copied_bytes meta mismatch",
                )?;
                require(
                    rmeta["save"]["state_sha256"] == expected[1]
                        && rmeta["resume"]["state_sha256"] == expected[3],
                    "restart checkpoint hash mismatch",
                )?;
                verify_retained_science_parity(&days[1], &res_day)?;
                let additivity = verify_restart_additivity(&rmeta, &slots[1])?;
                restart_eval[grid] = json!({
                    "step_s": step,
                    "checkpoint_43200_bytes": rmeta["checkpoint_43200_bytes"],
                    "checkpoint_43200_sha256": rmeta["checkpoint_43200_sha256"],
                    "end_86400_sha256": rmeta["resume"]["state_sha256"],
                    "matches_uninterrupted_43200_and_86400_digests": true,
                    "matches_uninterrupted_retained_science_fields": true,
                    "save_interval_0_43200": rmeta["save"],
                    "resume_interval_43200_86400": rmeta["resume"],
                    "interval_work_and_copied_bytes_additivity": additivity,
                });

                for s in slots {
                    all_slots_loaded.push((grid, step, s));
                }
                all_restarts_loaded.push((grid, step, rmeta));
            }

            let slot_refs: Vec<(&str, f64, &Value)> = all_slots_loaded
                .iter()
                .map(|(g, s, v)| (*g, *s, v))
                .collect();
            let rest_refs: Vec<(&str, f64, &Value)> = all_restarts_loaded
                .iter()
                .map(|(g, s, v)| (*g, *s, v))
                .collect();
            let csv_path = out_dir.join("timing.csv");
            let csv_sha = write_timing_csv(&csv_path, &slot_refs, &rest_refs)?;

            let report = json!({
                "schema": "metroflow_q08_perf_crossover_v1",
                "scope": "Isolated 1-thread same-binary AB-BA-AB crossover (A=plain, B=METROFLOW_QIM_EVENT_FAST=1) on 1.25 s and 0.625 s s65-197 fixed-route anchors (12 full-day runs) plus 43,200 s fresh-process save/resume checks (4 half-day runs). Distinguishes single-execution latency from multi-process throughput, reports host loadavg per run, and flags the separate 600 s / 4 GiB design targets without relaxing the 7,200 s / 8 GiB hard caps.",
                "executable_sha256": exe_sha,
                "run_budget": {
                    "full_day_runs": 12,
                    "full_day_budget_cap": 12,
                    "half_day_runs": 4,
                    "half_day_budget_cap": 4,
                    "isolation_mode": "strictly_sequential_single_metroflow_process_1_thread",
                    "throughput_vs_latency_note": "All wall_s figures measure single-execution 1-thread latency in isolation (no concurrent MetroFlow runs); multi-process throughput across independent scenarios is not conflated with single-run latency.",
                },
                "timing_csv_sha256": csv_sha,
                "crossover_ab_ba_ab": grid_eval,
                "restart_43200": restart_eval,
            });
            write(&out_dir.join("resume.json"), &report)?;
            eprintln!("PERF analyze complete: 12 full-day + 4 half-day runs verified, timing.csv sha={csv_sha}");
            Ok(())
        }
        other => Err(format!("unknown subcommand {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_slot(
        grid: &str,
        slot: usize,
        fast: bool,
        wall: f64,
        copied: u64,
        exe: &str,
        hashes: &[String],
    ) -> Value {
        json!({
            "grid": grid,
            "slot": slot,
            "fast": fast,
            "wall_s": wall,
            "sim_wall_s": wall - 1.0,
            "rusage_user_system_maxrss_kib": [wall - 2.0, 1.0, 200000.0],
            "peak_rss_bytes": 200_000_000u64,
            "copied_bytes": copied,
            "work": {"visits": 100, "replays": 10, "direct_steps": if fast { 40 } else { 0 }, "skipped_settlements": if fast { 50 } else { 0 }, "road_evaluations": if fast { 260 } else { 310 }, "snapshots": if fast { 60 } else { 100 }},
            "loadavg_before": [1.0, 1.0, 1.0],
            "loadavg_after": [1.1, 1.0, 1.0],
            "executable_sha256": exe,
            "state_sha256": hashes,
        })
    }

    #[test]
    fn rejects_wrong_order_mixed_binary_and_non_additive_interval_work() {
        let hashes: Vec<String> = (0..4).map(|i| format!("{i:064x}")).collect();
        let exe = "a".repeat(64);
        let mut slots: Vec<Value> = ORDER
            .iter()
            .enumerate()
            .map(|(i, &f)| mk_slot("coarse", i, f, if f { 700.0 } else { 900.0 }, if f { 500 } else { 1000 }, &exe, &hashes))
            .collect();
        assert!(evaluate_grid_pairs("coarse", 1.25, &slots, &hashes).is_ok());

        // Wrong order rejected.
        let mut bad_order = slots.clone();
        bad_order[2]["fast"] = json!(false);
        assert!(evaluate_grid_pairs("coarse", 1.25, &bad_order, &hashes).is_err());

        // Mixed binary rejected.
        let mut bad_bin = slots.clone();
        bad_bin[4]["executable_sha256"] = json!("b".repeat(64));
        assert!(evaluate_grid_pairs("coarse", 1.25, &bad_bin, &hashes).is_err());

        // Non-additive restart interval rejected.
        let good_restart = json!({
            "save":   {"V": 40, "R": 4, "D": 15, "Z": 20, "N": 104, "C": 25, "copied_bytes": 200},
            "resume": {"V": 60, "R": 6, "D": 25, "Z": 30, "N": 156, "C": 35, "copied_bytes": 300},
        });
        assert!(verify_restart_additivity(&good_restart, &slots[1]).is_ok());
        let mut bad_restart = good_restart.clone();
        bad_restart["resume"]["copied_bytes"] = json!(301);
        assert!(verify_restart_additivity(&bad_restart, &slots[1]).is_err());
        slots[1]["state_sha256"][0] = json!("f".repeat(64));
        assert!(evaluate_grid_pairs("coarse", 1.25, &slots, &hashes).is_err());
    }

    #[test]
    fn median_paired_difference_gate_and_600s_target_flag() {
        let hashes: Vec<String> = (0..4).map(|i| format!("{i:064x}")).collect();
        let exe = "a".repeat(64);
        // Case 1: Positive median reduction, but fast > 600s -> speedup_supported=true, meets_600s=false.
        let walls = [900.0, 680.0, 690.0, 910.0, 895.0, 700.0];
        let slots: Vec<Value> = ORDER
            .iter()
            .enumerate()
            .map(|(i, &f)| mk_slot("coarse", i, f, walls[i], if f { 500 } else { 1000 }, &exe, &hashes))
            .collect();
        let rep = evaluate_grid_pairs("coarse", 1.25, &slots, &hashes).unwrap();
        assert_eq!(rep["summary"]["speedup_supported_on_grid"], true);
        assert_eq!(rep["summary"]["meets_600s_design_target_median"], false);
        assert_eq!(rep["summary"]["meets_hard_limits_7200s_8gib"], true);
        assert_eq!(rep["summary"]["median_wall_diff_plain_minus_fast_s"], 220.0);

        // Case 2: Inverted median (fast slower on 2 of 3 pairs) -> speedup_supported=false.
        let inv_walls = [700.0, 720.0, 710.0, 690.0, 700.0, 680.0];
        let inv_slots: Vec<Value> = ORDER
            .iter()
            .enumerate()
            .map(|(i, &f)| mk_slot("coarse", i, f, inv_walls[i], if f { 500 } else { 1000 }, &exe, &hashes))
            .collect();
        let inv_rep = evaluate_grid_pairs("coarse", 1.25, &inv_slots, &hashes).unwrap();
        assert_eq!(inv_rep["summary"]["speedup_supported_on_grid"], false);
        assert_eq!(inv_rep["summary"]["median_wall_diff_plain_minus_fast_s"], -20.0);

        // Case 3: Single plain outlier > 7,200 s fails hard-limit gate even when median plain <= 7,200 s.
        let outlier_walls = [7500.0, 680.0, 690.0, 700.0, 700.0, 680.0];
        let outlier_slots: Vec<Value> = ORDER
            .iter()
            .enumerate()
            .map(|(i, &f)| mk_slot("coarse", i, f, outlier_walls[i], if f { 500 } else { 1000 }, &exe, &hashes))
            .collect();
        let outlier_rep = evaluate_grid_pairs("coarse", 1.25, &outlier_slots, &hashes).unwrap();
        assert_eq!(outlier_rep["summary"]["median_plain_wall_s"], 700.0);
        assert_eq!(outlier_rep["summary"]["meets_hard_limits_7200s_8gib"], false);
    }
}
