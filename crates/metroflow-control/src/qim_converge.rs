//! Native Rust convergence utilities: compute ownership census, manifest realization,
//! scenario builders, streaming summaries, and multimodal coverage diagnostics.
//! Zero Python subprocess or fallback.

use crate::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
    fs::{self, OpenOptions},
    io::Write,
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
        _ => Err("usage: metroflow qim-converge census [--root REPO] [--baseline NAME=RECEIPT]... [--out FILE]".into()),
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

/// Native Rust equivalent of tools/research/qim_realize.py:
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

/// Native Rust equivalent of tools/research/morph_scenarios.py (`signals` and `closure`),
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
