//! Native Rust SERVICE node driver and 2x2 factorial transit supply analyzer.
//!
//! Evaluates 4 supply arms on the s65-197 [07:00, 10:00) closure across 1.25 s and 0.625 s
//! under identical `source=causal;clock=anchors` fixed car routing (`METROFLOW_QIM_EVENT_FAST` unset):
//!   1. `orig_540`    : Original 24-stop network, 4 arterial lines x 135 runs = 540 runs (reused/verified from TRIP)
//!   2. `orig_2160`   : Original 24-stop network, 4 arterial lines x 540 runs [21600, 86400) @ 120 s = 2,160 runs
//!   3. `feeder_540`  : Split bridge-platform + feeder 36-stop network, 10 lines x 54 runs [21600, 79200) = 540 runs
//!   4. `feeder_2160` : Split bridge-platform + feeder 36-stop network, 10 lines x 216 runs [21600, 86400) @ 300 s = 2,160 runs
//! Plus 1 deterministic repeat run on 1.25 s and 0.625 s for `feeder_2160` (8 new full-day runs <= 10 DAG cap).
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, reseal, write, Harness},
    qim_converge, qim_plan, read_json, require, Result,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
};

const SOLVER: &str = "metroflow-qim-run";
const OBS_CERT: &str = "METROFLOW_QIM_QUEUE_CERT";
const OBS_CAUSES: &str = "METROFLOW_QIM_TRIP_CAUSES";
const ENV_FAST: &str = "METROFLOW_QIM_EVENT_FAST";
const ANCHOR_SUFFIX: &str = ";source=causal;clock=anchors";
const HORIZON: f64 = 86400.0;
const HARD_WALL_S: f64 = 7200.0;
const HARD_MEM_BYTES: u64 = 8 << 30;

const ORIG_CITY_PIN: &str = "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3";
const PLAT_CITY_PIN: &str = "44ca662be5d03a5dbeff0c5f2d017ec0e9153c00d40d4f5abf1223fd39c83b98";
const DEMAND_KEYS: [&str; 10] = [
    "config",
    "constants",
    "freight",
    "freight_profile",
    "homes",
    "labels",
    "laws",
    "modes",
    "profiles",
    "targets",
];

fn as_int(val: &Value, lbl: &str) -> Result<u64> {
    if let Some(u) = val.as_u64() {
        return Ok(u);
    }
    let f = val.as_f64().ok_or_else(|| format!("missing {lbl}"))?;
    require(f.is_finite() && f >= 0.0 && f.fract() == 0.0, lbl)?;
    Ok(f as u64)
}

fn scale_mm_departures(
    base_mm: &Value,
    target_per_line: usize,
    start_s: f64,
    end_s: f64,
    service_label: &str,
    step_s_manifest: &Value,
) -> Result<Value> {
    let mut mm = base_mm.clone();
    let lines = mm["service"]["lines"]
        .as_array_mut()
        .ok_or("mm service lines")?;
    require(!lines.is_empty(), "empty bus lines")?;
    let n_lines = lines.len();
    let headway = (end_s - start_s) / target_per_line as f64;
    require(headway > 0.0 && headway.is_finite(), "invalid headway")?;
    let mut deps = Vec::with_capacity(target_per_line);
    for k in 0..target_per_line {
        deps.push(start_s + k as f64 * headway);
    }
    let groups = step_s_manifest["static"]["groups"]
        .as_array()
        .ok_or("manifest groups")?;
    let mut total_runs = 0usize;
    let mut total_bus_km = 0.0f64;
    for l in lines.iter_mut() {
        let mut route_len_m = 0.0f64;
        for leg in l["legs"].as_array().ok_or("line legs")? {
            for cell in leg.as_array().ok_or("leg cells")? {
                let ci = cell.as_u64().ok_or("cell u64")? as usize;
                route_len_m += groups[ci][0].as_f64().ok_or("cell len")?;
            }
        }
        l["departures"] = json!(deps);
        total_runs += target_per_line;
        total_bus_km += target_per_line as f64 * route_len_m / 1000.0;
    }
    require(
        total_runs == n_lines * target_per_line,
        "unexpected total runs",
    )?;
    mm["service"]["id"] = json!(service_label);
    mm["service"]["runs"] = json!(total_runs);
    mm["service"]["bus_km"] = json!(total_bus_km);
    mm["manifest_static_identity"] = step_s_manifest["static"]["identity"].clone();
    reseal(&mut mm, "identity")?;
    Ok(mm)
}

fn derive_fine_pair(man_125: &Value, mm_125: &Value) -> Result<(Value, Value)> {
    let mut m = man_125.clone();
    let mut mm = mm_125.clone();
    m["static"]["step_s"] = json!(0.625);
    mm["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    reseal(&mut mm, "identity")?;
    Ok((m, mm))
}

fn add_s65_197_closure(man: &mut Value) -> Result<[usize; 2]> {
    let link_ids = man["static"]["link_ids"]
        .as_array()
        .ok_or("link_ids")?;
    let c0 = link_ids
        .iter()
        .position(|v| v == "s65-197|0")
        .ok_or("missing s65-197|0")?;
    let c1 = link_ids
        .iter()
        .position(|v| v == "s65-197|1")
        .ok_or("missing s65-197|1")?;
    man["static"]["windows"] = json!([[c0, 25200.0, 36000.0, 0.0], [c1, 25200.0, 36000.0, 0.0]]);
    reseal(&mut man["static"], "identity")?;
    Ok([c0, c1])
}

fn prepare_arms(
    root: &Path,
    bins: &Path,
    input_root: &Path,
    s3_inputs: &Path,
    work_dir: &Path,
) -> Result<Value> {
    let orig_city_p = s3_inputs.join("sim/fabric_compact_river_s11/city.json");
    require(file_sha(&orig_city_p)? == ORIG_CITY_PIN, "orig city SHA mismatch")?;

    let prep_dir = work_dir.join("prepared");
    fs::create_dir_all(&prep_dir).map_err(|e| e.to_string())?;
    let plat_city_p = prep_dir.join("platform_city.json");
    if !plat_city_p.exists() {
        let out = Command::new(bins.join("metroflow-morph-city"))
            .arg("feeder-platforms")
            .arg(&orig_city_p)
            .arg(&plat_city_p)
            .output()
            .map_err(|e| format!("feeder-platforms: {e}"))?;
        require(
            out.status.success(),
            &format!("feeder-platforms failed: {}", String::from_utf8_lossy(&out.stderr)),
        )?;
    }
    require(file_sha(&plat_city_p)? == PLAT_CITY_PIN, "platform city SHA mismatch")?;

    // Verify pre/post road-split correspondence in Rust.
    let orig_city = read_json(&orig_city_p)?;
    let plat_city = read_json(&plat_city_p)?;
    for k in ["blocks", "portals", "requested_population", "unplaced_residents"] {
        require(
            orig_city[k] == plat_city[k],
            &format!("platform split mutated {k}"),
        )?;
    }
    let find_s65 = |c: &Value| -> Result<Value> {
        c["roadmap"]["sections"]
            .as_array()
            .ok_or("sections")?
            .iter()
            .find(|s| s["id"] == "s65-197")
            .cloned()
            .ok_or_else(|| "missing s65-197".into())
    };
    require(
        find_s65(&orig_city)? == find_s65(&plat_city)?,
        "s65-197 geometry altered by bridge platform split",
    )?;

    // Prepare platform 1.25 s base manifest via metroflow-native-city.
    let plat_native_dir = prep_dir.join("plat_native_125");
    if !plat_native_dir.join("manifest.json").exists() {
        let out = Command::new(bins.join("metroflow-native-city"))
            .args([
                "prepare",
                &path(&root.join("scenarios/morph/matrix.json"))?,
                "morph_weekday_a",
                "4",
                "1.25",
                &path(&plat_native_dir)?,
                &path(&plat_city_p)?,
            ])
            .output()
            .map_err(|e| format!("metroflow-native-city prepare: {e}"))?;
        require(
            out.status.success(),
            &format!(
                "metroflow-native-city prepare failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ),
        )?;
    }

    // Apply s65-197 [25200, 36000) closure to platform 1.25 s manifest.
    let mut plat_man_125 = read_json(&plat_native_dir.join("manifest.json"))?;
    let plat_s65_cells = add_s65_197_closure(&mut plat_man_125)?;

    // Verify demand & closure equivalence against original 1.25 s connected manifest.
    let orig_man_125_p = input_root.join("connected/closure0.manifest.sparse.json");
    let orig_mm_125_p = input_root.join("connected/closure0.mm.json");
    let orig_man_125 = read_json(&orig_man_125_p)?;
    let orig_mm_125 = read_json(&orig_mm_125_p)?;
    require(
        orig_man_125["static"]["groups"][3116] == plat_man_125["static"]["groups"][plat_s65_cells[0]]
            && orig_man_125["static"]["groups"][3117] == plat_man_125["static"]["groups"][plat_s65_cells[1]],
        "platform split altered s65-197 link parameters",
    )?;
    for k in DEMAND_KEYS {
        require(
            orig_man_125["calendar"][k] == plat_man_125["calendar"][k],
            &format!("platform split altered calendar.{k}"),
        )?;
    }

    let plat_man_125_p = prep_dir.join("feeder_2160.125.manifest.json");
    fs::write(
        &plat_man_125_p,
        serde_json::to_vec(&plat_man_125).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // Build feeder_2160 1.25 s mm.json via metroflow-qim-mm-prepare.
    let plat_mm_2160_125_p = prep_dir.join("feeder_2160.125.mm.json");
    if !plat_mm_2160_125_p.exists() {
        let out = Command::new(bins.join("metroflow-qim-mm-prepare"))
            .arg(root)
            .arg(root.join("scenarios/morph/matrix.json"))
            .arg("morph_weekday_a")
            .arg(&plat_man_125_p)
            .arg("arterial-feeder")
            .arg(&plat_mm_2160_125_p)
            .arg("bridge_urban")
            .arg(format!("snapshot={}", path(&plat_city_p)?))
            .output()
            .map_err(|e| format!("mm-prepare: {e}"))?;
        require(
            out.status.success(),
            &format!("mm-prepare failed: {}", String::from_utf8_lossy(&out.stderr)),
        )?;
    }
    let plat_mm_2160_125 = read_json(&plat_mm_2160_125_p)?;
    require(
        plat_mm_2160_125["service"]["runs"] == 2160
            && plat_mm_2160_125["service"]["lines"].as_array().is_some_and(|a| a.len() == 10)
            && plat_mm_2160_125["service"]["stops"] == 36,
        "unexpected feeder_2160 mm metadata",
    )?;

    // Build orig_2160 (4 arterial lines x 540 runs in [21600, 86400) @ 120 s = 2160 runs).
    let orig_mm_2160_125 = scale_mm_departures(
        &orig_mm_125,
        540,
        21600.0,
        86400.0,
        "arterial-high-2160-fullspan",
        &orig_man_125,
    )?;
    // Build feeder_540 (10 lines x 54 runs in [21600, 79200) = 540 runs).
    let feeder_mm_540_125 = scale_mm_departures(
        &plat_mm_2160_125,
        54,
        21600.0,
        79200.0,
        "arterial-feeder-540-basespan",
        &plat_man_125,
    )?;

    // Write 1.25 s and 0.625 s manifests & mms for the 3 new arms.
    let write_pair = |name: &str, m125: &Value, mm125: &Value| -> Result<Value> {
        let (m0625, mm0625) = derive_fine_pair(m125, mm125)?;
        let p_m1 = prep_dir.join(format!("{name}.coarse.manifest.json"));
        let p_mm1 = prep_dir.join(format!("{name}.coarse.mm.json"));
        let p_m2 = prep_dir.join(format!("{name}.fine.manifest.json"));
        let p_mm2 = prep_dir.join(format!("{name}.fine.mm.json"));
        fs::write(&p_m1, serde_json::to_vec(m125).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::write(&p_mm1, serde_json::to_vec(mm125).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::write(&p_m2, serde_json::to_vec(&m0625).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::write(&p_mm2, serde_json::to_vec(&mm0625).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(json!({
            "coarse": {"manifest_sha256": file_sha(&p_m1)?, "mm_sha256": file_sha(&p_mm1)?},
            "fine": {"manifest_sha256": file_sha(&p_m2)?, "mm_sha256": file_sha(&p_mm2)?},
            "lines": mm125["service"]["lines"].as_array().map_or(0, Vec::len),
            "stops": mm125["service"]["stops"],
            "runs": as_int(&mm125["service"]["runs"], "mm runs")?,
            "bus_km": mm125["service"]["bus_km"],
            "seat_runs": as_int(&mm125["service"]["runs"], "mm runs")? * 60,
            "seat_km": mm125["service"]["bus_km"].as_f64().unwrap_or(0.0) * 60.0,
            "residents_within_s": mm125["service"]["residents_within_s"],
        }))
    };

    let info_orig_2160 = write_pair("orig_2160", &orig_man_125, &orig_mm_2160_125)?;
    let info_feeder_540 = write_pair("feeder_540", &plat_man_125, &feeder_mm_540_125)?;
    let info_feeder_2160 = write_pair("feeder_2160", &plat_man_125, &plat_mm_2160_125)?;

    let prep_meta = json!({
        "orig_city_sha256": ORIG_CITY_PIN,
        "platform_city_sha256": PLAT_CITY_PIN,
        "pre_post_split_invariance": {
            "blocks_and_portals_identical": true,
            "s65_197_section_identical": true,
            "s65_197_cells_orig": [3116, 3117],
            "s65_197_cells_platform": plat_s65_cells,
            "calendar_demand_keys_identical": true,
            "calendar_demand_keys_checked": DEMAND_KEYS,
        },
        "arms": {
            "orig_540": {
                "lines": orig_mm_125["service"]["lines"].as_array().map_or(0, Vec::len),
                "stops": orig_mm_125["service"]["stops"],
                "runs": orig_mm_125["service"]["runs"],
                "bus_km": orig_mm_125["service"]["bus_km"],
                "seat_runs": 540 * 60,
                "seat_km": orig_mm_125["service"]["bus_km"].as_f64().unwrap_or(0.0) * 60.0,
                "residents_within_s": orig_mm_125["service"]["residents_within_s"],
            },
            "orig_2160": info_orig_2160,
            "feeder_540": info_feeder_540,
            "feeder_2160": info_feeder_2160,
        },
    });
    fs::write(
        prep_dir.join("prep_meta.json"),
        serde_json::to_vec_pretty(&prep_meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(prep_meta)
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

fn run_service_job(
    h: &Harness,
    work_dir: &Path,
    arm: &str,
    grid: &str,
    sub_label: &str,
) -> Result<()> {
    let step = if grid == "coarse" { 1.25 } else { 0.625 };
    let prep = work_dir.join("prepared");
    let man = prep.join(format!("{arm}.{grid}.manifest.json"));
    let mm = prep.join(format!("{arm}.{grid}.mm.json"));
    let dir = work_dir.join("runs").join(sub_label).join(grid);
    let sum_p = dir.join("summary.json");
    if sum_p.exists() {
        let s = read_json(&sum_p)?;
        require(s["label"] == sub_label && s["grid"] == grid, "cached service summary mismatch")?;
        eprintln!("SERVICE skip already-completed {sub_label}/{grid}");
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day_p = dir.join("day.json");
    let locks_p = dir.join("day.locks.json");
    let causes_p = dir.join("trip_causes.json");
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        ANCHOR_SUFFIX,
        path(&mm)?
    );
    let args = vec![
        "--threads=1".into(),
        path(&man)?,
        "86400".into(),
        path(&day_p)?,
        "28800,43200,64800,86400".into(),
        spec,
    ];
    let extras = vec![
        (OBS_CERT, path(&locks_p)?),
        (OBS_CAUSES, path(&causes_p)?),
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
        &format!("SERVICE {sub_label}/{grid}: contract failed"),
    )?;
    write(
        &sum_p,
        &json!({
            "arm": arm,
            "label": sub_label,
            "grid": grid,
            "step_s": step,
            "wall_s": wall,
            "peak_rss_bytes": rss,
            "executable_sha256": day["executable_sha256"],
            "manifest_sha256": file_sha(&man)?,
            "mm_sha256": file_sha(&mm)?,
            "state_sha256": hashes,
            "day_sha256": file_sha(&day_p)?,
            "locks_sha256": file_sha(&locks_p)?,
            "causes_sha256": file_sha(&causes_p)?,
        }),
    )?;
    eprintln!(
        "SERVICE {sub_label}/{grid} wall={wall:.2}s rss={rss} transit_completed={}/30020 OK",
        day["multimodal"]["by_mode"]["transit"]["completed"]
    );
    Ok(())
}

#[derive(Clone, Debug)]
struct PaxRow {
    key: String,
    status: String,
    wait_s: f64,
    denied: u64,
}

fn load_trip_causes(causes_path: &Path) -> Result<Vec<PaxRow>> {
    let doc = read_json(causes_path)?;
    let arr = doc["requests"].as_array().ok_or("trip_causes requests")?;
    require(arr.len() == 30020, &format!("expected 30020 requests, got {}", arr.len()))?;
    // First pass: map (outward_leg, outward_slot) -> canonical manifest-independent person key
    // so sparse (orig_*) and full (feeder_*) manifests pair 1-to-1 on identical OD + release bits.
    let mut out_key: BTreeMap<(u64, u64), String> = BTreeMap::new();
    for r in arr {
        if r["direction"].as_str() == Some("outward") {
            let oleg = as_int(&r["outward_leg"], "outward_leg")?;
            let oslot = as_int(&r["outward_slot"], "outward_slot")?;
            let ob = r["origin_block"].as_str().ok_or("origin_block")?;
            let od = as_int(&r["origin_door"], "origin_door")?;
            let db = r["dest_block"].as_str().ok_or("dest_block")?;
            let dd = as_int(&r["dest_door"], "dest_door")?;
            let purp = r["purpose"].as_str().ok_or("purpose")?;
            let rel = r["release_s"].as_f64().ok_or("outward release_s")?;
            let k = format!("{ob}:{od}:{db}:{dd}:{purp}:{oslot}:{:016x}", rel.to_bits());
            let prev = out_key.insert((oleg, oslot), k);
            require(prev.is_none(), "duplicate outward (leg, slot)")?;
        }
    }
    require(out_key.len() == 15010, &format!("expected 15010 outward rows, got {}", out_key.len()))?;
    let mut out = Vec::with_capacity(30020);
    for r in arr {
        let oleg = as_int(&r["outward_leg"], "outward_leg")?;
        let oslot = as_int(&r["outward_slot"], "outward_slot")?;
        let dir = r["direction"].as_str().ok_or("direction")?;
        let base = out_key.get(&(oleg, oslot)).ok_or("missing parent outward key")?;
        let key = format!("{base}:{dir}");
        let status = r["terminal_status"]
            .as_str()
            .ok_or("terminal_status")?
            .to_owned();
        let wait_s = r["wait_s"].as_f64().unwrap_or(0.0);
        let denied = r
            .get("denied_total")
            .and_then(|v| as_int(v, "denied_total").ok())
            .unwrap_or(0);
        out.push(PaxRow {
            key,
            status,
            wait_s,
            denied,
        });
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    for w in out.windows(2) {
        require(w[0].key != w[1].key, "duplicate canonical passenger key")?;
    }
    Ok(out)
}

fn coarse_status(s: &str) -> &'static str {
    if s == "completed" {
        "completed"
    } else if s.starts_with("unreachable") {
        "unreachable"
    } else if s.starts_with("stranded") {
        "stranded"
    } else {
        "other_unfinished"
    }
}

fn analyze(
    s3_inputs: &Path,
    clock_work: &Path,
    service_work: &Path,
    out_dir: &Path,
) -> Result<()> {
    let prep = read_json(&service_work.join("prepared/prep_meta.json"))?;
    let arms = ["orig_540", "orig_2160", "feeder_540", "feeder_2160"];
    let grids = ["coarse", "fine"];

    // Run diagnose-mm on feeder_2160 1.25 s to confirm connected-component unreachable == 0.
    let diag_out = qim_converge::command(&[
        "diagnose-mm".into(),
        path(&service_work.join("prepared/platform_city.json"))?,
        path(&service_work.join("prepared/feeder_2160.coarse.mm.json"))?,
        path(&service_work.join("runs/feeder_2160/coarse/day.json"))?,
        "--manifest".into(),
        path(&service_work.join("prepared/feeder_2160.coarse.manifest.json"))?,
    ])?;
    require(
        diag_out["doors_unreachable_active"] == 0
            && diag_out["manifest_bus_attribution"]["bus_total_no_stop_unreachable"] == 0,
        "feeder_2160 diagnose-mm reported unreachable doors",
    )?;
    // Also verify orig_city baseline diagnose-mm.
    let diag_orig = qim_converge::command(&[
        "diagnose-mm".into(),
        path(&s3_inputs.join("sim/fabric_compact_river_s11/city.json"))?,
        path(&service_work.join("prepared/orig_2160.coarse.mm.json"))?,
        path(&service_work.join("runs/orig_2160/coarse/day.json"))?,
        "--manifest".into(),
        path(&service_work.join("prepared/orig_2160.coarse.manifest.json"))?,
    ])?;

    let mut days: BTreeMap<(String, String), Value> = BTreeMap::new();
    let mut locks: BTreeMap<(String, String), Value> = BTreeMap::new();
    let mut sums: BTreeMap<(String, String), Value> = BTreeMap::new();
    let mut causes: BTreeMap<(String, String), Vec<PaxRow>> = BTreeMap::new();

    for g in grids {
        let base_dir = clock_work.join("trip_runs").join(g);
        days.insert(("orig_540".into(), g.into()), read_json(&base_dir.join("day.json"))?);
        locks.insert(("orig_540".into(), g.into()), read_json(&base_dir.join("day.locks.json"))?);
        sums.insert(("orig_540".into(), g.into()), read_json(&base_dir.join("summary.json"))?);
        causes.insert(
            ("orig_540".into(), g.into()),
            load_trip_causes(&base_dir.join("trip_causes.json"))?,
        );
        for arm in ["orig_2160", "feeder_540", "feeder_2160"] {
            let d = service_work.join("runs").join(arm).join(g);
            days.insert((arm.into(), g.into()), read_json(&d.join("day.json"))?);
            locks.insert((arm.into(), g.into()), read_json(&d.join("day.locks.json"))?);
            sums.insert((arm.into(), g.into()), read_json(&d.join("summary.json"))?);
            causes.insert(
                (arm.into(), g.into()),
                load_trip_causes(&d.join("trip_causes.json"))?,
            );
        }
    }

    // Verify deterministic repeat parity for feeder_2160 on both grids.
    let mut repeat_parity = json!({});
    for g in grids {
        let r1 = &sums[&("feeder_2160".into(), g.into())];
        let r2 = read_json(&service_work.join("runs/feeder_2160_repeat").join(g).join("summary.json"))?;
        let d1 = &days[&("feeder_2160".into(), g.into())];
        let d2 = read_json(&service_work.join("runs/feeder_2160_repeat").join(g).join("day.json"))?;
        let exact_hashes = r1["state_sha256"] == r2["state_sha256"];
        let exact_transit = d1["multimodal"]["by_mode"]["transit"] == d2["multimodal"]["by_mode"]["transit"];
        require(exact_hashes && exact_transit, &format!("feeder_2160 repeat diverged on {g}"))?;
        repeat_parity[g] = json!({
            "run1_wall_s": r1["wall_s"],
            "run2_wall_s": r2["wall_s"],
            "run1_rss_bytes": r1["peak_rss_bytes"],
            "run2_rss_bytes": r2["peak_rss_bytes"],
            "state_sha256_bit_identical": exact_hashes,
            "transit_ledger_identical": exact_transit,
        });
    }

    // Write raw 30,020-row paired passenger CSV outside repo and pin its SHA-256.
    let raw_pax_p = service_work.join("raw_paired_passengers_30020.csv");
    {
        let mut w = BufWriter::new(File::create(&raw_pax_p).map_err(|e| e.to_string())?);
        writeln!(
            w,
            "key,orig_540_c,orig_2160_c,feeder_540_c,feeder_2160_c,orig_540_f,orig_2160_f,feeder_540_f,feeder_2160_f"
        )
        .map_err(|e| e.to_string())?;
        let b_c = &causes[&("orig_540".into(), "coarse".into())];
        for i in 0..30020 {
            let k = &b_c[i].key;
            for arm in arms {
                for g in grids {
                    require(
                        causes[&(arm.into(), g.into())][i].key == *k,
                        &format!("passenger key alignment mismatch at row {i}"),
                    )?;
                }
            }
            writeln!(
                w,
                "{k},{},{},{},{},{},{},{},{}",
                coarse_status(&causes[&("orig_540".into(), "coarse".into())][i].status),
                coarse_status(&causes[&("orig_2160".into(), "coarse".into())][i].status),
                coarse_status(&causes[&("feeder_540".into(), "coarse".into())][i].status),
                coarse_status(&causes[&("feeder_2160".into(), "coarse".into())][i].status),
                coarse_status(&causes[&("orig_540".into(), "fine".into())][i].status),
                coarse_status(&causes[&("orig_2160".into(), "fine".into())][i].status),
                coarse_status(&causes[&("feeder_540".into(), "fine".into())][i].status),
                coarse_status(&causes[&("feeder_2160".into(), "fine".into())][i].status),
            )
            .map_err(|e| e.to_string())?;
        }
        w.flush().map_err(|e| e.to_string())?;
    }
    let raw_pax_sha = file_sha(&raw_pax_p)?;

    let mut arm_results = json!({});
    let mut csv_rows = vec![
        "arm,grid,step_s,baseline_orig_540_status,arm_status,count,mean_wait_s,total_denied_boardings"
            .to_string(),
    ];

    for arm in arms {
        let mut by_grid = json!({});
        for g in grids {
            let step = if g == "coarse" { 1.25 } else { 0.625 };
            let d = &days[&(arm.into(), g.into())];
            let l = &locks[&(arm.into(), g.into())];
            let s = &sums[&(arm.into(), g.into())];
            let tr = &d["multimodal"]["by_mode"]["transit"];
            let ctrs = &d["multimodal"]["counters"];
            let req = as_int(&tr["requested"], "req")?;
            let comp = as_int(&tr["completed"], "comp")?;
            let unr = as_int(&tr["unreachable"], "unr")?;
            let unf = as_int(&tr["unfinished"], "unf")?;
            let strd = as_int(&tr["stranded"], "strd")?;
            let residual = req as i64 - (comp + unr + unf) as i64;
            require(req == 30020 && residual == 0, "transit conservation failed")?;

            // Transition matrix from orig_540 -> arm on same grid.
            let base_rows = &causes[&("orig_540".into(), g.into())];
            let cur_rows = &causes[&(arm.into(), g.into())];
            let mut trans: BTreeMap<(&'static str, &'static str), (u64, f64, u64)> = BTreeMap::new();
            let mut status_counts: BTreeMap<String, u64> = BTreeMap::new();
            for i in 0..30020 {
                *status_counts.entry(cur_rows[i].status.clone()).or_default() += 1;
                let bs = coarse_status(&base_rows[i].status);
                let cs = coarse_status(&cur_rows[i].status);
                let e = trans.entry((bs, cs)).or_insert((0, 0.0, 0));
                e.0 += 1;
                e.1 += cur_rows[i].wait_s;
                e.2 += cur_rows[i].denied;
            }
            let mut trans_json = json!({});
            for ((bs, cs), (cnt, wsum, den)) in &trans {
                let mw = if *cnt > 0 { wsum / *cnt as f64 } else { 0.0 };
                trans_json[format!("{bs}_to_{cs}")] = json!({
                    "count": cnt,
                    "mean_wait_s": mw,
                    "total_denied_boardings": den,
                });
                csv_rows.push(format!("{arm},{g},{step},{bs},{cs},{cnt},{mw:.3},{den}"));
            }

            let v = &d["vehicles"];
            let v_off: u64 = v["offered"]
                .as_array()
                .ok_or("v offered")?
                .iter()
                .map(|x| as_int(x, "v_off"))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .sum();
            let v_ex = as_int(&d["road_totals"][1], "v_ex")?;
            let v_on = as_int(&v["on_road"], "v_on")?;
            let v_pend = as_int(&v["pending_entry"], "v_pend")?;
            let v_res = v_off as i64 - (v_ex + v_on + v_pend) as i64;
            require(v_res == 0, "vehicle conservation failed in SERVICE")?;

            by_grid[g] = json!({
                "step_s": step,
                "wall_s": s["wall_s"],
                "peak_rss_bytes": s["peak_rss_bytes"],
                "state_sha256": s["state_sha256"],
                "locked_end": l["locked_end"],
                "vehicles": {
                    "offered_total": v_off,
                    "offered_by_mode": v["offered"],
                    "completed_by_mode": v["completed"],
                    "on_road_end": v["on_road"],
                    "pending_entry_end": v["pending_entry"],
                    "conservation_residual": v_res,
                    "car_travel_time_s": d["car_travel_time_s"],
                },
                "transit": {
                    "requested": req,
                    "completed": comp,
                    "completion_pct": 100.0 * comp as f64 / req as f64,
                    "unreachable": unr,
                    "unfinished": unf,
                    "stranded": strd,
                    "stranded_pct": 100.0 * strd as f64 / req as f64,
                    "conservation_residual": residual,
                    "boardings": ctrs["boardings"],
                    "alightings": ctrs["alightings"],
                    "denied_boardings": ctrs["denied_boardings"],
                    "persons_denied_at_least_once": tr["persons_denied_at_least_once"],
                    "door_to_door_s": tr["door_to_door_s"],
                    "wait_incl_unfinished_s": tr["wait_incl_unfinished_s"],
                    "terminal_status_counts": status_counts,
                },
                "transition_from_orig_540": trans_json,
            });
        }
        // Within-arm 1.25 vs 0.625 s refinement using that arm's own coarse vehicle denominator!
        let d_c = &days[&(arm.into(), "coarse".into())];
        let d_f = &days[&(arm.into(), "fine".into())];
        let arm_d0 = d_c["road_totals"][0].as_f64().ok_or("arm D0")?;
        let ref_125_0625 = refinement(d_c, d_f, arm_d0, 24)?;
        arm_results[arm] = json!({
            "supply": prep["arms"][arm],
            "grids": by_grid,
            "refinement_1.25_vs_0.625": {
                "denominator_offered_vehicles": arm_d0 as u64,
                "result": ref_125_0625,
            },
        });
    }

    // Candidate gate evaluation for feeder_2160.
    let f2160_c = &arm_results["feeder_2160"]["grids"]["coarse"]["transit"];
    let f2160_f = &arm_results["feeder_2160"]["grids"]["fine"]["transit"];
    let candidate_gates = json!({
        "candidate_arm": "feeder_2160",
        "connected_component_no_stop_within_access_zero": diag_out["doors_unreachable_active"] == 0,
        "coarse_completion_ge_98_5_pct": f2160_c["completion_pct"].as_f64().unwrap() >= 98.5,
        "fine_completion_ge_98_5_pct": f2160_f["completion_pct"].as_f64().unwrap() >= 98.5,
        "coarse_stranded_le_0_5_pct": f2160_c["stranded_pct"].as_f64().unwrap() <= 0.5,
        "fine_stranded_le_0_5_pct": f2160_f["stranded_pct"].as_f64().unwrap() <= 0.5,
        "conservation_residual_zero_both": f2160_c["conservation_residual"] == 0 && f2160_f["conservation_residual"] == 0,
        "repeat_parity_bit_identical_both": repeat_parity["coarse"]["state_sha256_bit_identical"] == true && repeat_parity["fine"]["state_sha256_bit_identical"] == true,
        "refinement_1.25_vs_0.625_passed": arm_results["feeder_2160"]["refinement_1.25_vs_0.625"]["result"]["passed"] == true,
    });

    let serv_out = out_dir.join("SERVICE");
    fs::create_dir_all(&serv_out).map_err(|e| e.to_string())?;
    let csv_p = serv_out.join("paired_passengers.csv");
    fs::write(&csv_p, (csv_rows.join("\n") + "\n").as_bytes()).map_err(|e| e.to_string())?;
    let csv_sha = file_sha(&csv_p)?;

    let report = json!({
        "schema": "metroflow_q08_service_arms_v1",
        "node": "SERVICE",
        "scope": "2x2 factorial transit supply decomposition ({original 24-stop, split platform+feeder 36-stop} x {540 runs, 2,160 runs}) under identical s65-197 [07:00, 10:00) closure and source=causal;clock=anchors fixed car routing (zero forced mode change, METROFLOW_QIM_EVENT_FAST unset). Because spreading 540 runs over 10 lines changes per-stop frequency vs 4 lines, bus_km, seat_runs, seat_km, and induced road congestion are reported explicitly.",
        "pre_post_split_invariance": prep["pre_post_split_invariance"],
        "diagnose_mm_orig_2160": {
            "doors_unreachable_active": diag_orig["doors_unreachable_active"],
            "bus_total_no_stop_unreachable": diag_orig["manifest_bus_attribution"]["bus_total_no_stop_unreachable"],
        },
        "diagnose_mm_feeder_2160": {
            "doors_unreachable_active": diag_out["doors_unreachable_active"],
            "bus_total_no_stop_unreachable": diag_out["manifest_bus_attribution"]["bus_total_no_stop_unreachable"],
        },
        "raw_paired_passengers_30020_csv_sha256": raw_pax_sha,
        "paired_passengers_csv_sha256": csv_sha,
        "arms": arm_results,
        "feeder_2160_repeat_parity": repeat_parity,
        "candidate_gates": candidate_gates,
    });
    require(
        !report.to_string().contains("/home/"),
        "service_arms.json leaked /home/",
    )?;
    fs::write(
        serv_out.join("service_arms.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    eprintln!("SERVICE analyze OK: 4 arms x 2 grids + 2 repeats verified, paired_passengers.csv sha={csv_sha}");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, bins, input, s3_inputs, work_dir] if cmd == "run" => {
            require(
                std::env::var_os(ENV_FAST).is_none(),
                "unset METROFLOW_QIM_EVENT_FAST before SERVICE runs",
            )?;
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins_p = fs::canonicalize(bins).map_err(|e| e.to_string())?;
            let input_p = fs::canonicalize(input).map_err(|e| e.to_string())?;
            let s3_p = fs::canonicalize(s3_inputs).map_err(|e| e.to_string())?;
            let work_p = PathBuf::from(work_dir);
            fs::create_dir_all(&work_p).map_err(|e| e.to_string())?;
            let work_p = fs::canonicalize(&work_p).map_err(|e| e.to_string())?;
            prepare_arms(&root, &bins_p, &input_p, &s3_p, &work_p)?;
            let h = Harness::with_extra(root, bins_p, &[])?;
            h.unchanged()?;
            // Wave 1 (4 independent 1-thread runs): orig_2160 (c,f) + feeder_540 (c,f)
            // Wave 2 (4 independent 1-thread runs): feeder_2160 (c,f) + feeder_2160_repeat (c,f)
            let waves = [
                [
                    ("orig_2160", "coarse", "orig_2160"),
                    ("orig_2160", "fine", "orig_2160"),
                    ("feeder_540", "coarse", "feeder_540"),
                    ("feeder_540", "fine", "feeder_540"),
                ],
                [
                    ("feeder_2160", "coarse", "feeder_2160"),
                    ("feeder_2160", "fine", "feeder_2160"),
                    ("feeder_2160", "coarse", "feeder_2160_repeat"),
                    ("feeder_2160", "fine", "feeder_2160_repeat"),
                ],
            ];
            for wave in waves {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(4)
                    .build()
                    .map_err(|e| e.to_string())?;
                let res: Vec<Result<()>> = pool.install(|| {
                    wave.par_iter()
                        .map(|&(arm, g, lbl)| run_service_job(&h, &work_p, arm, g, lbl))
                        .collect()
                });
                for r in res {
                    r?;
                }
            }
            h.unchanged()?;
            eprintln!("SERVICE run OK: all 8 new full-day runs completed");
            Ok(())
        }
        [cmd, s3_inputs, clock_work, service_work, out_dir] if cmd == "analyze" => analyze(
            Path::new(s3_inputs),
            Path::new(clock_work),
            Path::new(service_work),
            Path::new(out_dir),
        ),
        _ => Err(
            "usage: metroflow-service-arms run BINS INPUT S3_INPUTS SERVICE_WORK | analyze S3_INPUTS CLOCK_WORK SERVICE_WORK OUT_DIR"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarse_status_maps_paired_return_to_unreachable_without_double_count() {
        assert_eq!(coarse_status("completed"), "completed");
        assert_eq!(coarse_status("unreachable"), "unreachable");
        assert_eq!(coarse_status("unreachable_paired_return"), "unreachable");
        assert_eq!(coarse_status("stranded"), "stranded");
        assert_eq!(coarse_status("waiting"), "other_unfinished");
    }
}
