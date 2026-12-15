//! Native Rust LUTI fine-grid (1.25 s vs 0.625 s) multi-epoch coupling & state-replay audit.
//!
//! Runs `river_weekday_s17` (scenarios/v1/release_matrix.json, adapter="full", rule="A",
//! increment=2000, SLOW=7d) for 3 epochs (X_0 -> X_1 -> X_2 -> X_3) across:
//!   - 2 service policies: `fixed_base` ("arterial-base") vs `prior_denied` ("prior:denied")
//!   - 2 fine grids: `1.25 s` vs `0.625 s`
//! under `kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors`
//! (--threads=1, METROFLOW_QIM_EVENT_FAST unset), plus shadow common-X_n 0.625 s days whenever
//! stocks/services diverge across grids, plus fresh-directory Epoch-1 save/restore/replay check.
use _metroflow_rust::{
    frozen_city::{Case, Matrix},
    qim_luti::{init_with_step, judge, plan_for, step_with_step, Config, State},
    qim_mm_prepare::{prepare_lineage, Service},
    transit_plan::{chain_stats, mean_headway, select, service_id},
    v1_prepare_city::prepare_snapshot,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const SOLVER: &str = "metroflow-qim-run";
const SPEC_BASE: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
const ENV_FAST: &str = "METROFLOW_QIM_EVENT_FAST";
const HORIZON: f64 = 86400.0;
const HARD_WALL_S: f64 = 7200.0;
const HARD_MEM_BYTES: u64 = 8 << 30;
const INCREMENT: u64 = 2000;
const EPOCHS: u32 = 3;

fn require(cond: bool, msg: &str) -> R<()> {
    if !cond {
        return Err(msg.to_owned().into());
    }
    Ok(())
}

fn path_str(p: &Path) -> R<String> {
    Ok(p.to_str().ok_or("non-UTF8 path")?.to_owned())
}

fn file_sha(p: &Path) -> R<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

fn read_json(p: &Path) -> R<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}

fn write_json(p: &Path, v: &Value) -> R<()> {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(p, serde_json::to_vec_pretty(v)?)?;
    Ok(())
}

fn write_json_compact(p: &Path, v: &Value) -> R<()> {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(p, serde_json::to_vec(v)?)?;
    Ok(())
}

fn as_int(v: &Value, lbl: &str) -> R<u64> {
    if let Some(u) = v.as_u64() {
        return Ok(u);
    }
    let f = v.as_f64().ok_or_else(|| format!("missing {lbl}"))?;
    require(f.is_finite() && f >= 0.0 && f.fract() == 0.0, lbl)?;
    Ok(f as u64)
}

fn state_digests_4(day: &Value) -> R<Vec<String>> {
    let arr = day["state_digests"].as_array().ok_or("state_digests")?;
    require(arr.len() == 4, "expected 4 state_digests")?;
    let mut out = Vec::with_capacity(4);
    for (v, t) in arr.iter().zip([28800.0, 43200.0, 64800.0, 86400.0]) {
        let s = v["sha256"].as_str().ok_or("digest sha256")?;
        require(v["time_s"].as_f64() == Some(t) && s.len() == 64, "bad state digest")?;
        out.push(s.to_owned());
    }
    Ok(out)
}

fn run_transport_day(
    bins: &Path,
    manifest_p: &Path,
    mm_p: &Path,
    run_dir: &Path,
    step_s: f64,
    label: &str,
) -> R<Value> {
    require(
        std::env::var_os(ENV_FAST).is_none(),
        "METROFLOW_QIM_EVENT_FAST must be unset",
    )?;
    let exe = bins.join(SOLVER);
    let exe_sha = file_sha(&exe)?;
    let man_sha = file_sha(manifest_p)?;
    let mm_sha = file_sha(mm_p)?;
    let day_p = run_dir.join("day.json");
    let acc_p = run_dir.join("access.json");
    let sum_p = run_dir.join("summary.json");
    if sum_p.exists() && day_p.exists() && acc_p.exists() {
        let s = read_json(&sum_p)?;
        if s["executable_sha256"] == exe_sha
            && s["manifest_sha256"] == man_sha
            && s["mm_sha256"] == mm_sha
            && s["step_s"] == step_s
        {
            eprintln!("LUTI skip cached {label}");
            return Ok(s);
        }
    }
    fs::create_dir_all(run_dir)?;
    let rusage_p = run_dir.join("day.rusage");
    let stdout_p = run_dir.join("day.stdout");
    let stderr_p = run_dir.join("day.stderr");
    let spec = format!("{SPEC_BASE};mm={}", path_str(mm_p)?);

    let t0 = Instant::now();
    let status = Command::new("/usr/bin/time")
        .args(["-f", "%U %S %M", "-o"])
        .arg(&rusage_p)
        .arg("/usr/bin/timeout")
        .args([
            "--kill-after=10s",
            "7200",
            "/usr/bin/prlimit",
            &format!("--as={HARD_MEM_BYTES}"),
            "--",
        ])
        .arg(&exe)
        .args([
            "--threads=1",
            &path_str(manifest_p)?,
            "86400",
            &path_str(&day_p)?,
            "28800,43200,64800,86400",
            &spec,
        ])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("RAYON_NUM_THREADS", "1")
        .env("METROFLOW_QIM_ACCESS_OUT", &acc_p)
        .env("METROFLOW_QIM_CHOICE_OBSERVE", "1")
        .env("METROFLOW_QIM_DEST_OBSERVE", "1")
        .stdout(Stdio::from(File::create(&stdout_p)?))
        .stderr(Stdio::from(File::create(&stderr_p)?))
        .status()?;
    let wall = t0.elapsed().as_secs_f64();
    let rusage_txt = fs::read_to_string(&rusage_p).unwrap_or_default();
    let rusage_rss = rusage_txt
        .split_whitespace()
        .last()
        .and_then(|x| x.parse::<u64>().ok())
        .unwrap_or(0)
        .saturating_mul(1024);
    require(
        status.success(),
        &format!(
            "LUTI day failed ({label}): {}",
            fs::read_to_string(&stderr_p).unwrap_or_default()
        ),
    )?;
    let day = read_json(&day_p)?;
    let digests = state_digests_4(&day)?;
    let day_rss = day["peak_rss_bytes"].as_u64().unwrap_or(0).max(rusage_rss);
    require(
        day["step_s"].as_f64() == Some(step_s)
            && day["time_s"].as_f64() == Some(HORIZON)
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day.get("event_work").is_none()
            && wall <= HARD_WALL_S
            && day_rss <= HARD_MEM_BYTES,
        &format!("LUTI day contract failed ({label})"),
    )?;
    let summary = json!({
        "label": label,
        "step_s": step_s,
        "wall_s": wall,
        "peak_rss_bytes": day_rss,
        "executable_sha256": exe_sha,
        "manifest_sha256": man_sha,
        "mm_sha256": mm_sha,
        "day_sha256": file_sha(&day_p)?,
        "access_sha256": file_sha(&acc_p)?,
        "state_sha256": digests,
    });
    write_json(&sum_p, &summary)?;
    eprintln!("LUTI {label} wall={wall:.2}s rss={day_rss} OK");
    Ok(summary)
}

fn advance_epoch(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    arm_dir: &Path,
    n: u32,
    step_s: f64,
    day_p: &Path,
    acc_p: &Path,
) -> R<(State, Value)> {
    let state: State = serde_json::from_value(read_json(&arm_dir.join(format!("state_{n}.json")))?)?;
    require(state.epoch == n, "state epoch mismatch")?;
    let snapshot = read_json(&arm_dir.join(format!("snapshot_{n}.json")))?;
    let access = read_json(acc_p)?;
    let (mut next, snap, manifest, mut summary) =
        step_with_step(matrix, case, &state, snapshot, &access, step_s)
            .map_err(|e| format!("step_with_step: {e}"))?;

    let service = match state.config.service.strip_prefix("prior:") {
        Some(rule) => {
            let report = read_json(day_p)?;
            require(
                report["run_spec"] == access["binding"]["run_spec"]
                    && report["time_s"].as_f64() == Some(HORIZON)
                    && (!state.mm_identity.is_empty()
                        && report["multimodal"]["input_identity"].as_str()
                            == Some(state.mm_identity.as_str())),
                "prior plan: day report binding mismatch",
            )?;
            let mm_n = read_json(&arm_dir.join(format!("mm_{n}.json")))?;
            let periods: Vec<(f64, f64, f64)> =
                serde_json::from_value(mm_n["service"]["design"]["periods"].clone())?;
            let stats = chain_stats(&report).map_err(|e| e.to_string())?;
            let (chains, rec) =
                select(rule, &stats, mean_headway(&periods)).map_err(|e| e.to_string())?;
            summary["transit_plan"] = rec;
            service_id(&chains)
        }
        None => state.config.service.clone(),
    };
    summary["next_service"] = json!(service);
    next.services.push(service.clone());
    if let Some(last) = next.chain.last_mut() {
        *last = summary.clone();
    }
    let base = read_json(&arm_dir.join("manifest_0.json"))?;
    let chain = json!({"chain": next.chain});
    let mm = prepare_lineage(
        root,
        matrix,
        case,
        &manifest,
        Service::parse(&service).map_err(|e| e.to_string())?,
        state.config.bridge_urban,
        Some((&chain, &base)),
    )
    .map_err(|e| format!("prepare_lineage: {e}"))?;
    let m = n + 1;
    next.mm_identity = mm["identity"].as_str().unwrap_or("").into();
    summary["mm_identity"] = mm["identity"].clone();

    write_json_compact(&arm_dir.join(format!("snapshot_{m}.json")), &snap)?;
    write_json_compact(&arm_dir.join(format!("manifest_{m}.json")), &manifest)?;
    write_json_compact(&arm_dir.join(format!("mm_{m}.json")), &mm)?;
    write_json(&arm_dir.join(format!("summary_{m}.json")), &summary)?;
    write_json(&arm_dir.join(format!("state_{m}.json")), &serde_json::to_value(&next)?)?;
    Ok((next, summary))
}

fn init_arm(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    arm_dir: &Path,
    service: &str,
    step_s: f64,
) -> R<State> {
    let st_p = arm_dir.join("state_0.json");
    if st_p.exists() && arm_dir.join("manifest_0.json").exists() && arm_dir.join("mm_0.json").exists() {
        return Ok(serde_json::from_value(read_json(&st_p)?)?);
    }
    fs::create_dir_all(arm_dir)?;
    let cfg = Config {
        case: case.id.clone(),
        adapter: "full".into(),
        rule: "A".into(),
        fixed_placements: BTreeMap::new(),
        increment: INCREMENT,
        service: service.into(),
        bridge_urban: false,
        tie_z: 1.0,
        road_patch: None,
    };
    let (mut state, snapshot, manifest) =
        init_with_step(root, matrix, case, cfg.clone(), step_s).map_err(|e| e.to_string())?;
    let mm = prepare_lineage(
        root,
        matrix,
        case,
        &manifest,
        Service::parse(&state.service()).map_err(|e| e.to_string())?,
        cfg.bridge_urban,
        None,
    )
    .map_err(|e| e.to_string())?;
    state.mm_identity = mm["identity"].as_str().unwrap_or("").into();
    write_json_compact(&arm_dir.join("snapshot_0.json"), &snapshot)?;
    write_json_compact(&arm_dir.join("manifest_0.json"), &manifest)?;
    write_json_compact(&arm_dir.join("mm_0.json"), &mm)?;
    write_json(&st_p, &serde_json::to_value(&state)?)?;
    Ok(state)
}

fn compare_common_xn(
    state_125: &State,
    acc_125: &Value,
    state_0625_common: &State,
    acc_0625_common: &Value,
) -> R<Value> {
    let (j1, _, _) = judge(state_125, acc_125).map_err(|e| e.to_string())?;
    let (j2, _, _) = judge(state_0625_common, acc_0625_common).map_err(|e| e.to_string())?;
    let (p1, _) = plan_for(state_125, acc_125, "A").map_err(|e| e.to_string())?;
    let (p2, _) = plan_for(state_0625_common, acc_0625_common, "A").map_err(|e| e.to_string())?;
    require(j1.len() == j2.len(), "judgement block count mismatch")?;

    let mut elig_both = Vec::new();
    let mut elig_flips = 0usize;
    let mut diffs = Vec::new();
    for (a, b) in j1.iter().zip(&j2) {
        require(a.block == b.block, "block order mismatch")?;
        if a.eligible != b.eligible {
            elig_flips += 1;
        }
        if a.eligible && b.eligible {
            let d = (a.score - b.score).abs();
            diffs.push(d);
            elig_both.push((a.block.clone(), a.score, b.score, d));
        }
    }
    diffs.sort_by(f64::total_cmp);
    let eps_max = diffs.last().copied().unwrap_or(0.0);
    let eps_med = if diffs.is_empty() {
        0.0
    } else {
        diffs[diffs.len() / 2]
    };
    let eps_p95 = if diffs.is_empty() {
        0.0
    } else {
        diffs[((diffs.len() - 1) * 95) / 100]
    };

    let band = 2.0 * eps_max;
    let mut total_pairs = 0u64;
    let mut outer_pairs = 0u64;
    let mut outer_inversions = 0u64;
    let mut inner_pairs = 0u64;
    let mut inner_inversions = 0u64;
    for i in 0..elig_both.len() {
        for j in (i + 1)..elig_both.len() {
            total_pairs += 1;
            let gap_125 = elig_both[i].1 - elig_both[j].1;
            let gap_0625 = elig_both[i].2 - elig_both[j].2;
            let inv = (gap_125 > 0.0 && gap_0625 < 0.0) || (gap_125 < 0.0 && gap_0625 > 0.0);
            if gap_125.abs() > band {
                outer_pairs += 1;
                if inv {
                    outer_inversions += 1;
                }
            } else {
                inner_pairs += 1;
                if inv {
                    inner_inversions += 1;
                }
            }
        }
    }
    require(
        outer_inversions == 0,
        &format!("triangle-inequality rank violation: outer_inversions={outer_inversions}"),
    )?;

    let proj1: BTreeSet<usize> = p1.projects.iter().map(|x| x.0).collect();
    let proj2: BTreeSet<usize> = p2.projects.iter().map(|x| x.0).collect();
    let proj_shared = proj1.intersection(&proj2).count();
    let l1_res: u64 = p1
        .placed
        .iter()
        .zip(&p2.placed)
        .map(|(x, y)| x.abs_diff(*y))
        .sum::<u64>()
        + p1.pending.abs_diff(p2.pending);

    Ok(json!({
        "common_city_identity": state_125.city_identity,
        "eligible_both_blocks": elig_both.len(),
        "eligibility_flips": elig_flips,
        "eps_max": eps_max,
        "eps_p95": eps_p95,
        "eps_median": eps_med,
        "two_eps_max": band,
        "total_candidate_pairs": total_pairs,
        "outer_band_pairs": outer_pairs,
        "outer_band_inversions": outer_inversions,
        "triangle_inequality_certified": outer_inversions == 0,
        "inner_band_pairs": inner_pairs,
        "inner_band_inversions": inner_inversions,
        "rule_a_projects_125": proj1.len(),
        "rule_a_projects_0625": proj2.len(),
        "rule_a_projects_overlap": proj_shared,
        "rule_a_residents_moved_half_l1": l1_res as f64 / 2.0,
    }))
}

fn main() -> R<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (bins_p, work_p, out_root) = match args.as_slice() {
        [b, w, o] => (PathBuf::from(b), PathBuf::from(w), PathBuf::from(o)),
        _ => return Err("usage: metroflow-luti-fine BIN_DIR WORK_DIR OUT_ROOT".into()),
    };
    require(
        std::env::var_os(ENV_FAST).is_none(),
        "unset METROFLOW_QIM_EVENT_FAST before LUTI runs",
    )?;
    let root = std::env::current_dir()?;
    let bins = fs::canonicalize(&bins_p)?;
    fs::create_dir_all(&work_p)?;
    let work = fs::canonicalize(&work_p)?;

    let (matrix, _) = Matrix::load(&root.join("scenarios/v1/release_matrix.json"))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "river_weekday_s17")
        .ok_or("missing river_weekday_s17")?
        .clone();

    let arms: [(&str, &str, &str, f64); 4] = [
        ("fixed_base", "arterial-base", "coarse", 1.25),
        ("fixed_base", "arterial-base", "fine", 0.625),
        ("prior_denied", "prior:denied", "coarse", 1.25),
        ("prior_denied", "prior:denied", "fine", 0.625),
    ];

    // Initialize epoch 0 for all 4 arms and verify common X_0 city_identity & schedule_identity.
    let mut init_states = Vec::new();
    for (pol, svc, grid, step_s) in arms {
        let dir = work.join(format!("{pol}_{grid}"));
        let st = init_arm(&root, &matrix, &case, &dir, svc, step_s)?;
        init_states.push((pol, grid, step_s, st));
    }
    for w in init_states.windows(2) {
        require(
            w[0].3.city_identity == w[1].3.city_identity,
            "epoch 0 city_identity diverged across arms",
        )?;
    }

    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
    let mut total_transport_runs = 0u64;
    let mut ledger_rows = vec![
        "policy,grid,step_s,epoch,service,city_identity,residents_total,placed_epoch,placed_cum,pending_cum,requested_cum,projects,eligible_blocks,veh_offered,veh_completed,veh_residual,transit_req,transit_comp,transit_unr,transit_unf,transit_residual,wall_s,peak_rss_bytes".to_string(),
    ];
    let mut arm_records: BTreeMap<(String, String, u32), Value> = BTreeMap::new();

    // Run 3 epochs (0 -> 1 -> 2 -> 3), 4 parallel 1-thread days per wave.
    for epoch in 0..EPOCHS {
        let wave_res: Vec<R<Value>> = pool.install(|| {
            arms.par_iter()
                .map(|&(pol, _svc, grid, step_s)| {
                    let arm_dir = work.join(format!("{pol}_{grid}"));
                    let run_dir = arm_dir.join(format!("day_{epoch}"));
                    let man_p = arm_dir.join(format!("manifest_{epoch}.json"));
                    let mm_p = arm_dir.join(format!("mm_{epoch}.json"));
                    run_transport_day(
                        &bins,
                        &man_p,
                        &mm_p,
                        &run_dir,
                        step_s,
                        &format!("{pol}/{grid}/e{epoch}"),
                    )
                })
                .collect()
        });
        let mut wave_sums = Vec::with_capacity(4);
        for r in wave_res {
            wave_sums.push(r?);
            total_transport_runs += 1;
        }

        for (idx, &(pol, _svc, grid, step_s)) in arms.iter().enumerate() {
            let arm_dir = work.join(format!("{pol}_{grid}"));
            let run_dir = arm_dir.join(format!("day_{epoch}"));
            let st_before: State =
                serde_json::from_value(read_json(&arm_dir.join(format!("state_{epoch}.json")))?)?;
            let day = read_json(&run_dir.join("day.json"))?;
            let (st_next, sum_next) = advance_epoch(
                &root,
                &matrix,
                &case,
                &arm_dir,
                epoch,
                step_s,
                &run_dir.join("day.json"),
                &run_dir.join("access.json"),
            )?;

            let v = &day["vehicles"];
            let v_off: u64 = v["offered"]
                .as_array()
                .ok_or("v offered")?
                .iter()
                .map(|x| as_int(x, "v_off"))
                .collect::<R<Vec<_>>>()?
                .into_iter()
                .sum();
            let v_ex = as_int(&day["road_totals"][1], "v_ex")?;
            let v_on = as_int(&v["on_road"], "v_on")?;
            let v_pend = as_int(&v["pending_entry"], "v_pend")?;
            let v_res = v_off as i64 - (v_ex + v_on + v_pend) as i64;
            require(v_res == 0, "LUTI day vehicle conservation failed")?;

            let tr = &day["multimodal"]["by_mode"]["transit"];
            let t_req = as_int(&tr["requested"], "t_req")?;
            let t_comp = as_int(&tr["completed"], "t_comp")?;
            let t_unr = as_int(&tr["unreachable"], "t_unr")?;
            let t_unf = as_int(&tr["unfinished"], "t_unf")?;
            let t_res = t_req as i64 - (t_comp + t_unr + t_unf) as i64;
            require(t_res == 0, "LUTI day transit conservation failed")?;

            let placed_cum: u64 = st_next.stocks.iter().map(|s| s.inmigrants).sum();
            let res_total: u64 = st_next.stocks.iter().map(|s| s.residents()).sum();
            let expected_req = (epoch as u64 + 1) * INCREMENT;
            require(
                placed_cum + st_next.pending == expected_req
                    && st_next.requested_inmigrants == expected_req,
                "LUTI in-migrant conservation failed",
            )?;

            let placed_ep = as_int(&sum_next["placed"], "placed_ep")?;
            let projects = as_int(&sum_next["projects"], "projects")?;
            let elig = as_int(&sum_next["eligible_blocks"], "eligible_blocks")?;
            let wall_s = wave_sums[idx]["wall_s"].as_f64().unwrap_or(0.0);
            let rss = wave_sums[idx]["peak_rss_bytes"].as_u64().unwrap_or(0);
            let svc_used = st_before.service();

            ledger_rows.push(format!(
                "{pol},{grid},{step_s},{epoch},{svc_used},{},{res_total},{placed_ep},{placed_cum},{},{expected_req},{projects},{elig},{v_off},{v_ex},{v_res},{t_req},{t_comp},{t_unr},{t_unf},{t_res},{wall_s:.3},{rss}",
                st_before.city_identity, st_next.pending
            ));
            arm_records.insert(
                (pol.into(), grid.into(), epoch),
                json!({
                    "service": svc_used,
                    "next_service": st_next.service(),
                    "city_identity_before": st_before.city_identity,
                    "city_identity_after": st_next.city_identity,
                    "placed_epoch": placed_ep,
                    "placed_cum": placed_cum,
                    "pending_cum": st_next.pending,
                    "requested_cum": expected_req,
                    "projects": projects,
                    "eligible_blocks": elig,
                    "wall_s": wall_s,
                    "peak_rss_bytes": rss,
                    "state_sha256": wave_sums[idx]["state_sha256"],
                    "vehicles": {"offered": v_off, "completed": v_ex, "residual": v_res},
                    "transit": {"requested": t_req, "completed": t_comp, "unreachable": t_unr, "unfinished": t_unf, "residual": t_res},
                }),
            );
        }
    }

    // Prepare & run shadow common-X_n 0.625 s days whenever evolved stocks or services differ for epochs 1..2.
    let mut shadow_jobs: Vec<(String, u32, PathBuf, PathBuf, PathBuf)> = Vec::new();
    for pol in ["fixed_base", "prior_denied"] {
        for epoch in 1..EPOCHS {
            let d125 = work.join(format!("{pol}_coarse"));
            let d0625 = work.join(format!("{pol}_fine"));
            let st125: State =
                serde_json::from_value(read_json(&d125.join(format!("state_{epoch}.json")))?)?;
            let st0625: State =
                serde_json::from_value(read_json(&d0625.join(format!("state_{epoch}.json")))?)?;
            if st125.city_identity != st0625.city_identity || st125.service() != st0625.service() {
                let sdir = work.join(format!("shadow_{pol}_e{epoch}_0625"));
                fs::create_dir_all(&sdir)?;
                let snap125 = read_json(&d125.join(format!("snapshot_{epoch}.json")))?;
                let (man_sh, _) = prepare_snapshot(snap125, &case, &matrix, 0.625)
                    .map_err(|e| format!("shadow prepare_snapshot: {e}"))?;
                let base0625 = read_json(&d0625.join("manifest_0.json"))?;
                let chain125 = json!({"chain": st125.chain});
                let mm_sh = prepare_lineage(
                    &root,
                    &matrix,
                    &case,
                    &man_sh,
                    Service::parse(&st125.service()).map_err(|e| e.to_string())?,
                    false,
                    Some((&chain125, &base0625)),
                )
                .map_err(|e| format!("shadow prepare_lineage: {e}"))?;
                let mut sh_state = st125.clone();
                sh_state.manifest_static_identity =
                    man_sh["static"]["identity"].as_str().unwrap_or("").into();
                sh_state.mm_identity = mm_sh["identity"].as_str().unwrap_or("").into();
                sh_state.run_spec.clear();
                let man_p = sdir.join("manifest.json");
                let mm_p = sdir.join("mm.json");
                write_json_compact(&man_p, &man_sh)?;
                write_json_compact(&mm_p, &mm_sh)?;
                write_json(&sdir.join("state.json"), &serde_json::to_value(&sh_state)?)?;
                shadow_jobs.push((pol.into(), epoch, man_p, mm_p, sdir));
            }
        }
    }
    if !shadow_jobs.is_empty() {
        let sh_res: Vec<R<Value>> = pool.install(|| {
            shadow_jobs
                .par_iter()
                .map(|(pol, epoch, man_p, mm_p, sdir)| {
                    run_transport_day(
                        &bins,
                        man_p,
                        mm_p,
                        &sdir.join("day"),
                        0.625,
                        &format!("shadow_{pol}/e{epoch}/0.625"),
                    )
                })
                .collect()
        });
        for r in sh_res {
            let _ = r?;
            total_transport_runs += 1;
        }
    }

    // Epoch-1 Save / Fresh-Directory Restore / Replay audit on prior_denied 1.25 s.
    let src_dir = work.join("prior_denied_coarse");
    let rep_dir = work.join("replay_epoch1_prior_denied_125");
    fs::create_dir_all(&rep_dir)?;
    for f in [
        "state_1.json",
        "snapshot_1.json",
        "manifest_0.json",
        "manifest_1.json",
        "mm_1.json",
    ] {
        fs::copy(src_dir.join(f), rep_dir.join(f))?;
    }
    let rep_sum = run_transport_day(
        &bins,
        &rep_dir.join("manifest_1.json"),
        &rep_dir.join("mm_1.json"),
        &rep_dir.join("day_1"),
        1.25,
        "replay/prior_denied/coarse/e1",
    )?;
    total_transport_runs += 1;
    let (rep_st2, _) = advance_epoch(
        &root,
        &matrix,
        &case,
        &rep_dir,
        1,
        1.25,
        &rep_dir.join("day_1/day.json"),
        &rep_dir.join("day_1/access.json"),
    )?;
    let orig_st2: State = serde_json::from_value(read_json(&src_dir.join("state_2.json"))?)?;
    let orig_day1_sum = read_json(&src_dir.join("day_1/summary.json"))?;
    let orig_snap2_sha = file_sha(&src_dir.join("snapshot_2.json"))?;
    let rep_snap2_sha = file_sha(&rep_dir.join("snapshot_2.json"))?;
    let replay_hashes_ok = orig_day1_sum["state_sha256"] == rep_sum["state_sha256"];
    let replay_state_ok = orig_st2.city_identity == rep_st2.city_identity
        && orig_st2.stocks == rep_st2.stocks
        && orig_st2.pending == rep_st2.pending
        && orig_st2.services == rep_st2.services
        && orig_st2.mm_identity == rep_st2.mm_identity
        && orig_snap2_sha == rep_snap2_sha;
    require(
        replay_hashes_ok && replay_state_ok,
        "LUTI Epoch-1 save/restore replay diverged",
    )?;

    // Build common-X_n rank-margin & evolved-X_n trajectory comparison JSON.
    let mut comparisons = json!({});
    for pol in ["fixed_base", "prior_denied"] {
        let mut by_ep = json!({});
        for epoch in 0..EPOCHS {
            let d125 = work.join(format!("{pol}_coarse"));
            let d0625 = work.join(format!("{pol}_fine"));
            let st125: State =
                serde_json::from_value(read_json(&d125.join(format!("state_{epoch}.json")))?)?;
            let st0625: State =
                serde_json::from_value(read_json(&d0625.join(format!("state_{epoch}.json")))?)?;
            let acc125 = read_json(&d125.join(format!("day_{epoch}/access.json")))?;
            let evolved_same_stock = st125.city_identity == st0625.city_identity
                && st125.service() == st0625.service();
            let (st_common_0625, acc_common_0625, used_shadow) = if evolved_same_stock {
                (
                    st0625.clone(),
                    read_json(&d0625.join(format!("day_{epoch}/access.json")))?,
                    false,
                )
            } else {
                let sdir = work.join(format!("shadow_{pol}_e{epoch}_0625"));
                (
                    serde_json::from_value(read_json(&sdir.join("state.json"))?)?,
                    read_json(&sdir.join("day/access.json"))?,
                    true,
                )
            };
            let common_cmp =
                compare_common_xn(&st125, &acc125, &st_common_0625, &acc_common_0625)?;

            // Evolved stock difference at start of epoch n (and after epoch n -> n+1).
            let st125_after: State = serde_json::from_value(read_json(
                &d125.join(format!("state_{}.json", epoch + 1)),
            )?)?;
            let st0625_after: State = serde_json::from_value(read_json(
                &d0625.join(format!("state_{}.json", epoch + 1)),
            )?)?;
            let evolved_l1_before: u64 = st125
                .stocks
                .iter()
                .zip(&st0625.stocks)
                .map(|(a, b)| a.residents().abs_diff(b.residents()))
                .sum();
            let evolved_l1_after: u64 = st125_after
                .stocks
                .iter()
                .zip(&st0625_after.stocks)
                .map(|(a, b)| a.residents().abs_diff(b.residents()))
                .sum();

            by_ep[format!("epoch_{epoch}")] = json!({
                "evolved_same_stock_and_service_at_start": evolved_same_stock,
                "shadow_common_xn_run_executed": used_shadow,
                "evolved_residents_half_l1_before": evolved_l1_before as f64 / 2.0,
                "evolved_residents_half_l1_after": evolved_l1_after as f64 / 2.0,
                "evolved_city_identity_match_after": st125_after.city_identity == st0625_after.city_identity,
                "evolved_service_125": st125.service(),
                "evolved_service_0625": st0625.service(),
                "common_xn_125_vs_0625": common_cmp,
            });
        }
        comparisons[pol] = by_ep;
    }

    let luti_out = out_root.join("LUTI");
    fs::create_dir_all(&luti_out)?;
    let csv_p = luti_out.join("epoch_ledger.csv");
    fs::write(&csv_p, (ledger_rows.join("\n") + "\n").as_bytes())?;
    let csv_sha = file_sha(&csv_p)?;

    let report = json!({
        "schema": "metroflow_q08_luti_fine_rank_margin_v1",
        "node": "LUTI",
        "scope": "Fine-grid (1.25 s vs 0.625 s) 3-epoch causal LUTI coupling on river_weekday_s17 (adapter=full, rule=A, increment=2000/epoch, SLOW=7d) under source=causal;clock=anchors (METROFLOW_QIM_EVENT_FAST unset, --threads=1), contrasting fixed arterial-base vs causal prior:denied transit updates, decomposing common-X_n discretization error from evolved-X_n stock divergence, and certifying Epoch-1 save/restore replay.",
        "case": "river_weekday_s17",
        "adapter": "full",
        "rule": "A",
        "increment_per_epoch": INCREMENT,
        "epochs": EPOCHS,
        "total_transport_runs_executed": total_transport_runs,
        "dag_run_budget_max": 36,
        "epoch_ledger_csv_sha256": csv_sha,
        "comparisons": comparisons,
        "epoch1_save_restore_replay": {
            "policy": "prior_denied",
            "step_s": 1.25,
            "state_sha256_bit_identical": replay_hashes_ok,
            "state2_and_snapshot2_bit_identical": replay_state_ok,
            "snapshot2_sha256": orig_snap2_sha,
            "replay_wall_s": rep_sum["wall_s"],
            "replay_peak_rss_bytes": rep_sum["peak_rss_bytes"],
        },
        "arm_epoch_records": arm_records.into_iter().map(|((p, g, e), v)| (format!("{p}_{g}_e{e}"), v)).collect::<serde_json::Map<String, Value>>(),
    });
    let report_str = serde_json::to_string_pretty(&report)? + "\n";
    require(!report_str.contains("/home/"), "rank_margin.json leaked /home/")?;
    fs::write(luti_out.join("rank_margin.json"), report_str)?;
    eprintln!(
        "LUTI COMPLETE OK: runs={total_transport_runs}<=36, replay bit-identical, epoch_ledger.csv sha={csv_sha}"
    );
    Ok(())
}
