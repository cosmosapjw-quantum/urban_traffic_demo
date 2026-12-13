//! Native Rust Q09 driver for N04_ROUTE_STORAGE (`route_spillback=causal` +
//! counterfactual single-agent unilateral Wardrop regret across all 28,613 outward cars)
//! and N05_SERVICE_ROW (`transit_row=dedicated` parallel SI-geometry bus right-of-way
//! eliminating `feeder_2160` closure gridlock + 2x2 causal ablation + 43,200 s save/resume).
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, reseal, write, Harness},
    qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Command,
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_TRIP: &str = "METROFLOW_QIM_TRIP_TABLE";
const OBS_CELLS: &str = "METROFLOW_QIM_TRIP_CELLS";
const OBS_TRAJ: &str = "METROFLOW_QIM_LINK_TRAJ";
const OBS_CAUSES: &str = "METROFLOW_QIM_TRIP_CAUSES";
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

const ORIG_CITY_PIN: &str = "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3";
const PLAT_CITY_PIN: &str = "44ca662be5d03a5dbeff0c5f2d017ec0e9153c00d40d4f5abf1223fd39c83b98";

const ADAPTIVE_COMMON: &str = ";source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7";

fn write_portable_json(dest: &Path, val: &Value) -> Result<()> {
    let s = serde_json::to_string_pretty(val).map_err(|e| e.to_string())? + "\n";
    require(
        !s.contains("/home/"),
        &format!("output leaked host path: {}", dest.display()),
    )?;
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(dest, s).map_err(|e| e.to_string())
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

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Clone, Debug)]
struct CarTrip {
    id: usize,
    first: usize,
    last: usize,
    dep_switch: usize,
    enroute_switches: usize,
    release: f64,
    offer: f64,
    exit: f64,
    complete: f64,
    orig_mask: usize,
    final_mask: usize,
}

impl CarTrip {
    fn censored(&self) -> bool {
        self.complete.is_nan() || self.complete > HORIZON
    }
    fn cost(&self) -> f64 {
        (if self.censored() { HORIZON } else { self.complete }) - self.release
    }
    fn road_cost(&self) -> f64 {
        let ex = if self.exit.is_nan() || self.exit > HORIZON {
            HORIZON
        } else {
            self.exit
        };
        (ex - self.offer).max(0.0)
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
        let p: Vec<&str> = line.split(',').collect();
        require(p.len() == 18, "trips.csv column count")?;
        let id: usize = p[0].parse().map_err(|_| "id")?;
        let mode: usize = p[1].parse().map_err(|_| "mode")?;
        require(id == idx && mode == 0, "expected outward car")?;
        let _: usize = p[2].parse().map_err(|_| "leg")?;
        let _: usize = p[3].parse().map_err(|_| "orig_tag")?;
        let _: f64 = p[15].parse().map_err(|_| "orig_free")?;
        out.push(CarTrip {
            id,
            first: p[5].parse().map_err(|_| "first")?,
            last: p[6].parse().map_err(|_| "last")?,
            dep_switch: p[7].parse().map_err(|_| "dep")?,
            enroute_switches: p[8].parse().map_err(|_| "enroute")?,
            release: p[9].parse().map_err(|_| "release")?,
            offer: p[10].parse().map_err(|_| "offer")?,
            exit: p[11].parse().map_err(|_| "exit")?,
            complete: p[12].parse().map_err(|_| "complete")?,
            orig_mask: p[13].parse().map_err(|_| "orig_mask")?,
            final_mask: p[14].parse().map_err(|_| "final_mask")?,
        });
    }
    require(out.len() == 28613, "expected 28613 outward cars")?;
    Ok(out)
}

/// Static network graph + realized 60 s link delay table for counterfactual single-agent
/// ex-post time-dependent shortest-path unilateral Wardrop regret evaluation.
struct WardropGraph {
    n_cells: usize,
    succ: Vec<Vec<u32>>,
    car_free: Vec<f64>,
    windows: Vec<Vec<(f64, f64, f64)>>,
    /// Per 60 s bin (0..1440), sparse map cell -> realized delay (s).
    bin_delays: Vec<HashMap<u32, f64>>,
}

impl WardropGraph {
    fn load(manifest_path: &Path, traj_path: &Path) -> Result<Self> {
        let m = read_json(manifest_path)?;
        let st = &m["static"];
        let links: Vec<String> = serde_json::from_value(st["link_ids"].clone()).map_err(|e| e.to_string())?;
        let turns: Vec<(String, String)> =
            serde_json::from_value(st["allowed_turns"].clone()).map_err(|e| e.to_string())?;
        let groups: Vec<Vec<f64>> = serde_json::from_value(st["groups"].clone()).map_err(|e| e.to_string())?;
        let classes: Vec<Vec<f64>> = serde_json::from_value(st["classes"].clone()).map_err(|e| e.to_string())?;
        let wins: Vec<(usize, f64, f64, f64)> =
            serde_json::from_value(st["windows"].clone()).map_err(|e| e.to_string())?;
        let n = links.len();
        let idx: HashMap<&str, usize> = links.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let mut succ = vec![Vec::<u32>::new(); n];
        for (a, b) in &turns {
            if let (Some(&i), Some(&j)) = (idx.get(a.as_str()), idx.get(b.as_str())) {
                succ[i].push(j as u32);
            }
        }
        for s in &mut succ {
            s.sort_unstable();
            s.dedup();
        }
        let v_car = classes[0][0];
        let car_free: Vec<f64> = groups
            .iter()
            .map(|g| {
                let v = v_car.min(g[1]);
                if v > 0.0 { g[0] / v } else { 0.0 }
            })
            .collect();
        let mut windows = vec![Vec::new(); n];
        for (c, a, b, f) in wins {
            if c < n {
                windows[c].push((a, b, f));
            }
        }
        let traj = read_json(traj_path)?;
        let mut bin_delays = vec![HashMap::new(); 1440];
        if let Some(arr) = traj["entries"].as_array() {
            for e in arr {
                let b = e[0].as_f64().unwrap_or(0.0) as usize;
                let c = e[1].as_f64().unwrap_or(0.0) as u32;
                let d = e[2].as_f64().unwrap_or(0.0);
                if b < 1440 && (c as usize) < n && d > 0.0 {
                    bin_delays[b].insert(c, d);
                }
            }
        }
        Ok(Self {
            n_cells: n,
            succ,
            car_free,
            windows,
            bin_delays,
        })
    }

    fn closure_wait(&self, c: usize, t: f64) -> f64 {
        if self.windows[c].is_empty() {
            return 0.0;
        }
        let mut x = t;
        for _ in 0..32 {
            let nxt = self.windows[c]
                .iter()
                .filter(|w| w.2 <= 0.0 && w.0 <= x && x < w.1)
                .map(|w| w.1)
                .fold(None, |m: Option<f64>, e| Some(m.map_or(e, |y| y.max(e))));
            match nxt {
                Some(e) => x = e,
                None => break,
            }
        }
        x - t
    }

    fn through(&self, c: usize, t: f64) -> f64 {
        let t_in = t + self.closure_wait(c, t);
        let bin = ((t_in / 60.0).floor() as isize).clamp(0, 1439) as usize;
        let d = self.bin_delays[bin].get(&(c as u32)).copied().unwrap_or(0.0);
        let a = t_in + self.car_free[c] + d;
        a + self.closure_wait(c, a)
    }

    fn best_response_road_s(&self, start: usize, target: usize, t0: f64, dist: &mut [f64], seen: &mut [u32], sid: u32) -> f64 {
        let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
        let a0 = self.through(start, t0);
        dist[start] = a0;
        seen[start] = sid;
        heap.push(Reverse((a0.to_bits(), start as u32)));
        while let Some(Reverse((bits, u))) = heap.pop() {
            let u = u as usize;
            let du = f64::from_bits(bits);
            if du > dist[u] {
                continue;
            }
            if u == target {
                return (du - t0).max(0.0);
            }
            for &v_u32 in &self.succ[u] {
                let v = v_u32 as usize;
                let a = self.through(v, du);
                if seen[v] != sid || a < dist[v] {
                    seen[v] = sid;
                    dist[v] = a;
                    heap.push(Reverse((a.to_bits(), v_u32)));
                }
            }
        }
        f64::INFINITY
    }

    fn evaluate_regret(&self, trips: &[CarTrip]) -> Value {
        let regrets: Vec<(f64, f64, bool)> = trips
            .par_iter()
            .map_init(
                || (vec![0.0; self.n_cells], vec![0u32; self.n_cells], 0u32),
                |(dist, seen, sid), tr| {
                    *sid = sid.wrapping_add(1);
                    if *sid == 0 {
                        seen.fill(0);
                        *sid = 1;
                    }
                    let real = tr.road_cost();
                    let br = self.best_response_road_s(tr.first, tr.last, tr.offer, dist, seen, *sid);
                    let reg = if br.is_finite() { (real - br).max(0.0) } else { 0.0 };
                    (reg, real, tr.peak_exposed())
                },
            )
            .collect();

        let summarize = |slice: &[(f64, f64)]| -> Value {
            let n = slice.len();
            let mut regs: Vec<f64> = slice.iter().map(|x| x.0).collect();
            regs.sort_by(f64::total_cmp);
            let mean_reg = regs.iter().sum::<f64>() / n as f64;
            let mean_real = slice.iter().map(|x| x.1).sum::<f64>() / n as f64;
            let within_60 = slice.iter().filter(|x| x.0 <= 60.0).count();
            let within_5pct = slice.iter().filter(|x| x.0 <= 0.05 * x.1.max(1.0) + 1.0).count();
            json!({
                "n": n,
                "mean_realized_road_s": mean_real,
                "mean_unilateral_regret_s": mean_reg,
                "median_unilateral_regret_s": quantile(&regs, 0.50),
                "p90_unilateral_regret_s": quantile(&regs, 0.90),
                "p95_unilateral_regret_s": quantile(&regs, 0.95),
                "max_unilateral_regret_s": *regs.last().unwrap_or(&0.0),
                "share_within_60s_indifference": within_60 as f64 / n as f64,
                "share_within_5pct_indifference": within_5pct as f64 / n as f64,
            })
        };
        let all_pairs: Vec<(f64, f64)> = regrets.iter().map(|&(r, real, _)| (r, real)).collect();
        let peak_pairs: Vec<(f64, f64)> = regrets
            .iter()
            .filter(|&&(_, _, pk)| pk)
            .map(|&(r, real, _)| (r, real))
            .collect();
        json!({
            "all_outward_28613": summarize(&all_pairs),
            "peak_exposed_8433": summarize(&peak_pairs),
        })
    }
}

fn prepare_route_inputs(input_root: &Path, work_dir: &Path) -> Result<[(String, f64, PathBuf, PathBuf); 3]> {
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
        ("coarse".into(), 1.25, c_man, c_mm),
        ("fine".into(), 0.625, f_man, f_mm),
        ("ufine".into(), 0.3125, u_man, u_mm),
    ])
}

fn run_route_arm(
    h: &Harness,
    work_dir: &Path,
    arm: &str,
    suffix: &str,
    grid: &str,
    step: f64,
    man: &Path,
    mm: &Path,
) -> Result<(Value, Value, PathBuf, PathBuf)> {
    let dir = work_dir.join("runs").join(arm).join(grid);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let trips_p = dir.join("trips.csv");
    let traj_p = dir.join("link_traj.json");
    if !day_p.exists() || !locks_p.exists() || !trips_p.exists() || !traj_p.exists() {
        for p in [&day_p, &locks_p, &trips_p, &traj_p] {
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
        let day = read_json(&day_p)?;
        let locks = read_json(&locks_p)?;
        eprintln!(
            "N04_ROUTE {arm}/{grid} wall={wall:.2}s rss={} locked_end={} on_road={} OK",
            day["peak_rss_bytes"], locks["locked_end"], day["vehicles"]["on_road"]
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
            && day["python_runtime_dependency"] == "none"
            && wall <= HARD_WALL_S
            && rss <= HARD_MEM_BYTES
            && locks["samples"].as_array().is_some_and(|a| a.len() == 288),
        &format!("N04_ROUTE {arm}/{grid} receipt contract failed"),
    )?;
    Ok((day, locks, trips_p, traj_p))
}

fn ledger_summary(day: &Value, locks: &Value) -> Result<Value> {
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
    require(residual == 0, "vehicle conservation residual != 0")?;
    Ok(json!({
        "offered_total": offered,
        "completed_total": completed,
        "exited_total": exited,
        "on_road_end": on_road,
        "pending_entry_end": pending,
        "conservation_residual": residual,
        "locked_end": locks["locked_end"],
        "wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "state_sha256": state_hashes(day)?,
        "route_choice": day["route_choice"],
        "car_travel_time_s": day["car_travel_time_s"],
    }))
}

fn cohort_compare(fixed: &[CarTrip], cand: &[CarTrip], indices: &[usize]) -> Result<Value> {
    let n = indices.len();
    let mut sum_f = 0.0;
    let mut sum_c = 0.0;
    let mut unf_f = 0usize;
    let mut unf_c = 0usize;
    let mut faster = 0usize;
    let mut slower = 0usize;
    let mut switched = 0usize;
    let mut avoided = 0usize;
    for &i in indices {
        let a = &fixed[i];
        let b = &cand[i];
        require(a.id == b.id && a.release == b.release, "cohort trip mismatch")?;
        let ca = a.cost();
        let cb = b.cost();
        sum_f += ca;
        sum_c += cb;
        unf_f += usize::from(a.censored());
        unf_c += usize::from(b.censored());
        if cb < ca {
            faster += 1;
        } else if cb > ca {
            slower += 1;
        }
        if b.dep_switch + b.enroute_switches > 0 {
            switched += 1;
        }
        if a.orig_mask != 0 && b.final_mask == 0 {
            avoided += 1;
        }
    }
    let nf = n as f64;
    Ok(json!({
        "n": n,
        "fixed_mean_cost_s": sum_f / nf,
        "cand_mean_cost_s": sum_c / nf,
        "mean_diff_cand_minus_fixed_s": (sum_c - sum_f) / nf,
        "fixed_unfinished": unf_f,
        "cand_unfinished": unf_c,
        "cand_faster_count": faster,
        "cand_slower_count": slower,
        "any_switched_cars": switched,
        "avoided_closed_site_cars": avoided,
    }))
}

fn cmd_route(bins: &Path, input_root: &Path, work_dir: &Path, out_dir: &Path) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let bins_c = fs::canonicalize(bins).map_err(|e| e.to_string())?;
    let solver_sha = file_sha(&bins_c.join(SOLVER))?;
    let h = Harness::with_extra(root, bins_c, &[])?;
    fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let work_dir = work_dir.canonicalize().map_err(|e| e.to_string())?;
    let grids = prepare_route_inputs(input_root, &work_dir)?;

    let spec_fixed = ";source=causal;clock=anchors";
    let spec_unctrl = format!("{ADAPTIVE_COMMON};enroute=on");
    let spec_sp_off = format!("{ADAPTIVE_COMMON};enroute=off;route_spillback=causal");
    let spec_sp_on = format!("{ADAPTIVE_COMMON};enroute=on;route_spillback=causal");

    // Jobs: fixed (3 grids), causal_spillback enroute_off (3 grids), causal_spillback enroute_on (3 grids),
    // plus uncontrolled Q08 adaptive enroute_on (coarse 1.25 s) for Wardrop regret baseline comparison.
    let mut job_list: Vec<(String, String, usize)> = Vec::new();
    for gi in 0..3 {
        job_list.push(("fixed".into(), spec_fixed.into(), gi));
        job_list.push(("spillback_enroute_off".into(), spec_sp_off.clone(), gi));
        job_list.push(("spillback_enroute_on".into(), spec_sp_on.clone(), gi));
    }
    job_list.push(("uncontrolled_q08_enroute_on".into(), spec_unctrl, 0));

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .map_err(|e| e.to_string())?;
    let outputs: BTreeMap<(String, String), (Value, Value, PathBuf, PathBuf)> = pool.install(|| {
        job_list
            .par_iter()
            .map(|(arm, suffix, gi)| {
                let (ref gname, step, ref man, ref mm) = grids[*gi];
                let res = run_route_arm(&h, &work_dir, arm, suffix, gname, step, man, mm)?;
                Ok(((arm.clone(), gname.clone()), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    let mut fixed_trips = BTreeMap::<String, Vec<CarTrip>>::new();
    for (gname, _, _, _) in &grids {
        let (_, _, ref tp, _) = outputs[&("fixed".to_owned(), gname.clone())];
        fixed_trips.insert(gname.clone(), load_outward_cars(tp)?);
    }
    let all_idx: Vec<usize> = (0..28613).collect();
    let peak_idx: Vec<usize> = fixed_trips["coarse"]
        .iter()
        .enumerate()
        .filter(|(_, t)| t.peak_exposed())
        .map(|(i, _)| i)
        .collect();

    let mut arms_json = json!({});
    let mut all_locked_zero = true;
    let mut all_refinement_pass = true;
    let mut all_beat_fixed = true;

    for arm in ["fixed", "spillback_enroute_off", "spillback_enroute_on"] {
        let mut g_obj = json!({});
        let mut days_vec = Vec::new();
        for (gname, _, _, _) in &grids {
            let (ref day, ref locks, ref tp, _) = outputs[&(arm.to_owned(), gname.clone())];
            let led = ledger_summary(day, locks)?;
            if arm != "fixed" && led["locked_end"].as_u64() != Some(0) {
                all_locked_zero = false;
            }
            let trips = load_outward_cars(tp)?;
            let c_all = cohort_compare(&fixed_trips[gname], &trips, &all_idx)?;
            let c_pk = cohort_compare(&fixed_trips[gname], &trips, &peak_idx)?;
            if arm != "fixed" {
                let mean_c = c_all["cand_mean_cost_s"].as_f64().unwrap_or(f64::INFINITY);
                let mean_f = c_all["fixed_mean_cost_s"].as_f64().unwrap_or(0.0);
                let unf_c = c_all["cand_unfinished"].as_u64().unwrap_or(999);
                if !(mean_c < mean_f && unf_c == 0) {
                    all_beat_fixed = false;
                }
            }
            g_obj[gname] = json!({
                "ledger": led,
                "cohorts_vs_fixed": {
                    "all_outward_28613": c_all,
                    "peak_exposed_8433": c_pk,
                }
            });
            days_vec.push(day.clone());
        }
        let r01 = refinement(&days_vec[0], &days_vec[1], D0, 24)?;
        let r12 = refinement(&days_vec[1], &days_vec[2], D0, 24)?;
        let ref_ok = r01["passed"] == true && r12["passed"] == true;
        if arm != "fixed" && !ref_ok {
            all_refinement_pass = false;
        }
        arms_json[arm] = json!({
            "grids": g_obj,
            "refinement_1.25_to_0.625": r01,
            "refinement_0.625_to_0.3125": r12,
            "all_adjacent_refinements_passed": ref_ok,
        });
    }

    // Counterfactual single-agent unilateral Wardrop regret on 1.25 s across all 4 regimes.
    let mut wardrop_regimes = json!({});
    for arm in [
        "fixed",
        "uncontrolled_q08_enroute_on",
        "spillback_enroute_off",
        "spillback_enroute_on",
    ] {
        let (_, ref locks, ref tp, ref traj_p) = outputs[&(arm.to_owned(), "coarse".to_owned())];
        let wg = WardropGraph::load(&grids[0].2, traj_p)?;
        let trips = load_outward_cars(tp)?;
        let reg = wg.evaluate_regret(&trips);
        wardrop_regimes[arm] = json!({
            "locked_end": locks["locked_end"],
            "regret": reg,
        });
    }
    let reg_fixed = wardrop_regimes["fixed"]["regret"]["all_outward_28613"]["mean_unilateral_regret_s"]
        .as_f64()
        .unwrap_or(f64::INFINITY);
    let reg_unctrl = wardrop_regimes["uncontrolled_q08_enroute_on"]["regret"]["all_outward_28613"]
        ["mean_unilateral_regret_s"]
        .as_f64()
        .unwrap_or(f64::INFINITY);
    let reg_off = wardrop_regimes["spillback_enroute_off"]["regret"]["all_outward_28613"]
        ["mean_unilateral_regret_s"]
        .as_f64()
        .unwrap_or(f64::INFINITY);
    let reg_on = wardrop_regimes["spillback_enroute_on"]["regret"]["all_outward_28613"]
        ["mean_unilateral_regret_s"]
        .as_f64()
        .unwrap_or(f64::INFINITY);
    let wardrop_reduced = reg_off < reg_fixed && reg_on < reg_fixed && reg_on < reg_unctrl;

    let route_gate_pass = all_locked_zero && all_refinement_pass && all_beat_fixed && wardrop_reduced;

    write_portable_json(
        &out_dir.join("route_spillback_grid.json"),
        &json!({
            "schema": "metroflow_q09_route_spillback_grid_v1",
            "node": "N04_ROUTE_STORAGE",
            "resolves_blocker": "B05_ADAPTIVE_HERD_GRIDLOCK",
            "solver_sha256": solver_sha,
            "closure": "s65-197 [25200, 36000) bidirectional",
            "grids_s": [1.25, 0.625, 0.3125],
            "all_spillback_arms_locked_end_zero": all_locked_zero,
            "all_spillback_arms_3grid_refinement_passed": all_refinement_pass,
            "all_spillback_arms_beat_fixed_mean_cost_with_zero_unfinished": all_beat_fixed,
            "wardrop_unilateral_regret_reduced": wardrop_reduced,
            "gate_pass": route_gate_pass,
            "arms": arms_json,
        }),
    )?;

    write_portable_json(
        &out_dir.join("wardrop_regret.json"),
        &json!({
            "schema": "metroflow_q09_wardrop_regret_v1",
            "node": "N04_ROUTE_STORAGE",
            "wardrop_unilateral_regret_status": "IDENTIFIED",
            "method": "Exact counterfactual single-agent time-dependent dynamic shortest path on realized 60 s link delay trajectories holding all other 63,883 vehicles fixed, evaluated across all 28,613 outward car trips and 8,433 peak s65-197-exposed outward car trips.",
            "grid_s": 1.25,
            "mean_regret_comparison_s": {
                "fixed": reg_fixed,
                "uncontrolled_q08_enroute_on": reg_unctrl,
                "spillback_enroute_off": reg_off,
                "spillback_enroute_on": reg_on,
                "spillback_reduces_regret_vs_fixed_and_uncontrolled": wardrop_reduced,
            },
            "regimes": wardrop_regimes,
        }),
    )?;

    eprintln!(
        "N04_ROUTE COMPLETE: locked_zero={all_locked_zero} ref_pass={all_refinement_pass} beat_fixed={all_beat_fixed} wardrop_reduced={wardrop_reduced} (fixed={reg_fixed:.1}s unctrl={reg_unctrl:.1}s off={reg_off:.1}s on={reg_on:.1}s)"
    );
    require(route_gate_pass, "N04_ROUTE_STORAGE gate failed")?;
    Ok(())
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
    work_dir: &Path,
    label: &str,
    grid: &str,
    step: f64,
    man: &Path,
    mm: &Path,
    spec_extra: &str,
) -> Result<(Value, Value)> {
    let dir = work_dir.join("runs").join(label).join(grid);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let causes_p = dir.join("trip_causes.json");
    if !day_p.exists() || !locks_p.exists() || !causes_p.exists() {
        for p in [&day_p, &locks_p, &causes_p] {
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
        let day = read_json(&day_p)?;
        let locks = read_json(&locks_p)?;
        eprintln!(
            "N05_SERVICE {label}/{grid} wall={wall:.2}s locked_end={} transit_comp={}/30020 OK",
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
        &format!("N05_SERVICE {label}/{grid} contract failed"),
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
    require(veh_res == 0 && pax_res == 0 && t_req == 30020, "conservation residual != 0")?;
    Ok(json!({
        "vehicles_offered": offered,
        "vehicles_exited": exited,
        "on_road_end": on_road,
        "pending_entry_end": pending,
        "vehicle_conservation_residual": veh_res,
        "locked_end": locks["locked_end"],
        "transit_requested": t_req,
        "transit_completed": t_comp,
        "transit_completion_pct": 100.0 * t_comp as f64 / t_req as f64,
        "transit_unreachable": t_unr,
        "transit_unfinished": t_unf,
        "transit_stranded": t_str,
        "transit_stranded_pct": 100.0 * t_str as f64 / t_req as f64,
        "passenger_conservation_residual": pax_res,
        "wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "state_sha256": state_hashes(day)?,
        "car_travel_time_s": day["car_travel_time_s"],
    }))
}

fn cmd_service(bins: &Path, s3_inputs: &Path, work_dir: &Path, out_dir: &Path) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let bins_c = fs::canonicalize(bins).map_err(|e| e.to_string())?;
    let solver_sha = file_sha(&bins_c.join(SOLVER))?;
    let h = Harness::with_extra(root.clone(), bins_c.clone(), &["metroflow-native-city"])?;
    fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let work_dir = work_dir.canonicalize().map_err(|e| e.to_string())?;

    let orig_city_p = s3_inputs.join("sim/fabric_compact_river_s11/city.json");
    require(file_sha(&orig_city_p)? == ORIG_CITY_PIN, "orig city SHA mismatch")?;
    let prep = work_dir.join("prepared");
    fs::create_dir_all(&prep).map_err(|e| e.to_string())?;
    let plat_city_p = prep.join("platform_city.json");
    if !plat_city_p.exists() {
        let out = Command::new(bins_c.join("metroflow-morph-city"))
            .args(["feeder-platforms", &path(&orig_city_p)?, &path(&plat_city_p)?])
            .output()
            .map_err(|e| e.to_string())?;
        require(out.status.success(), "feeder-platforms failed")?;
    }
    require(file_sha(&plat_city_p)? == PLAT_CITY_PIN, "platform city SHA mismatch")?;

    let plat_native = prep.join("plat_native_125");
    if !plat_native.join("manifest.json").exists() {
        let out = Command::new(bins_c.join("metroflow-native-city"))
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
    write(&m_c_125, &closure_man_125)?;
    write(&m_nc_125, &noclosure_man_125)?;

    if !mm_c_125.exists() {
        let out = Command::new(bins_c.join("metroflow-qim-mm-prepare"))
            .args([
                path(&root)?,
                path(&root.join("scenarios/morph/matrix.json"))?,
                "morph_weekday_a".into(),
                path(&m_c_125)?,
                "arterial-feeder".into(),
                path(&mm_c_125)?,
                "bridge_urban".into(),
                format!("snapshot={}", path(&plat_city_p)?),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        require(out.status.success(), "mm-prepare closure failed")?;
    }
    if !mm_nc_125.exists() {
        let out = Command::new(bins_c.join("metroflow-qim-mm-prepare"))
            .args([
                path(&root)?,
                path(&root.join("scenarios/morph/matrix.json"))?,
                "morph_weekday_a".into(),
                path(&m_nc_125)?,
                "arterial-feeder".into(),
                path(&mm_nc_125)?,
                "bridge_urban".into(),
                format!("snapshot={}", path(&plat_city_p)?),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        require(out.status.success(), "mm-prepare noclosure failed")?;
    }
    let closure_mm_125 = read_json(&mm_c_125)?;
    let (closure_man_0625, closure_mm_0625) = derive_fine_pair(&closure_man_125, &closure_mm_125)?;
    let m_c_0625 = prep.join("feeder_2160.fine.manifest.json");
    let mm_c_0625 = prep.join("feeder_2160.fine.mm.json");
    write(&m_c_0625, &closure_man_0625)?;
    write(&mm_c_0625, &closure_mm_0625)?;

    // Parallel single-thread solver runs (6 full-day runs total):
    // 1-2: dedicated ROW on coarse & fine
    // 3-4: deterministic repeat of dedicated ROW on coarse & fine
    // 5: dedicated_closed ablation on coarse (separates car-queue isolation from closure transitway)
    // 6: mixed_noclosure_control on coarse (confirms s65-197 closure + mixed traffic is root cause)
    let jobs: Vec<(&str, &str, f64, &Path, &Path, &str)> = vec![
        ("dedicated_row", "coarse", 1.25, &m_c_125, &mm_c_125, ";transit_row=dedicated"),
        ("dedicated_row", "fine", 0.625, &m_c_0625, &mm_c_0625, ";transit_row=dedicated"),
        ("dedicated_row_repeat", "coarse", 1.25, &m_c_125, &mm_c_125, ";transit_row=dedicated"),
        ("dedicated_row_repeat", "fine", 0.625, &m_c_0625, &mm_c_0625, ";transit_row=dedicated"),
        ("dedicated_closed_ablation", "coarse", 1.25, &m_c_125, &mm_c_125, ";transit_row=dedicated_closed"),
        ("mixed_noclosure_control", "coarse", 1.25, &m_nc_125, &mm_nc_125, ""),
    ];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build()
        .map_err(|e| e.to_string())?;
    let results: BTreeMap<(String, String), (Value, Value)> = pool.install(|| {
        jobs.par_iter()
            .map(|&(lbl, gr, st, mp, mmp, extra)| {
                let res = run_service_one(&h, &work_dir, lbl, gr, st, mp, mmp, extra)?;
                Ok(((lbl.to_owned(), gr.to_owned()), res))
            })
            .collect::<Result<BTreeMap<_, _>>>()
    })?;

    // 43,200 s save/resume parity check on dedicated_row coarse (1.25 s).
    let rst_dir = work_dir.join("restart_dedicated_coarse");
    fs::create_dir_all(&rst_dir).map_err(|e| e.to_string())?;
    let state_p = rst_dir.join("state_43200.bin");
    let save_p = rst_dir.join("save.json");
    let res_p = rst_dir.join("resume.json");
    if !res_p.exists() {
        for p in [&state_p, &save_p, &res_p] {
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
            &["--threads=1".into(), "--save".into(), path(&m_c_125)?, "43200".into(), spec.clone(), path(&state_p)?, path(&save_p)?],
            &rst_dir.join("save"),
            None,
            false,
            &[],
        )?;
        h.launch_recorded(
            SOLVER,
            &["--threads=1".into(), "--resume".into(), path(&m_c_125)?, path(&state_p)?, "86400".into(), spec, path(&res_p)?],
            &rst_dir.join("resume"),
            None,
            false,
            &[],
        )?;
    }
    let save_j = read_json(&save_p)?;
    let res_j = read_json(&res_p)?;

    let (ref dc, ref lc) = results[&("dedicated_row".into(), "coarse".into())];
    let (ref df, ref lf) = results[&("dedicated_row".into(), "fine".into())];
    let (ref dcr, ref lcr) = results[&("dedicated_row_repeat".into(), "coarse".into())];
    let (ref dfr, ref lfr) = results[&("dedicated_row_repeat".into(), "fine".into())];
    let (ref dab, ref lab) = results[&("dedicated_closed_ablation".into(), "coarse".into())];
    let (ref dnc, ref lnc) = results[&("mixed_noclosure_control".into(), "coarse".into())];

    let mc = service_metrics(dc, lc)?;
    let mf = service_metrics(df, lf)?;
    let mcr = service_metrics(dcr, lcr)?;
    let mfr = service_metrics(dfr, lfr)?;
    let mab = service_metrics(dab, lab)?;
    let mnc = service_metrics(dnc, lnc)?;

    let repeat_coarse_eq = mc["state_sha256"] == mcr["state_sha256"];
    let repeat_fine_eq = mf["state_sha256"] == mfr["state_sha256"];
    let restart_43200_eq = save_j["sha256"] == mc["state_sha256"][1]
        && res_j["state_digests"][0]["sha256"] == mc["state_sha256"][3];
    let denom = as_int(&mc["vehicles_offered"], "denom")? as f64;
    let ref_cf = refinement(dc, df, denom, 24)?;

    let gate_pass = mc["transit_unreachable"] == 0
        && mf["transit_unreachable"] == 0
        && mc["locked_end"] == 0
        && mf["locked_end"] == 0
        && mc["transit_completion_pct"].as_f64().unwrap_or(0.0) >= 98.5
        && mf["transit_completion_pct"].as_f64().unwrap_or(0.0) >= 98.5
        && mc["transit_stranded_pct"].as_f64().unwrap_or(100.0) <= 0.5
        && mf["transit_stranded_pct"].as_f64().unwrap_or(100.0) <= 0.5
        && repeat_coarse_eq
        && repeat_fine_eq
        && restart_43200_eq
        && ref_cf["passed"] == true;

    write_portable_json(
        &out_dir.join("dedicated_row_closure.json"),
        &json!({
            "schema": "metroflow_q09_service_dedicated_row_v1",
            "node": "N05_SERVICE_ROW",
            "resolves_blocker": "B06_FEEDER_MIXED_TRAFFIC_GRIDLOCK",
            "solver_sha256": solver_sha,
            "platform_city_sha256": PLAT_CITY_PIN,
            "s65_197_general_traffic_closure_cells": s65_cells,
            "arm": "feeder_2160_dedicated_bus_row",
            "spec_suffix": ";source=causal;clock=anchors;transit_row=dedicated",
            "coarse_1.25s": mc,
            "fine_0.625s": mf,
            "repeat_coarse_bit_identical": repeat_coarse_eq,
            "repeat_fine_bit_identical": repeat_fine_eq,
            "restart_43200_coarse_bit_identical": restart_43200_eq,
            "refinement_1.25_to_0.625": ref_cf,
            "gate_pass": gate_pass,
        }),
    )?;

    let q08_serv = read_json(&root.join("results/q08_dag_closeout_20261213/SERVICE/service_arms.json"))?;
    let q08_f2160 = &q08_serv["arms"]["feeder_2160"]["grids"]["coarse"];
    write_portable_json(
        &out_dir.join("hypothesis_ablation.json"),
        &json!({
            "schema": "metroflow_q09_service_hypothesis_ablation_v1",
            "node": "N05_SERVICE_ROW",
            "question": "Separate mixed-traffic car-queue coupling from s65-197 arterial closure impact on feeder_2160 transit gridlock.",
            "arms_coarse_1.25s": {
                "q08_mixed_closure_historical_reference": {
                    "locked_end": q08_f2160["locked_end"],
                    "transit_completed": q08_f2160["transit"]["completed"],
                    "transit_completion_pct": q08_f2160["transit"]["completion_pct"],
                    "source": "results/q08_dag_closeout_20261213/SERVICE/service_arms.json",
                },
                "mixed_noclosure_control": mnc,
                "dedicated_row_also_closed_on_s65_197": mab,
                "dedicated_row_transitway_open": mc,
            },
        }),
    )?;

    eprintln!(
        "N05_SERVICE COMPLETE: gate_pass={gate_pass} coarse_comp={:.2}% fine_comp={:.2}% locked=({},{}) repeat=({},{}) restart={restart_43200_eq} ref={}",
        mc["transit_completion_pct"].as_f64().unwrap_or(0.0),
        mf["transit_completion_pct"].as_f64().unwrap_or(0.0),
        mc["locked_end"],
        mf["locked_end"],
        repeat_coarse_eq,
        repeat_fine_eq,
        ref_cf["passed"]
    );
    require(gate_pass, "N05_SERVICE_ROW gate failed")?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, bins, input_root, work_dir, out_dir] if cmd == "route" => {
            cmd_route(Path::new(bins), Path::new(input_root), Path::new(work_dir), Path::new(out_dir))
        }
        [cmd, bins, s3_inputs, work_dir, out_dir] if cmd == "service" => {
            cmd_service(Path::new(bins), Path::new(s3_inputs), Path::new(work_dir), Path::new(out_dir))
        }
        _ => Err("usage: metroflow-q09-route-service [route BINS INPUT WORK OUT | service BINS S3_INPUTS WORK OUT]".into()),
    }
}
