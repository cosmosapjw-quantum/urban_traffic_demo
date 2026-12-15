//! Native Rust GRID3 (0.3125 s) driver and refinement analyzer:
//! Derives 0.3125 s manifest+mm from frozen 1.25 s `connected` inputs (after self-checking
//! exact 0.625 s derivation against frozen `fine-standard`), verifies invariance of OD,
//! calendar, timetable, road network, and s65-197 [07:00, 10:00) closure, executes one
//! 1-thread `source=causal;clock=anchors` run with `METROFLOW_QIM_EVENT_FAST` unset, and
//! audits both adjacent refinements (1.25 -> 0.625, 0.625 -> 0.3125) and matched 28,613
//! outward car cost quantiles.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, reseal, write, Harness},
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
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const ANCHOR_SUFFIX: &str = ";source=causal;clock=anchors";

const COARSE_MAN_PIN: &str = "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e";
const COARSE_MM_PIN: &str = "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff";
const FINE_MAN_PIN: &str = "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf";
const FINE_MM_PIN: &str = "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01";
const STEP_UFINE: f64 = 0.3125;
const OUTER_STEPS_UFINE: u64 = 276_480;
const HORIZON: f64 = 86400.0;

fn derive_step(src_man: &Value, src_mm: &Value, step_s: f64) -> Result<(Value, Value)> {
    let mut m = src_man.clone();
    let mut mm = src_mm.clone();
    m["static"]["step_s"] = json!(step_s);
    mm["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    reseal(&mut mm, "identity")?;
    Ok((m, mm))
}

fn verify_invariance(a_man: &Value, a_mm: &Value, b_man: &Value, b_mm: &Value) -> Result<Value> {
    // 1. Top-level manifest keys outside `static` (OD, calendar, realization, etc.).
    let a_obj = a_man.as_object().ok_or("a_man obj")?;
    let b_obj = b_man.as_object().ok_or("b_man obj")?;
    require(a_obj.len() == b_obj.len(), "top-level manifest key count diff")?;
    for (k, v) in a_obj {
        if k == "static" {
            continue;
        }
        require(
            b_obj.get(k) == Some(v),
            &format!("manifest top-level key {k} changed"),
        )?;
    }

    // 2. `static` keys outside `step_s` and `identity`.
    let as_obj = a_man["static"].as_object().ok_or("a_static obj")?;
    let bs_obj = b_man["static"].as_object().ok_or("b_static obj")?;
    require(as_obj.len() == bs_obj.len(), "static key count diff")?;
    for (k, v) in as_obj {
        if k == "step_s" || k == "identity" {
            continue;
        }
        require(
            bs_obj.get(k) == Some(v),
            &format!("manifest.static.{k} changed"),
        )?;
    }

    // Verify closure windows are exactly s65-197 bidirectional [25200, 36000).
    let expected_windows = json!([[3116, 25200.0, 36000.0, 0.0], [3117, 25200.0, 36000.0, 0.0]]);
    require(
        a_man["static"]["windows"] == expected_windows
            && b_man["static"]["windows"] == expected_windows,
        "closure windows altered from s65-197 [25200, 36000)",
    )?;
    require(
        a_man["static"]["link_ids"][3116] == "s65-197|0"
            && a_man["static"]["link_ids"][3117] == "s65-197|1",
        "unexpected link_ids for cells 3116/3117",
    )?;

    // 3. `mm` keys outside `identity` and `manifest_static_identity`.
    let am_obj = a_mm.as_object().ok_or("a_mm obj")?;
    let bm_obj = b_mm.as_object().ok_or("b_mm obj")?;
    require(am_obj.len() == bm_obj.len(), "mm key count diff")?;
    for (k, v) in am_obj {
        if k == "identity" || k == "manifest_static_identity" {
            continue;
        }
        require(bm_obj.get(k) == Some(v), &format!("mm.{k} changed"))?;
    }
    require(
        b_mm["manifest_static_identity"] == b_man["static"]["identity"],
        "derived mm manifest_static_identity mismatch",
    )?;

    Ok(json!({
        "od_and_calendar_identical": true,
        "road_network_and_routes_identical": true,
        "closure_window_s65_197_identical": true,
        "multimodal_timetable_and_access_identical": true,
        "only_step_s_and_identities_changed": true,
        "source_step_s": a_man["static"]["step_s"],
        "derived_step_s": b_man["static"]["step_s"],
    }))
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

#[derive(Clone, Copy, Debug)]
struct TripRow {
    id: u32,
    mode: u8,
    leg: i64,
    orig_tag: u32,
    release: f64,
    offered: f64,
    exit: f64,
    complete: f64,
}

fn parse_trips(csv_path: &Path) -> Result<Vec<TripRow>> {
    let text = fs::read_to_string(csv_path).map_err(|e| format!("{}: {e}", csv_path.display()))?;
    let mut lines = text.lines();
    let header = lines.next().ok_or("empty trips.csv")?;
    require(
        header.starts_with("id,mode,leg,orig_tag,final_tag,"),
        "unexpected trips.csv header",
    )?;
    let mut out = Vec::with_capacity(64000);
    for (idx, line) in lines.enumerate() {
        let p: Vec<&str> = line.split(',').collect();
        require(p.len() >= 18, "malformed trips.csv row")?;
        let id: u32 = p[0].parse().map_err(|_| "id")?;
        require(id as usize == idx, "non-sequential trip id")?;
        let mode: u8 = p[1].parse().map_err(|_| "mode")?;
        let leg: i64 = p[2].parse().map_err(|_| "leg")?;
        let orig_tag: u32 = p[3].parse().map_err(|_| "orig_tag")?;
        let final_tag: u32 = p[4].parse().map_err(|_| "final_tag")?;
        let dep_sw: u32 = p[7].parse().map_err(|_| "dep_sw")?;
        let enr_sw: u32 = p[8].parse().map_err(|_| "enr_sw")?;
        require(
            orig_tag == final_tag && dep_sw == 0 && enr_sw == 0,
            &format!("unexpected route switch on vehicle {id}"),
        )?;
        let release: f64 = p[9].parse().map_err(|_| "release")?;
        let offered: f64 = p[10].parse().map_err(|_| "offered")?;
        let exit: f64 = p[11].parse().map_err(|_| "exit")?;
        let complete: f64 = p[12].parse().map_err(|_| "complete")?;
        out.push(TripRow {
            id,
            mode,
            leg,
            orig_tag,
            release,
            offered,
            exit,
            complete,
        });
    }
    Ok(out)
}

fn diff_quantiles(vals: &mut [f64]) -> Value {
    if vals.is_empty() {
        return json!({"n": 0});
    }
    vals.sort_by(f64::total_cmp);
    let q = |p: f64| vals[((vals.len() - 1) as f64 * p).round() as usize];
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    let mut abs_vals: Vec<f64> = vals.iter().map(|x| x.abs()).collect();
    let mean_abs = abs_vals.iter().sum::<f64>() / abs_vals.len() as f64;
    abs_vals.sort_by(f64::total_cmp);
    let qa = |p: f64| abs_vals[((abs_vals.len() - 1) as f64 * p).round() as usize];
    let nonzero = vals.iter().filter(|&&x| x != 0.0).count();
    let gt_1e_9 = abs_vals.iter().filter(|&&x| x > 1e-9).count();
    let gt_0_3125 = abs_vals.iter().filter(|&&x| x > 0.3125).count();
    let gt_0_625 = abs_vals.iter().filter(|&&x| x > 0.625).count();
    json!({
        "n": vals.len(),
        "nonzero_count": nonzero,
        "gt_1e_9_count": gt_1e_9,
        "gt_0_3125_s_count": gt_0_3125,
        "gt_0_625_s_count": gt_0_625,
        "mean_signed_s": mean,
        "mean_abs_s": mean_abs,
        "min_s": vals[0],
        "p01_s": q(0.01),
        "p05_s": q(0.05),
        "p50_s": q(0.50),
        "p95_s": q(0.95),
        "p99_s": q(0.99),
        "max_s": vals[vals.len() - 1],
        "p50_abs_s": qa(0.50),
        "p95_abs_s": qa(0.95),
        "p99_abs_s": qa(0.99),
        "max_abs_s": abs_vals[abs_vals.len() - 1],
    })
}

fn stock_diff(a: &Value, b: &Value) -> Result<Value> {
    let sa = a["samples"].as_array().ok_or("samples a")?;
    let sb = b["samples"].as_array().ok_or("samples b")?;
    require(sa.len() == 288 && sb.len() == 288, "expected 288 lock samples")?;
    let mut diff_count = 0usize;
    let mut max_abs = 0u64;
    let mut max_locked_abs = 0u64;
    let mut first_diff_t = Value::Null;
    for (x, y) in sa.iter().zip(sb.iter()) {
        let va = x["on_road"].as_u64().ok_or("on_road a")?;
        let vb = y["on_road"].as_u64().ok_or("on_road b")?;
        let la = x["locked_vehicles"].as_u64().ok_or("locked a")?;
        let lb = y["locked_vehicles"].as_u64().ok_or("locked b")?;
        max_locked_abs = max_locked_abs.max(la.abs_diff(lb));
        let d = va.abs_diff(vb);
        if d > 0 {
            diff_count += 1;
            if first_diff_t.is_null() {
                first_diff_t = x["t"].clone();
            }
            max_abs = max_abs.max(d);
        }
    }
    Ok(json!({
        "samples": 288,
        "different": diff_count,
        "max_absolute_on_road_vehicles": max_abs,
        "max_absolute_locked_vehicles": max_locked_abs,
        "first_stock_diff_t_s": first_diff_t,
    }))
}

fn summarize_grid_day(label: &str, day: &Value, locks: &Value, sum: &Value) -> Result<Value> {
    let v = &day["vehicles"];
    let completed = v["completed"].as_array().ok_or("completed")?;
    let total_done: u64 = completed.iter().map(|x| x.as_u64().unwrap_or(0)).sum();
    let on_road = v["on_road"].as_u64().ok_or("on_road")?;
    let pending = v["pending_entry"].as_u64().ok_or("pending")?;
    let created = v["trips_created"].as_u64().ok_or("created")?;
    let residual = (total_done + on_road + pending) as i64 - created as i64;
    require(residual == 0, "vehicle conservation violated")?;

    let cea = &day["clock_event_audit"];
    let bv = cea["boundary_visits"].as_u64().ok_or("boundary_visits")?;
    let pr = cea["prefix_replays"].as_u64().ok_or("prefix_replays")?;
    let ps = cea["preview_steps"].as_u64().ok_or("preview_steps")?;
    let zs = cea["zero_settlements"].as_u64().ok_or("zero_settlements")?;
    require(
        ps == bv && zs == 2 * bv,
        "unexpected clock_event_audit counters with EVENT_FAST unset",
    )?;
    let road_evals = 3 * bv + pr;

    let pt = &day["multimodal"]["by_mode"]["transit"];
    Ok(json!({
        "label": label,
        "step_s": day["step_s"],
        "steps_outer": day["steps"],
        "clock_event_audit": {
            "boundary_visits": bv,
            "prefix_replays": pr,
            "preview_steps": ps,
            "zero_settlements": zs,
            "road_segment_evaluations_3V_plus_R": road_evals,
        },
        "wall_s": sum["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "manifest_sha256": sum["manifest_sha256"],
        "mm_sha256": sum["mm_sha256"],
        "executable_sha256": sum["executable_sha256"],
        "state_sha256": state_hashes(day)?,
        "vehicles": {
            "trips_created": created,
            "completed_by_mode": completed,
            "completed_total": total_done,
            "on_road_end": on_road,
            "pending_entry_end": pending,
            "conservation_residual": residual,
        },
        "car_travel_time_s": day["car_travel_time_s"],
        "queue_lock": {
            "first_sample_s": locks["first_sample_s"],
            "locked_end": locks["locked_end"],
            "cycles_count": locks["cycles"].as_array().map_or(0, Vec::len),
        },
        "transit": {
            "requested": pt["requested"],
            "completed": pt["completed"],
            "unreachable": pt["unreachable"],
            "stranded": pt["stranded"],
            "unfinished": pt["unfinished"],
        },
    }))
}

fn compare_outward_pair(a: &[TripRow], b: &[TripRow]) -> Result<Value> {
    let mut diff_comp = Vec::with_capacity(28613);
    let mut diff_road = Vec::with_capacity(28613);
    let mut diff_cens = Vec::with_capacity(28613);
    let (mut both_done, mut left_only, mut right_only, mut neither) = (0u64, 0u64, 0u64, 0u64);
    for (x, y) in a.iter().take(28613).zip(b.iter().take(28613)) {
        require(
            x.id == y.id
                && x.mode == 0
                && y.mode == 0
                && x.leg == y.leg
                && x.orig_tag == y.orig_tag
                && x.release.to_bits() == y.release.to_bits(),
            &format!("outward car mismatch at id {}", x.id),
        )?;
        let da = x.complete.is_finite();
        let db = y.complete.is_finite();
        match (da, db) {
            (true, true) => {
                both_done += 1;
                diff_comp.push((x.complete - x.release) - (y.complete - y.release));
                if x.exit.is_finite() && y.exit.is_finite() {
                    diff_road.push((x.exit - x.offered) - (y.exit - y.offered));
                }
            }
            (true, false) => left_only += 1,
            (false, true) => right_only += 1,
            (false, false) => neither += 1,
        }
        let ca = if da { x.complete.min(HORIZON) } else { HORIZON } - x.release;
        let cb = if db { y.complete.min(HORIZON) } else { HORIZON } - y.release;
        diff_cens.push(ca - cb);
    }
    Ok(json!({
        "matched_outward_cars": 28613,
        "both_completed": both_done,
        "left_only_completed": left_only,
        "right_only_completed": right_only,
        "neither_completed": neither,
        "release_to_complete_diff_left_minus_right_s": diff_quantiles(&mut diff_comp),
        "offer_to_exit_diff_left_minus_right_s": diff_quantiles(&mut diff_road),
        "censored_min_T_86400_minus_r_diff_s": diff_quantiles(&mut diff_cens),
    }))
}

fn write_matched_outward_csv(
    csv_path: &Path,
    coarse: &[TripRow],
    fine: &[TripRow],
    ufine: &[TripRow],
) -> Result<String> {
    require(
        coarse.len() >= 28613 && fine.len() >= 28613 && ufine.len() >= 28613,
        "expected >= 28613 rows per grid",
    )?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(csv_path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(file);
    writeln!(
        w,
        "id,leg,orig_tag,release_s,cost_1_25_s,cost_0_625_s,cost_0_3125_s,diff_1_25_minus_0_625_s,diff_0_625_minus_0_3125_s,diff_1_25_minus_0_3125_s,road_1_25_s,road_0_625_s,road_0_3125_s"
    )
    .map_err(|e| e.to_string())?;
    for i in 0..28613 {
        let (a, b, c) = (&coarse[i], &fine[i], &ufine[i]);
        require(
            a.id == b.id
                && b.id == c.id
                && a.mode == 0
                && b.mode == 0
                && c.mode == 0
                && a.leg == b.leg
                && b.leg == c.leg
                && a.orig_tag == b.orig_tag
                && b.orig_tag == c.orig_tag
                && a.release.to_bits() == b.release.to_bits()
                && b.release.to_bits() == c.release.to_bits(),
            &format!("tri-grid outward mismatch at id {}", a.id),
        )?;
        let ca = a.complete - a.release;
        let cb = b.complete - b.release;
        let cc = c.complete - c.release;
        let ra = a.exit - a.offered;
        let rb = b.exit - b.offered;
        let rc = c.exit - c.offered;
        writeln!(
            w,
            "{},{},{},{:.9},{:.9},{:.9},{:.9},{:.12},{:.12},{:.12},{:.9},{:.9},{:.9}",
            a.id,
            a.leg,
            a.orig_tag,
            a.release,
            ca,
            cb,
            cc,
            ca - cb,
            cb - cc,
            ca - cc,
            ra,
            rb,
            rc,
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    drop(w);
    file_sha(csv_path)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        !args.is_empty(),
        "usage: metroflow-grid3 <run BINS INPUT OUT | analyze INPUT CLOCK_OBS_DIR GRID3_RUN_DIR OUT>",
    )?;
    let published: Value = serde_json::from_str(COMPARE_REF).map_err(|e| e.to_string())?;

    match args[0].as_str() {
        "run" => {
            require(args.len() == 4, "run needs BINS INPUT OUT_DIR")?;
            require(
                std::env::var_os("METROFLOW_QIM_EVENT_FAST").is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before GRID3 run",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let out = PathBuf::from(&args[3]);
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let out = fs::canonicalize(&out).map_err(|e| e.to_string())?;

            let c_man_path = input.join("connected/closure0.manifest.sparse.json");
            let c_mm_path = input.join("connected/closure0.mm.json");
            let f_man_path = input.join("fine-standard/closure0.manifest.sparse.json");
            let f_mm_path = input.join("fine-standard/closure0.mm.json");
            require(
                file_sha(&c_man_path)? == COARSE_MAN_PIN
                    && file_sha(&c_mm_path)? == COARSE_MM_PIN
                    && file_sha(&f_man_path)? == FINE_MAN_PIN
                    && file_sha(&f_mm_path)? == FINE_MM_PIN,
                "frozen 1.25s/0.625s input SHA mismatch",
            )?;

            let c_man = read_json(&c_man_path)?;
            let c_mm = read_json(&c_mm_path)?;
            let f_man = read_json(&f_man_path)?;
            let f_mm = read_json(&f_mm_path)?;

            // Self-check: deriving 0.625 from 1.25 MUST reproduce pinned fine-standard byte-for-byte.
            let (check_f_man, check_f_mm) = derive_step(&c_man, &c_mm, 0.625)?;
            require(
                check_f_man == f_man && check_f_mm == f_mm,
                "self-check 0.625 Value mismatch vs frozen fine-standard",
            )?;
            let sc_dir = out.join("selfcheck_fine");
            fs::create_dir_all(&sc_dir).map_err(|e| e.to_string())?;
            let sc_man_p = sc_dir.join("closure0.manifest.sparse.json");
            let sc_mm_p = sc_dir.join("closure0.mm.json");
            if !sc_man_p.exists() {
                write(&sc_man_p, &check_f_man)?;
            }
            if !sc_mm_p.exists() {
                write(&sc_mm_p, &check_f_mm)?;
            }
            let sc_man_sha = file_sha(&sc_man_p)?;
            let sc_mm_sha = file_sha(&sc_mm_p)?;
            require(
                sc_man_sha == FINE_MAN_PIN && sc_mm_sha == FINE_MM_PIN,
                &format!(
                    "self-check 0.625 file SHA mismatch: man={sc_man_sha} mm={sc_mm_sha}"
                ),
            )?;
            let inv_125_0625 = verify_invariance(&c_man, &c_mm, &check_f_man, &check_f_mm)?;

            // Derive 0.3125 from frozen 1.25 connected inputs.
            let (u_man, u_mm) = derive_step(&c_man, &c_mm, STEP_UFINE)?;
            let inv_125_03125 = verify_invariance(&c_man, &c_mm, &u_man, &u_mm)?;

            let udir = out.join("ufine");
            fs::create_dir_all(&udir).map_err(|e| e.to_string())?;
            let u_man_p = udir.join("closure0.manifest.sparse.json");
            let u_mm_p = udir.join("closure0.mm.json");
            write(&u_man_p, &u_man)?;
            write(&u_mm_p, &u_mm)?;
            let u_man_sha = file_sha(&u_man_p)?;
            let u_mm_sha = file_sha(&u_mm_p)?;

            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;
            let day_path = udir.join("day.json");
            let locks_path = udir.join("day.locks.json");
            let trips_path = udir.join("trips.csv");
            let spec = format!(
                "{}{};mm={}",
                qim_plan::CANDIDATE_SPEC,
                ANCHOR_SUFFIX,
                path(&u_mm_p)?
            );
            let args_run = vec![
                "--threads=1".into(),
                path(&u_man_p)?,
                "86400".into(),
                path(&day_path)?,
                "28800,43200,64800,86400".into(),
                spec,
            ];
            let extras = vec![
                (OBS_CERT, path(&locks_path)?),
                (OBS_TRIP, path(&trips_path)?),
            ];
            let wall =
                h.launch_recorded(SOLVER, &args_run, &udir.join("day"), None, false, &extras)?;
            h.unchanged()?;

            let day = read_json(&day_path)?;
            let exec = read_json(&udir.join("day.execution.json"))?;
            require(
                day["step_s"] == STEP_UFINE
                    && day["steps"] == OUTER_STEPS_UFINE
                    && day["time_s"] == HORIZON
                    && day["threads"] == 1
                    && day["python_runtime_dependency"] == "none"
                    && day["manifest_sha256"] == u_man_sha
                    && day["multimodal"]["input_identity"] == u_mm["identity"]
                    && day["executable_sha256"] == exec["sha256"]
                    && day.get("event_work").is_none(),
                "GRID3 day receipt contract mismatch",
            )?;

            write(
                &udir.join("summary.json"),
                &json!({
                    "grid": "ufine",
                    "step_s": STEP_UFINE,
                    "steps_outer": OUTER_STEPS_UFINE,
                    "wall_s": wall,
                    "peak_rss_bytes": day["peak_rss_bytes"],
                    "state_sha256": state_hashes(&day)?,
                    "manifest_sha256": u_man_sha,
                    "mm_sha256": u_mm_sha,
                    "manifest_static_identity": u_man["static"]["identity"],
                    "mm_identity": u_mm["identity"],
                    "executable_sha256": day["executable_sha256"],
                    "locks_sha256": file_sha(&locks_path)?,
                    "trips_sha256": file_sha(&trips_path)?,
                    "selfcheck_0_625_exact_file_sha_match": true,
                    "invariance_1_25_vs_0_625": inv_125_0625,
                    "invariance_1_25_vs_0_3125": inv_125_03125,
                }),
            )?;
            eprintln!(
                "GRID3 ufine 0.3125s complete wall={wall:.3}s rss={} steps={}",
                day["peak_rss_bytes"], day["steps"]
            );
            Ok(())
        }
        "analyze" => {
            require(
                args.len() == 5,
                "analyze needs INPUT CLOCK_OBS_DIR GRID3_RUN_DIR OUT_DIR",
            )?;
            let _input = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let clock_obs = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let grid3_run = fs::canonicalize(&args[3]).map_err(|e| e.to_string())?;
            let out_dir = PathBuf::from(&args[4]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;

            let c_dir = clock_obs.join("anchors/coarse");
            let f_dir = clock_obs.join("anchors/fine");
            let u_dir = grid3_run.join("ufine");

            let c_day = read_json(&c_dir.join("day.json"))?;
            let f_day = read_json(&f_dir.join("day.json"))?;
            let u_day = read_json(&u_dir.join("day.json"))?;
            let c_locks = read_json(&c_dir.join("day.locks.json"))?;
            let f_locks = read_json(&f_dir.join("day.locks.json"))?;
            let u_locks = read_json(&u_dir.join("day.locks.json"))?;
            let c_sum = read_json(&c_dir.join("summary.json"))?;
            let f_sum = read_json(&f_dir.join("summary.json"))?;
            let u_sum = read_json(&u_dir.join("summary.json"))?;

            // Pin coarse & fine against published comparison.json.
            require(
                c_sum["state_sha256"] == published["anchors"]["coarse"]["receipt"]["state_sha256"]
                    && f_sum["state_sha256"]
                        == published["anchors"]["fine"]["receipt"]["state_sha256"],
                "anchors coarse/fine state_sha256 mismatch vs comparison.json",
            )?;

            let s_coarse = summarize_grid_day("coarse_1_25", &c_day, &c_locks, &c_sum)?;
            let s_fine = summarize_grid_day("fine_0_625", &f_day, &f_locks, &f_sum)?;
            let s_ufine = summarize_grid_day("ufine_0_3125", &u_day, &u_locks, &u_sum)?;

            let ref_125_0625 = refinement(&c_day, &f_day, 63884.0, 24)?;
            let ref_0625_03125 = refinement(&f_day, &u_day, 63884.0, 24)?;
            let ref_125_03125 = refinement(&c_day, &u_day, 63884.0, 24)?;

            let stk_125_0625 = stock_diff(&c_locks, &f_locks)?;
            let stk_0625_03125 = stock_diff(&f_locks, &u_locks)?;
            let stk_125_03125 = stock_diff(&c_locks, &u_locks)?;

            let c_trips = parse_trips(&c_dir.join("trips.csv"))?;
            let f_trips = parse_trips(&f_dir.join("trips.csv"))?;
            let u_trips = parse_trips(&u_dir.join("trips.csv"))?;
            let csv_path = out_dir.join("matched_outward.csv");
            let csv_sha = write_matched_outward_csv(&csv_path, &c_trips, &f_trips, &u_trips)?;

            let out_125_0625 = compare_outward_pair(&c_trips, &f_trips)?;
            let out_0625_03125 = compare_outward_pair(&f_trips, &u_trips)?;
            let out_125_03125 = compare_outward_pair(&c_trips, &u_trips)?;

            let u_v = &s_ufine["vehicles"];
            let u_passed_core = ref_125_0625["passed"] == true
                && ref_0625_03125["passed"] == true
                && u_v["completed_total"] == 63884
                && u_v["on_road_end"] == 0
                && u_v["pending_entry_end"] == 0
                && u_v["conservation_residual"] == 0
                && s_ufine["queue_lock"]["locked_end"] == 0;

            let report = json!({
                "schema": "metroflow_q08_grid3_v1",
                "scope": "Third grid (0.3125 s, 276,480 outer steps) verification of fixed-route s65-197 closure under source=causal;clock=anchors with METROFLOW_QIM_EVENT_FAST unset. Stops after three grids without adding a 4th grid.",
                "derivation_and_invariance": {
                    "selfcheck_0_625_exact_file_sha_match": u_sum["selfcheck_0_625_exact_file_sha_match"],
                    "invariance_1_25_vs_0_625": u_sum["invariance_1_25_vs_0_625"],
                    "invariance_1_25_vs_0_3125": u_sum["invariance_1_25_vs_0_3125"],
                    "ufine_manifest_sha256": u_sum["manifest_sha256"],
                    "ufine_mm_sha256": u_sum["mm_sha256"],
                    "ufine_manifest_static_identity": u_sum["manifest_static_identity"],
                    "ufine_mm_identity": u_sum["mm_identity"],
                },
                "grids": {
                    "1.25": s_coarse,
                    "0.625": s_fine,
                    "0.3125": s_ufine,
                },
                "adjacent_refinement": {
                    "1.25_to_0.625": {
                        "refinement": ref_125_0625,
                        "road_stock_288": stk_125_0625,
                        "matched_outward_28613": out_125_0625,
                    },
                    "0.625_to_0.3125": {
                        "refinement": ref_0625_03125,
                        "road_stock_288": stk_0625_03125,
                        "matched_outward_28613": out_0625_03125,
                    },
                    "1.25_to_0.3125": {
                        "refinement": ref_125_03125,
                        "road_stock_288": stk_125_03125,
                        "matched_outward_28613": out_125_03125,
                    },
                },
                "matched_outward_csv_sha256": csv_sha,
                "verdict": {
                    "grid3_passed": u_passed_core,
                    "both_adjacent_refinements_passed": ref_125_0625["passed"] == true && ref_0625_03125["passed"] == true,
                    "ufine_completed_63884_zero_end_stock_zero_locked": u_v["completed_total"] == 63884 && u_v["on_road_end"] == 0 && u_v["pending_entry_end"] == 0 && s_ufine["queue_lock"]["locked_end"] == 0,
                },
            });
            write(&out_dir.join("grid3.json"), &report)?;
            eprintln!(
                "GRID3 analyze complete: passed={} csv_sha={csv_sha}",
                u_passed_core
            );
            Ok(())
        }
        other => Err(format!("unknown mode {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_step_changes_only_step_s_and_identities() {
        let mut link_ids = vec![json!("a"); 3118];
        link_ids[3116] = json!("s65-197|0");
        link_ids[3117] = json!("s65-197|1");
        let mut src_man = json!({
            "calendar": {"legs": 10},
            "static": {
                "step_s": 1.25,
                "link_ids": link_ids,
                "windows": [[3116, 25200.0, 36000.0, 0.0], [3117, 25200.0, 36000.0, 0.0]],
                "groups": [[1.0, 2.0, 3.0, 4.0, 50.0]],
                "identity": "placeholder",
            }
        });
        let id0 = reseal(&mut src_man["static"], "identity").unwrap();
        let mut src_mm = json!({
            "manifest_static_identity": id0,
            "lines": [{"id": "art-01-f"}],
            "identity": "placeholder",
        });
        reseal(&mut src_mm, "identity").unwrap();

        let (u_man, u_mm) = derive_step(&src_man, &src_mm, 0.3125).unwrap();
        assert_eq!(u_man["static"]["step_s"], 0.3125);
        assert_ne!(u_man["static"]["identity"], src_man["static"]["identity"]);
        assert_eq!(u_mm["manifest_static_identity"], u_man["static"]["identity"]);
        assert_ne!(u_mm["identity"], src_mm["identity"]);
        let inv = verify_invariance(&src_man, &src_mm, &u_man, &u_mm).unwrap();
        assert_eq!(inv["only_step_s_and_identities_changed"], true);
    }

    #[test]
    fn diff_quantiles_reports_exact_zero_and_nonzero_stats() {
        let mut zeros = vec![0.0; 10];
        let q0 = diff_quantiles(&mut zeros);
        assert_eq!(q0["nonzero_count"], 0);
        assert_eq!(q0["max_abs_s"], 0.0);

        let mut vals = vec![-2.0, -0.5, 0.0, 0.25, 1.0];
        let q1 = diff_quantiles(&mut vals);
        assert_eq!(q1["nonzero_count"], 4);
        assert_eq!(q1["gt_0_3125_s_count"], 3);
        assert_eq!(q1["gt_0_625_s_count"], 2);
        assert_eq!(q1["max_abs_s"], 2.0);
        assert_eq!(q1["min_s"], -2.0);
        assert_eq!(q1["max_s"], 1.0);
    }
}
