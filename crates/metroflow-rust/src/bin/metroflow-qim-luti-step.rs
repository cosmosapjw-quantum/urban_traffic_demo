//! Causal adapter from one QIM multimodal day to the D08 lagged growth (M04 `lagged_growth`), on
//! the actual blocks of the city. Inputs of the slow epoch are only quantities completed before the
//! epoch stamp (the end of the simulated day):
//!   * realized door-to-door costs of completed outward person trips (every mode) by origin block
//!     -> D08 `compile_accessibility` (completed observations, mass = persons);
//!   * the causal opportunity accessibility of the same day (a snapshot time of that day)
//!     -> priority of each residential block's development site (higher accessibility first);
//!   * `Growth::advance` one slow epoch (7 days after the observed day) with an exogenous resident
//!     increment; D08 eligibility: completed mean door-to-door cost <= MAX_ACCESS_S;
//!   * `materialize_snapshot` -> next city snapshot -> `prepare_snapshot` -> next demand manifest.
//! Not a LUTI model: no land-use equilibrium, prices or relocation choice; one minimal epoch.
//! usage: metroflow-qim-luti-step ROOT MATRIX CASE ACCESS_JSON SNAPSHOT_TIME_S OUT_DIR [INCREMENT]
use _metroflow_rust::causal::{Key, Observation};
use _metroflow_rust::frozen_city::Matrix;
use _metroflow_rust::lagged_growth::{compile_accessibility, materialize_snapshot, Block, Entry, Growth, Site};
use _metroflow_rust::qim_mm_prepare::native_snapshot;
use _metroflow_rust::v1_prepare_city::prepare_snapshot;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

const DAY: f64 = 86400.;
const SLOW: f64 = 7. * 86400.;
const MAX_ACCESS_S: f64 = 1800.;
const SITE_LENGTH_M: f64 = 25.;
const SITES_PER_EPOCH: f64 = 10.;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 7 && a.len() != 8 {
        return Err("usage: metroflow-qim-luti-step ROOT MATRIX CASE ACCESS_JSON SNAPSHOT_TIME_S OUT_DIR [INCREMENT]".into());
    }
    let root = Path::new(&a[1]);
    let (matrix, _) = Matrix::load(Path::new(&a[2]))?;
    let case = matrix.cases.iter().find(|c| c.id == a[3]).ok_or("unknown case")?;
    let access: Value = serde_json::from_reader(BufReader::new(File::open(&a[4])?))?;
    let snap_t: f64 = a[5].parse()?;
    let out = Path::new(&a[6]);
    let increment: u64 = a.get(7).map(|s| s.parse()).transpose()?.unwrap_or(1000);
    if !(snap_t >= 0. && snap_t < DAY) {
        return Err("snapshot time must lie inside the observed day".into());
    }
    std::fs::create_dir_all(out)?;
    let (snapshot, city) = native_snapshot(root, case, &matrix).map_err(|e| e.to_string())?;
    let blocks: Vec<Block> = city.blocks.iter().map(|b| Block { id: b.0.clone(), residents: b.1, housing_capacity: b.2 }).collect();
    let door = &city.doors;
    // D08 completed accessibility from realized costs (stamp: end of the observed day).
    let mut rows = Vec::new();
    for r in access["realized"]["d08_rows"].as_array().ok_or("access JSON: realized.d08_rows")? {
        let (b, persons, mean, s, e) = (r["block"].as_str().ok_or("block")?, r["persons"].as_f64().ok_or("persons")?,
            r["mean_s"].as_f64().ok_or("mean")?, r["start_s"].as_f64().ok_or("start")?, r["end_s"].as_f64().ok_or("end")?);
        if e > DAY {
            continue; // completed after the epoch stamp: not observed by this epoch
        }
        rows.push((b.to_string(), Observation {
            key: Key { kind: "route".into(), id: "qim-completed-door-to-door".into(), class: "all-modes".into() },
            seconds: mean, stamp_s: DAY, start_s: s, end_s: e, mass_veh: persons, sensor_xy: [0., 0.],
            source: "completed_QIM_person_trips".into(), version: "qim-mm-v1".into(), population: format!("block-{b}"),
            measure: "persons-weighted mean door-to-door seconds of completed outward trips".into(),
        }));
    }
    let acc = compile_accessibility(&city.identity, &rows, DAY).map_err(|e| e.to_string())?;
    // Site priorities from the causal opportunity accessibility (composite exp measure) at snap_t.
    let snaps = access["snapshots"].as_array().ok_or("access JSON: snapshots")?;
    let snap = snaps.iter().find(|s| (s["t"].as_f64().unwrap_or(-1.) - snap_t).abs() < 1e-6).ok_or("no snapshot at that time")?;
    let mut score: Vec<(f64, String)> = snap["blocks"].as_array().ok_or("snapshot blocks")?.iter()
        .map(|r| (r["composite"][2].as_f64().unwrap_or(0.), r["block"].as_str().unwrap_or("").to_string())).collect();
    score.sort_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1)));
    let rank: BTreeMap<String, i64> = score.iter().enumerate().map(|(i, (_, b))| (b.clone(), i as i64)).collect();
    let (mut entries, mut sites) = (Vec::new(), Vec::new());
    for (id, residents, housing) in &city.blocks {
        let (Some(node), Some(&p)) = (door.get(id), rank.get(id)) else { continue };
        if *residents == 0 {
            continue;
        }
        let eid = format!("door-{id}");
        entries.push(Entry { id: eid.clone(), block: id.clone(), city_identity: city.identity.clone(), node: node.clone(),
            construction_length_m: SITE_LENGTH_M, capacity_veh_s: 1. });
        sites.push(Site { block: id.clone(), entry_id: eid, added_capacity: (housing / 20).max(1), priority: p });
    }
    let growth = Growth::new(&city.identity, blocks, entries, sites.clone(), SITE_LENGTH_M * SITES_PER_EPOCH, SLOW, MAX_ACCESS_S).map_err(|e| e.to_string())?;
    let s0 = growth.initial();
    let s1 = growth.advance(&s0, &acc, SLOW, increment, &[]).map_err(|e| e.to_string())?;
    let next = materialize_snapshot(&growth, &s1, snapshot).map_err(|e| e.to_string())?;
    let step = 5.;
    let (manifest, report) = prepare_snapshot(next.clone(), case, &matrix, step).map_err(|e| e.to_string())?;
    let eligible = acc.costs.iter().filter(|(_, c)| c.is_finite() && *c <= MAX_ACCESS_S).count();
    let mut sorted: Vec<&(String, u64, u64)> = city.blocks.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let changed: Vec<Value> = sorted.iter().enumerate().filter(|(i, b)| s1.allocations[*i] != b.1)
        .map(|(i, b)| json!({"block": b.0, "residents_before": b.1, "residents_after": s1.allocations[i], "added_capacity": s1.added[i],
            "realized_cost_s": acc.costs.iter().find(|x| x.0 == b.0).map(|x| x.1), "priority": rank.get(&b.0)})).collect();
    std::fs::write(out.join("growth_state.json"), serde_json::to_vec_pretty(&s1)?)?;
    std::fs::write(out.join("next_city_snapshot.json"), serde_json::to_vec(&next)?)?;
    std::fs::write(out.join("next_manifest.dt5.json"), serde_json::to_vec(&manifest)?)?;
    let summary = json!({"city_identity": city.identity, "next_city_identity": next["identity"], "growth_model": growth.id,
        "epoch_stamp_s": DAY, "slow_epoch_s": SLOW, "accessibility_source_version": acc.source_version,
        "observations": rows.len(), "blocks_with_cost": acc.costs.len(), "eligible_blocks": eligible, "max_access_s": MAX_ACCESS_S,
        "sites": sites.len(), "built_sites": s1.built.iter().filter(|x| **x).count(), "increment": increment,
        "placed": s1.allocations.iter().sum::<u64>() - s0.allocations.iter().sum::<u64>(), "pending": s1.pending_increment,
        "status": s1.status, "changed_blocks": changed, "snapshot_time_s": snap_t,
        "next_manifest": {"static_identity": manifest["static"]["identity"], "population": report["population"], "requested_workers": report["requested_workers"],
            "calendar_city_identity": manifest["calendar"]["city_identity"]}});
    std::fs::write(out.join("summary.json"), serde_json::to_vec_pretty(&summary)?)?;
    println!("{}", serde_json::to_string(&summary)?);
    Ok(())
}
