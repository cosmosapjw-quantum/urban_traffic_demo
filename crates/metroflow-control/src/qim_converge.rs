//! Native Rust convergence utilities: compute ownership census, manifest realization,
//! scenario builders, streaming summaries, and multimodal coverage diagnostics.
//! Zero Python subprocess or fallback.

use crate::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

pub const CONVERGE_SCHEMA: &str = "metroflow_q06_converge_census_v1";

const PYTHON_COMPUTE_TARGETS: &[(&str, &str, &str)] = &[
    ("tools/research/qim_realize.py", "C02", "metroflow qim-realize"),
    ("tools/research/morph_scenarios.py", "C02", "metroflow qim-scenario"),
    ("tools/research/morph_day_summary.py", "C03", "metroflow qim-day-summary"),
    ("tools/research/qim_realization_compare.py", "C03", "metroflow qim-realization-compare"),
    ("tools/research/qim_link_volumes.py", "C03", "metroflow qim-link-volumes"),
    ("frontend/src/metroflow_frontend/zones.py", "C04", "metroflow qim-zones / qim-spatial --zones"),
    ("tools/research/city_fabric_audit.py", "C04", "metroflow-morph-city audit"),
    ("tools/research/street_fabric_v2.py", "C05", "metroflow-morph-city fabric-city"),
    ("tools/research/fabric_calibration.py", "C05", "metroflow-morph-city fabric-calibrate"),
    ("tools/research/fabric_validate.py", "C05", "metroflow-morph-city fabric-validate"),
];

pub(crate) fn write_json_new(path: &Path, val: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    f.write_all(b"\n").map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

fn summarize_receipt(path: &Path) -> Result<Value> {
    let r = read_json(path)?;
    let last_digest = r["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .cloned()
        .unwrap_or(Value::Null);
    Ok(json!({
        "schema": r["schema"],
        "time_s": r["time_s"],
        "step_s": r["step_s"],
        "wall_s": r["wall_s"],
        "peak_rss_bytes": r["peak_rss_bytes"],
        "calendar_legs": r["calendar_legs"],
        "unique_paths": r["unique_paths"],
        "timing_s": r["timing_s"],
        "original_identity": r["original_identity"],
        "model_identity": r["model_identity"],
        "final_state_sha256": last_digest["sha256"],
        "final_state_bytes": last_digest["state_bytes"],
        "route_choice_counters": r["route_choice"]["counters"],
        "persons": r["persons"],
        "vehicles": r["vehicles"],
        "transit_unreachable": r["multimodal"]["by_mode"]["transit"]["unreachable"],
        "transit_unreachable_reasons": r["multimodal"]["by_mode"]["transit"]["unreachable_reasons"],
        "transit_stranded": r["multimodal"]["by_mode"]["transit"]["stranded"],
    }))
}

pub fn census(args: &[String]) -> Result<Value> {
    let mut root = PathBuf::from(".");
    let mut out_path: Option<PathBuf> = None;
    let mut baselines: Vec<(String, PathBuf)> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                require(i + 1 < args.len(), "--root requires a path")?;
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--out" => {
                require(i + 1 < args.len(), "--out requires a path")?;
                out_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--baseline" => {
                require(i + 1 < args.len(), "--baseline requires NAME=PATH")?;
                let (name, path) = args[i + 1]
                    .split_once('=')
                    .ok_or("--baseline must be NAME=PATH")?;
                require(!name.is_empty() && !path.is_empty(), "empty baseline name or path")?;
                baselines.push((name.to_owned(), PathBuf::from(path)));
                i += 2;
            }
            other => return Err(format!("unknown census option: {other}")),
        }
    }

    let mut targets = Vec::with_capacity(PYTHON_COMPUTE_TARGETS.len());
    let mut present_bytes = 0u64;
    for &(rel, stage, rust_target) in PYTHON_COMPUTE_TARGETS {
        let p = root.join(rel);
        let bytes = fs::metadata(&p).map(|m| m.len()).ok();
        if let Some(b) = bytes {
            present_bytes += b;
        }
        targets.push(json!({
            "python_path": rel,
            "present": bytes.is_some(),
            "bytes": bytes,
            "migration_stage": stage,
            "rust_target": rust_target,
        }));
    }

    let mut frontend_py = BTreeMap::<String, u64>::new();
    let fe_dir = root.join("frontend/src/metroflow_frontend");
    if let Ok(entries) = fs::read_dir(&fe_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("py") {
                if let (Some(name), Ok(meta)) = (p.file_name().and_then(|s| s.to_str()), e.metadata()) {
                    frontend_py.insert(name.to_owned(), meta.len());
                }
            }
        }
    }

    let mut baseline_map = BTreeMap::<String, Value>::new();
    for (name, path) in baselines {
        require(
            baseline_map.insert(name.clone(), summarize_receipt(&path)?).is_none(),
            &format!("duplicate baseline name: {name}"),
        )?;
    }

    let doc = json!({
        "schema": CONVERGE_SCHEMA,
        "control_language": "Rust",
        "python_runtime_dependency": "none",
        "architecture_boundary": "Rust backend - Python presentation frontend",
        "python_compute_targets": targets,
        "python_compute_total_bytes": present_bytes,
        "frontend_python_files_bytes": frontend_py,
        "baselines": baseline_map,
    });
    if let Some(p) = out_path {
        write_json_new(&p, &doc)?;
    }
    Ok(doc)
}

pub fn command(args: &[String]) -> Result<Value> {
    match args.first().map(String::as_str) {
        Some("census") => census(&args[1..]),
        Some("diagnose-mm") => diagnose_mm(&args[1..]),
        _ => Err("usage: metroflow qim-converge census [--root REPO] [--baseline NAME=RECEIPT]... [--out FILE] | diagnose-mm CITY_JSON MM_JSON [RECEIPT_JSON] [--manifest FILE] [--out FILE]".into()),
    }
}

fn write_compact_json(path: &Path, val: &Value, create_new: bool) -> Result<String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
    let mut opt = OpenOptions::new();
    opt.write(true);
    if create_new {
        opt.create_new(true);
    } else {
        opt.create(true).truncate(true);
    }
    let mut f = opt
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    Ok(sha(&bytes))
}

fn py_float_str(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}

/// Native realization behind the qim_realize.py compatibility entry point:
/// Adds calendar.realization = "systematic_integer_v1" without altering factor tables or identities.
pub fn qim_realize(args: &[String]) -> Result<Value> {
    require(args.len() == 2, "usage: metroflow qim-realize MANIFEST OUT")?;
    let src = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let source_sha = file_sha(src)?;
    let mut manifest = read_json(src)?;
    require(
        manifest["schema"] == "metroflow_native_declaration_v1",
        "not a native declaration",
    )?;
    let cal = manifest["calendar"]
        .as_object_mut()
        .ok_or("manifest.calendar missing")?;
    require(
        !cal.contains_key("realization"),
        "the calendar already declares a realization",
    )?;
    cal.insert("realization".to_owned(), json!("systematic_integer_v1"));
    let output_sha = write_compact_json(out, &manifest, true)?;
    Ok(json!({
        "source_sha256": source_sha,
        "output_sha256": output_sha,
        "static_identity": manifest["static"]["identity"],
        "realization": "systematic_integer_v1",
    }))
}

fn hierarchy_rank(h: &str) -> Result<u8> {
    match h {
        "local" => Ok(0),
        "collector" => Ok(1),
        "arterial" => Ok(2),
        "expressway" => Ok(3),
        other => Err(format!("unknown section hierarchy: {other}")),
    }
}

/// Compute minimum directed storage-cycle girth (in 5 m car footprints) among simple cycles
/// incident to `focus_nodes` on the open directed link graph (`Theorem R02.2 / Corollary R02.3`).
fn min_storage_cycle_girth(
    manifest: &Value,
    closed_links: &[usize],
    focus_nodes: &[String],
) -> Option<Value> {
    let st = &manifest["static"];
    let arcs = st["route_arcs"].as_array()?;
    let groups = st["groups"].as_array()?;
    if arcs.len() != groups.len() {
        return None;
    }
    let mut closed = vec![false; arcs.len()];
    for &c in closed_links {
        if c < closed.len() {
            closed[c] = true;
        }
    }
    let mut node_ids: HashMap<String, usize> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    let mut intern = |s: &str| -> usize {
        if let Some(&id) = node_ids.get(s) {
            id
        } else {
            let id = names.len();
            names.push(s.to_owned());
            node_ids.insert(s.to_owned(), id);
            id
        }
    };
    let mut adj: Vec<Vec<(usize, usize, f64, u64)>> = Vec::new();
    for (k, (arc, grp)) in arcs.iter().zip(groups.iter()).enumerate() {
        if closed[k] {
            continue;
        }
        let a = arc.as_array()?;
        if a.len() < 3 {
            continue;
        }
        let u = intern(a[a.len() - 2].as_str()?);
        let v = intern(a[a.len() - 1].as_str()?);
        let need = u.max(v) + 1;
        if adj.len() < need {
            adj.resize_with(need, Vec::new);
        }
        let storage_m = grp.as_array()?.get(4)?.as_f64().unwrap_or(0.0).max(0.0);
        let cars = (storage_m / 5.0).floor().max(1.0) as u64;
        adj[u].push((v, k, storage_m, cars));
    }
    let n = names.len();
    let mut best: Option<(u64, f64, usize, String)> = None;
    for focus in focus_nodes {
        let Some(&start) = node_ids.get(focus) else { continue };
        // For each first hop (start -> v0), find shortest path v0 -> start forbidding direct
        // reversal (v0 -> start), yielding the exact minimum >= 3-link directed cycle through start.
        for &(v0, _, sm0, cars0) in &adj[start] {
            if v0 == start {
                continue;
            }
            let mut dist = vec![u64::MAX; n];
            let mut len_m = vec![0.0_f64; n];
            let mut hops = vec![0usize; n];
            let mut heap: BinaryHeap<Reverse<(u64, usize, usize)>> = BinaryHeap::new();
            dist[v0] = cars0;
            len_m[v0] = sm0;
            hops[v0] = 1;
            heap.push(Reverse((cars0, 1, v0)));
            while let Some(Reverse((d, h, u))) = heap.pop() {
                if d > dist[u] {
                    continue;
                }
                if let Some(ref b) = best {
                    if d > b.0 {
                        break;
                    }
                }
                for &(v, _, sm, cars) in &adj[u] {
                    if u == v0 && v == start {
                        continue; // forbid trivial 2-hop reversal start -> v0 -> start
                    }
                    let nd = d.saturating_add(cars);
                    let nh = h + 1;
                    if v == start {
                        let cand = (nd, len_m[u] + sm, nh, focus.clone());
                        if best
                            .as_ref()
                            .is_none_or(|b| cand.0 < b.0 || (cand.0 == b.0 && cand.2 < b.2))
                        {
                            best = Some(cand);
                        }
                        continue;
                    }
                    if nd < dist[v] {
                        dist[v] = nd;
                        len_m[v] = len_m[u] + sm;
                        hops[v] = nh;
                        heap.push(Reverse((nd, nh, v)));
                    }
                }
            }
        }
    }
    best.map(|(cars, storage_m, links, anchor_node)| {
        json!({
            "min_cycle_car_footprints": cars,
            "min_cycle_storage_m": storage_m,
            "min_cycle_links": links,
            "anchor_node": anchor_node,
        })
    })
}

/// Native scenario builder for the morph_scenarios.py compatibility entry point (`signals` and `closure`),
/// plus `--flow-receipt RECEIPT_JSON` active-flow bridge ranking & storage-cycle girth (`R02.3`).
pub fn qim_scenario(args: &[String]) -> Result<Value> {
    require(
        args.len() >= 4,
        "usage: metroflow qim-scenario signals CITY MANIFEST OUT [CYCLE_S GREEN_S] | closure CITY MANIFEST OUT START_S END_S FACTOR RANK... [--flow-receipt RECEIPT]",
    )?;
    let mode = args[0].as_str();
    let city = read_json(Path::new(&args[1]))?;
    let man_path = Path::new(&args[2]);
    let source_sha = file_sha(man_path)?;
    let mut manifest = read_json(man_path)?;
    let out = Path::new(&args[3]);

    let mut xy: HashMap<String, [f64; 2]> = HashMap::new();
    for n in city["roadmap"]["nodes"].as_array().ok_or("city.roadmap.nodes missing")? {
        let id = n["id"].as_str().ok_or("node.id")?;
        let xyz = n["xyz"].as_array().ok_or("node.xyz")?;
        xy.insert(
            id.to_owned(),
            [
                xyz[0].as_f64().ok_or("node.x")?,
                xyz[1].as_f64().ok_or("node.y")?,
            ],
        );
    }

    match mode {
        "signals" => {
            require(
                args.len() == 4 || args.len() == 6,
                "signals expects CITY MANIFEST OUT [CYCLE_S GREEN_S]",
            )?;
            let (cycle, green) = if args.len() == 6 {
                (
                    args[4].parse::<f64>().map_err(|_| "invalid cycle")?,
                    args[5].parse::<f64>().map_err(|_| "invalid green")?,
                )
            } else {
                (60.0, 27.5)
            };
            let on_grid = |x: f64| x.is_finite() && x > 0.0 && ((x / 2.5) - (x / 2.5).round()).abs() <= 1e-12;
            require(
                on_grid(cycle) && on_grid(green) && on_grid(cycle / 2.0) && green <= cycle / 2.0 + 1e-9,
                "cycle, green and the half cycle must lie on the 2.5 s grid; green at most half a cycle",
            )?;
            let existing = manifest["static"]["signals"]
                .as_array()
                .ok_or("static.signals missing")?;
            require(
                existing.iter().all(Value::is_null),
                "manifest already has signals",
            )?;
            let sections = city["roadmap"]["sections"]
                .as_array()
                .ok_or("city.roadmap.sections missing")?;
            let mut hierarchy: HashMap<String, u8> = HashMap::new();
            let mut main_deg: BTreeMap<String, usize> = BTreeMap::new();
            for s in sections {
                let sid = s["id"].as_str().ok_or("section.id")?;
                let rk = hierarchy_rank(s["hierarchy"].as_str().ok_or("section.hierarchy")?)?;
                hierarchy.insert(sid.to_owned(), rk);
                if rk >= 1 {
                    for k in ["start", "end"] {
                        let nid = s[k].as_str().ok_or("section endpoint")?;
                        *main_deg.entry(nid.to_owned()).or_insert(0) += 1;
                    }
                }
            }
            let link_ids = manifest["static"]["link_ids"]
                .as_array()
                .ok_or("static.link_ids missing")?;
            let route_arcs = manifest["static"]["route_arcs"]
                .as_array()
                .ok_or("static.route_arcs missing")?;
            require(link_ids.len() == route_arcs.len(), "route_arcs and link_ids disagree")?;
            let mut incoming: HashMap<String, Vec<(usize, String, String)>> = HashMap::new();
            for (k, (lv, av)) in link_ids.iter().zip(route_arcs.iter()).enumerate() {
                let link = lv.as_str().ok_or("link id")?;
                let a = av.as_array().ok_or("route arc")?;
                require(a.len() >= 3 && a[0].as_str() == Some(link), "route_arcs and link_ids disagree")?;
                let tail = a[a.len() - 2].as_str().ok_or("arc tail")?;
                let head = a[a.len() - 1].as_str().ok_or("arc head")?;
                incoming
                    .entry(head.to_owned())
                    .or_default()
                    .push((k, link.to_owned(), tail.to_owned()));
            }
            let mut plan: Vec<Value> = vec![Value::Null; link_ids.len()];
            let mut junctions = 0usize;
            let slots = (cycle / 2.5).round() as u32;
            for (node, deg) in &main_deg {
                if *deg < 3 {
                    continue;
                }
                let Some(links) = incoming.get(node) else { continue };
                if links.len() < 3 {
                    continue;
                }
                junctions += 1;
                let nxy = xy.get(node).ok_or("missing node xy")?;
                let bearing = |tail: &str| -> Result<f64> {
                    let txy = xy.get(tail).ok_or("missing tail xy")?;
                    Ok((nxy[1] - txy[1]).atan2(nxy[0] - txy[0]).to_degrees())
                };
                let lead = links
                    .iter()
                    .max_by(|a, b| {
                        let sa = a.1.rsplit_once('|').map_or(a.1.as_str(), |x| x.0);
                        let sb = b.1.rsplit_once('|').map_or(b.1.as_str(), |x| x.0);
                        hierarchy
                            .get(sa)
                            .copied()
                            .unwrap_or(0)
                            .cmp(&hierarchy.get(sb).copied().unwrap_or(0))
                            .then_with(|| a.1.cmp(&b.1))
                    })
                    .unwrap();
                let lead_b = bearing(&lead.2)?;
                let b0 = Sha256::digest(node.as_bytes())[0] as u32;
                let offset = 2.5 * (b0 % slots) as f64;
                for (k, _, tail) in links {
                    let turn = (bearing(tail)? - lead_b).abs() % 180.0;
                    let phase_a = turn.min(180.0 - turn) <= 45.0;
                    let off = if phase_a {
                        offset
                    } else {
                        (offset + cycle / 2.0) % cycle
                    };
                    plan[*k] = json!([cycle, green, off]);
                }
            }
            let signalised_links = plan.iter().filter(|v| !v.is_null()).count();
            manifest["static"]["signals"] = Value::Array(plan);
            let old = manifest["static"]["identity"]
                .as_str()
                .ok_or("static.identity missing")?
                .to_owned();
            // Match morph_scenarios.py exact Python json.dumps default formatting so static.identity is byte-identical.
            let add_str = format!(
                "{{\"rule\": \"two-phase fixed-time at main junctions\", \"cycle_s\": {}, \"green_s\": {}}}",
                py_float_str(cycle),
                py_float_str(green)
            );
            let new_id = sha(format!("{old}:signals+{add_str}").as_bytes());
            manifest["static"]["identity"] = json!(new_id);
            let output_sha = write_compact_json(out, &manifest, false)?;
            Ok(json!({
                "field": "signals",
                "source_sha256": source_sha,
                "old_identity": old,
                "new_identity": new_id,
                "output_sha256": output_sha,
                "signalised_junctions": junctions,
                "signalised_links": signalised_links,
            }))
        }
        "closure" => {
            require(
                args.len() >= 8,
                "closure expects CITY MANIFEST OUT START_S END_S FACTOR RANK... [--flow-receipt RECEIPT]",
            )?;
            let start: f64 = args[4].parse().map_err(|_| "invalid start_s")?;
            let end: f64 = args[5].parse().map_err(|_| "invalid end_s")?;
            let factor: f64 = args[6].parse().map_err(|_| "invalid factor")?;
            let mut ranks: Vec<usize> = Vec::new();
            let mut flow_receipt_path: Option<PathBuf> = None;
            let mut i = 7usize;
            while i < args.len() {
                if args[i] == "--flow-receipt" {
                    require(i + 1 < args.len(), "--flow-receipt requires a path")?;
                    flow_receipt_path = Some(PathBuf::from(&args[i + 1]));
                    i += 2;
                } else {
                    ranks.push(args[i].parse::<usize>().map_err(|_| "invalid bridge rank")?);
                    i += 1;
                }
            }
            require(!ranks.is_empty(), "closure requires at least one bridge rank")?;

            let blocks = city["blocks"].as_array().ok_or("city.blocks missing")?;
            let (mut wx, mut wy, mut wa) = (0.0_f64, 0.0_f64, 0.0_f64);
            for b in blocks {
                let hc = b["housing_capacity"].as_f64().unwrap_or(0.0);
                let jc = b["job_capacity"].as_f64().unwrap_or(0.0);
                if hc + jc > 0.0 {
                    let area = b["area_m2"].as_f64().unwrap_or(0.0);
                    let bxy = b["xy"].as_array().ok_or("block.xy")?;
                    wx += bxy[0].as_f64().unwrap_or(0.0) * area;
                    wy += bxy[1].as_f64().unwrap_or(0.0) * area;
                    wa += area;
                }
            }
            require(wa > 0.0, "no developed blocks with positive area")?;
            let (cx, cy) = (wx / wa, wy / wa);

            let link_ids = manifest["static"]["link_ids"]
                .as_array()
                .ok_or("static.link_ids missing")?;
            let mut index: HashMap<String, usize> = HashMap::new();
            for (k, v) in link_ids.iter().enumerate() {
                index.insert(v.as_str().ok_or("link id")?.to_owned(), k);
            }

            let flow_entered: Option<Vec<f64>> = if let Some(ref rp) = flow_receipt_path {
                let rec = read_json(rp)?;
                let arr = rec["cell_entered_end"]
                    .as_array()
                    .ok_or("flow receipt missing cell_entered_end (run with METROFLOW_QIM_CELL_FLAGS=1)")?;
                require(arr.len() == link_ids.len(), "cell_entered_end length differs from link_ids")?;
                Some(arr.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
            } else {
                None
            };

            struct BridgeInfo {
                id: String,
                start_node: String,
                end_node: String,
                dist: f64,
                daily_flow: Option<f64>,
            }
            let mut bridges: Vec<BridgeInfo> = Vec::new();
            for s in city["roadmap"]["sections"].as_array().ok_or("sections")? {
                if s["facility"].as_str() == Some("bridge") {
                    let sid = s["id"].as_str().ok_or("bridge id")?.to_owned();
                    let u = s["start"].as_str().ok_or("bridge start")?.to_owned();
                    let v = s["end"].as_str().ok_or("bridge end")?.to_owned();
                    let pu = xy.get(&u).ok_or("bridge start xy")?;
                    let pv = xy.get(&v).ok_or("bridge end xy")?;
                    let dist = ((pu[0] + pv[0]) / 2.0 - cx).hypot((pu[1] + pv[1]) / 2.0 - cy);
                    let daily_flow = flow_entered.as_ref().map(|fe| {
                        let f0 = index.get(&format!("{sid}|0")).map_or(0.0, |&k| fe[k]);
                        let f1 = index.get(&format!("{sid}|1")).map_or(0.0, |&k| fe[k]);
                        f0 + f1
                    });
                    bridges.push(BridgeInfo { id: sid, start_node: u, end_node: v, dist, daily_flow });
                }
            }
            require(!bridges.is_empty(), "city has no bridge sections")?;
            if flow_entered.is_some() {
                bridges.sort_by(|a, b| {
                    b.daily_flow
                        .unwrap_or(0.0)
                        .total_cmp(&a.daily_flow.unwrap_or(0.0))
                        .then_with(|| a.dist.total_cmp(&b.dist))
                        .then_with(|| a.id.cmp(&b.id))
                });
            } else {
                bridges.sort_by(|a, b| a.dist.total_cmp(&b.dist));
            }

            let mut chosen: Vec<String> = Vec::new();
            let mut chosen_flows: Vec<f64> = Vec::new();
            let mut focus_nodes: Vec<String> = Vec::new();
            for &r in &ranks {
                require(r < bridges.len(), "bridge rank out of range")?;
                let b = &bridges[r];
                if let Some(f) = b.daily_flow {
                    require(
                        f > 0.0,
                        &format!("bridge {} at flow rank {r} has zero baseline flow", b.id),
                    )?;
                    chosen_flows.push(f);
                }
                chosen.push(b.id.clone());
                focus_nodes.push(b.start_node.clone());
                focus_nodes.push(b.end_node.clone());
            }

            let mut add: Vec<Value> = Vec::new();
            let mut closed_links: Vec<usize> = Vec::new();
            let mut add_py_parts: Vec<String> = Vec::new();
            for b in &chosen {
                for d in [0u8, 1u8] {
                    let lid = format!("{b}|{d}");
                    let k = *index.get(&lid).ok_or_else(|| format!("missing link {lid}"))?;
                    closed_links.push(k);
                    add.push(json!([k, start, end, factor]));
                    add_py_parts.push(format!(
                        "[{k}, {}, {}, {}]",
                        py_float_str(start),
                        py_float_str(end),
                        py_float_str(factor)
                    ));
                }
            }
            let wins = manifest["static"]["windows"]
                .as_array_mut()
                .ok_or("static.windows missing")?;
            wins.extend(add);
            let old = manifest["static"]["identity"]
                .as_str()
                .ok_or("static.identity missing")?
                .to_owned();
            let add_str = format!("[{}]", add_py_parts.join(", "));
            let new_id = sha(format!("{old}:windows+{add_str}").as_bytes());
            manifest["static"]["identity"] = json!(new_id);
            let output_sha = write_compact_json(out, &manifest, false)?;

            let mut resp = json!({
                "field": "windows",
                "source_sha256": source_sha,
                "old_identity": old,
                "new_identity": new_id,
                "output_sha256": output_sha,
                "bridges": chosen,
                "ranking_mode": if flow_entered.is_some() { "baseline_flow_desc" } else { "centroid_distance_asc" },
                "all_bridges_ordered": bridges.iter().map(|b| b.id.clone()).collect::<Vec<_>>(),
            });
            if flow_entered.is_some() {
                resp["chosen_baseline_daily_flows"] = json!(chosen_flows);
                resp["storage_cycle_girth"] = min_storage_cycle_girth(&manifest, &closed_links, &focus_nodes)
                    .unwrap_or(Value::Null);
            } else {
                resp["all_bridges_by_distance"] = json!(bridges.iter().map(|b| b.id.clone()).collect::<Vec<_>>());
            }
            Ok(resp)
        }
        other => Err(format!("unknown qim-scenario mode: {other}")),
    }
}

fn kahan_sum(vals: &[f64]) -> f64 {
    let (mut acc, mut c) = (0.0_f64, 0.0_f64);
    for &v in vals {
        let y = v - c;
        let t = acc + y;
        c = (t - acc) - y;
        acc = t;
    }
    acc
}

fn linear_quantile(sorted: &[f64], q: f64) -> f64 {
    let x = q * (sorted.len() - 1) as f64;
    let i = x.floor() as usize;
    let j = (i + 1).min(sorted.len() - 1);
    sorted[i] + (x - i as f64) * (sorted[j] - sorted[i])
}

fn stats_json(mut vals: Vec<f64>) -> Value {
    if vals.is_empty() {
        return json!({"n": 0});
    }
    vals.sort_by(f64::total_cmp);
    let n = vals.len();
    json!({
        "n": n,
        "mean": kahan_sum(&vals) / n as f64,
        "p50": linear_quantile(&vals, 0.5),
        "p90": linear_quantile(&vals, 0.9),
        "p95": linear_quantile(&vals, 0.95),
        "p99": linear_quantile(&vals, 0.99),
        "max": vals[n - 1],
    })
}

fn parse_csv_f64(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("nan") {
        f64::NAN
    } else {
        t.parse::<f64>().unwrap_or(f64::NAN)
    }
}

/// Streaming day summary behind the morph_day_summary.py compatibility entry point.
pub fn qim_day_summary(args: &[String]) -> Result<Value> {
    require(
        args.len() == 4,
        "usage: metroflow qim-day-summary RECEIPT_JSON TRIPS_CSV REGIME_JSON OUT_JSON",
    )?;
    let day = read_json(Path::new(&args[0]))?;
    let regime = read_json(Path::new(&args[2]))?;
    let out_path = Path::new(&args[3]);
    let digests = day["state_digests"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("receipt missing state_digests")?;
    let last_digest = digests.last().unwrap();
    let horizon = last_digest["time_s"]
        .as_f64()
        .filter(|x| x.is_finite() && *x > 0.0)
        .ok_or("invalid horizon")?;
    let slots = (horizon / 300.0).floor() as usize;
    require(slots > 0, "horizon must be at least 300 s")?;

    let mut entered = vec![0i64; slots];
    let mut left = vec![0i64; slots];
    let mut road: Vec<f64> = Vec::new();
    let mut door: Vec<f64> = Vec::new();
    let mut delay: Vec<f64> = Vec::new();
    let mut ratio: Vec<f64> = Vec::new();
    let mut histogram = vec![0u64; 121];
    let (mut cars, mut switched_dep, mut switched_enr, mut unfinished) = (0u64, 0u64, 0u64, 0u64);
    let mut scheduled_after_horizon = 0u64;

    let file = File::open(&args[1]).map_err(|e| format!("{}: {e}", args[1]))?;
    let mut reader = BufReader::with_capacity(1 << 16, file);
    let mut line = String::new();
    let nread = reader.read_line(&mut line).map_err(|e| e.to_string())?;
    require(nread > 0, "empty trips CSV")?;
    let header: Vec<String> = line
        .trim_end_matches(&['\r', '\n'][..])
        .split(',')
        .map(str::to_owned)
        .collect();
    let col = |name: &str| -> Result<usize> {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("trips CSV missing column {name}"))
    };
    let (c_mode, c_dep, c_enr, c_off, c_exit, c_comp, c_ent, c_free, c_rel) = (
        col("mode")?,
        col("dep_switch")?,
        col("enroute_switches")?,
        col("offered")?,
        col("exit")?,
        col("complete")?,
        col("entered")?,
        col("final_free_s")?,
        col("release")?,
    );
    let max_col = [c_mode, c_dep, c_enr, c_off, c_exit, c_comp, c_ent, c_free, c_rel]
        .into_iter()
        .max()
        .unwrap();

    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(header.len());
    let split_spans = |s: &str, out: &mut Vec<(usize, usize)>| {
        out.clear();
        let mut start = 0usize;
        for (i, b) in s.bytes().enumerate() {
            if b == b',' {
                out.push((start, i));
                start = i + 1;
            }
        }
        out.push((start, s.len()));
    };
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            continue;
        }
        split_spans(trimmed, &mut spans);
        if spans.len() <= max_col {
            return Err("malformed trips CSV row".into());
        }
        let field = |k: usize| -> &str {
            let (a, b) = spans[k];
            &trimmed[a..b]
        };
        if field(c_mode) != "0" {
            continue;
        }
        cars += 1;
        if field(c_dep) != "0" {
            switched_dep += 1;
        }
        if field(c_enr) != "0" {
            switched_enr += 1;
        }
        let offered = parse_csv_f64(field(c_off));
        let out = parse_csv_f64(field(c_exit));
        let done = parse_csv_f64(field(c_comp));
        let begin = parse_csv_f64(field(c_ent));
        if !(out.is_finite() && done.is_finite() && (0.0..=horizon).contains(&out)) {
            unfinished += 1;
            if begin.is_finite() && begin >= 0.0 && begin < horizon {
                let idx = ((begin / 300.0).floor() as usize).min(slots - 1);
                entered[idx] += 1;
            }
            continue;
        }
        if begin.is_finite() && begin >= 0.0 {
            let idx = ((begin / 300.0).floor() as usize).min(slots - 1);
            entered[idx] += 1;
        }
        // Keep the legacy scheduled-arrival statistics and count right censoring separately.
        scheduled_after_horizon += u64::from(done > horizon);
        let lidx = ((out / 300.0).floor() as usize).min(slots - 1);
        left[lidx] += 1;
        let free = parse_csv_f64(field(c_free));
        let rel = parse_csv_f64(field(c_rel));
        let rt = out - offered;
        road.push(rt);
        door.push(done - rel);
        delay.push(rt - free);
        ratio.push(rt / free);
        let hbin = if rt < 0.0 {
            0
        } else {
            ((rt / 30.0).floor() as usize).min(120)
        };
        histogram[hbin] += 1;
    }

    let mut on_road = Vec::with_capacity(slots);
    let mut stock = 0i64;
    for (&a, &b) in entered.iter().zip(left.iter()) {
        stock += a - b;
        on_road.push(stock);
    }

    let hourly: Vec<Value> = day["hourly"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|h| {
                    json!({
                        "hour": h["hour"],
                        "admissions": h["admissions"],
                        "sinks": h["sinks"],
                        "transfers": h["transfers"],
                        "max_atoms_on_road": h["max_atoms_on_road"],
                        "max_pending": h["max_pending"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut mm_out = serde_json::Map::new();
    let mut transit_detail = serde_json::Map::new();
    if let Some(by_mode) = day["multimodal"]["by_mode"].as_object() {
        for (m, v) in by_mode {
            if let Some(obj) = v.as_object() {
                if obj.contains_key("requested") {
                    let mut sub = serde_json::Map::new();
                    for k in ["requested", "completed", "unreachable", "door_to_door_s"] {
                        if let Some(val) = obj.get(k) {
                            sub.insert(k.to_owned(), val.clone());
                        }
                    }
                    mm_out.insert(m.clone(), Value::Object(sub));
                }
            }
        }
        if let Some(tr) = by_mode.get("transit").and_then(Value::as_object) {
            for k in [
                "persons_denied_at_least_once",
                "rides_per_completed_trip",
                "realized_minus_planned_arrival_s",
            ] {
                if let Some(val) = tr.get(k) {
                    transit_detail.insert(k.to_owned(), val.clone());
                }
            }
        }
    }
    let mut freight_out = serde_json::Map::new();
    if let Some(fr) = day["freight"].as_object() {
        for k in ["consignments", "consignments_delivered"] {
            if let Some(val) = fr.get(k) {
                freight_out.insert(k.to_owned(), val.clone());
            }
        }
    }

    let road_stats = stats_json(road);
    let road_mean = road_stats.get("mean").cloned().unwrap_or(Value::Null);
    let verdict = regime.get("verdict").cloned().unwrap_or(Value::Null);
    let summary = json!({
        "schema": "metroflow_morph_day_summary_v1",
        "run_spec": day["run_spec"],
        "manifest_sha256": day["manifest_sha256"],
        "final_state_sha256": last_digest["sha256"],
        "step_s": day["step_s"],
        "wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "calendar_legs": day["calendar_legs"],
        "unique_paths": day["unique_paths"],
        "persons": day["persons"],
        "vehicles": day["vehicles"],
        "max_vehicles_on_road": day["max_atoms_on_road"],
        "route_choice": day["route_choice"]["counters"],
        "regime": regime,
        "hourly": hourly,
        "car_trips": {
            "count": cars,
            "unfinished": unfinished,
            "scheduled_after_horizon": scheduled_after_horizon,
            "unfinished_at_horizon": unfinished + scheduled_after_horizon,
            "switched_at_departure": switched_dep,
            "switched_en_route": switched_enr,
            "road_offer_to_exit_s": road_stats,
            "release_to_completion_s": stats_json(door),
            "delay_over_free_s": stats_json(delay),
            "road_time_over_free_time": stats_json(ratio),
            "road_time_histogram_30s": histogram,
        },
        "cars_entering_per_5_min": entered,
        "cars_leaving_per_5_min": left,
        "cars_on_road_at_5_min_ends": on_road,
        "multimodal": Value::Object(mm_out),
        "transit_detail": Value::Object(transit_detail),
        "bus": day["product"]["bus"],
        "freight": Value::Object(freight_out),
    });
    write_compact_json(out_path, &summary, false)?;
    Ok(json!({
        "cars": cars,
        "unfinished": unfinished,
        "road_mean_s": road_mean,
        "verdict": verdict,
    }))
}

fn compare_csv_tables(path_a: &Path, path_b: &Path) -> Result<Value> {
    const INDEX_COLS: &[&str] = &["leg", "orig_tag", "final_tag", "tag", "parent"];
    let mut ra = BufReader::with_capacity(1 << 16, File::open(path_a).map_err(|e| format!("{}: {e}", path_a.display()))?);
    let mut rb = BufReader::with_capacity(1 << 16, File::open(path_b).map_err(|e| format!("{}: {e}", path_b.display()))?);
    let (mut la, mut lb) = (String::new(), String::new());
    require(ra.read_line(&mut la).map_err(|e| e.to_string())? > 0, "empty dense csv")?;
    require(rb.read_line(&mut lb).map_err(|e| e.to_string())? > 0, "empty realized csv")?;
    let ha: Vec<String> = la.trim_end_matches(&['\r', '\n'][..]).split(',').map(str::to_owned).collect();
    let hb: Vec<String> = lb.trim_end_matches(&['\r', '\n'][..]).split(',').map(str::to_owned).collect();
    if ha != hb {
        return Ok(json!({"header_equal": false, "dense_header": ha, "realized_header": hb}));
    }
    let keep: Vec<usize> = (0..ha.len())
        .filter(|&k| !INDEX_COLS.contains(&ha[k].as_str()))
        .collect();
    let mut not_compared: Vec<String> = ha
        .iter()
        .filter(|h| INDEX_COLS.contains(&h.as_str()))
        .cloned()
        .collect();
    not_compared.sort();
    not_compared.dedup();
    let (mut rows, mut equal) = (0u64, 0u64);
    let tail: u64;
    let mut differing: BTreeMap<String, u64> = BTreeMap::new();
    let mut largest: BTreeMap<String, f64> = BTreeMap::new();
    let (mut sa, mut sb) = (Vec::<(usize, usize)>::with_capacity(ha.len()), Vec::<(usize, usize)>::with_capacity(ha.len()));
    let split_spans = |s: &str, out: &mut Vec<(usize, usize)>| {
        out.clear();
        let mut start = 0usize;
        for (i, b) in s.bytes().enumerate() {
            if b == b',' {
                out.push((start, i));
                start = i + 1;
            }
        }
        out.push((start, s.len()));
    };
    loop {
        la.clear();
        lb.clear();
        let na = ra.read_line(&mut la).map_err(|e| e.to_string())?;
        let nb = rb.read_line(&mut lb).map_err(|e| e.to_string())?;
        if na == 0 || nb == 0 {
            tail = u64::from(na > 0) + u64::from(nb > 0);
            break;
        }
        rows += 1;
        let ta = la.trim_end_matches(&['\r', '\n'][..]);
        let tb = lb.trim_end_matches(&['\r', '\n'][..]);
        split_spans(ta, &mut sa);
        split_spans(tb, &mut sb);
        let mut same = true;
        for &k in &keep {
            let va = sa.get(k).map_or("", |&(x, y)| &ta[x..y]);
            let vb = sb.get(k).map_or("", |&(x, y)| &tb[x..y]);
            if va != vb {
                same = false;
                *differing.entry(ha[k].clone()).or_insert(0) += 1;
                if let (Ok(xa), Ok(xb)) = (va.parse::<f64>(), vb.parse::<f64>()) {
                    let d = (xa - xb).abs();
                    if d.is_finite() {
                        let e = largest.entry(ha[k].clone()).or_insert(0.0);
                        if d > *e {
                            *e = d;
                        }
                    }
                }
            }
        }
        if same {
            equal += 1;
        }
    }
    Ok(json!({
        "header_equal": true,
        "rows": rows,
        "rows_equal": equal,
        "extra_rows_in_one_file": tail,
        "columns_compared": keep.iter().map(|&k| ha[k].clone()).collect::<Vec<_>>(),
        "columns_not_compared": not_compared,
        "rows_differing_by_column": differing,
        "largest_absolute_difference": largest,
    }))
}

/// Native comparison behind the qim_realization_compare.py compatibility entry point.
/// Returns `(result_json, trips_identical)` so CLI can exit 1 when trips differ.
pub fn qim_realization_compare(args: &[String]) -> Result<(Value, bool)> {
    require(
        args.len() == 2 || args.len() == 3,
        "usage: metroflow qim-realization-compare DENSE_PREFIX REALIZED_PREFIX [OUT_JSON]",
    )?;
    let (dense, realized) = (&args[0], &args[1]);
    let a = read_json(Path::new(&format!("{dense}.json")))?;
    let b = read_json(Path::new(&format!("{realized}.json")))?;
    let view = |r: &Value| -> BTreeMap<&'static str, Value> {
        let hourly: Value = Value::Array(
            r["hourly"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .map(|h| {
                            json!({
                                "hour": h["hour"],
                                "admissions": h["admissions"],
                                "sinks": h["sinks"],
                                "transfers": h["transfers"],
                                "max_atoms_on_road": h["max_atoms_on_road"],
                                "max_pending": h["max_pending"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        );
        let mut m = BTreeMap::new();
        m.insert("persons", r["persons"].clone());
        m.insert("vehicles", r["vehicles"].clone());
        m.insert("car_travel_time_s", r["car_travel_time_s"].clone());
        m.insert("hourly_ledger", hourly);
        m.insert("series_per_minute", r["series_per_minute"].clone());
        m.insert("max_atoms_on_road", r["max_atoms_on_road"].clone());
        m.insert("road_totals", r["road_totals"].clone());
        m.insert("road_ledger_by_class", r["road_ledger_by_class"].clone());
        m.insert("cargo_kg", r.get("cargo_kg").cloned().unwrap_or(Value::Null));
        m.insert("freight", r.get("freight").cloned().unwrap_or(Value::Null));
        m.insert("product", r.get("product").cloned().unwrap_or(Value::Null));
        m.insert("offer_entry_audit", r.get("offer_entry_audit").cloned().unwrap_or(Value::Null));
        m.insert("multimodal_by_mode", r["multimodal"]["by_mode"].clone());
        m.insert("route_counters", r["route_choice"]["counters"].clone());
        m
    };
    let (va, vb) = (view(&a), view(&b));
    let mut eq_map = serde_json::Map::new();
    let mut all_sections_eq = true;
    for (k, val_a) in &va {
        let same = val_a == &vb[k];
        all_sections_eq &= same;
        eq_map.insert((*k).to_owned(), json!(same));
    }
    let veh = compare_csv_tables(
        Path::new(&format!("{dense}.trips.csv")),
        Path::new(&format!("{realized}.trips.csv")),
    )?;
    let mm_a = PathBuf::from(format!("{dense}.mmtrips.csv"));
    let mm_b = PathBuf::from(format!("{realized}.mmtrips.csv"));
    let person = if mm_a.is_file() || mm_b.is_file() {
        compare_csv_tables(&mm_a, &mm_b)?
    } else {
        Value::Null
    };
    let table_ok = |t: &Value| {
        t["header_equal"] == true
            && t["rows"] == t["rows_equal"]
            && t["extra_rows_in_one_file"] == 0
    };
    let trips_identical = table_ok(&veh) && (person.is_null() || table_ok(&person));
    let last_sha = |r: &Value| {
        r["state_digests"]
            .as_array()
            .and_then(|x| x.last())
            .and_then(|x| x.get("sha256"))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let doc = json!({
        "schema": "metroflow_qim_realization_compare_v1",
        "receipt_sections_equal": Value::Object(eq_map),
        "calendar_legs": [a["calendar_legs"], b["calendar_legs"]],
        "unique_paths": [a["unique_paths"], b["unique_paths"]],
        "calendar_totals_fluid": [a["calendar_totals_fluid"], b["calendar_totals_fluid"]],
        "realization": b.get("calendar_realization").cloned().unwrap_or(Value::Null),
        "peak_rss_bytes": [a["peak_rss_bytes"], b["peak_rss_bytes"]],
        "wall_s": [a["wall_s"], b["wall_s"]],
        "timing_s": [a["timing_s"], b["timing_s"]],
        "final_state_sha256": [last_sha(&a), last_sha(&b)],
        "vehicle_trips": veh,
        "person_trips": person,
        "trips_identical": trips_identical,
        "receipts_identical_on_compared_sections": all_sections_eq,
    });
    if let Some(out) = args.get(2) {
        let mut f = File::create(out).map_err(|e| format!("{out}: {e}"))?;
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok((doc, trips_identical))
}

/// Metadata may contain commas, quotes or newlines. Keep ordinary IDs borrowed.
fn csv_metadata(field: &str) -> std::borrow::Cow<'_, str> {
    if field.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", field.replace('"', "\"\"")).into()
    } else {
        field.into()
    }
}

/// Native volume export behind the qim_link_volumes.py compatibility entry point.
pub fn qim_link_volumes(args: &[String]) -> Result<Value> {
    require(
        args.len() == 4,
        "usage: metroflow qim-link-volumes CITY_JSON MANIFEST RECEIPT OUT_CSV",
    )?;
    let city = read_json(Path::new(&args[0]))?;
    let manifest = read_json(Path::new(&args[1]))?;
    let rec = read_json(Path::new(&args[2]))?;
    let out = Path::new(&args[3]);
    let mut xy: HashMap<String, [f64; 2]> = HashMap::new();
    for n in city["roadmap"]["nodes"].as_array().ok_or("nodes")? {
        let id = n["id"].as_str().ok_or("node id")?.to_owned();
        let c = n["xyz"].as_array().ok_or("node xyz")?;
        require(c.len() >= 2, "node xyz requires x and y")?;
        xy.insert(id, [c[0].as_f64().ok_or("x")?, c[1].as_f64().ok_or("y")?]);
    }
    let mut hier: HashMap<(String, String), (String, String, String)> = HashMap::new();
    for s in city["roadmap"]["sections"].as_array().ok_or("sections")? {
        let u = s["start"].as_str().ok_or("start")?.to_owned();
        let v = s["end"].as_str().ok_or("end")?.to_owned();
        let val = (
            s["hierarchy"].as_str().unwrap_or("local").to_owned(),
            s["facility"].as_str().unwrap_or("surface").to_owned(),
            s["id"].as_str().ok_or("section id")?.to_owned(),
        );
        hier.insert((u.clone(), v.clone()), val.clone());
        hier.insert((v, u), val);
    }
    let st = &manifest["static"];
    let links = st["link_ids"].as_array().ok_or("link_ids")?;
    let arcs = st["route_arcs"].as_array().ok_or("route_arcs")?;
    let entered = rec["cell_entered_end"]
        .as_array()
        .ok_or("receipt missing cell_entered_end")?;
    require(
        entered.len() == links.len() && arcs.len() == links.len(),
        "cells against links: no one-to-one map",
    )?;
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let mut w = BufWriter::new(File::create(out).map_err(|e| format!("{}: {e}", out.display()))?);
    writeln!(w, "link,section,hierarchy,facility,x0,y0,x1,y1,entered_per_day").map_err(|e| e.to_string())?;
    let (mut total, mut max_e) = (0.0_f64, 0.0_f64);
    for (k, (lv, av)) in links.iter().zip(arcs.iter()).enumerate() {
        let link = lv.as_str().ok_or("link")?;
        let arc = av.as_array().ok_or("arc")?;
        require(arc.len() >= 3 && arc[0].as_str() == Some(link), "route_arcs and link_ids disagree")?;
        let tail = arc[arc.len() - 2].as_str().ok_or("tail")?;
        let head = arc[arc.len() - 1].as_str().ok_or("head")?;
        let (h, fac, sec) = hier
            .get(&(tail.to_owned(), head.to_owned()))
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .unwrap_or(("?", "?", "?"));
        let p0 = xy.get(tail).ok_or("tail xy")?;
        let p1 = xy.get(head).ok_or("head xy")?;
        let ent = entered[k].as_f64().ok_or("entered value")?;
        total += ent;
        if k == 0 || ent > max_e {
            max_e = ent;
        }
        // One decimal directly from f64 avoids a second rounding after *10.
        // Fixed-point display rounds exact halfway values to the even digit.
        writeln!(
            w,
            "{},{},{},{},{:.1},{:.1},{:.1},{:.1},{}",
            csv_metadata(link),
            csv_metadata(sec),
            csv_metadata(h),
            csv_metadata(fac),
            p0[0], p0[1], p1[0], p1[1], ent
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(json!({
        "links": links.len(),
        "total_entries": total,
        "max": max_e,
    }))
}

fn multi_source_reverse_dijkstra(n: usize, rev_adj: &[Vec<(usize, f64)>], sources: &[usize]) -> Vec<f32> {
    let mut dist = vec![f64::INFINITY; n];
    let mut heap: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
    for &s in sources {
        if s < n && dist[s] > 0.0 {
            dist[s] = 0.0;
            heap.push(Reverse((0.0_f64.to_bits(), s)));
        }
    }
    while let Some(Reverse((bits, u))) = heap.pop() {
        let du = f64::from_bits(bits);
        if du > dist[u] {
            continue;
        }
        for &(prev, w) in &rev_adj[u] {
            let nd = du + w;
            if nd < dist[prev] {
                dist[prev] = nd;
                heap.push(Reverse((nd.to_bits(), prev)));
            }
        }
    }
    dist.into_iter().map(|d| d as f32).collect()
}

#[derive(Clone, Copy)]
struct SystematicSampler {
    acc: f64,
    comp: f64,
    prev: f64,
}
impl SystematicSampler {
    fn new() -> Self {
        Self { acc: 0.0, comp: 0.0, prev: 0.5f64.floor() }
    }
    fn take(&mut self, m: f64) -> u32 {
        let m = if m.is_finite() && m > 0.0 { m } else { 0.0 };
        let y = m - self.comp;
        let t = self.acc + y;
        self.comp = (t - self.acc) - y;
        self.acc = t;
        let now = (self.acc + 0.5).floor();
        let n = (now - self.prev).max(0.0) as u32;
        self.prev = now;
        n
    }
}

/// Replicate `v1_calendar::visit_factorized` + category-3 systematic sampling to
/// attribute exact integer bus outward and paired-return person-trips to doors
/// whose walk distance to the nearest transit stop exceeds `access_walk_max_s`.
fn attribute_manifest_bus_legs(
    manifest: &Value,
    block_unreach: &HashMap<&str, bool>,
    require_stop_access: bool,
) -> Result<Value> {
    let cal = manifest.get("calendar").ok_or("manifest.calendar missing")?;
    let st = manifest.get("static").ok_or("manifest.static missing")?;
    let labels: Vec<String> = serde_json::from_value(
        cal.get("labels").cloned().ok_or("calendar.labels missing")?,
    )
    .map_err(|e| format!("calendar.labels: {e}"))?;
    let constants: Vec<u32> = serde_json::from_value(
        cal.get("constants")
            .cloned()
            .ok_or("calendar.constants missing")?,
    )
    .map_err(|e| format!("calendar.constants: {e}"))?;
    require(constants.len() >= 5, "calendar.constants requires >= 5 entries")?;
    let config: (f64, f64, f64, f64, f64) = serde_json::from_value(
        cal.get("config").cloned().ok_or("calendar.config missing")?,
    )
    .map_err(|e| format!("calendar.config: {e}"))?;
    let homes: Vec<(u32, f64, u32)> = serde_json::from_value(
        cal.get("homes").cloned().ok_or("calendar.homes missing")?,
    )
    .map_err(|e| format!("calendar.homes: {e}"))?;
    #[allow(clippy::type_complexity)]
    let targets: Vec<(u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>)> = serde_json::from_value(
        cal.get("targets")
            .cloned()
            .ok_or("calendar.targets missing")?,
    )
    .map_err(|e| format!("calendar.targets: {e}"))?;
    let modes: Vec<(u32, u32, f64, f64, bool)> = serde_json::from_value(
        cal.get("modes").cloned().ok_or("calendar.modes missing")?,
    )
    .map_err(|e| format!("calendar.modes: {e}"))?;
    let laws_raw: Vec<(u32, u32, u32, u32)> = serde_json::from_value(
        cal.get("laws").cloned().ok_or("calendar.laws missing")?,
    )
    .map_err(|e| format!("calendar.laws: {e}"))?;
    let law_map: HashMap<(u32, u32, u32), u32> = laws_raw
        .into_iter()
        .map(|(h, d, p, l)| ((h, d, p), l))
        .collect();
    #[allow(clippy::type_complexity)]
    let choice_rows: Vec<(u32, u32, Vec<(u32, f64)>)> = match cal.get("destination_choice") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("calendar.destination_choice: {e}"))?,
        _ => Vec::new(),
    };
    let mut choice_index: HashMap<(u32, u32), Vec<(usize, f64)>> = HashMap::new();
    if !choice_rows.is_empty() {
        let home_ids: std::collections::HashSet<u32> = homes.iter().map(|h| h.0).collect();
        require(home_ids.len() == homes.len(), "duplicate choice home")?;
        #[allow(clippy::type_complexity)]
        let mut support: HashMap<u32, (&(u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>), HashMap<u32, usize>)> =
            HashMap::new();
        for t in &targets {
            let mut positions = HashMap::new();
            for (di, &(d, w)) in t.6.iter().enumerate() {
                require(
                    w.is_finite() && w >= 0.0 && positions.insert(d, di).is_none(),
                    "invalid choice stock support",
                )?;
            }
            require(
                support.insert(t.0, (t, positions)).is_none(),
                "duplicate choice purpose",
            )?;
        }
        for (h, g, weights) in choice_rows {
            let &(t, ref positions) = support.get(&g).ok_or("unknown choice purpose")?;
            require(
                home_ids.contains(&h) && !t.5 && t.3 > 0.0 && !weights.is_empty(),
                "invalid destination_choice row",
            )?;
            let mut row = Vec::with_capacity(weights.len());
            for (d, w) in weights {
                let di = *positions.get(&d).ok_or("unknown choice destination")?;
                require(
                    t.6[di].1 > 0.0 && w.is_finite() && w > 0.0,
                    "destination_choice must preserve positive stock support",
                )?;
                row.push((di, w));
            }
            row.sort_unstable_by_key(|r| r.0);
            require(
                !row.windows(2).any(|r| r[0].0 == r[1].0),
                "duplicate choice destination",
            )?;
            let before: f64 = row.iter().map(|r| t.6[r.0].1).sum();
            let after: f64 = row.iter().map(|r| r.1).sum();
            require(
                before.is_finite()
                    && after.is_finite()
                    && (after - before).abs() <= 1e-12 * before,
                "destination_choice row mass differs from stock",
            )?;
            require(
                choice_index.insert((h, g), row).is_none(),
                "duplicate destination_choice row",
            )?;
        }
    }

    // Map activity label -> (block_id, car_node_id)
    let mut act_block: HashMap<&str, &str> = HashMap::new();
    let mut act_car_node: HashMap<&str, &str> = HashMap::new();
    for a in st["activities"]
        .as_array()
        .ok_or("manifest.static.activities missing")?
    {
        if let (Some(lbl), Some(blk)) = (a[0].as_str(), a[1].as_str()) {
            act_block.insert(lbl, blk);
            if let Some(cn) = a[2].as_str() {
                act_car_node.insert(lbl, cn);
            }
        }
    }
    let mut car_node_ids: HashMap<&str, u32> = HashMap::new();
    let label_car_node: Vec<Option<u32>> = labels
        .iter()
        .map(|l| {
            act_car_node.get(l.as_str()).map(|&cn| {
                let next = car_node_ids.len() as u32;
                *car_node_ids.entry(cn).or_insert(next)
            })
        })
        .collect();
    let label_door_unreach: Vec<Option<bool>> = labels
        .iter()
        .map(|l| {
            act_block
                .get(l.as_str())
                .and_then(|blk| block_unreach.get(blk).copied())
        })
        .collect();
    let flag = |name: &str| -> Vec<bool> { labels.iter().map(|x| x == name).collect() };
    let is_car = flag("\"car\"");
    let is_bus = flag("\"bus\"");
    let is_noncar = flag("\"noncar\"");
    let is_intra = flag("\"intrazonal\"");
    let is_inter = flag("\"interzonal\"");

    let (population, service_fraction, external_fraction, _, _) = config;
    let mut pick = [SystematicSampler::new(); 3];
    let mut bus_outward_requested = 0u64;
    let mut reassigned_legs = 0u64;
    let mut bus_return_requested = 0u64;
    let mut bus_outward_no_door = 0u64;
    let mut bus_outward_origin_unreach_only = 0u64;
    let mut bus_outward_dest_unreach_only = 0u64;
    let mut bus_outward_both_unreach = 0u64;
    let mut bus_return_implied_unreach = 0u64;
    let mut distinct_unreach_origin_blocks: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    let mut distinct_unreach_dest_blocks: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();

    for &(home, home_mass, _stationary) in &homes {
        let ratio = home_mass / population;
        for (purpose, _out_prof, _ret_prof, total, support, external, destinations) in &targets {
            if *total == 0.0 {
                continue;
            }
            let overrides = choice_index
                .get(&(home, *purpose))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mut k = 0usize;
            for (di, &(destination, stock)) in destinations.iter().enumerate() {
                let destination_mass = if overrides.get(k).is_some_and(|r| r.0 == di) {
                    let w = overrides[k].1;
                    k += 1;
                    w
                } else {
                    stock
                };
                for &(mode, _class, share, occupancy, noncar) in &modes {
                    let mass = if *external {
                        home_mass * service_fraction * external_fraction * share
                    } else {
                        total * ratio * destination_mass / support * share
                    };
                    if mass <= 0.0 {
                        continue;
                    }
                    let law = law_map
                        .get(&(home, destination, *purpose))
                        .copied()
                        .unwrap_or(constants[0]);
                    let endpoint = if *external {
                        constants[4]
                    } else if law != constants[0] {
                        constants[3]
                    } else {
                        constants[2]
                    };
                    let m_idx = mode as usize;
                    let e_idx = endpoint as usize;
                    let cat = if is_intra[e_idx] && (is_car[m_idx] || is_noncar[m_idx]) {
                        2
                    } else if is_car[m_idx] && is_inter[e_idx] {
                        match (label_car_node[home as usize], label_car_node[destination as usize]) {
                            (Some(a), Some(b)) if a == b => 2,
                            (Some(_), Some(_)) => 1,
                            _ => 3,
                        }
                    } else {
                        3
                    };
                    let sample_mass = if cat == 1 {
                        if noncar { 0.0 } else { mass / occupancy }
                    } else {
                        mass
                    };
                    let count = pick[cat - 1].take(sample_mass) as u64;
                    if count == 0 || *external || !is_bus[m_idx] {
                        continue;
                    }
                    // Every non-external outward bus leg has one paired return child leg.
                    let endpoints = (label_door_unreach[home as usize], label_door_unreach[destination as usize]);
                    if require_stop_access && endpoints != (Some(false), Some(false)) {
                        reassigned_legs += 2 * count;
                        continue;
                    }
                    bus_outward_requested += count;
                    bus_return_requested += count;
                    match endpoints {
                        (None, _) | (_, None) => {
                            bus_outward_no_door += count;
                        }
                        (Some(ou), Some(du)) => {
                            if ou && du {
                                bus_outward_both_unreach += count;
                                bus_return_implied_unreach += count;
                                if let Some(b) = act_block.get(labels[home as usize].as_str()) {
                                    distinct_unreach_origin_blocks.insert((*b).to_owned());
                                }
                                if let Some(b) = act_block.get(labels[destination as usize].as_str()) {
                                    distinct_unreach_dest_blocks.insert((*b).to_owned());
                                }
                            } else if ou {
                                bus_outward_origin_unreach_only += count;
                                bus_return_implied_unreach += count;
                                if let Some(b) = act_block.get(labels[home as usize].as_str()) {
                                    distinct_unreach_origin_blocks.insert((*b).to_owned());
                                }
                            } else if du {
                                bus_outward_dest_unreach_only += count;
                                bus_return_implied_unreach += count;
                                if let Some(b) = act_block.get(labels[destination as usize].as_str()) {
                                    distinct_unreach_dest_blocks.insert((*b).to_owned());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let outward_no_stop =
        bus_outward_origin_unreach_only + bus_outward_dest_unreach_only + bus_outward_both_unreach;
    let mut union_blocks = distinct_unreach_origin_blocks.clone();
    union_blocks.extend(distinct_unreach_dest_blocks.iter().cloned());
    let mut report = json!({
        "bus_outward_requested": bus_outward_requested,
        "bus_return_requested": bus_return_requested,
        "bus_total_requested": bus_outward_requested + bus_return_requested,
        "bus_outward_no_door": bus_outward_no_door,
        "bus_outward_no_stop_within_access": outward_no_stop,
        "bus_outward_origin_unreach_only": bus_outward_origin_unreach_only,
        "bus_outward_dest_unreach_only": bus_outward_dest_unreach_only,
        "bus_outward_both_unreach": bus_outward_both_unreach,
        "bus_return_implied_unreachable": bus_return_implied_unreach,
        "bus_total_no_stop_unreachable": outward_no_stop + bus_return_implied_unreach,
        "unreach_doors_carrying_origin_bus_trips": distinct_unreach_origin_blocks.len(),
        "unreach_doors_carrying_dest_bus_trips": distinct_unreach_dest_blocks.len(),
        "unreach_doors_carrying_any_bus_trips": union_blocks.len(),
    });
    if require_stop_access {
        report["bus_calendar_requested_before_access_guard"] = json!(bus_outward_requested + bus_return_requested + reassigned_legs);
        report["person_legs_reassigned_to_noncar"] = json!(reassigned_legs);
    }
    Ok(report)
}

/// Theorem R08.1: Voronoi walk-access reachability partition of multimodal doors
/// comparing active `G_W`, `G_W \ E_bridge`, and `G_W U E_urban_bridge`.
/// Note: `mm.walk` rows are `[u, v, length_m, walk_time_s]` (symmetric `walk_time_s`
/// on both directions, matching `v1_qim_mm::MmNet::build`).
pub fn diagnose_mm(args: &[String]) -> Result<Value> {
    let mut positional: Vec<&str> = Vec::new();
    let mut out_path: Option<PathBuf> = None;
    let mut manifest_path: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--out" {
            require(i + 1 < args.len(), "--out requires a path")?;
            out_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--manifest" {
            require(i + 1 < args.len(), "--manifest requires a path")?;
            manifest_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            positional.push(&args[i]);
            i += 1;
        }
    }
    require(
        positional.len() == 2 || positional.len() == 3,
        "usage: metroflow qim-converge diagnose-mm CITY_JSON MM_JSON [RECEIPT_JSON] [--manifest FILE] [--out FILE]",
    )?;
    let city = read_json(Path::new(positional[0]))?;
    let mm = read_json(Path::new(positional[1]))?;
    let receipt = positional.get(2).map(|p| read_json(Path::new(p))).transpose()?;
    let manifest = manifest_path.as_ref().map(|p| read_json(p)).transpose()?;

    let nodes = mm["nodes"].as_array().ok_or("mm.nodes missing")?;
    let n = nodes.len();
    let mut node_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
    for (idx, nv) in nodes.iter().enumerate() {
        if let Some(s) = nv.as_str() {
            node_idx.insert(s, idx);
        }
    }
    let rules = &mm["rules"];
    let access_max = rules["access_walk_max_s"].as_f64().unwrap_or(900.0);
    let walk_mps = rules["walk_mps"].as_f64().unwrap_or(1.4);
    let walk_grade_k = rules["walk_grade_k"].as_f64().unwrap_or(3.0);
    let bridge_urban = rules["bridge_urban"].as_bool().unwrap_or(false);

    // Map city bridge sections to node index pairs
    let mut bridge_pairs: HashMap<(usize, usize), (f64, String)> = HashMap::new();
    let mut bridge_sections_total = 0usize;
    let mut urban_bridge_sections = 0usize;
    for s in city["roadmap"]["sections"].as_array().ok_or("city.roadmap.sections")? {
        if s["facility"].as_str() == Some("bridge") {
            bridge_sections_total += 1;
            let hier = s["hierarchy"].as_str().unwrap_or("local").to_owned();
            let is_urban_bridge = !matches!(hier.as_str(), "expressway" | "motorway" | "ramp");
            if is_urban_bridge {
                urban_bridge_sections += 1;
            }
            if let (Some(su), Some(sv)) = (s["start"].as_str(), s["end"].as_str()) {
                if let (Some(&u), Some(&v)) = (node_idx.get(su), node_idx.get(sv)) {
                    let len = s["length_m"].as_f64().unwrap_or(0.0);
                    let grade = s["max_grade"].as_f64().unwrap_or(0.0).abs();
                    let w_s = len / (walk_mps / (1.0 + walk_grade_k * grade));
                    let key = if u <= v { (u, v) } else { (v, u) };
                    bridge_pairs.insert(key, (w_s, hier));
                }
            }
        }
    }

    let walk = mm["walk"].as_array().ok_or("mm.walk missing")?;
    let mut rev_active = vec![Vec::new(); n];
    let mut rev_no_bridge = vec![Vec::new(); n];
    let mut rev_with_urban = vec![Vec::new(); n];
    let mut active_bridge_edges = 0usize;
    let mut active_edges_set: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::with_capacity(walk.len());

    for e in walk {
        let arr = e.as_array().ok_or("walk edge")?;
        let u = arr[0].as_u64().ok_or("walk u")? as usize;
        let v = arr[1].as_u64().ok_or("walk v")? as usize;
        // MmNet sums f64 edge times, then stores each finished walk field in f32.
        let walk_s = arr[3].as_f64().ok_or("walk time_s")?;
        let key = if u <= v { (u, v) } else { (v, u) };
        active_edges_set.insert(key);
        let is_bridge = bridge_pairs.contains_key(&key);
        if is_bridge {
            active_bridge_edges += 1;
        }
        if u < n && v < n {
            rev_active[v].push((u, walk_s));
            rev_active[u].push((v, walk_s));
            rev_with_urban[v].push((u, walk_s));
            rev_with_urban[u].push((v, walk_s));
            if !is_bridge {
                rev_no_bridge[v].push((u, walk_s));
                rev_no_bridge[u].push((v, walk_s));
            }
        }
    }
    for (&(u, v), (w_s, hier)) in &bridge_pairs {
        let is_urban = !matches!(hier.as_str(), "expressway" | "motorway" | "ramp");
        if is_urban && !active_edges_set.contains(&(u, v)) && u < n && v < n {
            let wf = *w_s;
            rev_with_urban[v].push((u, wf));
            rev_with_urban[u].push((v, wf));
        }
    }

    let mut stops: Vec<usize> = Vec::new();
    if let Some(lines) = mm["service"]["lines"].as_array() {
        for line in lines {
            if let Some(st) = line["stops"].as_array() {
                for sv in st {
                    if let Some(idx) = sv.as_u64() {
                        stops.push(idx as usize);
                    }
                }
            }
        }
    }
    stops.sort_unstable();
    stops.dedup();

    let d_active = multi_source_reverse_dijkstra(n, &rev_active, &stops);
    let d_no_bridge = multi_source_reverse_dijkstra(n, &rev_no_bridge, &stops);
    let d_with_urban = multi_source_reverse_dijkstra(n, &rev_with_urban, &stops);

    let doors = mm["doors"].as_array().ok_or("mm.doors missing")?;
    let mut within_access_max = 0usize;
    let mut bridge_walk_barrier = 0usize;
    let mut beyond_even_with_urban_bridges = 0usize;
    let mut saved_by_active_bridge_urban = 0usize;
    let mut unreach_finite_s: Vec<f64> = Vec::new();
    let mut unreach_disconnected = 0usize;

    let mut block_unreach: HashMap<&str, bool> = HashMap::with_capacity(doors.len());

    for dv in doors {
        let arr = dv.as_array().ok_or("door row")?;
        let blk = arr[0].as_str().ok_or("door block")?;
        let dn = arr[1].as_u64().ok_or("door node")? as usize;
        let da = d_active.get(dn).copied().unwrap_or(f32::INFINITY) as f64;
        let dnb = d_no_bridge.get(dn).copied().unwrap_or(f32::INFINITY) as f64;
        let dwu = d_with_urban.get(dn).copied().unwrap_or(f32::INFINITY) as f64;
        let unreach = !da.is_finite() || da > access_max;
        block_unreach.insert(blk, unreach);
        if !unreach {
            within_access_max += 1;
            if dnb > access_max {
                saved_by_active_bridge_urban += 1;
            }
        } else {
            if da.is_finite() {
                unreach_finite_s.push(da);
            } else {
                unreach_disconnected += 1;
            }
            if dwu <= access_max {
                bridge_walk_barrier += 1;
            } else {
                beyond_even_with_urban_bridges += 1;
            }
        }
    }
    unreach_finite_s.sort_by(f64::total_cmp);
    let q_at = |v: &[f64], p: f64| -> Value {
        if v.is_empty() {
            Value::Null
        } else {
            let pos = p * (v.len() - 1) as f64;
            let lo = pos.floor() as usize;
            let hi = (lo + 1).min(v.len() - 1);
            json!(v[lo] + (pos - lo as f64) * (v[hi] - v[lo]))
        }
    };

    let receipt_transit = receipt.as_ref().map(|r| {
        let tr = &r["multimodal"]["by_mode"]["transit"];
        let unreach = tr["unreachable"].as_u64().unwrap_or(0);
        let no_stop = tr["unreachable_reasons"]["no_stop_within_access"].as_u64().unwrap_or(0);
        json!({
            "requested": tr["requested"],
            "completed": tr["completed"],
            "unreachable": unreach,
            "unreachable_reasons": tr["unreachable_reasons"],
            "stranded": tr["stranded"],
            "paired_return_exact": unreach == 2 * no_stop && no_stop > 0,
        })
    });

    let mut manifest_attribution = manifest
        .as_ref()
        .map(|m| attribute_manifest_bus_legs(m, &block_unreach, mm["service"]["id"] == "arterial-feeder"))
        .transpose()?;
    if let (Some(attr), Some(rt)) = (manifest_attribution.as_mut(), receipt_transit.as_ref()) {
        let r_no_stop = rt["unreachable_reasons"]["no_stop_within_access"]
            .as_u64()
            .unwrap_or(0);
        let r_unreach = rt["unreachable"].as_u64().unwrap_or(0);
        let r_req = rt["requested"].as_u64().unwrap_or(0);
        let a_out = attr["bus_outward_no_stop_within_access"].as_u64().unwrap_or(0);
        let a_tot = attr["bus_total_no_stop_unreachable"].as_u64().unwrap_or(0);
        let a_req = attr["bus_total_requested"].as_u64().unwrap_or(0);
        attr["matches_receipt_requested"] = json!(a_req == r_req);
        attr["matches_receipt_no_stop_outward"] = json!(a_out == r_no_stop);
        attr["matches_receipt_unreachable_total"] = json!(a_tot == r_unreach);
    }

    let doc = json!({
        "schema": "metroflow_q06_mm_diagnose_v1",
        "python_runtime_dependency": "none",
        "access_walk_max_s": access_max,
        "bridge_urban_rule": bridge_urban,
        "nodes": n,
        "walk_edges": walk.len(),
        "bridge_sections_total": bridge_sections_total,
        "urban_bridge_sections": urban_bridge_sections,
        "active_bridge_walk_edges": active_bridge_edges,
        "transit_stops": stops.len(),
        "doors_total": doors.len(),
        "doors_within_access_max": within_access_max,
        "doors_unreachable_active": doors.len() - within_access_max,
        "doors_bridge_walk_barrier": bridge_walk_barrier,
        "doors_beyond_access_max_even_with_urban_bridges": beyond_even_with_urban_bridges,
        "doors_saved_by_active_bridge_urban": saved_by_active_bridge_urban,
        "unreachable_door_walk_s": {
            "finite_count": unreach_finite_s.len(),
            "disconnected_count": unreach_disconnected,
            "min_s": q_at(&unreach_finite_s, 0.0),
            "p50_s": q_at(&unreach_finite_s, 0.5),
            "p90_s": q_at(&unreach_finite_s, 0.9),
            "max_s": q_at(&unreach_finite_s, 1.0),
        },
        "receipt_transit": receipt_transit,
        "manifest_bus_attribution": manifest_attribution,
    });
    if let Some(p) = out_path {
        write_json_new(&p, &doc)?;
    }
    Ok(doc)
}
