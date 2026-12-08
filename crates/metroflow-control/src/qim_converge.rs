//! Native Rust convergence utilities: compute ownership census, manifest realization,
//! scenario builders, streaming summaries, and multimodal coverage diagnostics.
//! Zero Python subprocess or fallback.

use crate::{read_json, require, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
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
