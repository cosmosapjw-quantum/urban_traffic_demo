//! Pure-Rust C08 2x5 + 2-control service matrix and 108,000 s frozen-demand drain driver.
//!
//! usage: metroflow-q14-service-matrix SOLVER_BIN PREPARED_DIR OUT_DIR DESIGN_TSV SERVICE_TSV DRAIN_JSON [JOBS]
use metroflow_control::{
    file_sha,
    qim_exec_replay::{validate_day_receipt, verify_driver_seal, write_driver_seal},
    read_json, require, Result,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const HORIZON_S: &str = "86400";
const DRAIN_END_S: &str = "108000";
const DIGEST_TIMES: &str = "28800,43200,64800,86400";
const BASE_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";

#[derive(Clone, Debug)]
struct Arm {
    arm: String,
    grid: String,
    step_s: f64,
    transit_row: String,
    closure: String,
    cycle_guard: String,
    role: String,
    transit_denom: u64,
    min_completed_num_x1000: u64,
    max_stranded_num_x1000: u64,
    locked_end_req: String,
    cons_fifo_viol_req: u64,
}

fn parse_design(path: &Path) -> Result<Vec<Arm>> {
    let text = fs::read_to_string(path).map_err(|e| format!("read design: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty design.tsv")?;
    require(
        header == "arm\tgrid\tstep_s\ttransit_row\ts65_197_closure\tcycle_guard\trole\ttransit_denom\tmin_completed_num_x1000\tmax_stranded_num_x1000\tlocked_end_req\tcons_fifo_viol_req",
        "unexpected design.tsv header",
    )?;
    let mut out = Vec::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 12, &format!("bad design row: {line}"))?;
        out.push(Arm {
            arm: cols[0].to_owned(),
            grid: cols[1].to_owned(),
            step_s: cols[2].parse::<f64>().map_err(|_| "bad step_s")?,
            transit_row: cols[3].to_owned(),
            closure: cols[4].to_owned(),
            cycle_guard: cols[5].to_owned(),
            role: cols[6].to_owned(),
            transit_denom: cols[7].parse::<u64>().map_err(|_| "bad transit_denom")?,
            min_completed_num_x1000: cols[8].parse::<u64>().map_err(|_| "bad min_completed")?,
            max_stranded_num_x1000: cols[9].parse::<u64>().map_err(|_| "bad max_stranded")?,
            locked_end_req: cols[10].to_owned(),
            cons_fifo_viol_req: cols[11].parse::<u64>().map_err(|_| "bad cons_fifo_viol_req")?,
        });
    }
    require(out.len() == 12, &format!("expected 12 arms, got {}", out.len()))?;
    Ok(out)
}

fn check_conservation_fifo(day: &Value) -> (u64, u64) {
    let mut cons_viol = 0u64;
    let mut fifo_viol = 0u64;
    if let Some(modes) = day["multimodal"]["by_mode"].as_object() {
        for (_name, m) in modes {
            if let (Some(req), Some(comp), Some(unfin), Some(unreach)) = (
                m["requested"].as_u64(),
                m["completed"].as_u64(),
                m["unfinished"].as_u64(),
                m["unreachable"].as_u64(),
            ) {
                if comp.saturating_add(unfin).saturating_add(unreach) != req {
                    cons_viol += 1;
                }
            }
        }
    }
    if let (Some(offered), Some(comp), Some(on_r), Some(pend)) = (
        day["vehicles"]["offered"].as_array(),
        day["vehicles"]["completed"].as_array(),
        day["vehicles"]["on_road"].as_u64(),
        day["vehicles"]["pending_entry"].as_u64(),
    ) {
        let sum_off: u64 = offered.iter().filter_map(Value::as_u64).sum();
        let sum_comp: u64 = comp.iter().filter_map(Value::as_u64).sum();
        if sum_comp.saturating_add(on_r).saturating_add(pend) != sum_off {
            cons_viol += 1;
        }
    } else {
        cons_viol += 1;
    }
    if let Some(v) = day["fifo_violations"].as_u64() {
        fifo_viol += v;
    }
    if let Some(v) = day["causal_event_audit"]["fifo_violations"].as_u64() {
        fifo_viol += v;
    }
    if let Some(v) = day["causal_event_audit"]["bus_road_exit_lag"]["negative_count"].as_u64() {
        if v > 0 {
            fifo_viol += v;
        }
    }
    (cons_viol, fifo_viol)
}

fn run_one(
    solver: &Path,
    prep: &Path,
    out_dir: &Path,
    arm: &Arm,
) -> Result<(ArmResult, Option<(String, Value)>)> {
    let dir = out_dir.join(format!("{}_{}", arm.arm, arm.grid));
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("locks.json");
    let drain_p = dir.join("drain.json");
    let want_drain = arm.arm == "mixed_closure" || arm.arm == "mixed_closure_legacy_off";
    let prefix = if arm.closure == "none" {
        "feeder_2160_noclosure"
    } else {
        "feeder_2160"
    };
    let man_p = prep.join(format!("{prefix}.{}.manifest.json", arm.grid));
    let mm_p = prep.join(format!("{prefix}.{}.mm.json", arm.grid));
    require(man_p.exists() && mm_p.exists(), &format!("missing prepared input for {prefix}.{}", arm.grid))?;

    let mut spec_label = BASE_SPEC.to_owned();
    if arm.transit_row != "off" {
        spec_label.push_str(&format!(";transit_row={}", arm.transit_row));
    }
    if arm.cycle_guard == "off" {
        spec_label.push_str(";cycle_guard=off");
    }
    let full_spec = format!("{spec_label};mm={}", mm_p.to_string_lossy());

    let solver_sha = file_sha(solver)?;
    let seal_p = dir.join("driver_seal.json");
    let digest_ts = [28800.0, 43200.0, 64800.0, 86400.0];
    let seal_in = [("manifest", man_p.as_path()), ("mm", mm_p.as_path())];
    let mut seal_out: Vec<(&str, &Path)> = vec![("day.json", &day_p), ("locks.json", &locks_p)];
    if want_drain {
        seal_out.push(("drain.json", &drain_p));
    }
    let exit_code = if verify_driver_seal(
        &seal_p,
        &solver_sha,
        &seal_in,
        &spec_label,
        1,
        86400.0,
        &digest_ts,
        &seal_out,
        Some(&day_p),
    )
    .is_ok()
    {
        0i32
    } else {
        for p in [&day_p, &locks_p, &drain_p, &seal_p] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
        let mut cmd = Command::new(solver);
        cmd.arg("--threads=1");
        if want_drain {
            cmd.arg("--drain-to").arg(DRAIN_END_S).arg(&drain_p);
        }
        cmd.arg(&man_p)
            .arg(HORIZON_S)
            .arg(&day_p)
            .arg(DIGEST_TIMES)
            .arg(&full_spec)
            .env("RAYON_NUM_THREADS", "1")
            .env("METROFLOW_QIM_QUEUE_CERT", &locks_p);
        let status = cmd.output().map_err(|e| format!("spawn solver {}/{}: {e}", arm.arm, arm.grid))?;
        fs::write(dir.join("stdout.log"), &status.stdout).ok();
        fs::write(dir.join("stderr.log"), &status.stderr).ok();
        let rc = status.status.code().unwrap_or(-1);
        if rc == 0 {
            let _ = validate_day_receipt(&day_p, 86400.0, &digest_ts)?;
            write_driver_seal(
                &seal_p,
                &solver_sha,
                &seal_in,
                &spec_label,
                1,
                86400.0,
                &digest_ts,
                &seal_out,
                Some(&day_p),
            )?;
        }
        rc
    };
    require(exit_code == 0, &format!("solver failed {}/{} rc={exit_code}", arm.arm, arm.grid))?;

    let day = read_json(&day_p)?;
    let locks = read_json(&locks_p)?;
    require(day["step_s"].as_f64() == Some(arm.step_s), &format!("step_s mismatch {}/{}", arm.arm, arm.grid))?;
    let sha = day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|v| v["sha256"].as_str())
        .ok_or("missing final state_digest")?
        .to_owned();
    let locked_end = locks["locked_end"].as_u64().ok_or("missing locked_end")?;
    let tr = &day["multimodal"]["by_mode"]["transit"];
    let t_req = tr["requested"].as_u64().ok_or("missing transit.requested")?;
    let t_comp = tr["completed"].as_u64().ok_or("missing transit.completed")?;
    let t_str = tr["stranded"].as_u64().ok_or("missing transit.stranded")?;
    let t_mean = tr["door_to_door_s"]["mean"].as_f64().unwrap_or(f64::NAN);
    let t_p95 = tr["door_to_door_s"]["p95"].as_f64().unwrap_or(f64::NAN);
    let t_max_wait = tr["wait_incl_unfinished_s"]["max"].as_f64().unwrap_or(f64::NAN);
    let veh_comp: u64 = day["vehicles"]["completed"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).sum())
        .unwrap_or(0);
    let on_road_end = day["vehicles"]["on_road"].as_u64().unwrap_or(0);
    let pending_end = day["vehicles"]["pending_entry"].as_u64().unwrap_or(0);
    let cg_holds = day["cycle_guard"]["holds"].as_u64().unwrap_or(0);
    let cg_max_hold_s = day["cycle_guard"]["max_hold_s"].as_f64().unwrap_or(0.0);
    let wall_s = day["wall_s"].as_f64().unwrap_or(0.0);
    let peak_rss = day["peak_rss_bytes"].as_u64().unwrap_or(0);
    let (cons_viol, fifo_viol) = check_conservation_fifo(&day);

    let locked_ok = if arm.locked_end_req == ">0" {
        locked_end > 0
    } else {
        locked_end == arm.locked_end_req.parse::<u64>().map_err(|_| "bad locked_end_req")?
    };
    let rate_ok = t_req == arm.transit_denom
        && t_comp.saturating_mul(1000) >= arm.min_completed_num_x1000
        && t_str.saturating_mul(1000) <= arm.max_stranded_num_x1000;
    let viol_ok = cons_viol.saturating_add(fifo_viol) <= arm.cons_fifo_viol_req;
    let status = if locked_ok && rate_ok && viol_ok { "PASS" } else { "FAIL" }.to_owned();

    let drain_val = if want_drain {
        let mut d = read_json(&drain_p)?;
        d["arm"] = json!(arm.arm);
        d["grid"] = json!(arm.grid);
        d["cycle_guard"] = json!(arm.cycle_guard);
        d["role"] = json!(arm.role);
        d["day_86400_sha256"] = json!(sha);
        d["locked_end_86400"] = json!(locked_end);
        Some((format!("{}_{}", arm.arm, arm.grid), d))
    } else {
        None
    };

    eprintln!(
        "C08 {}/{} [{}] wall={wall_s:.1}s rss={}MiB locked={locked_end} transit={t_comp}/{t_req} stranded={t_str} holds={cg_holds} cons_v={cons_viol} fifo_v={fifo_viol}",
        arm.arm, arm.grid, status, peak_rss / (1024 * 1024)
    );

    Ok((
        ArmResult {
            arm: arm.clone(),
            spec_label,
            exit_code,
            status,
            sha,
            veh_comp,
            on_road_end,
            pending_end,
            locked_end,
            t_req,
            t_comp,
            t_str,
            t_mean,
            t_p95,
            t_max_wait,
            cg_holds,
            cg_max_hold_s,
            cons_viol,
            fifo_viol,
            wall_s,
            peak_rss,
        },
        drain_val,
    ))
}

#[derive(Clone, Debug)]
struct ArmResult {
    arm: Arm,
    spec_label: String,
    exit_code: i32,
    status: String,
    sha: String,
    veh_comp: u64,
    on_road_end: u64,
    pending_end: u64,
    locked_end: u64,
    t_req: u64,
    t_comp: u64,
    t_str: u64,
    t_mean: f64,
    t_p95: f64,
    t_max_wait: f64,
    cg_holds: u64,
    cg_max_hold_s: f64,
    cons_viol: u64,
    fifo_viol: u64,
    wall_s: f64,
    peak_rss: u64,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    require(args.len() == 7 || args.len() == 8, "usage: metroflow-q14-service-matrix SOLVER_BIN PREPARED_DIR OUT_DIR DESIGN_TSV SERVICE_TSV DRAIN_JSON [JOBS]")?;
    let solver = PathBuf::from(&args[1]);
    let prep = PathBuf::from(&args[2]);
    let out_dir = PathBuf::from(&args[3]);
    let design_p = PathBuf::from(&args[4]);
    let service_tsv = PathBuf::from(&args[5]);
    let drain_json = PathBuf::from(&args[6]);
    let jobs: usize = args.get(7).map_or(Ok(4), |s| s.parse::<usize>()).map_err(|_| "bad JOBS")?;
    require((1..=8).contains(&jobs), "JOBS must be 1..=8")?;
    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir out: {e}"))?;

    let arms = parse_design(&design_p)?;
    let queue = Arc::new(Mutex::new(arms.into_iter().enumerate().collect::<Vec<_>>()));
    let results = Arc::new(Mutex::new(Vec::<(usize, ArmResult)>::new()));
    let drains = Arc::new(Mutex::new(BTreeMap::<String, Value>::new()));
    let first_err = Arc::new(Mutex::new(None::<String>));

    std::thread::scope(|s| {
        for _ in 0..jobs {
            let queue = Arc::clone(&queue);
            let results = Arc::clone(&results);
            let drains = Arc::clone(&drains);
            let first_err = Arc::clone(&first_err);
            let solver = &solver;
            let prep = &prep;
            let out_dir = &out_dir;
            s.spawn(move || loop {
                if first_err.lock().unwrap().is_some() {
                    break;
                }
                let next = queue.lock().unwrap().pop();
                let Some((idx, arm)) = next else { break };
                match run_one(solver, prep, out_dir, &arm) {
                    Ok((res, dr)) => {
                        results.lock().unwrap().push((idx, res));
                        if let Some((k, v)) = dr {
                            drains.lock().unwrap().insert(k, v);
                        }
                    }
                    Err(e) => {
                        let mut g = first_err.lock().unwrap();
                        if g.is_none() {
                            *g = Some(e);
                        }
                        break;
                    }
                }
            });
        }
    });

    if let Some(err) = first_err.lock().unwrap().take() {
        return Err(err);
    }
    let mut rows = results.lock().unwrap().clone();
    rows.sort_by_key(|(idx, _)| *idx);
    let mut by_key: BTreeMap<(String, String), &ArmResult> = BTreeMap::new();
    for (_, r) in &rows {
        by_key.insert((r.arm.arm.clone(), r.arm.grid.clone()), r);
    }

    let mut tsv = String::from(
        "arm\tgrid\tstep_s\ttransit_row\ts65_197_closure\tcycle_guard\trole\trun_spec\texit_code\tstatus\tstate_digest\tvehicles_completed\ton_road_end\tpending_end\tlocked_end\ttransit_requested\ttransit_completed\ttransit_stranded\ttransit_mean_s\ttransit_p95_s\ttransit_max_wait_s\tcg_holds\tcg_max_hold_s\tcons_viol\tfifo_viol\twall_s\tpeak_rss_bytes\tgrid_diff_completed\n",
    );
    let mut all_ok = true;
    for (_, r) in &rows {
        let other_grid = if r.arm.grid == "coarse" { "fine" } else { "coarse" };
        let diff = by_key
            .get(&(r.arm.arm.clone(), other_grid.to_owned()))
            .map_or(0i64, |o| r.t_comp as i64 - o.t_comp as i64);
        if r.status != "PASS" {
            all_ok = false;
        }
        tsv.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{}\t{:.6}\t{}\t{}\t{:.6}\t{}\t{}\n",
            r.arm.arm, r.arm.grid, r.arm.step_s, r.arm.transit_row, r.arm.closure,
            r.arm.cycle_guard, r.arm.role, r.spec_label, r.exit_code, r.status, r.sha,
            r.veh_comp, r.on_road_end, r.pending_end, r.locked_end,
            r.t_req, r.t_comp, r.t_str, r.t_mean, r.t_p95, r.t_max_wait,
            r.cg_holds, r.cg_max_hold_s, r.cons_viol, r.fifo_viol,
            r.wall_s, r.peak_rss, diff,
        ));
    }
    if let Some(p) = service_tsv.parent() {
        fs::create_dir_all(p).map_err(|e| format!("mkdir service_tsv parent: {e}"))?;
    }
    fs::write(&service_tsv, &tsv).map_err(|e| format!("write service.tsv: {e}"))?;

    let drains_map = drains.lock().unwrap().clone();
    let mut drain_ok = true;
    for key in ["mixed_closure_coarse", "mixed_closure_fine"] {
        let d = drains_map.get(key).ok_or_else(|| format!("missing drain key {key}"))?;
        if d["permanently_blocked"].as_u64() != Some(0)
            || d["physical_cycles_at_drain_end"].as_u64() != Some(0)
            || d["conservation_ok"].as_bool() != Some(true)
            || d["qim_check_ok"].as_bool() != Some(true)
        {
            drain_ok = false;
        }
    }
    for key in ["mixed_closure_legacy_off_coarse", "mixed_closure_legacy_off_fine"] {
        let d = drains_map.get(key).ok_or_else(|| format!("missing drain control key {key}"))?;
        if d["permanently_blocked"].as_u64().unwrap_or(0) == 0
            || d["physical_cycles_at_drain_end"].as_u64().unwrap_or(0) == 0
        {
            drain_ok = false;
        }
    }
    let drain_doc = json!({
        "schema": "metroflow_q14_c08_drain_summary_v1",
        "frozen_at_s": 86400.0,
        "drain_end_s": 108000.0,
        "all_repaired_drained_cleanly": drain_ok,
        "arms": drains_map,
    });
    if let Some(p) = drain_json.parent() {
        fs::create_dir_all(p).map_err(|e| format!("mkdir drain_json parent: {e}"))?;
    }
    fs::write(&drain_json, serde_json::to_vec_pretty(&drain_doc).map_err(|e| e.to_string())?)
        .map_err(|e| format!("write drain.json: {e}"))?;

    require(all_ok, "one or more C08 service.tsv arms FAILED")?;
    require(drain_ok, "one or more C08 drain.json checks FAILED")?;
    eprintln!("C08 ALL 12 ARMS + 4 DRAINS PASSED");
    Ok(())
}
