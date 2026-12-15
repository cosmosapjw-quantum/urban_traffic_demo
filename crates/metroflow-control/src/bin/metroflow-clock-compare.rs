//! Native Rust CLOCK separation runner and comparator (`causal` slab vs `events` vs `anchors`).
//! Enforces `source=causal`, fixed routes, `s65-197` [07:00, 10:00) closure, and zero observer drift.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const COMPARE_REF: &str =
    include_str!("../../../../results/q08_queue_research_20261212/comparison.json");
const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const OBS_TRACE: &str = "METROFLOW_QIM_MOVE_TRACE";
const OBS_WIN: &str = "METROFLOW_QIM_TRACE_WINDOW";
const HORIZON: f64 = 86400.0;
const DENOM: f64 = 63884.0;

fn suffix(clock: &str) -> Result<&'static str> {
    match clock {
        "causal" => Ok(";source=causal"),
        "events" => Ok(";source=causal;clock=events"),
        "anchors" => Ok(";source=causal;clock=anchors"),
        _ => Err(format!("CLOCK only compares source=causal groups (got {clock})")),
    }
}

fn canonical_spec(clock: &str, reference_spec: &str) -> Result<String> {
    suffix(clock)?;
    require(
        !reference_spec.contains(";clock=")
            && reference_spec.contains(";source=event;")
            && reference_spec.contains(";transfers=live;"),
        "unexpected baseline run_spec",
    )?;
    let mut s = reference_spec.replace(";source=event;", ";source=causal;");
    if matches!(clock, "events" | "anchors") {
        s = s.replace(";transfers=live;", &format!(";transfers=live;clock={clock};"));
    }
    Ok(s)
}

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

fn verify_closure_manifest(man: &Value, step: f64) -> Result<Value> {
    let st = &man["static"];
    require(st["step_s"].as_f64() == Some(step), "step_s mismatch")?;
    let windows = st["windows"].as_array().ok_or("missing windows")?;
    require(windows.len() == 2, "expected 2 bidirectional closure windows")?;
    let link_ids = st["link_ids"].as_array().ok_or("missing link_ids")?;
    let mut links = Vec::new();
    for (idx, expected_cell, expected_link) in [(0, 3116u64, "s65-197|0"), (1, 3117u64, "s65-197|1")]
    {
        let w = windows[idx].as_array().ok_or("window row")?;
        require(
            w.len() == 4
                && w[0].as_u64() == Some(expected_cell)
                && w[1].as_f64() == Some(25200.0)
                && w[2].as_f64() == Some(36000.0)
                && w[3].as_f64() == Some(0.0)
                && link_ids[expected_cell as usize].as_str() == Some(expected_link),
            "s65-197 [07:00, 10:00) bidirectional closure changed",
        )?;
        links.push(json!({"cell": expected_cell, "link": expected_link, "start_s": 25200.0, "end_s": 36000.0, "factor": 0.0}));
    }
    Ok(json!({
        "site": "s65-197",
        "static_identity": st["identity"],
        "city_identity": man["calendar"]["city_identity"],
        "schedule_identity": man["calendar"]["schedule_identity"],
        "windows": links,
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

fn run_one(
    h: &Harness,
    input: &Path,
    out_dir: &Path,
    clock: &str,
    grid: &str,
    published: &Value,
    verify_events: Option<&Path>,
) -> Result<()> {
    let (cell, step, man_pin, mm_pin) = grid_meta(grid)?;
    let src = input.join(cell);
    let man_path = src.join("closure0.manifest.sparse.json");
    let mm_path = src.join("closure0.mm.json");
    let prev_path = src.join("static.json");
    require(
        file_sha(&man_path)? == man_pin && file_sha(&mm_path)? == mm_pin,
        "frozen grid input SHA mismatch",
    )?;
    let man = read_json(&man_path)?;
    let _ = verify_closure_manifest(&man, step)?;
    let prev = read_json(&prev_path)?;
    let expected_spec = canonical_spec(clock, prev["run_spec"].as_str().ok_or("prev spec")?)?;

    let dest = out_dir.join(clock).join(grid);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let day_path = dest.join("day.json");
    let locks_path = dest.join("day.locks.json");
    let trips_path = dest.join("trips.csv");
    let trace_path = dest.join("move_trace.json");
    let spec = format!("{}{};mm={}", qim_plan::CANDIDATE_SPEC, suffix(clock)?, path(&mm_path)?);
    let args = vec![
        "--threads=1".into(),
        path(&man_path)?,
        "86400".into(),
        path(&day_path)?,
        "28800,43200,64800,86400".into(),
        spec,
    ];
    let extras = vec![
        (OBS_CERT, path(&locks_path)?),
        (OBS_TRIP, path(&trips_path)?),
        (OBS_TRACE, path(&trace_path)?),
    ];
    let wall = h.launch_recorded(SOLVER, &args, &dest.join("day"), None, false, &extras)?;
    let day = read_json(&day_path)?;
    let exec = read_json(&dest.join("day.execution.json"))?;
    require(
        day["run_spec"] == expected_spec
            && day["step_s"] == step
            && day["time_s"] == HORIZON
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day["manifest_sha256"] == man_pin
            && day["executable_sha256"] == exec["sha256"]
            && day.get("event_work").is_none(),
        "observed run contract mismatch",
    )?;
    let hashes = state_hashes(&day)?;
    if matches!(clock, "causal" | "anchors") {
        let pinned: Vec<String> = published[clock][grid]["receipt"]["state_sha256"]
            .as_array()
            .ok_or("published hashes")?
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        require(
            hashes == pinned,
            &format!("{clock}/{grid}: observed state hashes diverged from published comparison.json"),
        )?;
    } else if let Some(ev_root) = verify_events {
        let ev_sum = read_json(&ev_root.join(grid).join("summary.json"))?;
        let ev_hashes: Vec<String> = ev_sum["state_sha256"]
            .as_array()
            .ok_or("official events hashes")?
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        require(
            hashes == ev_hashes,
            &format!("events/{grid}: observed trace altered state hashes vs official events run"),
        )?;
    }
    write(
        &dest.join("summary.json"),
        &json!({
            "clock": clock,
            "grid": grid,
            "step_s": step,
            "wall_s": wall,
            "state_sha256": hashes,
            "manifest_sha256": man_pin,
            "mm_sha256": mm_pin,
            "executable_sha256": day["executable_sha256"],
            "receipt_sha256": file_sha(&day_path)?,
            "locks_sha256": file_sha(&locks_path)?,
            "trips_sha256": file_sha(&trips_path)?,
            "trace_sha256": file_sha(&trace_path)?,
            "launch_sha256": file_sha(&dest.join("day.execution.json"))?,
        }),
    )?;
    eprintln!("CLOCK observed {clock}/{grid} wall={wall:.3}s hashes_verified=true");
    Ok(())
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
    let header = lines.next().ok_or("empty trip table")?;
    require(
        header.starts_with("id,mode,leg,orig_tag,final_tag,"),
        "unexpected trip_table header",
    )?;
    let mut out = Vec::with_capacity(64000);
    for (idx, line) in lines.enumerate() {
        let p: Vec<&str> = line.split(',').collect();
        require(p.len() >= 18, "malformed trip row")?;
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
            &format!("unexpected route change on vehicle {id}"),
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

fn quantiles(vals: &mut [f64]) -> Value {
    if vals.is_empty() {
        return json!({"n": 0});
    }
    vals.sort_by(f64::total_cmp);
    let q = |p: f64| vals[((vals.len() - 1) as f64 * p).round() as usize];
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    let abs_vals: Vec<f64> = vals.iter().map(|x| x.abs()).collect();
    let mut abs_sorted = abs_vals.clone();
    abs_sorted.sort_by(f64::total_cmp);
    let qa = |p: f64| abs_sorted[((abs_sorted.len() - 1) as f64 * p).round() as usize];
    let nonzero = vals.iter().filter(|&&x| x != 0.0).count();
    json!({
        "n": vals.len(),
        "nonzero": nonzero,
        "mean_signed_s": mean,
        "mean_abs_s": abs_vals.iter().sum::<f64>() / vals.len() as f64,
        "min_s": vals[0],
        "p50_s": q(0.5),
        "p95_s": q(0.95),
        "p99_s": q(0.99),
        "max_s": vals[vals.len() - 1],
        "p50_abs_s": qa(0.5),
        "p95_abs_s": qa(0.95),
        "p99_abs_s": qa(0.99),
        "max_abs_s": abs_sorted[abs_sorted.len() - 1],
    })
}

fn compare_matched_vehicles(a: &[TripRow], b: &[TripRow]) -> Result<Value> {
    // Outward cars occupy deterministic fixed IDs 0..28613 (same calendar leg & orig_tag).
    let outward_a: Vec<&TripRow> = a.iter().take(28613).collect();
    let outward_b: Vec<&TripRow> = b.iter().take(28613).collect();
    require(
        outward_a.len() == 28613 && outward_b.len() == 28613,
        "expected 28613 outward cars",
    )?;
    let (mut both_done, mut left_only, mut right_only, mut neither) = (0u64, 0u64, 0u64, 0u64);
    let mut diff_comp = Vec::new();
    let mut diff_road = Vec::new();
    let mut diff_censored = Vec::with_capacity(28613);
    let (mut sum_cens_a, mut sum_cens_b) = (0.0f64, 0.0f64);
    for (x, y) in outward_a.iter().zip(outward_b.iter()) {
        require(
            x.id == y.id
                && x.mode == 0
                && y.mode == 0
                && x.leg == y.leg
                && x.orig_tag == y.orig_tag
                && x.release.to_bits() == y.release.to_bits(),
            &format!("outward car identity mismatch at id {}", x.id),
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
        sum_cens_a += ca;
        sum_cens_b += cb;
        diff_censored.push(ca - cb);
    }

    // Also match all vehicle rows where (mode, leg, orig_tag, release_bits) match in prefix or exact id.
    let shared_len = a.len().min(b.len());
    let mut exact_id_aligned = 0u64;
    let mut all_both_done = 0u64;
    let mut all_diff_road = Vec::new();
    for i in 0..shared_len {
        let (x, y) = (&a[i], &b[i]);
        if x.mode == y.mode && x.leg == y.leg && x.orig_tag == y.orig_tag {
            exact_id_aligned += 1;
            if x.exit.is_finite() && y.exit.is_finite() {
                all_both_done += 1;
                all_diff_road.push((x.exit - x.offered) - (y.exit - y.offered));
            }
        }
    }

    Ok(json!({
        "left_rows": a.len(),
        "right_rows": b.len(),
        "outward_cars_28613": {
            "matched_count": 28613,
            "both_completed": both_done,
            "left_only_completed": left_only,
            "right_only_completed": right_only,
            "neither_completed": neither,
            "common_completed_release_to_complete_diff_s": quantiles(&mut diff_comp),
            "common_completed_offer_to_exit_diff_s": quantiles(&mut diff_road),
            "all_28613_censored_min_T_86400_minus_r": {
                "left_mean_s": sum_cens_a / 28613.0,
                "right_mean_s": sum_cens_b / 28613.0,
                "diff_left_minus_right_s": quantiles(&mut diff_censored),
            }
        },
        "all_vehicles_id_and_route_aligned": {
            "aligned_count": exact_id_aligned,
            "both_exited_count": all_both_done,
            "offer_to_exit_diff_s": quantiles(&mut all_diff_road),
        }
    }))
}

fn stock_diff(a: &Value, b: &Value) -> Result<Value> {
    let sa = a["samples"].as_array().ok_or("samples a")?;
    let sb = b["samples"].as_array().ok_or("samples b")?;
    require(sa.len() == 288 && sb.len() == 288, "expected 288 samples")?;
    let mut diff_count = 0usize;
    let mut max_abs = 0u64;
    let mut first_diff_t = Value::Null;
    let mut first_diff_pair = Value::Null;
    for (x, y) in sa.iter().zip(sb.iter()) {
        let va = x["on_road"].as_u64().ok_or("on_road a")?;
        let vb = y["on_road"].as_u64().ok_or("on_road b")?;
        let d = va.abs_diff(vb);
        if d > 0 {
            diff_count += 1;
            if first_diff_t.is_null() {
                first_diff_t = x["t"].clone();
                first_diff_pair = json!({"left_on_road": va, "right_on_road": vb, "left_locked": x["locked_vehicles"], "right_locked": y["locked_vehicles"]});
            }
            max_abs = max_abs.max(d);
        }
    }
    Ok(json!({
        "samples": 288,
        "different": diff_count,
        "max_absolute_vehicles": max_abs,
        "first_stock_diff_t_s": first_diff_t,
        "first_stock_diff_detail": first_diff_pair,
    }))
}

fn summarize_run(day: &Value, locks: &Value, trace: &Value, sum: &Value) -> Result<Value> {
    let v = &day["vehicles"];
    let completed = v["completed"].as_array().ok_or("completed")?;
    let total_done: u64 = completed.iter().map(|x| x.as_u64().unwrap_or(0)).sum();
    let on_road = v["on_road"].as_u64().ok_or("on_road")?;
    let pending = v["pending_entry"].as_u64().ok_or("pending_entry")?;
    let created = v["trips_created"].as_u64().ok_or("trips_created")?;
    let residual = (total_done + on_road + pending) as i64 - created as i64;
    require(residual == 0, "vehicle conservation violated")?;
    let outward_done = day["car_travel_time_s"]["outward_release_to_completion"]["count"]
        .as_u64()
        .ok_or("outward count")?;
    let pt = &day["multimodal"]["by_mode"]["transit"];
    let hourly_sinks: Vec<f64> = {
        let mut acc = 0.0;
        day["hourly"]
            .as_array()
            .ok_or("hourly")?
            .iter()
            .map(|h| {
                acc += h["sinks"].as_f64().unwrap_or(0.0);
                acc
            })
            .collect()
    };
    let work_evals = day
        .get("clock_event_audit")
        .and_then(|a| {
            let bv = a["boundary_visits"].as_u64()?;
            let pr = a["prefix_replays"].as_u64()?;
            Some(3 * bv + pr)
        });
    Ok(json!({
        "clock": sum["clock"],
        "grid": sum["grid"],
        "step_s": sum["step_s"],
        "run_spec": day["run_spec"],
        "executable_sha256": sum["executable_sha256"],
        "manifest_sha256": sum["manifest_sha256"],
        "mm_sha256": sum["mm_sha256"],
        "state_sha256": sum["state_sha256"],
        "wall_s": sum["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "steps_outer": day["steps"],
        "clock_event_audit": day["clock_event_audit"],
        "road_segment_evaluations": work_evals,
        "vehicles": {
            "trips_created": created,
            "completed_by_mode": completed,
            "completed_total": total_done,
            "on_road_end": on_road,
            "pending_entry_end": pending,
            "outward_car_completed": outward_done,
            "outward_car_unfinished": 28613u64.saturating_sub(outward_done),
            "conservation_residual": residual,
        },
        "car_travel_time_s": day["car_travel_time_s"],
        "hourly_cumulative_sinks": hourly_sinks,
        "queue_lock": {
            "first_sample_s": locks["first_sample_s"],
            "locked_end": locks["locked_end"],
            "cycles_count": locks["cycles"].as_array().map_or(0, Vec::len),
            "cycles": locks["cycles"].as_array().map(|a| {
                a.iter().map(|c| json!({
                    "min_cell": c["min_cell"],
                    "first_sample_s": c["first_sample_s"],
                    "length": c["edges"].as_array().map_or(0, Vec::len),
                })).collect::<Vec<_>>()
            }).unwrap_or_default(),
            "max_on_road_sample": locks["samples"].as_array().and_then(|a| a.iter().filter_map(|r| r["on_road"].as_u64()).max()),
        },
        "transit": {
            "requested": pt["requested"],
            "completed": pt["completed"],
            "unreachable": pt["unreachable"],
            "unreachable_decided": pt["unreachable_decided"],
            "returns_of_unreachable_outward": pt["returns_of_unreachable_outward"],
            "returns_not_created_outward_unfinished": pt["returns_not_created_outward_unfinished"],
            "unreachable_reasons": pt["unreachable_reasons"],
            "stranded": pt["stranded"],
            "stranded_by_reason": pt["stranded_by_reason"],
            "unfinished": pt["unfinished"],
            "unfinished_by_state": pt["unfinished_by_state"],
            "persons_denied_at_least_once": pt["persons_denied_at_least_once"],
            "persons_replanned": pt["persons_replanned"],
            "door_to_door_s": pt["door_to_door_s"],
        },
        "move_trace_summary": {
            "total_moves": trace["total_moves"],
            "total_road_rejections": trace["total_road_rejections"],
            "total_source_rejections": trace["total_source_rejections"],
            "road_rejections_by_reason": trace["road_rejections_by_reason"],
            "first_road_rejection": trace["first_road_rejections"].as_array().and_then(|a| a.first()).cloned(),
            "first_closure_onset_rejection": trace["closure_onset_rejections"].as_array().and_then(|a| a.first()).cloned(),
            "first_reopen_onset_rejection": trace["reopen_onset_rejections"].as_array().and_then(|a| a.first()).cloned(),
        },
    }))
}

fn first_differing_chunk(a: &[Value], b: &[Value]) -> Option<(usize, u64, f64, f64)> {
    let n = a.len().min(b.len());
    for i in 0..n {
        if a[i]["sha256"] != b[i]["sha256"] || a[i]["count"] != b[i]["count"] {
            let start = a[i]["start_seq"].as_u64().unwrap_or(0);
            let t0 = a[i]["first_t_s"]
                .as_f64()
                .unwrap_or(0.0)
                .min(b[i]["first_t_s"].as_f64().unwrap_or(0.0));
            let t1 = a[i]["last_t_s"]
                .as_f64()
                .unwrap_or(0.0)
                .max(b[i]["last_t_s"].as_f64().unwrap_or(0.0));
            return Some((i, start, t0, t1));
        }
    }
    if a.len() != b.len() {
        let extra = if a.len() > b.len() { &a[n] } else { &b[n] };
        let start = extra["start_seq"].as_u64().unwrap_or(0);
        let t0 = extra["first_t_s"].as_f64().unwrap_or(0.0);
        let t1 = extra["last_t_s"].as_f64().unwrap_or(0.0);
        return Some((n, start, t0, t1));
    }
    None
}

fn physical_move_eq(a: &Value, b: &Value) -> bool {
    for k in ["seq", "t_s", "from", "to", "vehicle", "tag", "offset", "ready_s", "enter_s"] {
        if a.get(k) != b.get(k) {
            return false;
        }
    }
    true
}

fn first_differing_move(a: &[Value], b: &[Value]) -> Option<(usize, Value, Value)> {
    let n = a.len().min(b.len());
    for i in 0..n {
        if !physical_move_eq(&a[i], &b[i]) {
            return Some((i, a[i].clone(), b[i].clone()));
        }
    }
    if a.len() != b.len() {
        return Some((
            n,
            a.get(n).cloned().unwrap_or(Value::Null),
            b.get(n).cloned().unwrap_or(Value::Null),
        ));
    }
    None
}

fn first_differing_entry(a: &[Value], b: &[Value]) -> Option<(usize, Value, Value)> {
    let n = a.len().min(b.len());
    for i in 0..n {
        if a[i] != b[i] {
            return Some((i, a[i].clone(), b[i].clone()));
        }
    }
    if a.len() != b.len() {
        return Some((
            n,
            a.get(n).cloned().unwrap_or(Value::Null),
            b.get(n).cloned().unwrap_or(Value::Null),
        ));
    }
    None
}

fn capture_window_replay(
    h: &Harness,
    input: &Path,
    win_root: &Path,
    label: &str,
    left: (&str, &str),
    right: (&str, &str),
    start_seq: u64,
    horizon_s: u64,
) -> Result<Value> {
    let run_side = |side: &str, clock: &str, grid: &str| -> Result<Value> {
        let (cell, _step, _, _) = grid_meta(grid)?;
        let src = input.join(cell);
        let dir = win_root.join(label).join(side);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let day_path = dir.join("day.json");
        let trace_path = dir.join("window_trace.json");
        let mm_path = src.join("closure0.mm.json");
        let spec = format!("{}{};mm={}", qim_plan::CANDIDATE_SPEC, suffix(clock)?, path(&mm_path)?);
        let args = vec![
            "--threads=1".into(),
            path(&src.join("closure0.manifest.sparse.json"))?,
            horizon_s.to_string(),
            path(&day_path)?,
            horizon_s.to_string(),
            spec,
        ];
        let win_arg = format!("moves:{}:2048", start_seq.saturating_sub(16));
        let extras = vec![(OBS_TRACE, path(&trace_path)?), (OBS_WIN, win_arg)];
        h.launch_recorded(SOLVER, &args, &dir.join("run"), None, false, &extras)?;
        read_json(&trace_path)
    };
    let ta = run_side("left", left.0, left.1)?;
    let tb = run_side("right", right.0, right.1)?;
    let ma = ta["window_moves"].as_array().ok_or("window_moves a")?;
    let mb = tb["window_moves"].as_array().ok_or("window_moves b")?;
    let diff = first_differing_move(ma, mb);
    let prior_left = diff
        .as_ref()
        .map(|(i, _, _)| ma[i.saturating_sub(5)..*i].to_vec())
        .unwrap_or_default();
    let prior_right = diff
        .as_ref()
        .map(|(i, _, _)| mb[i.saturating_sub(5)..*i].to_vec())
        .unwrap_or_default();
    Ok(json!({
        "window_horizon_s": horizon_s,
        "window_start_seq": start_seq.saturating_sub(16),
        "window_cap": 2048,
        "left_captured_moves": ma.len(),
        "right_captured_moves": mb.len(),
        "first_differing_window_offset": diff.as_ref().map(|(i, _, _)| *i),
        "first_differing_move_left": diff.as_ref().map(|(_, x, _)| x),
        "first_differing_move_right": diff.as_ref().map(|(_, _, y)| y),
        "preceding_moves_left": prior_left,
        "preceding_moves_right": prior_right,
        "concurrent_rejects_left_sample": ta["window_rejects"].as_array().map(|v| v.iter().take(16).cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "concurrent_rejects_right_sample": tb["window_rejects"].as_array().map(|v| v.iter().take(16).cloned().collect::<Vec<_>>()).unwrap_or_default(),
    }))
}

fn analyze_pair_divergence(
    h: Option<&Harness>,
    input: &Path,
    win_root: &Path,
    label: &str,
    left: (&str, &str, &Value),
    right: (&str, &str, &Value),
) -> Result<Value> {
    let mc_a = left.2["move_chunks"].as_array().ok_or("move_chunks a")?;
    let mc_b = right.2["move_chunks"].as_array().ok_or("move_chunks b")?;
    let rc_a = left.2["road_reject_chunks"].as_array().ok_or("road_reject_chunks a")?;
    let rc_b = right.2["road_reject_chunks"].as_array().ok_or("road_reject_chunks b")?;
    let move_chunk_diff = first_differing_chunk(mc_a, mc_b);
    let rej_chunk_diff = first_differing_chunk(rc_a, rc_b);

    let first_move_direct = first_differing_move(
        left.2["first_moves"].as_array().ok_or("first_moves a")?,
        right.2["first_moves"].as_array().ok_or("first_moves b")?,
    );
    let first_rej_direct = first_differing_entry(
        left.2["first_road_rejections"].as_array().ok_or("first_rej a")?,
        right.2["first_road_rejections"].as_array().ok_or("first_rej b")?,
    );
    let closure_rej_diff = first_differing_entry(
        left.2["closure_onset_rejections"].as_array().ok_or("closure_rej a")?,
        right.2["closure_onset_rejections"].as_array().ok_or("closure_rej b")?,
    );
    let reopen_rej_diff = first_differing_entry(
        left.2["reopen_onset_rejections"].as_array().ok_or("reopen_rej a")?,
        right.2["reopen_onset_rejections"].as_array().ok_or("reopen_rej b")?,
    );

    let bounded_window_probe = if let (Some(harness), Some((_, start_seq, _, last_t))) =
        (h, move_chunk_diff)
    {
        if first_move_direct.is_none() {
            let horizon = (((last_t / 300.0).ceil() as u64).max(1) * 300).min(86400);
            Some(capture_window_replay(
                harness,
                input,
                win_root,
                label,
                (left.0, left.1),
                (right.0, right.1),
                start_seq,
                horizon,
            )?)
        } else {
            None
        }
    } else {
        None
    };

    Ok(json!({
        "pair": label,
        "left": {"clock": left.0, "grid": left.1, "total_moves": left.2["total_moves"], "total_road_rejections": left.2["total_road_rejections"]},
        "right": {"clock": right.0, "grid": right.1, "total_moves": right.2["total_moves"], "total_road_rejections": right.2["total_road_rejections"]},
        "identical_committed_moves": move_chunk_diff.is_none(),
        "identical_road_rejections": rej_chunk_diff.is_none(),
        "first_differing_move_chunk": move_chunk_diff.map(|(c, s, t0, t1)| json!({"chunk": c, "start_seq": s, "first_t_s": t0, "last_t_s": t1})),
        "first_differing_reject_chunk": rej_chunk_diff.map(|(c, s, t0, t1)| json!({"chunk": c, "start_seq": s, "first_t_s": t0, "last_t_s": t1})),
        "first_move_diff_within_initial_512": first_move_direct.map(|(i, x, y)| json!({"seq": i, "left": x, "right": y})),
        "first_road_rejection_diff_within_initial_512": first_rej_direct.map(|(i, x, y)| json!({"seq": i, "left": x, "right": y})),
        "closure_onset_rejection_diff": closure_rej_diff.map(|(i, x, y)| json!({"offset": i, "left": x, "right": y})),
        "reopen_onset_rejection_diff": reopen_rej_diff.map(|(i, x, y)| json!({"offset": i, "left": x, "right": y})),
        "bounded_window_replay_probe": bounded_window_probe,
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        args.len() >= 4,
        "usage: metroflow-clock-compare (run BINS INPUT OUT [--groups c1,c2] [--verify-events DIR] | analyze BINS INPUT OBS_ROOT OUT_DIR [--official-events DIR] [--no-window-replay])",
    )?;
    let mode = args[0].as_str();
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
    let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
    let published: Value = serde_json::from_str(COMPARE_REF).map_err(|e| e.to_string())?;
    let h = Harness::with_extra(root, bins, &[])?;
    h.unchanged()?;

    match mode {
        "run" => {
            let out_dir = PathBuf::from(&args[3]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;
            let mut clocks: Vec<String> = vec!["causal".into(), "events".into(), "anchors".into()];
            let mut verify_events: Option<PathBuf> = None;
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--groups" => {
                        require(i + 1 < args.len(), "--groups requires value")?;
                        clocks = args[i + 1].split(',').map(|s| s.to_owned()).collect();
                        for c in &clocks {
                            suffix(c)?;
                        }
                        i += 2;
                    }
                    "--verify-events" => {
                        require(i + 1 < args.len(), "--verify-events requires dir")?;
                        verify_events = Some(fs::canonicalize(&args[i + 1]).map_err(|e| e.to_string())?);
                        i += 2;
                    }
                    other => return Err(format!("unknown option {other}")),
                }
            }
            require(
                std::env::var_os("METROFLOW_QIM_EVENT_FAST").is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before CLOCK runs",
            )?;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .map_err(|e| e.to_string())?;
            for clock in &clocks {
                let ev = if clock == "events" {
                    verify_events.as_deref()
                } else {
                    None
                };
                let (a, b) = pool.install(|| {
                    rayon::join(
                        || run_one(&h, &input, &out_dir, clock, "coarse", &published, ev),
                        || run_one(&h, &input, &out_dir, clock, "fine", &published, ev),
                    )
                });
                a?;
                b?;
                h.unchanged()?;
            }
            Ok(())
        }
        "analyze" => {
            require(args.len() >= 5, "analyze needs BINS INPUT OBS_ROOT OUT_DIR")?;
            let obs_root = fs::canonicalize(&args[3]).map_err(|e| e.to_string())?;
            let out_dir = PathBuf::from(&args[4]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;
            let mut official_events: Option<PathBuf> = None;
            let mut replay_windows = true;
            let mut i = 5;
            while i < args.len() {
                match args[i].as_str() {
                    "--official-events" => {
                        require(i + 1 < args.len(), "--official-events requires dir")?;
                        official_events = Some(fs::canonicalize(&args[i + 1]).map_err(|e| e.to_string())?);
                        i += 2;
                    }
                    "--no-window-replay" => {
                        replay_windows = false;
                        i += 1;
                    }
                    other => return Err(format!("unknown option {other}")),
                }
            }

            let closure_coarse = verify_closure_manifest(
                &read_json(&input.join("connected/closure0.manifest.sparse.json"))?,
                1.25,
            )?;
            let closure_fine = verify_closure_manifest(
                &read_json(&input.join("fine-standard/closure0.manifest.sparse.json"))?,
                0.625,
            )?;

            let mut days: BTreeMap<(&str, &str), Value> = BTreeMap::new();
            let mut locks: BTreeMap<(&str, &str), Value> = BTreeMap::new();
            let mut traces: BTreeMap<(&str, &str), Value> = BTreeMap::new();
            let mut summaries: BTreeMap<(&str, &str), Value> = BTreeMap::new();
            let mut trips: BTreeMap<(&str, &str), Vec<TripRow>> = BTreeMap::new();
            let mut exe_sha: Option<String> = None;

            for clock in ["causal", "events", "anchors"] {
                for grid in ["coarse", "fine"] {
                    let dir = obs_root.join(clock).join(grid);
                    let sum = read_json(&dir.join("summary.json"))?;
                    let day = read_json(&dir.join("day.json"))?;
                    let lk = read_json(&dir.join("day.locks.json"))?;
                    let tr = read_json(&dir.join("move_trace.json"))?;
                    let tp = parse_trips(&dir.join("trips.csv"))?;
                    let this_exe = sum["executable_sha256"].as_str().ok_or("exe")?.to_owned();
                    require(
                        exe_sha.get_or_insert(this_exe.clone()) == &this_exe,
                        "mixed executable_sha256 across CLOCK arms",
                    )?;
                    if matches!(clock, "causal" | "anchors") {
                        require(
                            sum["state_sha256"] == published[clock][grid]["receipt"]["state_sha256"],
                            &format!("{clock}/{grid} diverged from historical published state"),
                        )?;
                    } else if let Some(ev) = official_events.as_deref() {
                        let ev_sum = read_json(&ev.join(grid).join("summary.json"))?;
                        require(
                            sum["state_sha256"] == ev_sum["state_sha256"],
                            &format!("events/{grid} diverged from official events run"),
                        )?;
                    }
                    summaries.insert((clock, grid), summarize_run(&day, &lk, &tr, &sum)?);
                    days.insert((clock, grid), day);
                    locks.insert((clock, grid), lk);
                    traces.insert((clock, grid), tr);
                    trips.insert((clock, grid), tp);
                }
            }

            let mut by_clock = json!({});
            let mut failures = Vec::new();
            for clock in ["causal", "events", "anchors"] {
                let r = refinement(&days[&(clock, "coarse")], &days[&(clock, "fine")], DENOM, 24)?;
                let sd = stock_diff(&locks[&(clock, "coarse")], &locks[&(clock, "fine")])?;
                let mv = compare_matched_vehicles(
                    &trips[&(clock, "coarse")],
                    &trips[&(clock, "fine")],
                )?;
                let c_locked = summaries[&(clock, "coarse")]["queue_lock"]["locked_end"]
                    .as_u64()
                    .unwrap_or(0);
                let f_locked = summaries[&(clock, "fine")]["queue_lock"]["locked_end"]
                    .as_u64()
                    .unwrap_or(0);
                let passed = r["passed"] == true
                    && c_locked == 0
                    && f_locked == 0
                    && summaries[&(clock, "coarse")]["vehicles"]["on_road_end"] == 0
                    && summaries[&(clock, "fine")]["vehicles"]["on_road_end"] == 0
                    && summaries[&(clock, "coarse")]["vehicles"]["pending_entry_end"] == 0
                    && summaries[&(clock, "fine")]["vehicles"]["pending_entry_end"] == 0;
                if !passed {
                    failures.push(json!({
                        "clock": clock,
                        "refinement_passed": r["passed"],
                        "coarse_locked_end": c_locked,
                        "fine_locked_end": f_locked,
                        "coarse_on_road_end": summaries[&(clock, "coarse")]["vehicles"]["on_road_end"],
                        "fine_on_road_end": summaries[&(clock, "fine")]["vehicles"]["on_road_end"],
                        "coarse_pending_end": summaries[&(clock, "coarse")]["vehicles"]["pending_entry_end"],
                        "fine_pending_end": summaries[&(clock, "fine")]["vehicles"]["pending_entry_end"],
                        "curve_max_fraction": r["curve"]["max_absolute_fraction"],
                    }));
                }
                by_clock[clock] = json!({
                    "coarse": summaries[&(clock, "coarse")],
                    "fine": summaries[&(clock, "fine")],
                    "refinement_1_25_vs_0_625": r,
                    "road_stock_1_25_vs_0_625": sd,
                    "matched_vehicles_1_25_vs_0_625": mv,
                    "cleared_and_refined_both_grids": passed,
                });
            }

            let mut transitions = json!({});
            for grid in ["coarse", "fine"] {
                for (name, a, b) in [
                    ("slab_to_events", "causal", "events"),
                    ("events_to_anchors", "events", "anchors"),
                    ("slab_to_anchors", "causal", "anchors"),
                ] {
                    let key = format!("{grid}_{name}");
                    let da = &days[&(a, grid)];
                    let db = &days[&(b, grid)];
                    let ref_ab = refinement(da, db, DENOM, 24)?;
                    let st_ab = stock_diff(&locks[&(a, grid)], &locks[&(b, grid)])?;
                    let mv_ab = compare_matched_vehicles(&trips[&(a, grid)], &trips[&(b, grid)])?;
                    transitions[key] = json!({
                        "grid": grid,
                        "from_clock": a,
                        "to_clock": b,
                        "state_digests_equal": summaries[&(a, grid)]["state_sha256"] == summaries[&(b, grid)]["state_sha256"],
                        "comparison_on_same_grid": ref_ab,
                        "road_stock_diff": st_ab,
                        "matched_vehicles": mv_ab,
                    });
                }
            }

            let events_ok = by_clock["events"]["cleared_and_refined_both_grids"] == true;
            let anchors_ok = by_clock["anchors"]["cleared_and_refined_both_grids"] == true;
            let causal_ok = by_clock["causal"]["cleared_and_refined_both_grids"] == true;
            let verdict = if !causal_ok && events_ok && anchors_ok {
                "event_subdivision_sufficient_in_this_case_anchors_effect_secondary_or_null"
            } else if !causal_ok && !events_ok && anchors_ok {
                "service_epoch_anchor_effect_conditional_on_event_subdivision"
            } else if !events_ok && !anchors_ok {
                "clock_explanation_suspended_both_event_clocks_failed"
            } else {
                "unexpected_causal_slab_state_check_required"
            };

            let clock_pairs = json!({
                "schema": "metroflow_q08_clock_pairs_v1",
                "scope": "Fixed-route s65-197 [07:00, 10:00) bidirectional closure, source=causal held constant across slab (causal), clock=events, and clock=anchors; base (source=event) excluded from clock separation. Single synthetic 100k city case does not establish empirical validity for real cities.",
                "executable_sha256": exe_sha,
                "denominator_full_day_vehicles": DENOM,
                "closure_invariants": {
                    "coarse": closure_coarse,
                    "fine": closure_fine,
                },
                "clocks": by_clock,
                "within_grid_transitions": transitions,
                "failures": failures,
                "scientific_conclusion": {
                    "verdict_code": verdict,
                    "causal_slab_passed": causal_ok,
                    "events_clock_passed": events_ok,
                    "anchors_clock_passed": anchors_ok,
                    "interaction_identified": false,
                    "interaction_note": "No slab-clock arm with persistent service epochs exists; events->anchors identifies the conditional effect of persistent service reference time given event subdivision.",
                    "events_vs_anchors_exact_state_equal": {
                        "coarse": summaries[&("events", "coarse")]["state_sha256"] == summaries[&("anchors", "coarse")]["state_sha256"],
                        "fine": summaries[&("events", "fine")]["state_sha256"] == summaries[&("anchors", "fine")]["state_sha256"],
                    },
                },
            });

            let win_root = out_dir.join("window_replays");
            let harness_opt = replay_windows.then_some(&h);
            let mut divergence_pairs = Vec::new();
            for (label, (lc, lg), (rc, rg)) in [
                ("coarse_slab_vs_events", ("causal", "coarse"), ("events", "coarse")),
                ("coarse_events_vs_anchors", ("events", "coarse"), ("anchors", "coarse")),
                ("fine_slab_vs_events", ("causal", "fine"), ("events", "fine")),
                ("fine_events_vs_anchors", ("events", "fine"), ("anchors", "fine")),
                ("events_coarse_vs_fine", ("events", "coarse"), ("events", "fine")),
                ("anchors_coarse_vs_fine", ("anchors", "coarse"), ("anchors", "fine")),
            ] {
                divergence_pairs.push(analyze_pair_divergence(
                    harness_opt,
                    &input,
                    &win_root,
                    label,
                    (lc, lg, &traces[&(lc, lg)]),
                    (rc, rg, &traces[&(rc, rg)]),
                )?);
            }

            let first_divergence = json!({
                "schema": "metroflow_q08_first_divergence_v1",
                "executable_sha256": exe_sha,
                "first_rejection_by_arm": {
                    "causal_coarse": summaries[&("causal", "coarse")]["move_trace_summary"],
                    "causal_fine": summaries[&("causal", "fine")]["move_trace_summary"],
                    "events_coarse": summaries[&("events", "coarse")]["move_trace_summary"],
                    "events_fine": summaries[&("events", "fine")]["move_trace_summary"],
                    "anchors_coarse": summaries[&("anchors", "coarse")]["move_trace_summary"],
                    "anchors_fine": summaries[&("anchors", "fine")]["move_trace_summary"],
                },
                "pairs": divergence_pairs,
            });

            write(&out_dir.join("clock_pairs.json"), &clock_pairs)?;
            write(&out_dir.join("first_divergence.json"), &first_divergence)?;
            eprintln!("CLOCK analyze complete: verdict={verdict}");
            Ok(())
        }
        other => Err(format!("unknown mode {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_compare_excludes_base_and_builds_causal_specs() {
        assert!(suffix("base").is_err());
        assert!(suffix("gain300").is_err());
        let old = "kw;source=event;transfers=live;mm=x";
        assert_eq!(canonical_spec("causal", old).unwrap(), "kw;source=causal;transfers=live;mm=x");
        assert_eq!(
            canonical_spec("events", old).unwrap(),
            "kw;source=causal;transfers=live;clock=events;mm=x"
        );
        assert_eq!(
            canonical_spec("anchors", old).unwrap(),
            "kw;source=causal;transfers=live;clock=anchors;mm=x"
        );
    }

    #[test]
    fn chunk_diff_finds_exact_first_diverging_block() {
        let a = vec![
            json!({"chunk": 0, "start_seq": 0, "count": 1024, "first_t_s": 10.0, "last_t_s": 500.0, "sha256": "aaa"}),
            json!({"chunk": 1, "start_seq": 1024, "count": 1024, "first_t_s": 500.0, "last_t_s": 1000.0, "sha256": "bbb"}),
        ];
        let mut b = a.clone();
        assert!(first_differing_chunk(&a, &b).is_none());
        b[1]["sha256"] = json!("ccc");
        assert_eq!(first_differing_chunk(&a, &b), Some((1, 1024, 500.0, 1000.0)));
    }
}
