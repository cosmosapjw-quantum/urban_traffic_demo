//! Native Rust TRIP analyzer: decomposes all 30,020 transit requests (26,718 completed,
//! 2,440 unreachable = 1,220 outward + 1,220 paired return, 862 stranded/unfinished) across
//! 1.25 s and 0.625 s without conflating road bus vehicle completion with person completion.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, write, Harness},
    qim_converge, qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

const COMPARE_REF: &str =
    include_str!("../../../../results/q08_queue_research_20261212/comparison.json");
const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_CAUSES: &str = "METROFLOW_QIM_TRIP_CAUSES";
const ANCHOR_SUFFIX: &str = ";source=causal;clock=anchors";
const CITY_PIN: &str = "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3";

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

fn run_grid(h: &Harness, input: &Path, out: &Path, grid: &str, published: &Value) -> Result<()> {
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    require(
        file_sha(&man_path)? == man_pin && file_sha(&mm_path)? == mm_pin,
        "frozen grid input SHA mismatch",
    )?;
    let dest = out.join(grid);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let day_path = dest.join("day.json");
    let locks_path = dest.join("day.locks.json");
    let causes_path = dest.join("trip_causes.json");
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
    let extras = vec![(OBS_CERT, path(&locks_path)?), (OBS_CAUSES, path(&causes_path)?)];
    let wall = h.launch_recorded(SOLVER, &args, &dest.join("day"), None, false, &extras)?;
    let day = read_json(&day_path)?;
    let hashes = state_hashes(&day)?;
    let pinned: Vec<String> = published["anchors"][grid]["receipt"]["state_sha256"]
        .as_array()
        .ok_or("published hashes")?
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    require(
        hashes == pinned,
        &format!("TRIP anchors/{grid}: METROFLOW_QIM_TRIP_CAUSES altered state hashes"),
    )?;
    require(
        day["step_s"] == step && day["threads"] == 1 && day.get("event_work").is_none(),
        "unexpected TRIP run metadata",
    )?;
    write(
        &dest.join("summary.json"),
        &json!({
            "grid": grid,
            "step_s": step,
            "wall_s": wall,
            "peak_rss_bytes": day["peak_rss_bytes"],
            "executable_sha256": day["executable_sha256"],
            "manifest_sha256": man_pin,
            "mm_sha256": mm_pin,
            "state_sha256": hashes,
            "receipt_sha256": file_sha(&day_path)?,
            "locks_sha256": file_sha(&locks_path)?,
            "causes_sha256": file_sha(&causes_path)?,
        }),
    )?;
    eprintln!("TRIP anchors/{grid} wall={wall:.3}s hashes_verified=true");
    Ok(())
}

fn classify_stranded(r: &Value) -> &'static str {
    let denied = r["denied_total"].as_u64().unwrap_or(0);
    let mode = r["last_run_missed_mode"].as_str().unwrap_or("none");
    let reason = r["reason"].as_str().unwrap_or("none");
    if reason == "replan_limit" {
        return "replan_limit";
    }
    match (denied > 0, mode) {
        (true, "queued_when_last_run_left") => "denied_then_queued_when_last_run_left",
        (true, "arrived_after_last_run_left") => "denied_earlier_then_arrived_after_last_run",
        (false, "arrived_after_last_run_left") => "never_denied_arrived_after_last_run",
        (false, "queued_when_last_run_left") => "never_denied_queued_when_last_run_left",
        (true, _) => "denied_other",
        (false, _) => "never_denied_other",
    }
}

fn summarize_grid(day: &Value, causes: &Value, diag: &Value) -> Result<Value> {
    let pt = &day["multimodal"]["by_mode"]["transit"];
    let reqs = causes["requests"].as_array().ok_or("requests")?;
    let requested = pt["requested"].as_u64().ok_or("requested")?;
    require(
        requested == 30020 && reqs.len() as u64 == requested,
        "transit request denominator mismatch",
    )?;
    let mut by_terminal: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_dir_terminal: BTreeMap<String, u64> = BTreeMap::new();
    let mut unreach_access_split: BTreeMap<String, u64> = BTreeMap::new();
    let mut stranded_subcause: BTreeMap<String, u64> = BTreeMap::new();
    let mut stranded_by_line: BTreeMap<String, u64> = BTreeMap::new();
    let mut stranded_by_stop: BTreeMap<u64, u64> = BTreeMap::new();
    let mut stranded_by_first_denied_line: BTreeMap<String, u64> = BTreeMap::new();
    let mut stranded_by_ride_idx: BTreeMap<u64, u64> = BTreeMap::new();
    let mut stranded_by_fail_hour: BTreeMap<u64, u64> = BTreeMap::new();
    let mut stranded_by_release_hour: BTreeMap<u64, u64> = BTreeMap::new();
    let mut stranded_by_purpose: BTreeMap<String, u64> = BTreeMap::new();
    let mut stranded_denied_counts: Vec<u64> = Vec::new();
    let mut completed_denied_ge1 = 0u64;
    let mut stranded_denied_ge1 = 0u64;
    let mut seen_ids = std::collections::BTreeSet::new();

    for r in reqs {
        let id = r["request_id"].as_str().ok_or("request_id")?;
        require(seen_ids.insert(id.to_owned()), "duplicate request_id")?;
        let dir = r["direction"].as_str().ok_or("direction")?;
        let term = r["terminal_status"].as_str().ok_or("terminal_status")?;
        *by_terminal.entry(term.to_owned()).or_default() += 1;
        *by_dir_terminal.entry(format!("{dir}:{term}")).or_default() += 1;
        let denied = r["denied_total"].as_u64().unwrap_or(0);
        if term == "completed" && denied > 0 {
            completed_denied_ge1 += 1;
        }
        if matches!(term, "unreachable_outward" | "unreachable_paired_return") {
            let og = r["origin_gt_900s"].as_bool().unwrap_or(false);
            let dg = r["dest_gt_900s"].as_bool().unwrap_or(false);
            let key = match (dir, og, dg) {
                (d, true, false) => format!("{d}:origin_only_gt_900s"),
                (d, false, true) => format!("{d}:dest_only_gt_900s"),
                (d, true, true) => format!("{d}:both_gt_900s"),
                (d, false, false) => format!("{d}:neither_gt_900s"),
            };
            *unreach_access_split.entry(key).or_default() += 1;
        }
        if term.starts_with("stranded_") {
            if denied > 0 {
                stranded_denied_ge1 += 1;
            }
            stranded_denied_counts.push(denied);
            let sub = classify_stranded(r);
            *stranded_subcause.entry(sub.to_owned()).or_default() += 1;
            if let Some(l) = r["replan_fail_line"].as_str() {
                *stranded_by_line.entry(l.to_owned()).or_default() += 1;
            }
            if let Some(s) = r["replan_fail_stop_node"].as_u64() {
                *stranded_by_stop.entry(s).or_default() += 1;
            }
            if let Some(fl) = r["first_denied_line"].as_str() {
                *stranded_by_first_denied_line.entry(fl.to_owned()).or_default() += 1;
            }
            if let Some(k) = r["replan_fail_ride_idx"].as_u64() {
                *stranded_by_ride_idx.entry(k).or_default() += 1;
            }
            if let Some(ft) = r["replan_fail_t_s"].as_f64() {
                *stranded_by_fail_hour.entry((ft / 3600.0).floor() as u64).or_default() += 1;
            }
            if let Some(rt) = r["release_s"].as_f64() {
                *stranded_by_release_hour.entry((rt / 3600.0).floor() as u64).or_default() += 1;
            }
            if let Some(p) = r["purpose"].as_str() {
                *stranded_by_purpose.entry(p.to_owned()).or_default() += 1;
            }
        }
    }

    let completed = *by_terminal.get("completed").unwrap_or(&0);
    let unreach_out = *by_terminal.get("unreachable_outward").unwrap_or(&0);
    let unreach_ret = *by_terminal.get("unreachable_paired_return").unwrap_or(&0);
    let unreachable = unreach_out + unreach_ret;
    let stranded_no_itin = *by_terminal.get("stranded_no_itinerary_left").unwrap_or(&0);
    let stranded_limit = *by_terminal.get("stranded_replan_limit").unwrap_or(&0);
    let stranded = stranded_no_itin + stranded_limit;
    let other_unfinished = requested - completed - unreachable - stranded;
    require(
        completed == 26718
            && unreach_out == 1220
            && unreach_ret == 1220
            && unreachable == 2440
            && stranded == 862
            && stranded_limit == 0
            && other_unfinished == 0
            && completed == pt["completed"].as_u64().unwrap()
            && unreachable == pt["unreachable"].as_u64().unwrap()
            && stranded == pt["stranded"].as_u64().unwrap()
            && stranded == pt["unfinished"].as_u64().unwrap(),
        "30020 = 26718 + 2440 + 862 balance failed",
    )?;
    // Cross-check diagnose-mm 900s attribution
    let attr = &diag["manifest_bus_attribution"];
    require(
        attr["bus_total_requested"].as_u64() == Some(30020)
            && attr["bus_total_no_stop_unreachable"].as_u64() == Some(2440)
            && attr["matches_receipt_unreachable_total"] == true,
        "diagnose-mm 900s walk attribution mismatch",
    )?;

    let mut top_stops: Vec<(u64, u64)> = stranded_by_stop.into_iter().collect();
    top_stops.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

    stranded_denied_counts.sort_unstable();
    let max_denied = stranded_denied_counts.last().copied().unwrap_or(0);
    let median_denied = if stranded_denied_counts.is_empty() {
        0
    } else {
        stranded_denied_counts[stranded_denied_counts.len() / 2]
    };

    Ok(json!({
        "bus_vehicle_legs_completed": day["vehicles"]["completed"][2],
        "bus_vehicle_legs_offered": day["vehicles"]["offered"][2],
        "note_vehicle_vs_person": "Bus road-leg completion (6,210/6,210 = 100%) is strictly separate from transit person request completion (26,718/30,020 = 89.00%).",
        "balance": {
            "requested": requested,
            "completed": completed,
            "unreachable_total": unreachable,
            "unreachable_outward": unreach_out,
            "unreachable_paired_return": unreach_ret,
            "stranded_total": stranded,
            "stranded_no_itinerary_left": stranded_no_itin,
            "stranded_replan_limit": stranded_limit,
            "other_unfinished": other_unfinished,
            "unfinished_total_equals_stranded": stranded,
            "double_counted_stranded_in_unfinished": 0,
            "exact_sum_residual": (completed + unreachable + stranded) as i64 - requested as i64,
        },
        "by_terminal_status": by_terminal,
        "by_direction_and_terminal": by_dir_terminal,
        "unreachable_access_900s_split": unreach_access_split,
        "diagnose_mm_900s_crosscheck": {
            "doors_total": diag["doors_total"],
            "doors_unreachable_active": diag["doors_unreachable_active"],
            "unreachable_door_walk_s": diag["unreachable_door_walk_s"],
            "manifest_bus_attribution": attr,
        },
        "boarding_denials_overview": {
            "receipt_persons_denied_at_least_once": pt["persons_denied_at_least_once"],
            "completed_persons_denied_at_least_once": completed_denied_ge1,
            "stranded_persons_denied_at_least_once": stranded_denied_ge1,
            "stranded_persons_never_denied": stranded - stranded_denied_ge1,
            "stranded_denials_median": median_denied,
            "stranded_denials_max": max_denied,
        },
        "stranded_862_decomposition": {
            "by_subcause": stranded_subcause,
            "by_replan_fail_line": stranded_by_line,
            "by_first_denied_line": stranded_by_first_denied_line,
            "by_ride_index_k": stranded_by_ride_idx,
            "by_fail_hour": stranded_by_fail_hour,
            "by_release_hour": stranded_by_release_hour,
            "by_purpose": stranded_by_purpose,
            "top_replan_fail_stop_nodes": top_stops.into_iter().take(20).map(|(s, c)| json!({"stop_node": s, "count": c})).collect::<Vec<_>>(),
        },
        "completed_door_to_door_s": pt["door_to_door_s"],
        "wait_incl_unfinished_s": pt["wait_incl_unfinished_s"],
    }))
}

fn s_opt(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn join_and_write_csv(coarse: &Value, fine: &Value, csv_path: &Path) -> Result<Value> {
    let rc = coarse["requests"].as_array().ok_or("coarse requests")?;
    let rf = fine["requests"].as_array().ok_or("fine requests")?;
    require(rc.len() == 30020 && rf.len() == 30020, "expected 30020 rows per grid")?;
    let mut map_f: BTreeMap<&str, &Value> = BTreeMap::new();
    for r in rf {
        let id = r["request_id"].as_str().ok_or("fine request_id")?;
        require(map_f.insert(id, r).is_none(), "duplicate fine request_id")?;
    }
    let f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(csv_path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    writeln!(
        w,
        "request_id,direction,outward_leg,leg,outward_slot,purpose,origin_door,dest_door,origin_nearest_stop_walk_s,dest_nearest_stop_walk_s,coarse_status,fine_status,status_match,coarse_reason,fine_reason,coarse_stranded_subcause,fine_stranded_subcause,coarse_denied_total,fine_denied_total,coarse_first_denied_t_s,coarse_first_denied_line,coarse_first_denied_stop_node,coarse_first_denied_run,coarse_last_run_mode,coarse_last_run_t_s,coarse_last_run_line,coarse_last_run_stop_node,coarse_last_run_id,coarse_replan_fail_t_s,coarse_replan_fail_line,coarse_replan_fail_stop_node,coarse_replan_fail_ride_idx,coarse_wait_s,fine_wait_s,coarse_complete_s,fine_complete_s"
    )
    .map_err(|e| e.to_string())?;

    let mut exact_status_match = 0u64;
    let mut exact_subcause_match = 0u64;
    let mut max_complete_abs_diff_s = 0.0f64;
    let mut max_wait_abs_diff_s = 0.0f64;
    let mut status_mismatches = 0u64;

    for a in rc {
        let id = a["request_id"].as_str().ok_or("coarse request_id")?;
        let b = map_f
            .get(id)
            .copied()
            .ok_or_else(|| format!("missing request_id {id} in fine grid"))?;
        let sa = a["terminal_status"].as_str().unwrap_or("");
        let sb = b["terminal_status"].as_str().unwrap_or("");
        let sm = sa == sb;
        if sm {
            exact_status_match += 1;
        } else {
            status_mismatches += 1;
        }
        let sub_a = if sa.starts_with("stranded_") {
            classify_stranded(a)
        } else {
            ""
        };
        let sub_b = if sb.starts_with("stranded_") {
            classify_stranded(b)
        } else {
            ""
        };
        if sub_a == sub_b {
            exact_subcause_match += 1;
        }
        if let (Some(ca), Some(cb)) = (a["complete_s"].as_f64(), b["complete_s"].as_f64()) {
            max_complete_abs_diff_s = max_complete_abs_diff_s.max((ca - cb).abs());
        }
        if let (Some(wa), Some(wb)) = (a["wait_s"].as_f64(), b["wait_s"].as_f64()) {
            max_wait_abs_diff_s = max_wait_abs_diff_s.max((wa - wb).abs());
        }
        writeln!(
            w,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            id,
            s_opt(&a["direction"]),
            s_opt(&a["outward_leg"]),
            s_opt(&a["leg"]),
            s_opt(&a["outward_slot"]),
            s_opt(&a["purpose"]),
            s_opt(&a["origin_door"]),
            s_opt(&a["dest_door"]),
            s_opt(&a["origin_nearest_stop_walk_s"]),
            s_opt(&a["dest_nearest_stop_walk_s"]),
            sa,
            sb,
            sm,
            s_opt(&a["reason"]),
            s_opt(&b["reason"]),
            sub_a,
            sub_b,
            s_opt(&a["denied_total"]),
            s_opt(&b["denied_total"]),
            s_opt(&a["first_denied_t_s"]),
            s_opt(&a["first_denied_line"]),
            s_opt(&a["first_denied_stop_node"]),
            s_opt(&a["first_denied_run"]),
            s_opt(&a["last_run_missed_mode"]),
            s_opt(&a["last_run_t_s"]),
            s_opt(&a["last_run_line"]),
            s_opt(&a["last_run_stop_node"]),
            s_opt(&a["last_run_id"]),
            s_opt(&a["replan_fail_t_s"]),
            s_opt(&a["replan_fail_line"]),
            s_opt(&a["replan_fail_stop_node"]),
            s_opt(&a["replan_fail_ride_idx"]),
            s_opt(&a["wait_s"]),
            s_opt(&b["wait_s"]),
            s_opt(&a["complete_s"]),
            s_opt(&b["complete_s"]),
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(json!({
        "joined_requests": 30020,
        "exact_terminal_status_match": exact_status_match,
        "terminal_status_mismatches": status_mismatches,
        "exact_stranded_subcause_match": exact_subcause_match,
        "max_completed_time_abs_diff_s": max_complete_abs_diff_s,
        "max_wait_abs_diff_s": max_wait_abs_diff_s,
        "trip_causes_csv_sha256": file_sha(csv_path)?,
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        args.len() >= 4,
        "usage: metroflow-trip-causes (run BINS INPUT OUT | analyze INPUT RUN_DIR CITY_JSON OUT_DIR)",
    )?;
    let published: Value = serde_json::from_str(COMPARE_REF).map_err(|e| e.to_string())?;
    match args[0].as_str() {
        "run" => {
            require(
                std::env::var_os("METROFLOW_QIM_EVENT_FAST").is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before TRIP runs",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let out = PathBuf::from(&args[3]);
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let out = fs::canonicalize(&out).map_err(|e| e.to_string())?;
            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .map_err(|e| e.to_string())?;
            let (a, b) = pool.install(|| {
                rayon::join(
                    || run_grid(&h, &input, &out, "coarse", &published),
                    || run_grid(&h, &input, &out, "fine", &published),
                )
            });
            a?;
            b?;
            h.unchanged()?;
            Ok(())
        }
        "analyze" => {
            require(args.len() == 5, "analyze needs INPUT RUN_DIR CITY_JSON OUT_DIR")?;
            let input = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let run_dir = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let city = fs::canonicalize(&args[3]).map_err(|e| e.to_string())?;
            require(file_sha(&city)? == CITY_PIN, "unexpected city.json SHA-256")?;
            let out_dir = PathBuf::from(&args[4]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;

            let mut grid_reports = json!({});
            let mut raw_causes: BTreeMap<&str, Value> = BTreeMap::new();
            let mut exe_sha: Option<String> = None;
            for grid in ["coarse", "fine"] {
                let (cell, _step, man_pin, mm_pin) = grid_meta(grid)?;
                let src = input.join(cell);
                let man = src.join("closure0.manifest.sparse.json");
                let mm = src.join("closure0.mm.json");
                require(file_sha(&man)? == man_pin && file_sha(&mm)? == mm_pin, "grid pin")?;
                let gdir = run_dir.join(grid);
                let sum = read_json(&gdir.join("summary.json"))?;
                let day = read_json(&gdir.join("day.json"))?;
                let causes = read_json(&gdir.join("trip_causes.json"))?;
                require(
                    sum["state_sha256"] == published["anchors"][grid]["receipt"]["state_sha256"],
                    "TRIP state hash mismatch vs comparison.json",
                )?;
                let ex = sum["executable_sha256"].as_str().ok_or("exe")?.to_owned();
                require(exe_sha.get_or_insert(ex.clone()) == &ex, "mixed binary")?;

                let diag = qim_converge::command(&[
                    "diagnose-mm".into(),
                    path(&city)?,
                    path(&mm)?,
                    path(&gdir.join("day.json"))?,
                    "--manifest".into(),
                    path(&man)?,
                ])?;
                let mut rep = summarize_grid(&day, &causes, &diag)?;
                rep["step_s"] = sum["step_s"].clone();
                rep["wall_s"] = sum["wall_s"].clone();
                rep["peak_rss_bytes"] = sum["peak_rss_bytes"].clone();
                rep["state_sha256"] = sum["state_sha256"].clone();
                rep["manifest_sha256"] = json!(man_pin);
                rep["mm_sha256"] = json!(mm_pin);
                grid_reports[grid] = rep;
                raw_causes.insert(grid, causes);
            }

            let csv_path = out_dir.join("trip_causes.csv");
            let cross_grid = join_and_write_csv(&raw_causes["coarse"], &raw_causes["fine"], &csv_path)?;
            let balance = json!({
                "schema": "metroflow_q08_trip_balance_v1",
                "scope": "Per-request decomposition of 30,020 transit requests on fixed-route s65-197 closure (source=causal;clock=anchors) across 1.25 s and 0.625 s. Strictly distinguishes road bus leg completion (6,210/6,210) from transit person completion (26,718/30,020), and does not conflate this closure run with the historical baseline 867 stranded count or s2_transit_validation bundled supply intervention.",
                "executable_sha256": exe_sha,
                "city_json_sha256": CITY_PIN,
                "coarse": grid_reports["coarse"],
                "fine": grid_reports["fine"],
                "cross_grid_1_25_vs_0_625": cross_grid,
            });
            write(&out_dir.join("transit_balance.json"), &balance)?;
            eprintln!("TRIP analyze complete: 30020 = 26718 + 2440 + 862 verified on both grids");
            Ok(())
        }
        other => Err(format!("unknown mode {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stranded_subcause_separates_capacity_denial_from_late_arrival_after_last_run() {
        assert_eq!(
            classify_stranded(&json!({
                "denied_total": 3,
                "last_run_missed_mode": "queued_when_last_run_left",
                "reason": "no_itinerary_left"
            })),
            "denied_then_queued_when_last_run_left"
        );
        assert_eq!(
            classify_stranded(&json!({
                "denied_total": 0,
                "last_run_missed_mode": "arrived_after_last_run_left",
                "reason": "no_itinerary_left"
            })),
            "never_denied_arrived_after_last_run"
        );
        assert_eq!(
            classify_stranded(&json!({
                "denied_total": 2,
                "last_run_missed_mode": "arrived_after_last_run_left",
                "reason": "no_itinerary_left"
            })),
            "denied_earlier_then_arrived_after_last_run"
        );
        assert_eq!(
            classify_stranded(&json!({
                "denied_total": 0,
                "last_run_missed_mode": "none",
                "reason": "replan_limit"
            })),
            "replan_limit"
        );
    }
}
