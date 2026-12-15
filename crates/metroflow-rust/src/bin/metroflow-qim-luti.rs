//! Multi-epoch causal LUTI on QIM-KW multimodal days (`qim-luti-v1`, see `qim_luti`).
//! usage:
//!   metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR
//!       epoch 0: DIR/state_0.json, snapshot_0.json, manifest_0.dt5.json, mm_0.json
//!   metroflow-qim-luti step ROOT MATRIX DIR N ACCESS_JSON [DAY_REPORT_JSON]
//!       reads DIR/state_N.json, snapshot_N.json and the completed day's ACCESS_JSON (run on
//!       manifest_N with mm_N); writes DIR/state_{N+1}.json, snapshot_{N+1}.json,
//!       manifest_{N+1}.dt5.json, mm_{N+1}.json (lineage: the growth chain) and summary_{N+1}.json
//! Every file is created new (never overwritten). The transport day runs in its own process.
#[path = "qim_adaptive_growth/mod.rs"]
mod adaptive_growth;
use _metroflow_rust::frozen_city::Matrix;
use _metroflow_rust::qim_luti::{init, perturb_scores, plan_for, step, Config, State};
use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};
use _metroflow_rust::transit_plan::{chain_stats, mean_headway, select, service_id};
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;
use std::time::Instant;

type R<T> = Result<T, Box<dyn std::error::Error>>;
type _Plan = _metroflow_rust::qim_luti::Plan;
fn read(p: &Path) -> R<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn write(p: &Path, v: &Value) -> R<()> {
    let f = OpenOptions::new().write(true).create_new(true).open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut w = BufWriter::new(f);
    serde_json::to_writer(&mut w, v)?;
    w.flush()?;
    Ok(())
}

fn main() -> R<()> {
    let a: Vec<String> = std::env::args().collect();
    let t0 = Instant::now();
    match a.get(1).map(|s| s.as_str()) {
        Some("full-q04") => adaptive_growth::full_q04_run(&a[2..])?,
        Some("full-q04-entry") => adaptive_growth::full_q04_entry_run(&a[2..])?,
        Some("full-q04-audit") => adaptive_growth::full_q04_audit_run(&a[2..])?,
        Some("full-q04-fixtures") => adaptive_growth::full_q04_fixtures_run(&a[2..])?,
        Some("full-q04-verify") => adaptive_growth::full_q04_verify_run(&a[2..])?,
        Some("full-q04-parity") => adaptive_growth::full_q04_parity_run(&a[2..])?,
        Some("full-q04-frontier") => adaptive_growth::full_q04_frontier_run(&a[2..])?,
        Some("full-q04-completion") => adaptive_growth::full_q04_completion_run(&a[2..])?,
        Some("adaptive") => adaptive_growth::run(&a[2..])?,
        Some("adaptive-supply") => adaptive_growth::supply_run(&a[2..])?,
        Some("adaptive-sector") => adaptive_growth::sector_run(&a[2..])?,
        Some("adaptive-sector-path") => adaptive_growth::sector_path_run(&a[2..])?,
        Some("adaptive-land") => adaptive_growth::land_run(&a[2..])?,
        Some("adaptive-lexland") => adaptive_growth::lexland_run(&a[2..])?,
        Some("adaptive-pareto") => adaptive_growth::pareto_run(&a[2..])?,
        Some("adaptive-exchange") => adaptive_growth::exchange_run(&a[2..])?,
        Some("adaptive-gridrank") => adaptive_growth::gridrank_run(&a[2..])?,
        Some("adaptive-nodewait") => adaptive_growth::nodewait_run(&a[2..])?,
        Some("grid-certified-intervals") => adaptive_growth::grid_intervals(&a[2..])?,
        Some("adaptive-trajectory") => adaptive_growth::trajectory_run(&a[2..])?,
        Some("adaptive-factorial") => adaptive_growth::factorial_run(&a[2..])?,
        Some("adaptive-verify") => adaptive_growth::verify_run(&a[2..])?,
        Some("adaptive-fast-restart") => adaptive_growth::restart_run(&a[2..])?,
        Some("init") if a.len() == 6 => {
            let root = Path::new(&a[2]);
            let (matrix, _) = Matrix::load(Path::new(&a[3]))?;
            let config: Config = serde_json::from_value(read(Path::new(&a[4]))?)?;
            let case = matrix.cases.iter().find(|c| c.id == config.case).ok_or("unknown case")?;
            let dir = Path::new(&a[5]);
            std::fs::create_dir_all(dir)?;
            let (state, snapshot, manifest) = init(root, &matrix, case, config.clone()).map_err(|e| e.to_string())?;
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&state.service()).map_err(|e| e.to_string())?, config.bridge_urban, None)
                .map_err(|e| e.to_string())?;
            let mut state = state;
            state.mm_identity = mm["identity"].as_str().unwrap_or("").into();
            write(&dir.join("snapshot_0.json"), &snapshot)?;
            write(&dir.join("manifest_0.dt5.json"), &manifest)?;
            write(&dir.join("mm_0.json"), &mm)?;
            write(&dir.join("state_0.json"), &serde_json::to_value(&state)?)?;
            println!("{}", json!({"epoch": 0, "city_identity": state.city_identity, "manifest_static_identity": state.manifest_static_identity,
                "mm_identity": mm["identity"], "seconds": t0.elapsed().as_secs_f64()}));
        }
        Some("step") if a.len() == 7 || a.len() == 8 => {
            let root = Path::new(&a[2]);
            let (matrix, _) = Matrix::load(Path::new(&a[3]))?;
            let dir = Path::new(&a[4]);
            let n: u32 = a[5].parse()?;
            let state: State = serde_json::from_value(read(&dir.join(format!("state_{n}.json")))?)?;
            if state.epoch != n {
                return Err("state epoch".into());
            }
            let case = matrix.cases.iter().find(|c| c.id == state.config.case).ok_or("unknown case")?;
            let snapshot = read(&dir.join(format!("snapshot_{n}.json")))?;
            let access = read(Path::new(&a[6]))?;
            let (mut next, snap, manifest, summary) = step(&matrix, case, &state, snapshot, &access).map_err(|e| e.to_string())?;
            let grow_s = t0.elapsed().as_secs_f64();
            // Transit plan of the next day: fixed service, or the prior-day rule on day N's report.
            let mut summary = summary;
            let service = match state.config.service.strip_prefix("prior:") {
                Some(rule) => {
                    let report = read(Path::new(a.get(7).ok_or("prior:<rule> needs the day report of epoch N")?))?;
                    // The report must be the completed day of epoch N: its run spec (with the
                    // multimodal input) is the access record's, and it ended at 86,400 s.
                    if report["run_spec"] != access["binding"]["run_spec"] || report["time_s"].as_f64() != Some(86400.)
                        || (!state.mm_identity.is_empty() && report["multimodal"]["input_identity"].as_str() != Some(state.mm_identity.as_str()))
                    {
                        return Err("prior plan: the day report is not the completed day of epoch N".into());
                    }
                    let mm_n = read(&dir.join(format!("mm_{n}.json")))?;
                    let periods: Vec<(f64, f64, f64)> = serde_json::from_value(mm_n["service"]["design"]["periods"].clone())?;
                    let stats = chain_stats(&report).map_err(|e| e.to_string())?;
                    let (chains, rec) = select(rule, &stats, mean_headway(&periods)).map_err(|e| e.to_string())?;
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
            let base = read(&dir.join("manifest_0.dt5.json"))?;
            let chain = json!({"chain": next.chain});
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&service).map_err(|e| e.to_string())?,
                state.config.bridge_urban, Some((&chain, &base))).map_err(|e| e.to_string())?;
            let m = n + 1;
            next.mm_identity = mm["identity"].as_str().unwrap_or("").into();
            write(&dir.join(format!("snapshot_{m}.json")), &snap)?;
            write(&dir.join(format!("manifest_{m}.dt5.json")), &manifest)?;
            write(&dir.join(format!("mm_{m}.json")), &mm)?;
            summary["timing_s"] = json!({"growth_and_demand": grow_s, "total": t0.elapsed().as_secs_f64()});
            summary["mm_identity"] = mm["identity"].clone();
            write(&dir.join(format!("summary_{m}.json")), &summary)?;
            write(&dir.join(format!("state_{m}.json")), &serde_json::to_value(&next)?)?;
            println!("{}", json!({"epoch": m, "placed": summary["placed"], "pending": summary["pending"], "projects": summary["projects"],
                "eligible": summary["eligible_blocks"], "next_city_identity": summary["next_city_identity"], "seconds": t0.elapsed().as_secs_f64()}));
        }
        Some("perturb") if a.len() == 7 => {
            // perturb DIR N ACCESS_JSON EPS SAMPLES: L1 change of each rule's placements (and
            // project blocks) under score perturbations of relative size EPS.
            let dir = Path::new(&a[2]);
            let n: u32 = a[3].parse()?;
            let state: State = serde_json::from_value(read(&dir.join(format!("state_{n}.json")))?)?;
            let access = read(Path::new(&a[4]))?;
            let eps: f64 = a[5].parse()?;
            let samples: u64 = a[6].parse()?;
            let mut out = serde_json::Map::new();
            for rule in ["A", "B", "C", "C2", "C3"] {
                if state.config.adapter == "legacy" && rule.starts_with('C') {
                    continue;
                }
                let (base, _) = plan_for(&state, &access, rule).map_err(|e| e.to_string())?;
                let projects = |p: &_Plan| -> std::collections::BTreeSet<usize> { p.projects.iter().map(|x| x.0).collect() };
                // residents moved = half the L1 distance of the placements (exact, may be x.5);
                // projects moved = half the symmetric difference of the project blocks.
                let (mut moved, mut proj, mut changed) = (Vec::<f64>::new(), Vec::<f64>::new(), 0u64);
                for s in 0..samples {
                    let (p, _) = plan_for(&state, &perturb_scores(&access, eps, s), rule).map_err(|e| e.to_string())?;
                    let l1: u64 = p.placed.iter().zip(&base.placed).map(|(x, y)| x.abs_diff(*y)).sum::<u64>() + p.pending.abs_diff(base.pending);
                    moved.push(l1 as f64 / 2.);
                    proj.push(projects(&p).symmetric_difference(&projects(&base)).count() as f64 / 2.);
                    if l1 > 0 {
                        changed += 1;
                    }
                }
                let mx = |v: &Vec<f64>| v.iter().copied().fold(0., f64::max);
                out.insert(rule.into(), json!({"samples": samples, "changed_samples": changed, "residents_moved_mean": moved.iter().sum::<f64>() / samples.max(1) as f64,
                    "residents_moved_max": mx(&moved), "projects_moved_mean": proj.iter().sum::<f64>() / samples.max(1) as f64, "projects_moved_max": mx(&proj), "band": base.band}));
            }
            println!("{}", json!({"epoch": n, "eps": eps, "rules": out}));
        }
        _ => return Err("usage: metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR | step ROOT MATRIX DIR N ACCESS_JSON [DAY_REPORT] | perturb DIR N ACCESS_JSON EPS SAMPLES | full-q04 plan|baseline|job|suite|advance|resume ... | full-q04-entry CONTRACT OLD_RAW NEW_DIR | full-q04-frontier ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR ENTRY_GATE | full-q04-audit CAMPAIGN ORIGINAL_BIN_DIR PRODUCER_LUTI_SHA NEW_REPORT_JSON | full-q04-fixtures NEW_OUTPUT_JSON | full-q04-verify physical|physical-alias|effects|slow|audit ... | full-q04-completion ROOT ORIGINAL_BIN_DIR INPUTS_JSON NEW_DIR | full-q04-parity ORIGINAL_BIN_DIR CANDIDATE_BIN_DIR ACTUAL_SOURCE_EPOCH NEW_DIR".into()),
    }
    Ok(())
}
