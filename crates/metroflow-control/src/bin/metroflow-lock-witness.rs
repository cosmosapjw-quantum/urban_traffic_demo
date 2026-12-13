//! Native Rust LOCK witness runner and analyzer:
//! Reproduces 0.625 s fixed-route slab control and single-link +1 m storage interventions
//! (cell 1233 s301-2149|1 and cell 1281 s310-2320|1), verifies exact parity against published
//! base-fine.json and storage_trials.json, runs an independent O(V+E) cycle + hole-free
//! permanence check, pinpoints exact first move & outflow-rejection divergence via bounded
//! replay, and contrasts against CLOCK 0.625 s causal/events/anchors rejection order.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, reseal, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

const BASE_FINE_REF: &str =
    include_str!("../../../../results/q08_queue_research_20261212/base-fine.json");
const TRIALS_REF: &str =
    include_str!("../../../../results/q08_queue_research_20261212/storage/storage_trials.json");
const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRACE: &str = "METROFLOW_QIM_MOVE_TRACE";
const OBS_WIN: &str = "METROFLOW_QIM_TRACE_WINDOW";
const FINE_MAN_PIN: &str = "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf";
const FINE_MM_PIN: &str = "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01";
const STEP_FINE: f64 = 0.625;
const HORIZON: f64 = 86400.0;
const QIM_SPACE_EPS: f64 = 1e-9;

const ARMS: [(&str, Option<(usize, &str)>); 3] = [
    ("control", None),
    ("cell1233", Some((1233, "s301-2149|1"))),
    ("cell1281", Some((1281, "s310-2320|1"))),
];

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

fn prepare_arm_inputs(
    input: &Path,
    arm_dir: &Path,
    change: Option<(usize, &str)>,
    pinned_trial: &Value,
) -> Result<(PathBuf, PathBuf, Value)> {
    let src = input.join("fine-standard");
    let src_m = src.join("closure0.manifest.sparse.json");
    let src_s = src.join("closure0.mm.json");
    require(
        file_sha(&src_m)? == FINE_MAN_PIN && file_sha(&src_s)? == FINE_MM_PIN,
        "fine-standard frozen input SHA mismatch",
    )?;
    if let Some((j, key)) = change {
        let mut m = read_json(&src_m)?;
        let mut side = read_json(&src_s)?;
        require(m["static"]["link_ids"][j] == key, "wrong target cell/link")?;
        let s = &mut m["static"]["groups"][j][4];
        let before = s.as_f64().ok_or("missing storage")?;
        let after = before + 1.0;
        *s = json!(after);
        side["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
        reseal(&mut side, "identity")?;
        let man_path = arm_dir.join("manifest.json");
        let mm_path = arm_dir.join("mm.json");
        if !man_path.exists() {
            write(&man_path, &m)?;
        }
        if !mm_path.exists() {
            write(&mm_path, &side)?;
        }
        require(
            file_sha(&man_path)? == pinned_trial["manifest_sha256"].as_str().ok_or("man pin")?
                && file_sha(&mm_path)? == pinned_trial["mm_sha256"].as_str().ok_or("mm pin")?,
            "resealed +1m storage input SHA mismatch vs storage_trials.json",
        )?;
        Ok((
            man_path,
            mm_path,
            json!({"cell": j, "link": key, "before_m": before, "after_m": after}),
        ))
    } else {
        require(
            pinned_trial["manifest_sha256"] == FINE_MAN_PIN
                && pinned_trial["mm_sha256"] == FINE_MM_PIN,
            "control input pin mismatch",
        )?;
        Ok((src_m, src_s, Value::Null))
    }
}

fn run_arm(
    h: &Harness,
    input: &Path,
    out: &Path,
    arm: &str,
    change: Option<(usize, &str)>,
    trials_ref: &Value,
    base_fine_ref: &Value,
) -> Result<()> {
    let pinned = &trials_ref[arm]["fine"];
    let arm_dir = out.join(arm);
    fs::create_dir_all(&arm_dir).map_err(|e| e.to_string())?;
    let (man_path, mm_path, info) = prepare_arm_inputs(input, &arm_dir, change, pinned)?;
    let day_path = arm_dir.join("day.json");
    let locks_path = arm_dir.join("day.locks.json");
    let trace_path = arm_dir.join("move_trace.json");
    let spec = format!("{};mm={}", qim_plan::CANDIDATE_SPEC, path(&mm_path)?);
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
        (OBS_TRACE, path(&trace_path)?),
    ];
    let wall = if day_path.exists()
        && locks_path.exists()
        && trace_path.exists()
        && arm_dir.join("day.execution.json").exists()
    {
        let exec = read_json(&arm_dir.join("day.execution.json"))?;
        require(
            exec["exit_code"] == 0
                && exec["observed_file_sha256"][OBS_CERT] == file_sha(&locks_path)?
                && exec["observed_file_sha256"][OBS_TRACE] == file_sha(&trace_path)?,
            &format!("{arm}: existing execution receipt mismatch"),
        )?;
        exec["wall_s"].as_f64().ok_or("exec wall_s")?
    } else {
        h.launch_recorded(SOLVER, &args, &arm_dir.join("day"), None, false, &extras)?
    };
    let day = read_json(&day_path)?;
    let locks = read_json(&locks_path)?;
    let exec = read_json(&arm_dir.join("day.execution.json"))?;
    let hashes = state_hashes(&day)?;
    let pinned_hashes: Vec<String> = pinned["state_hashes"]
        .as_array()
        .ok_or("pinned state_hashes")?
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    require(
        hashes == pinned_hashes,
        &format!("{arm}: state_sha256 diverged from storage_trials.json"),
    )?;
    require(
        day["step_s"] == STEP_FINE
            && day["time_s"] == HORIZON
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day["executable_sha256"] == exec["sha256"]
            && day.get("event_work").is_none(),
        &format!("{arm}: invalid day receipt contract"),
    )?;
    let v = &day["vehicles"];
    let on_road = v["on_road"].as_u64().ok_or("on_road")?;
    let pending = v["pending_entry"].as_u64().ok_or("pending")?;
    let done: u64 = v["completed"]
        .as_array()
        .ok_or("completed")?
        .iter()
        .map(|x| x.as_u64().unwrap_or(0))
        .sum();
    let created = v["trips_created"].as_u64().ok_or("created")?;
    require(
        done + on_road + pending == created && created <= 63884,
        "conservation",
    )?;
    let outward_done = day["car_travel_time_s"]["outward_release_to_completion"]["count"]
        .as_u64()
        .ok_or("outward count")?;
    let outward_unfinished = 28613u64
        .checked_sub(outward_done)
        .ok_or("outward overflow")?;
    let last_sample = locks["samples"]
        .as_array()
        .and_then(|s| s.last())
        .ok_or("last lock sample")?;
    require(
        locks["locked_end"] == pinned["locked_vehicles"]
            && last_sample["locked_cells"] == pinned["locked_cells"]
            && on_road == pinned["on_road"].as_u64().unwrap()
            && pending == pinned["pending_entry"].as_u64().unwrap()
            && outward_unfinished == pinned["outward_unfinished"].as_u64().unwrap()
            && locks["first_sample_s"] == pinned["first_sample_s"]
            && last_sample["cyclic_cells"] == 23,
        &format!("{arm}: lock/stock summary diverged from storage_trials.json"),
    )?;
    if arm == "control" {
        require(
            locks["digests"] == base_fine_ref["digests"]
                && locks["samples"] == base_fine_ref["samples"]
                && locks["cycles"] == base_fine_ref["cycles"],
            "control locks diverged from base-fine.json",
        )?;
    }
    write(
        &arm_dir.join("summary.json"),
        &json!({
            "arm": arm,
            "step_s": STEP_FINE,
            "wall_s": wall,
            "peak_rss_bytes": day["peak_rss_bytes"],
            "state_sha256": hashes,
            "manifest_sha256": file_sha(&man_path)?,
            "mm_sha256": file_sha(&mm_path)?,
            "executable_sha256": day["executable_sha256"],
            "locks_sha256": file_sha(&locks_path)?,
            "trace_sha256": file_sha(&trace_path)?,
            "intervention": info,
        }),
    )?;
    eprintln!(
        "LOCK observed {arm} wall={wall:.3}s rss={} locked={} pending={} verified=true",
        day["peak_rss_bytes"], locks["locked_end"], pending
    );
    Ok(())
}

/// Independent O(V+E) simple-cycle, strict storage-inequality, and hole-free permanence audit.
fn verify_cycle_witness(
    edges: &[Value],
    link_ids: &[Value],
    fixed_route: bool,
) -> Result<Value> {
    require(!edges.is_empty(), "empty witness cycle")?;
    let mut next_map: HashMap<u32, u32> = HashMap::with_capacity(edges.len());
    let mut indeg: HashMap<u32, usize> = HashMap::with_capacity(edges.len());
    let mut edge_details = Vec::with_capacity(edges.len());

    let mut all_avail_match = true;
    let mut all_strict_storage_deficit = true;
    let mut all_return_queues_empty = true;
    let mut max_avail_m = 0u64;
    let mut min_deficit_m = f64::INFINITY;
    let mut max_deficit_m = 0.0f64;

    for e in edges {
        let u = e["from"].as_u64().ok_or("from")? as u32;
        let v = e["to"].as_u64().ok_or("to")? as u32;
        let veh = e["vehicle"].as_u64().ok_or("vehicle")?;
        let req = e["required_m"].as_u64().ok_or("required_m")?;
        let used = e["target_used_m"].as_u64().ok_or("target_used_m")?;
        let stor = e["target_storage_m"].as_f64().ok_or("target_storage_m")?;
        let avail_rep = e["available_integer_m"]
            .as_u64()
            .ok_or("available_integer_m")?;
        let empty_ret = e["target_return_queue_empty"]
            .as_bool()
            .ok_or("target_return_queue_empty")?;

        require(next_map.insert(u, v).is_none(), "duplicate out-edge in cycle")?;
        *indeg.entry(v).or_insert(0) += 1;

        let slack_m = (stor - used as f64).max(0.0);
        let recomputed_avail = (slack_m + QIM_SPACE_EPS).floor() as u64;
        let avail_matches = recomputed_avail == avail_rep;
        let strict_int = req > recomputed_avail;
        let strict_float = (req as f64) > slack_m + QIM_SPACE_EPS;
        let deficit_m = (req as f64) - slack_m;

        all_avail_match &= avail_matches;
        all_strict_storage_deficit &= strict_int && strict_float;
        all_return_queues_empty &= empty_ret;
        max_avail_m = max_avail_m.max(recomputed_avail);
        min_deficit_m = min_deficit_m.min(deficit_m);
        max_deficit_m = max_deficit_m.max(deficit_m);

        let from_link = link_ids
            .get(u as usize)
            .and_then(|x| x.as_str())
            .unwrap_or("unknown");
        let to_link = link_ids
            .get(v as usize)
            .and_then(|x| x.as_str())
            .unwrap_or("unknown");

        edge_details.push(json!({
            "from": u,
            "from_link": from_link,
            "to": v,
            "to_link": to_link,
            "vehicle": veh,
            "required_m": req,
            "target_used_m": used,
            "target_storage_m": stor,
            "slack_m": slack_m,
            "available_integer_m": avail_rep,
            "recomputed_available_integer_m": recomputed_avail,
            "deficit_m": deficit_m,
            "strict_deficit": strict_int && strict_float,
            "target_return_queue_empty": empty_ret,
        }));
    }

    // O(V+E) single-pass walk to verify one closed simple directed cycle covering all vertices.
    let start = edges[0]["from"].as_u64().unwrap() as u32;
    let mut visited = HashSet::with_capacity(edges.len());
    let mut cur = start;
    let mut steps = 0usize;
    while visited.insert(cur) {
        steps += 1;
        let Some(&nxt) = next_map.get(&cur) else {
            break;
        };
        cur = nxt;
    }
    let all_indeg_one =
        indeg.len() == edges.len() && indeg.values().all(|&d| d == 1);
    let is_simple_cycle = steps == edges.len() && cur == start && all_indeg_one;

    let classification = if is_simple_cycle
        && all_avail_match
        && all_strict_storage_deficit
        && all_return_queues_empty
        && fixed_route
    {
        "permanent_storage_deadlock_under_fixed_route"
    } else if is_simple_cycle && all_strict_storage_deficit && !all_return_queues_empty {
        "temporary_cycle_with_pending_hole_returns"
    } else if !fixed_route {
        "cycle_with_rerouting_unexcluded"
    } else {
        "not_a_certified_storage_deadlock"
    };

    Ok(json!({
        "cycle_len": edges.len(),
        "is_simple_directed_cycle": is_simple_cycle,
        "all_available_integer_recomputed_match": all_avail_match,
        "all_edges_strict_storage_deficit": all_strict_storage_deficit,
        "all_target_return_queues_empty": all_return_queues_empty,
        "fixed_route_no_detour_escape": fixed_route,
        "max_available_integer_m_on_cycle": max_avail_m,
        "min_deficit_m_on_cycle": min_deficit_m,
        "max_deficit_m_on_cycle": max_deficit_m,
        "classification": classification,
        "edges": edge_details,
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
        return Some((
            n,
            extra["start_seq"].as_u64().unwrap_or(0),
            extra["first_t_s"].as_f64().unwrap_or(0.0),
            extra["last_t_s"].as_f64().unwrap_or(0.0),
        ));
    }
    None
}

fn physical_move_eq(a: &Value, b: &Value) -> bool {
    for k in [
        "seq", "t_s", "from", "to", "vehicle", "tag", "offset", "ready_s", "enter_s",
    ] {
        if a.get(k) != b.get(k) {
            return false;
        }
    }
    true
}

fn first_diff_move(a: &[Value], b: &[Value]) -> Option<(usize, Value, Value)> {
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

fn first_diff_reject(a: &[Value], b: &[Value]) -> Option<(usize, Value, Value)> {
    // Compare physical rejection outcome + fields, ignoring only dest_storage_m when comparing +1m?
    // No: compare full rejection tuple first AND also physical event identity (t_s, from, to, vehicle, reason_code).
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

fn first_diff_reject_event_identity(a: &[Value], b: &[Value]) -> Option<(usize, Value, Value)> {
    let keys = ["seq", "t_s", "from", "to", "vehicle", "reason_code"];
    let n = a.len().min(b.len());
    for i in 0..n {
        if keys.iter().any(|k| a[i].get(*k) != b[i].get(*k)) {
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

fn ceil_horizon_s(t_s: f64) -> u64 {
    // Round up to a multiple of 5 s (5 / 0.625 == 8 exact steps), capped at 86400.
    let raw = (t_s + 60.0).ceil().max(300.0) as u64;
    let mult5 = ((raw + 4) / 5) * 5;
    mult5.min(86400)
}

fn run_window_replay(
    h: &Harness,
    man_path: &Path,
    mm_path: &Path,
    dir: &Path,
    kind: &str,
    start_seq: u64,
    horizon_s: u64,
) -> Result<Value> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let day_path = dir.join("day.json");
    let trace_path = dir.join("window_trace.json");
    if trace_path.exists() {
        return read_json(&trace_path);
    }
    let spec = format!("{};mm={}", qim_plan::CANDIDATE_SPEC, path(mm_path)?);
    let args = vec![
        "--threads=1".into(),
        path(man_path)?,
        horizon_s.to_string(),
        path(&day_path)?,
        horizon_s.to_string(),
        spec,
    ];
    let win_arg = format!("{kind}:{}:2048", start_seq.saturating_sub(16));
    let extras = vec![(OBS_TRACE, path(&trace_path)?), (OBS_WIN, win_arg)];
    h.launch_recorded(SOLVER, &args, &dir.join("run"), None, false, &extras)?;
    read_json(&trace_path)
}

fn compare_arm_vs_control(
    h: &Harness,
    arm: &str,
    ctrl_man: &Path,
    ctrl_mm: &Path,
    arm_man: &Path,
    arm_mm: &Path,
    ctrl_trace: &Value,
    arm_trace: &Value,
    win_root: &Path,
) -> Result<Value> {
    let mc_c = ctrl_trace["move_chunks"].as_array().ok_or("move_chunks c")?;
    let mc_a = arm_trace["move_chunks"].as_array().ok_or("move_chunks a")?;
    let rc_c = ctrl_trace["road_reject_chunks"]
        .as_array()
        .ok_or("reject_chunks c")?;
    let rc_a = arm_trace["road_reject_chunks"]
        .as_array()
        .ok_or("reject_chunks a")?;

    let move_chunk_diff = first_differing_chunk(mc_c, mc_a);
    let reject_chunk_diff = first_differing_chunk(rc_c, rc_a);

    let move_window = if let Some((cidx, start_seq, t0, t1)) = move_chunk_diff {
        let horizon = ceil_horizon_s(t1);
        let tc = run_window_replay(
            h,
            ctrl_man,
            ctrl_mm,
            &win_root.join(format!("{arm}_moves_ctrl")),
            "moves",
            start_seq,
            horizon,
        )?;
        let ta = run_window_replay(
            h,
            arm_man,
            arm_mm,
            &win_root.join(format!("{arm}_moves_arm")),
            "moves",
            start_seq,
            horizon,
        )?;
        let ma = tc["window_moves"].as_array().ok_or("wm c")?;
        let mb = ta["window_moves"].as_array().ok_or("wm a")?;
        let diff = first_diff_move(ma, mb);
        json!({
            "chunk_index": cidx,
            "chunk_start_seq": start_seq,
            "chunk_t_range_s": [t0, t1],
            "window_horizon_s": horizon,
            "window_start_seq": start_seq.saturating_sub(16),
            "first_diff_offset": diff.as_ref().map(|(i, _, _)| *i),
            "control_move": diff.as_ref().map(|(_, x, _)| x),
            "intervention_move": diff.as_ref().map(|(_, _, y)| y),
        })
    } else {
        Value::Null
    };

    let reject_window = if let Some((cidx, start_seq, t0, t1)) = reject_chunk_diff {
        let horizon = ceil_horizon_s(t1);
        let tc = run_window_replay(
            h,
            ctrl_man,
            ctrl_mm,
            &win_root.join(format!("{arm}_rejects_ctrl")),
            "rejects",
            start_seq,
            horizon,
        )?;
        let ta = run_window_replay(
            h,
            arm_man,
            arm_mm,
            &win_root.join(format!("{arm}_rejects_arm")),
            "rejects",
            start_seq,
            horizon,
        )?;
        let ra = tc["window_rejects"].as_array().ok_or("wr c")?;
        let rb = ta["window_rejects"].as_array().ok_or("wr a")?;
        let diff_exact = first_diff_reject(ra, rb);
        let diff_event = first_diff_reject_event_identity(ra, rb);
        json!({
            "chunk_index": cidx,
            "chunk_start_seq": start_seq,
            "chunk_t_range_s": [t0, t1],
            "window_horizon_s": horizon,
            "window_start_seq": start_seq.saturating_sub(16),
            "first_exact_diff_offset": diff_exact.as_ref().map(|(i, _, _)| *i),
            "control_reject_exact": diff_exact.as_ref().map(|(_, x, _)| x),
            "intervention_reject_exact": diff_exact.as_ref().map(|(_, _, y)| y),
            "first_event_identity_diff_offset": diff_event.as_ref().map(|(i, _, _)| *i),
            "control_reject_event": diff_event.as_ref().map(|(_, x, _)| x),
            "intervention_reject_event": diff_event.as_ref().map(|(_, _, y)| y),
        })
    } else {
        Value::Null
    };

    Ok(json!({
        "arm": arm,
        "first_move_chunk_diff": move_chunk_diff.map(|(i, s, t0, t1)| json!({"chunk": i, "start_seq": s, "t_range_s": [t0, t1]})),
        "first_road_reject_chunk_diff": reject_chunk_diff.map(|(i, s, t0, t1)| json!({"chunk": i, "start_seq": s, "t_range_s": [t0, t1]})),
        "move_divergence": move_window,
        "road_reject_divergence": reject_window,
    }))
}

fn summarize_trace_brief(label: &str, trace: &Value, ctrl_trace: Option<&Value>) -> Value {
    let move_chunk_vs_ctrl = ctrl_trace.and_then(|ct| {
        let a = ct["move_chunks"].as_array()?;
        let b = trace["move_chunks"].as_array()?;
        first_differing_chunk(a, b)
            .map(|(i, s, t0, t1)| json!({"chunk": i, "start_seq": s, "t_range_s": [t0, t1]}))
    });
    let rej_chunk_vs_ctrl = ctrl_trace.and_then(|ct| {
        let a = ct["road_reject_chunks"].as_array()?;
        let b = trace["road_reject_chunks"].as_array()?;
        first_differing_chunk(a, b)
            .map(|(i, s, t0, t1)| json!({"chunk": i, "start_seq": s, "t_range_s": [t0, t1]}))
    });
    json!({
        "label": label,
        "total_moves": trace["total_moves"],
        "total_road_rejections": trace["total_road_rejections"],
        "total_source_rejections": trace["total_source_rejections"],
        "road_rejections_by_reason": trace["road_rejections_by_reason"],
        "first_road_rejection": trace["first_road_rejections"].as_array().and_then(|a| a.first()).cloned(),
        "first_closure_onset_rejection": trace["closure_onset_rejections"].as_array().and_then(|a| a.first()).cloned(),
        "first_reopen_onset_rejection": trace["reopen_onset_rejections"].as_array().and_then(|a| a.first()).cloned(),
        "first_move_chunk_diff_vs_base_control": move_chunk_vs_ctrl,
        "first_road_reject_chunk_diff_vs_base_control": rej_chunk_vs_ctrl,
    })
}

fn write_blocked_moves_csv(
    csv_path: &Path,
    arm_audits: &BTreeMap<&str, Value>,
    arm_divs: &BTreeMap<&str, Value>,
) -> Result<String> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(csv_path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(file);
    writeln!(
        w,
        "record_type,arm,edge_idx_or_seq,t_s,from_cell,from_link,to_cell,to_link,vehicle,reason,required_m,target_used_m,target_storage_m,available_integer_m,deficit_m,target_return_queue_empty"
    )
    .map_err(|e| e.to_string())?;

    for (arm, audit) in arm_audits {
        let t_s = audit["first_sample_s"].as_f64().unwrap_or(f64::NAN);
        if let Some(edges) = audit["cycle_audit"]["edges"].as_array() {
            for (idx, e) in edges.iter().enumerate() {
                writeln!(
                    w,
                    "cycle_edge,{arm},{idx},{t_s},{},{},{},{},{},storage_cycle,{},{},{},{},{:.6},{}",
                    e["from"],
                    e["from_link"].as_str().unwrap_or(""),
                    e["to"],
                    e["to_link"].as_str().unwrap_or(""),
                    e["vehicle"],
                    e["required_m"],
                    e["target_used_m"],
                    e["target_storage_m"],
                    e["available_integer_m"],
                    e["deficit_m"].as_f64().unwrap_or(f64::NAN),
                    e["target_return_queue_empty"],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    for (arm, div) in arm_divs {
        for (rtype, key) in [
            ("first_reject_div_control", "control_reject_exact"),
            ("first_reject_div_intervention", "intervention_reject_exact"),
            ("first_reject_event_div_control", "control_reject_event"),
            ("first_reject_event_div_intervention", "intervention_reject_event"),
        ] {
            let r = &div["road_reject_divergence"][key];
            if r.is_object() {
                writeln!(
                    w,
                    "{rtype},{arm},{},{},{},,{},,{},{},{},{},{},,,{}",
                    r["seq"],
                    r["t_s"],
                    r["from"],
                    r["to"],
                    r["vehicle"],
                    r["reason"].as_str().unwrap_or(""),
                    r["required_m"],
                    r["dest_occ_m"],
                    r["dest_storage_m"],
                    r["holes_m"].as_f64().map(|x| x == 0.0).unwrap_or(false),
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    w.flush().map_err(|e| e.to_string())?;
    drop(w);
    file_sha(csv_path)
}

fn check_sample_monotonicity(locks: &Value) -> Result<Value> {
    let samples = locks["samples"].as_array().ok_or("samples")?;
    require(samples.len() == 288, "expected 288 lock samples")?;
    let first_t = locks["first_sample_s"].as_f64().ok_or("first_sample_s")?;
    let mut prev_locked = 0u64;
    let mut monotone = true;
    let mut onset_row = Value::Null;
    let mut end_row = Value::Null;
    for s in samples {
        let t = s["t"].as_f64().unwrap_or(0.0);
        let lv = s["locked_vehicles"].as_u64().unwrap_or(0);
        if lv < prev_locked {
            monotone = false;
        }
        prev_locked = lv;
        if (t - first_t).abs() < 1e-9 {
            onset_row = s.clone();
        }
        end_row = s.clone();
    }
    Ok(json!({
        "samples_count": 288,
        "monotone_nondecreasing_locked_vehicles": monotone,
        "onset_sample": onset_row,
        "end_sample": end_row,
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        !args.is_empty(),
        "usage: metroflow-lock-witness <run BINS INPUT OUT | analyze BINS INPUT RUN_DIR CLOCK_OBS_DIR OUT>",
    )?;
    let trials_ref: Value = serde_json::from_str(TRIALS_REF).map_err(|e| e.to_string())?;
    let base_fine_ref: Value = serde_json::from_str(BASE_FINE_REF).map_err(|e| e.to_string())?;

    match args[0].as_str() {
        "run" => {
            require(args.len() == 4, "run needs BINS INPUT OUT_DIR")?;
            require(
                std::env::var_os("METROFLOW_QIM_EVENT_FAST").is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before LOCK runs",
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
                .num_threads(3)
                .build()
                .map_err(|e| e.to_string())?;
            let results: Vec<Result<()>> = pool.install(|| {
                use rayon::prelude::*;
                ARMS.par_iter()
                    .map(|(arm, ch)| run_arm(&h, &input, &out, arm, *ch, &trials_ref, &base_fine_ref))
                    .collect()
            });
            for r in results {
                r?;
            }
            h.unchanged()?;
            Ok(())
        }
        "analyze" => {
            require(
                args.len() == 6,
                "analyze needs BINS INPUT RUN_DIR CLOCK_OBS_DIR OUT_DIR",
            )?;
            require(
                std::env::var_os("METROFLOW_QIM_EVENT_FAST").is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before LOCK window replays",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
            let input = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
            let run_dir = fs::canonicalize(&args[3]).map_err(|e| e.to_string())?;
            let clock_obs = fs::canonicalize(&args[4]).map_err(|e| e.to_string())?;
            let out_dir = PathBuf::from(&args[5]);
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_dir = fs::canonicalize(&out_dir).map_err(|e| e.to_string())?;
            let h = Harness::with_extra(root, bins, &[])?;
            h.unchanged()?;

            let fine_src = input.join("fine-standard");
            let fine_man_path = fine_src.join("closure0.manifest.sparse.json");
            let fine_mm_path = fine_src.join("closure0.mm.json");
            let fine_man = read_json(&fine_man_path)?;
            let link_ids = fine_man["static"]["link_ids"]
                .as_array()
                .ok_or("link_ids")?;

            let mut arm_reports = json!({});
            let mut arm_audits: BTreeMap<&str, Value> = BTreeMap::new();
            let mut arm_traces: BTreeMap<&str, Value> = BTreeMap::new();
            let mut exe_sha: Option<String> = None;

            for (arm, _ch) in ARMS {
                let adir = run_dir.join(arm);
                let sum = read_json(&adir.join("summary.json"))?;
                let day = read_json(&adir.join("day.json"))?;
                let locks = read_json(&adir.join("day.locks.json"))?;
                let trace = read_json(&adir.join("move_trace.json"))?;
                let ex = sum["executable_sha256"].as_str().ok_or("exe")?.to_owned();
                require(exe_sha.get_or_insert(ex.clone()) == &ex, "mixed binary")?;

                let cycles = locks["cycles"].as_array().ok_or("cycles")?;
                require(cycles.len() == 1, "expected exactly 1 witness cycle")?;
                let edges = cycles[0]["edges"].as_array().ok_or("edges")?;
                let cycle_audit = verify_cycle_witness(edges, link_ids, true)?;
                let sample_audit = check_sample_monotonicity(&locks)?;

                // Extract targeted cells 1233 and 1281 on the witness cycle.
                let mut target_cells = json!({});
                for &cell in &[1233u64, 1281u64] {
                    if let Some(edge) = cycle_audit["edges"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|e| e["to"].as_u64() == Some(cell))
                    {
                        target_cells[cell.to_string()] = edge.clone();
                    }
                }

                let audit_obj = json!({
                    "arm": arm,
                    "step_s": STEP_FINE,
                    "intervention": sum["intervention"],
                    "wall_s": sum["wall_s"],
                    "peak_rss_bytes": sum["peak_rss_bytes"],
                    "manifest_sha256": sum["manifest_sha256"],
                    "mm_sha256": sum["mm_sha256"],
                    "state_sha256": sum["state_sha256"],
                    "locks_sha256": sum["locks_sha256"],
                    "trace_sha256": sum["trace_sha256"],
                    "vehicles": {
                        "trips_created": day["vehicles"]["trips_created"],
                        "completed": day["vehicles"]["completed"],
                        "on_road": day["vehicles"]["on_road"],
                        "pending_entry": day["vehicles"]["pending_entry"],
                        "outward_car_completed": day["car_travel_time_s"]["outward_release_to_completion"]["count"],
                    },
                    "first_sample_s": locks["first_sample_s"],
                    "locked_end": locks["locked_end"],
                    "sample_trajectory": sample_audit,
                    "target_cells_on_cycle": target_cells,
                    "cycle_audit": cycle_audit,
                });
                arm_reports[arm] = audit_obj.clone();
                arm_audits.insert(arm, audit_obj);
                arm_traces.insert(arm, trace);
            }

            let win_root = out_dir.join("windows");
            fs::create_dir_all(&win_root).map_err(|e| e.to_string())?;
            let mut arm_divs: BTreeMap<&str, Value> = BTreeMap::new();
            let mut divs_json = json!({});
            for arm in ["cell1233", "cell1281"] {
                let arm_man = run_dir.join(arm).join("manifest.json");
                let arm_mm = run_dir.join(arm).join("mm.json");
                let div = compare_arm_vs_control(
                    &h,
                    arm,
                    &fine_man_path,
                    &fine_mm_path,
                    &arm_man,
                    &arm_mm,
                    &arm_traces["control"],
                    &arm_traces[arm],
                    &win_root,
                )?;
                divs_json[arm] = div.clone();
                arm_divs.insert(arm, div);
            }
            h.unchanged()?;

            // Contrast with CLOCK 0.625 s runs (causal, events, anchors).
            let mut clock_contrast = json!({});
            let ctrl_trace = &arm_traces["control"];
            clock_contrast["base_control_fine"] =
                summarize_trace_brief("base_control_fine", ctrl_trace, None);
            clock_contrast["base_cell1233_fine"] = summarize_trace_brief(
                "base_cell1233_fine",
                &arm_traces["cell1233"],
                Some(ctrl_trace),
            );
            clock_contrast["base_cell1281_fine"] = summarize_trace_brief(
                "base_cell1281_fine",
                &arm_traces["cell1281"],
                Some(ctrl_trace),
            );
            for c_arm in ["causal", "events", "anchors"] {
                let t = read_json(&clock_obs.join(c_arm).join("fine").join("move_trace.json"))?;
                clock_contrast[format!("{c_arm}_fine")] =
                    summarize_trace_brief(&format!("{c_arm}_fine"), &t, Some(ctrl_trace));
            }

            let csv_path = out_dir.join("blocked_moves.csv");
            let csv_sha = write_blocked_moves_csv(&csv_path, &arm_audits, &arm_divs)?;

            let witness = json!({
                "schema": "metroflow_q08_lock_witness_v1",
                "scope": "0.625 s fixed-route s65-197 closure (base slab control vs single-link +1 m storage interventions on cell 1233 s301-2149|1 and cell 1281 s310-2320|1), verified against base-fine.json and storage_trials.json, with independent O(V+E) cycle + hole-free permanence check and contrast against CLOCK 0.625 s event order.",
                "executable_sha256": exe_sha,
                "blocked_moves_csv_sha256": csv_sha,
                "arms": arm_reports,
                "first_divergence_vs_control": divs_json,
                "clock_0_625_rejection_order_contrast": clock_contrast,
            });
            write(&out_dir.join("witness.json"), &witness)?;
            eprintln!("LOCK analyze complete: 3 arms verified, blocked_moves.csv sha={csv_sha}");
            Ok(())
        }
        other => Err(format!("unknown mode {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_edge(
        from: u32,
        to: u32,
        req: u64,
        used: u64,
        stor: f64,
        avail: u64,
        empty_ret: bool,
    ) -> Value {
        json!({
            "from": from,
            "to": to,
            "vehicle": from + 100,
            "required_m": req,
            "target_used_m": used,
            "target_storage_m": stor,
            "available_integer_m": avail,
            "target_return_queue_empty": empty_ret,
        })
    }

    #[test]
    fn independent_cycle_verifier_separates_permanent_deadlock_from_pending_holes() {
        let links = vec![json!("L0"), json!("L1"), json!("L2")];
        let perm = vec![
            mk_edge(0, 1, 5, 10, 14.2, 4, true),
            mk_edge(1, 2, 5, 15, 16.0, 1, true),
            mk_edge(2, 0, 12, 20, 31.9, 11, true),
        ];
        let res = verify_cycle_witness(&perm, &links, true).unwrap();
        assert_eq!(res["is_simple_directed_cycle"], true);
        assert_eq!(res["all_edges_strict_storage_deficit"], true);
        assert_eq!(res["all_target_return_queues_empty"], true);
        assert_eq!(
            res["classification"],
            "permanent_storage_deadlock_under_fixed_route"
        );

        // If any link still has returning holes, do NOT classify as permanent deadlock.
        let temp = vec![
            mk_edge(0, 1, 5, 10, 14.2, 4, false),
            mk_edge(1, 2, 5, 15, 16.0, 1, true),
            mk_edge(2, 0, 12, 20, 31.9, 11, true),
        ];
        let res_temp = verify_cycle_witness(&temp, &links, true).unwrap();
        assert_eq!(
            res_temp["classification"],
            "temporary_cycle_with_pending_hole_returns"
        );

        // If route is not fixed, permanence is unexcluded.
        let res_dyn = verify_cycle_witness(&perm, &links, false).unwrap();
        assert_eq!(res_dyn["classification"], "cycle_with_rerouting_unexcluded");
    }
}
