//! Native Rust ROUTE node driver and 3-grid adaptive rerouting analyzer.
//!
//! Compares fixed-route (`GRID3`) against causal-anchor adaptive routing
//! (`adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7`)
//! under `enroute=off` (departure-only) and `enroute=on` (en-route) across
//! 1.25 s, 0.625 s, and 0.3125 s on the s65-197 [07:00, 10:00) closure.
//! Fixed-route event-fast elision (`METROFLOW_QIM_EVENT_FAST`) is strictly disabled.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, reseal, write, Harness},
    qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const OBS_CELLS: &str = "METROFLOW_QIM_TRIP_CELLS";
const ENV_FAST: &str = "METROFLOW_QIM_EVENT_FAST";
const HORIZON: f64 = 86400.0;
const D0: f64 = 63884.0;
const HARD_WALL_S: f64 = 7200.0;
const HARD_MEM_BYTES: u64 = 8 << 30;

const COARSE_MAN_PIN: &str = "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e";
const COARSE_MM_PIN: &str = "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff";
const FINE_MAN_PIN: &str = "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf";
const FINE_MM_PIN: &str = "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01";
const UFINE_MAN_PIN: &str = "f755abc4b061280ca59a9f548307a9411a168e497cc87cfa69ad67009a5c4c97";
const UFINE_MM_PIN: &str = "d318ed7ecb8784c60c6952f3c6e9075bd60acee788169ed6dae9eca44aeecf88";

const ADAPTIVE_COMMON: &str = ";source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7";

fn arm_spec_suffix(arm: &str) -> Result<String> {
    match arm {
        "enroute_off" => Ok(format!("{ADAPTIVE_COMMON};enroute=off")),
        "enroute_on" => Ok(format!("{ADAPTIVE_COMMON};enroute=on")),
        _ => Err(format!("unknown ROUTE arm {arm}")),
    }
}

fn grid_step(grid: &str) -> Result<f64> {
    match grid {
        "coarse" => Ok(1.25),
        "fine" => Ok(0.625),
        "ufine" => Ok(0.3125),
        _ => Err(format!("unknown grid {grid}")),
    }
}

fn prepare_grid_inputs(input_root: &Path, work_dir: &Path) -> Result<[(String, PathBuf, PathBuf); 3]> {
    let c_man = input_root.join("connected/closure0.manifest.sparse.json");
    let c_mm = input_root.join("connected/closure0.mm.json");
    let f_man = input_root.join("fine-standard/closure0.manifest.sparse.json");
    let f_mm = input_root.join("fine-standard/closure0.mm.json");
    require(
        file_sha(&c_man)? == COARSE_MAN_PIN
            && file_sha(&c_mm)? == COARSE_MM_PIN
            && file_sha(&f_man)? == FINE_MAN_PIN
            && file_sha(&f_mm)? == FINE_MM_PIN,
        "frozen 1.25/0.625 inputs SHA mismatch",
    )?;
    let udir = work_dir.join("inputs/ufine");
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
        "derived 0.3125 inputs SHA mismatch vs GRID3 pin",
    )?;
    Ok([
        ("coarse".into(), c_man, c_mm),
        ("fine".into(), f_man, f_mm),
        ("ufine".into(), u_man, u_mm),
    ])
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
    arm: &str,
    grid: &str,
    man: &Path,
    mm: &Path,
    work_dir: &Path,
) -> Result<()> {
    let step = grid_step(grid)?;
    let dir = work_dir.join(arm).join(grid);
    let summary_p = dir.join("summary.json");
    if summary_p.exists() {
        let s = read_json(&summary_p)?;
        require(
            s["arm"] == arm && s["grid"] == grid && s["step_s"] == step,
            "cached ROUTE summary mismatch",
        )?;
        eprintln!("ROUTE skip already-completed {arm}/{grid}");
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let trips_p = dir.join("trips.csv");
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        arm_spec_suffix(arm)?,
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
    let extras = vec![
        (OBS_CERT, path(&locks_p)?),
        (OBS_TRIP, path(&trips_p)?),
        (OBS_CELLS, "3116,3117".into()),
    ];
    let wall = h.launch_recorded(SOLVER, &args, &dir.join("day"), None, false, &extras)?;
    let day = read_json(&day_p)?;
    let locks = read_json(&locks_p)?;
    let hashes = state_hashes(&day)?;
    let rss = day["peak_rss_bytes"].as_u64().ok_or("peak_rss_bytes")?;
    require(
        day["step_s"] == step
            && day["time_s"] == HORIZON
            && day["threads"] == 1
            && day["python_runtime_dependency"] == "none"
            && day.get("event_work").is_none()
            && wall <= HARD_WALL_S
            && rss <= HARD_MEM_BYTES
            && locks["samples"].as_array().is_some_and(|a| a.len() == 288),
        &format!("ROUTE {arm}/{grid}: receipt or resource contract failed"),
    )?;
    write(
        &summary_p,
        &json!({
            "arm": arm,
            "grid": grid,
            "step_s": step,
            "wall_s": wall,
            "peak_rss_bytes": rss,
            "executable_sha256": day["executable_sha256"],
            "manifest_sha256": file_sha(man)?,
            "mm_sha256": file_sha(mm)?,
            "run_spec": day["run_spec"],
            "model_identity": day["model_identity"],
            "state_sha256": hashes,
            "day_sha256": file_sha(&day_p)?,
            "locks_sha256": file_sha(&locks_p)?,
            "trips_sha256": file_sha(&trips_p)?,
        }),
    )?;
    eprintln!(
        "ROUTE {arm}/{grid} wall={wall:.2}s rss={rss} locked_end={} OK",
        locks["locked_end"]
    );
    Ok(())
}

#[derive(Clone, Debug)]
struct CarTrip {
    id: usize,
    leg: usize,
    orig_tag: usize,
    first: usize,
    last: usize,
    dep_switch: usize,
    enroute_switches: usize,
    release: f64,
    offer: f64,
    complete: f64,
    orig_mask: usize,
    final_mask: usize,
    orig_free_s: f64,
}

impl CarTrip {
    fn censored(&self) -> bool {
        self.complete.is_nan() || self.complete > HORIZON
    }
    fn cost(&self) -> f64 {
        (if self.censored() { HORIZON } else { self.complete }) - self.release
    }
    fn peak_exposed(&self) -> bool {
        (25200.0..36000.0).contains(&self.release) && self.orig_mask != 0
    }
}

fn load_outward_cars(csv_path: &Path) -> Result<Vec<CarTrip>> {
    let f = File::open(csv_path).map_err(|e| format!("{}: {e}", csv_path.display()))?;
    let mut lines = BufReader::new(f).lines();
    let header = lines
        .next()
        .ok_or("empty trips.csv")?
        .map_err(|e| e.to_string())?;
    require(header.starts_with("id,mode,leg,"), "unexpected trips.csv header")?;
    let mut out = Vec::with_capacity(28613);
    for (idx, row) in lines.take(28613).enumerate() {
        let line = row.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let p: Vec<&str> = line.split(',').collect();
        require(p.len() == 18, "trips.csv column count")?;
        let id: usize = p[0].parse().map_err(|_| "id")?;
        let mode: usize = p[1].parse().map_err(|_| "mode")?;
        let leg: usize = p[2].parse().map_err(|_| "leg")?;
        require(id == idx && mode == 0, &format!("expected outward car row {idx}, got id={id} mode={mode}"))?;
        let orig_tag: usize = p[3].parse().map_err(|_| "orig_tag")?;
        let first: usize = p[5].parse().map_err(|_| "first")?;
        let last: usize = p[6].parse().map_err(|_| "last")?;
        let dep_switch: usize = p[7].parse().map_err(|_| "dep")?;
        let enroute_switches: usize = p[8].parse().map_err(|_| "enroute")?;
        let release: f64 = p[9].parse().map_err(|_| "release")?;
        let offer: f64 = p[10].parse().map_err(|_| "offer")?;
        let complete: f64 = p[12].parse().map_err(|_| "complete")?;
        let orig_mask: usize = p[13].parse().map_err(|_| "orig_mask")?;
        let final_mask: usize = p[14].parse().map_err(|_| "final_mask")?;
        let orig_free_s: f64 = p[15].parse().map_err(|_| "orig_free")?;
        out.push(CarTrip {
            id,
            leg,
            orig_tag,
            first,
            last,
            dep_switch,
            enroute_switches,
            release,
            offer,
            complete,
            orig_mask,
            final_mask,
            orig_free_s,
        });
    }
    require(
        out.len() == 28613,
        &format!("expected 28613 outward cars, got {}", out.len()),
    )?;
    Ok(out)
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn cohort_summary(
    static_trips: &[CarTrip],
    cand_trips: &[CarTrip],
    orig_masks: &[usize],
    indices: &[usize],
) -> Result<Value> {
    let n = indices.len();
    require(n > 0, "empty cohort")?;
    let mut sum_s = 0.0;
    let mut sum_c = 0.0;
    let mut cens_s = 0usize;
    let mut cens_c = 0usize;
    let mut faster = 0usize;
    let mut slower = 0usize;
    let mut dep_sw = 0usize;
    let mut enr_sw = 0usize;
    let mut any_sw = 0usize;
    let mut avoided = 0usize;
    let mut costs_c = Vec::with_capacity(n);
    let mut diffs = Vec::with_capacity(n);
    for &i in indices {
        let a = &static_trips[i];
        let b = &cand_trips[i];
        require(
            a.id == b.id
                && a.leg == b.leg
                && a.orig_tag == b.orig_tag
                && a.first == b.first
                && a.last == b.last
                && a.release == b.release
                && a.offer.to_bits() == b.offer.to_bits()
                && a.orig_free_s == b.orig_free_s,
            &format!("unmatched outward car {}", a.id),
        )?;
        let ca = a.cost();
        let cb = b.cost();
        sum_s += ca;
        sum_c += cb;
        cens_s += usize::from(a.censored());
        cens_c += usize::from(b.censored());
        if cb < ca {
            faster += 1;
        } else if cb > ca {
            slower += 1;
        }
        dep_sw += usize::from(b.dep_switch > 0);
        enr_sw += usize::from(b.enroute_switches > 0);
        any_sw += usize::from(b.dep_switch + b.enroute_switches > 0);
        avoided += usize::from(orig_masks[i] != 0 && b.orig_mask != 0 && b.final_mask == 0);
        costs_c.push(cb);
        diffs.push(cb - ca);
    }
    costs_c.sort_by(f64::total_cmp);
    diffs.sort_by(f64::total_cmp);
    let nf = n as f64;
    Ok(json!({
        "n": n,
        "fixed_mean_cost_s": sum_s / nf,
        "cand_mean_cost_s": sum_c / nf,
        "mean_diff_cand_minus_fixed_s": (sum_c - sum_s) / nf,
        "fixed_unfinished": cens_s,
        "cand_unfinished": cens_c,
        "cand_faster_count": faster,
        "cand_slower_count": slower,
        "ties_count": n - faster - slower,
        "dep_switched_cars": dep_sw,
        "enroute_switched_cars": enr_sw,
        "any_switched_cars": any_sw,
        "avoided_closed_site_cars": avoided,
        "cand_cost_quantiles_s": {
            "p50": quantile(&costs_c, 0.50),
            "p90": quantile(&costs_c, 0.90),
            "p95": quantile(&costs_c, 0.95),
            "p99": quantile(&costs_c, 0.99),
            "max": *costs_c.last().unwrap(),
        },
        "diff_cand_minus_fixed_quantiles_s": {
            "p05": quantile(&diffs, 0.05),
            "p50": quantile(&diffs, 0.50),
            "p95": quantile(&diffs, 0.95),
            "min": diffs[0],
            "max": *diffs.last().unwrap(),
        },
    }))
}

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

fn vehicle_ledger(day: &Value, locks: &Value) -> Result<Value> {
    let v = &day["vehicles"];
    let offered: u64 = v["offered"]
        .as_array()
        .ok_or("offered")?
        .iter()
        .map(|x| as_int(x, "offered"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .sum();
    let completed: u64 = v["completed"]
        .as_array()
        .ok_or("completed")?
        .iter()
        .map(|x| as_int(x, "completed"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .sum();
    let on_road = as_int(&v["on_road"], "on_road")?;
    let pending = as_int(&v["pending_entry"], "pending_entry")?;
    let exited = as_int(&day["road_totals"][1], "exited")?;
    let residual = offered as i64 - (exited + on_road + pending) as i64;
    require(
        offered > 0 && offered <= 63884 && residual == 0,
        &format!("conservation violated: offered={offered} residual={residual}"),
    )?;
    let tr = &day["multimodal"]["by_mode"]["transit"];
    let t_req = as_int(&tr["requested"], "tr req")?;
    let t_comp = as_int(&tr["completed"], "tr comp")?;
    let t_unr = as_int(&tr["unreachable"], "tr unr")?;
    let t_unf = as_int(&tr["unfinished"], "tr unf")?;
    require(t_req == 30020 && t_comp + t_unr + t_unf == t_req, "transit balance failed")?;
    Ok(json!({
        "offered_total": offered,
        "returns_not_created_vs_63884": 63884u64.saturating_sub(offered),
        "completed_by_mode": v["completed"],
        "completed_total": completed,
        "exited_total": exited,
        "on_road_end": on_road,
        "pending_entry_end": pending,
        "conservation_residual": residual,
        "locked_end": locks["locked_end"],
        "lock_cycles_count": locks["cycles"].as_array().map_or(0, Vec::len),
        "car_travel_time_s": day["car_travel_time_s"],
        "route_choice": day["route_choice"],
        "transit": {
            "requested": t_req,
            "completed": t_comp,
            "unreachable": t_unr,
            "unfinished": t_unf,
            "stranded": tr["stranded"],
        },
    }))
}

fn analyze(
    clock_work: &Path,
    route_work: &Path,
    out_dir: &Path,
) -> Result<()> {
    let fixed_dirs = [
        ("coarse", clock_work.join("clock_obs/anchors/coarse")),
        ("fine", clock_work.join("clock_obs/anchors/fine")),
        ("ufine", clock_work.join("GRID3_runs/ufine")),
    ];
    let grids = [("coarse", 1.25_f64), ("fine", 0.625_f64), ("ufine", 0.3125_f64)];
    let arms = ["fixed", "enroute_off", "enroute_on"];

    let mut days: std::collections::BTreeMap<(String, String), Value> = Default::default();
    let mut locks: std::collections::BTreeMap<(String, String), Value> = Default::default();
    let mut trips: std::collections::BTreeMap<(String, String), Vec<CarTrip>> = Default::default();
    let mut summaries: std::collections::BTreeMap<(String, String), Value> = Default::default();

    for (g, dir) in &fixed_dirs {
        days.insert(("fixed".into(), (*g).into()), read_json(&dir.join("day.json"))?);
        locks.insert(("fixed".into(), (*g).into()), read_json(&dir.join("day.locks.json"))?);
        trips.insert(("fixed".into(), (*g).into()), load_outward_cars(&dir.join("trips.csv"))?);
        summaries.insert(("fixed".into(), (*g).into()), read_json(&dir.join("summary.json"))?);
    }
    for arm in ["enroute_off", "enroute_on"] {
        for (g, _) in grids {
            let dir = route_work.join(arm).join(g);
            days.insert((arm.into(), g.into()), read_json(&dir.join("day.json"))?);
            locks.insert((arm.into(), g.into()), read_json(&dir.join("day.locks.json"))?);
            trips.insert((arm.into(), g.into()), load_outward_cars(&dir.join("trips.csv"))?);
            summaries.insert((arm.into(), g.into()), read_json(&dir.join("summary.json"))?);
        }
    }

    // Confirm cohort index sets using `METROFLOW_QIM_TRIP_CELLS=3116,3117` masks from enroute_off/on
    // (verified identical across all 6 adaptive runs and aligned 1-to-1 on orig_tag with fixed).
    let ref_trips = &trips[&("enroute_off".into(), "coarse".into())];
    let orig_masks: Vec<usize> = ref_trips.iter().map(|t| t.orig_mask).collect();
    for arm in ["enroute_off", "enroute_on"] {
        for (g, _) in grids {
            let ct = &trips[&(arm.into(), g.into())];
            for (i, t) in ct.iter().enumerate() {
                require(
                    t.orig_mask == orig_masks[i],
                    &format!("orig_mask mismatch on {arm}/{g} car {i}"),
                )?;
            }
        }
    }
    let all_idx: Vec<usize> = (0..ref_trips.len()).collect();
    let peak_idx: Vec<usize> = (0..ref_trips.len())
        .filter(|&i| ref_trips[i].peak_exposed())
        .collect();
    let comp_idx: Vec<usize> = (0..ref_trips.len())
        .filter(|&i| !ref_trips[i].peak_exposed())
        .collect();
    require(
        all_idx.len() == 28613 && peak_idx.len() == 8433 && comp_idx.len() == 20180,
        &format!(
            "cohort counts mismatch: all={} peak={} comp={}",
            all_idx.len(),
            peak_idx.len(),
            comp_idx.len()
        ),
    )?;

    // Write raw individual-car join table outside repo (in route_work) and pin its SHA-256.
    let raw_join_p = route_work.join("raw_matched_outward_28613.csv");
    {
        let mut w = BufWriter::new(File::create(&raw_join_p).map_err(|e| e.to_string())?);
        writeln!(
            w,
            "id,peak_exposed,release_s,fixed_125,fixed_0625,fixed_03125,off_125,off_0625,off_03125,on_125,on_0625,on_03125"
        )
        .map_err(|e| e.to_string())?;
        for &i in &all_idx {
            let f0 = &trips[&("fixed".into(), "coarse".into())][i];
            let f1 = &trips[&("fixed".into(), "fine".into())][i];
            let f2 = &trips[&("fixed".into(), "ufine".into())][i];
            let o0 = &trips[&("enroute_off".into(), "coarse".into())][i];
            let o1 = &trips[&("enroute_off".into(), "fine".into())][i];
            let o2 = &trips[&("enroute_off".into(), "ufine".into())][i];
            let n0 = &trips[&("enroute_on".into(), "coarse".into())][i];
            let n1 = &trips[&("enroute_on".into(), "fine".into())][i];
            let n2 = &trips[&("enroute_on".into(), "ufine".into())][i];
            writeln!(
                w,
                "{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}",
                f0.id,
                u8::from(o0.peak_exposed()),
                f0.release,
                f0.cost(),
                f1.cost(),
                f2.cost(),
                o0.cost(),
                o1.cost(),
                o2.cost(),
                n0.cost(),
                n1.cost(),
                n2.cost()
            )
            .map_err(|e| e.to_string())?;
        }
        w.flush().map_err(|e| e.to_string())?;
    }
    let raw_join_sha = file_sha(&raw_join_p)?;

    let mut arm_reports = json!({});
    let mut csv_rows = Vec::new();
    csv_rows.push("arm,grid,step_s,cohort,n,fixed_mean_cost_s,cand_mean_cost_s,mean_diff_cand_minus_fixed_s,fixed_unfinished,cand_unfinished,cand_faster,cand_slower,dep_switched,enroute_switched,any_switched,avoided_closed_site,cand_p50_s,cand_p95_s,cand_max_s,locked_end,wall_s,peak_rss_bytes".to_string());

    let mut verdicts = json!({});
    for arm in arms {
        let mut by_grid = json!({});
        for (g, step) in grids {
            let d = &days[&(arm.into(), g.into())];
            let l = &locks[&(arm.into(), g.into())];
            let s = &summaries[&(arm.into(), g.into())];
            let led = vehicle_ledger(d, l)?;
            let f_t = &trips[&("fixed".into(), g.into())];
            let c_t = &trips[&(arm.into(), g.into())];
            let c_all = cohort_summary(f_t, c_t, &orig_masks, &all_idx)?;
            let c_peak = cohort_summary(f_t, c_t, &orig_masks, &peak_idx)?;
            let c_comp = cohort_summary(f_t, c_t, &orig_masks, &comp_idx)?;
            let wall = s["wall_s"].as_f64().or_else(|| d["wall_s"].as_f64()).unwrap_or(0.0);
            let rss = s["peak_rss_bytes"]
                .as_u64()
                .or_else(|| d["peak_rss_bytes"].as_u64())
                .unwrap_or(0);
            let locked_end = l["locked_end"].as_u64().unwrap_or(0);
            for (cname, cv) in [
                ("all_outward_28613", &c_all),
                ("peak_exposed_8433", &c_peak),
                ("complement_20180", &c_comp),
            ] {
                csv_rows.push(format!(
                    "{arm},{g},{step},{cname},{},{:.6},{:.6},{:.6},{},{},{},{},{},{},{},{},{:.6},{:.6},{:.6},{locked_end},{wall:.3},{rss}",
                    cv["n"],
                    cv["fixed_mean_cost_s"].as_f64().unwrap(),
                    cv["cand_mean_cost_s"].as_f64().unwrap(),
                    cv["mean_diff_cand_minus_fixed_s"].as_f64().unwrap(),
                    cv["fixed_unfinished"],
                    cv["cand_unfinished"],
                    cv["cand_faster_count"],
                    cv["cand_slower_count"],
                    cv["dep_switched_cars"],
                    cv["enroute_switched_cars"],
                    cv["any_switched_cars"],
                    cv["avoided_closed_site_cars"],
                    cv["cand_cost_quantiles_s"]["p50"].as_f64().unwrap(),
                    cv["cand_cost_quantiles_s"]["p95"].as_f64().unwrap(),
                    cv["cand_cost_quantiles_s"]["max"].as_f64().unwrap(),
                ));
            }
            by_grid[g] = json!({
                "step_s": step,
                "wall_s": wall,
                "peak_rss_bytes": rss,
                "executable_sha256": s["executable_sha256"],
                "manifest_sha256": s["manifest_sha256"],
                "mm_sha256": s["mm_sha256"],
                "state_sha256": s["state_sha256"],
                "ledger": led,
                "cohorts_vs_fixed": {
                    "all_outward_28613": c_all,
                    "peak_exposed_8433": c_peak,
                    "complement_20180": c_comp,
                },
            });
        }
        let r01 = refinement(
            &days[&(arm.into(), "coarse".into())],
            &days[&(arm.into(), "fine".into())],
            D0,
            24,
        )?;
        let r12 = refinement(
            &days[&(arm.into(), "fine".into())],
            &days[&(arm.into(), "ufine".into())],
            D0,
            24,
        )?;
        let both_ref_pass = r01["passed"] == true && r12["passed"] == true;
        if arm != "fixed" {
            let mut cohort_verdicts = json!({});
            for cname in ["all_outward_28613", "peak_exposed_8433", "complement_20180"] {
                let d_fine = by_grid["fine"]["cohorts_vs_fixed"][cname]["mean_diff_cand_minus_fixed_s"]
                    .as_f64()
                    .unwrap();
                let d_ufine = by_grid["ufine"]["cohorts_vs_fixed"][cname]["mean_diff_cand_minus_fixed_s"]
                    .as_f64()
                    .unwrap();
                let unf_ok_fine = by_grid["fine"]["cohorts_vs_fixed"][cname]["cand_unfinished"]
                    .as_u64()
                    .unwrap()
                    <= by_grid["fine"]["cohorts_vs_fixed"][cname]["fixed_unfinished"]
                        .as_u64()
                        .unwrap();
                let unf_ok_ufine = by_grid["ufine"]["cohorts_vs_fixed"][cname]["cand_unfinished"]
                    .as_u64()
                    .unwrap()
                    <= by_grid["ufine"]["cohorts_vs_fixed"][cname]["fixed_unfinished"]
                        .as_u64()
                        .unwrap();
                let lock_zero = by_grid["fine"]["ledger"]["locked_end"] == 0
                    && by_grid["ufine"]["ledger"]["locked_end"] == 0;
                let cost_reduction_supported =
                    both_ref_pass && lock_zero && unf_ok_fine && unf_ok_ufine && d_fine < 0.0 && d_ufine < 0.0;
                cohort_verdicts[cname] = json!({
                    "fine_mean_diff_s": d_fine,
                    "ufine_mean_diff_s": d_ufine,
                    "same_direction_both_fine_grids": (d_fine < 0.0 && d_ufine < 0.0) || (d_fine > 0.0 && d_ufine > 0.0),
                    "unfinished_not_increased_fine_and_ufine": unf_ok_fine && unf_ok_ufine,
                    "both_adjacent_refinements_passed": both_ref_pass,
                    "cost_reduction_supported": cost_reduction_supported,
                });
            }
            verdicts[arm] = cohort_verdicts;
        }
        arm_reports[arm] = json!({
            "grids": by_grid,
            "adjacent_refinement": {
                "1.25_to_0.625": r01,
                "0.625_to_0.3125": r12,
                "both_passed": both_ref_pass,
            },
        });
    }

    // Direct enroute_on vs enroute_off pairwise contrast on each grid.
    let mut on_vs_off = json!({});
    for (g, _) in grids {
        let off_t = &trips[&("enroute_off".into(), g.into())];
        let on_t = &trips[&("enroute_on".into(), g.into())];
        on_vs_off[g] = json!({
            "all_outward_28613": cohort_summary(off_t, on_t, &orig_masks, &all_idx)?,
            "peak_exposed_8433": cohort_summary(off_t, on_t, &orig_masks, &peak_idx)?,
            "complement_20180": cohort_summary(off_t, on_t, &orig_masks, &comp_idx)?,
        });
    }

    let route_out = out_dir.join("ROUTE");
    fs::create_dir_all(&route_out).map_err(|e| e.to_string())?;
    let csv_p = route_out.join("route_costs.csv");
    let csv_text = csv_rows.join("\n") + "\n";
    fs::write(&csv_p, csv_text.as_bytes()).map_err(|e| e.to_string())?;
    let csv_sha = file_sha(&csv_p)?;

    let report = json!({
        "schema": "metroflow_q08_route_grid_v1",
        "node": "ROUTE",
        "scope": "3-grid (1.25, 0.625, 0.3125 s) s65-197 [07:00, 10:00) closure comparing fixed-route GRID3 baseline against causal-anchor adaptive=finite enroute=off and enroute=on (METROFLOW_QIM_EVENT_FAST unset). Pairwise realized-world cost comparison is distinct from unilateral best-response regret (UNIDENTIFIED).",
        "event_fast_disabled": true,
        "unilateral_best_response_regret_status": "UNIDENTIFIED_REQUIRES_UNILATERAL_COUNTERFACTUAL",
        "pinned_parameters": {
            "base": qim_plan::CANDIDATE_SPEC,
            "adaptive_common": ADAPTIVE_COMMON,
            "denominator_D0": 63884,
            "outward_all_n": 28613,
            "peak_exposed_n": 8433,
            "complement_n": 20180,
        },
        "raw_matched_outward_28613_csv_sha256": raw_join_sha,
        "route_costs_csv_sha256": csv_sha,
        "arms": arm_reports,
        "enroute_on_minus_enroute_off": on_vs_off,
        "verdicts_vs_fixed": verdicts,
    });
    require(
        !report.to_string().contains("/home/"),
        "route_grid.json leaked /home/",
    )?;
    fs::write(
        route_out.join("route_grid.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    eprintln!("ROUTE analyze OK: 3 grids x 3 policies verified, route_costs.csv sha={csv_sha}");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, bins, input, work_dir] if cmd == "run" => {
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before ROUTE runs",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins_p = fs::canonicalize(bins).map_err(|e| e.to_string())?;
            let input_p = fs::canonicalize(input).map_err(|e| e.to_string())?;
            let work_p = PathBuf::from(work_dir);
            fs::create_dir_all(&work_p).map_err(|e| e.to_string())?;
            let work_p = fs::canonicalize(&work_p).map_err(|e| e.to_string())?;
            let h = Harness::with_extra(root, bins_p, &[])?;
            h.unchanged()?;
            let grids = prepare_grid_inputs(&input_p, &work_p)?;
            // Run 2 waves of 3 independent 1-thread processes (wave 1: enroute_off, wave 2: enroute_on).
            for arm in ["enroute_off", "enroute_on"] {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(3)
                    .build()
                    .map_err(|e| e.to_string())?;
                let results: Vec<Result<()>> = pool.install(|| {
                    grids
                        .par_iter()
                        .map(|(g, man, mm)| run_one(&h, arm, g, man, mm, &work_p))
                        .collect()
                });
                for r in results {
                    r?;
                }
            }
            h.unchanged()?;
            eprintln!("ROUTE run OK: all 6 adaptive full-day runs completed");
            Ok(())
        }
        [cmd, clock_work, route_work, out_dir] if cmd == "analyze" => analyze(
            Path::new(clock_work),
            Path::new(route_work),
            Path::new(out_dir),
        ),
        _ => Err(
            "usage: metroflow-route-grid run BINS INPUT ROUTE_WORK | analyze CLOCK_WORK ROUTE_WORK OUT_DIR"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_specs_differ_only_in_enroute_flag_and_reject_unknown() {
        let off = arm_spec_suffix("enroute_off").unwrap();
        let on = arm_spec_suffix("enroute_on").unwrap();
        assert!(off.contains("adaptive=finite") && off.ends_with(";enroute=off"));
        assert!(on.contains("adaptive=finite") && on.ends_with(";enroute=on"));
        assert_eq!(off.replace("enroute=off", "enroute=on"), on);
        assert!(arm_spec_suffix("gain300").is_err());
    }
}
