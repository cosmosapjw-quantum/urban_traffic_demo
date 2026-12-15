//! Multimodal input of the QIM runtime (`qim_multimodal_input_v1`): legal walking and cycling
//! graphs, block doors and one bus service candidate. No transport runs here.
//! usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban] [bus_detour] [lineage=GROWTH_SUMMARY,BASE_MANIFEST] [snapshot=CITY_JSON]
//! SERVICE: none | original24 | k12paired48 | arterial-base | arterial-high | arterial-feeder | arterial-targeted:N
use _metroflow_rust::frozen_city::Matrix;
use _metroflow_rust::qim_mm_prepare::{prepare_lineage, prepare_lineage_detour, Service};
use serde_json::json;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 7 || a.len() > 10 {
        return Err("usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban] [bus_detour] [lineage=GROWTH_SUMMARY,BASE_MANIFEST]".into());
    }
    let mut bridge_urban = false;
    let mut detour = false;
    let mut lineage: Option<(serde_json::Value, serde_json::Value)> = None;
    let mut snapshot: Option<serde_json::Value> = None;
    for o in &a[7..] {
        if o == "bridge_urban" {
            bridge_urban = true;
        } else if o == "bus_detour" {
            detour = true;
        } else if let Some(v) = o.strip_prefix("lineage=") {
            let (g, b) = v.split_once(',').ok_or("lineage=GROWTH_SUMMARY,BASE_MANIFEST")?;
            lineage = Some((serde_json::from_reader(BufReader::new(File::open(g)?))?, serde_json::from_reader(BufReader::new(File::open(b)?))?));
        } else if let Some(v) = o.strip_prefix("snapshot=") {
            snapshot = Some(serde_json::from_reader(BufReader::new(File::open(v)?))?);
        } else {
            return Err("options: bridge_urban, bus_detour, lineage=GROWTH_SUMMARY,BASE_MANIFEST, snapshot=CITY_JSON".into());
        }
    }
    let (matrix, matrix_sha) = Matrix::load(Path::new(&a[2]))?;
    let case = matrix.cases.iter().find(|c| c.id == a[3]).ok_or("unknown case")?;
    let manifest: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[4])?))?;
    let service = Service::parse(&a[5]).map_err(|e| e.to_string())?;
    let prep = if detour { prepare_lineage_detour } else { prepare_lineage };
    let out = match &snapshot {
        // A generated research city: validated native snapshot, no frozen archive, no lineage or detour.
        Some(city) if !detour && lineage.is_none() => _metroflow_rust::qim_mm_prepare::prepare_snapshot(&matrix, case, &manifest, city, service, bridge_urban),
        Some(_) => return Err("snapshot= excludes bus_detour and lineage=".into()),
        None => prep(Path::new(&a[1]), &matrix, case, &manifest, service, bridge_urban, lineage.as_ref().map(|(g, b)| (g, b))),
    }
    .map_err(|e| e.to_string())?;
    let f = OpenOptions::new().write(true).create_new(true).open(&a[6])?;
    let mut w = BufWriter::new(f);
    serde_json::to_writer(&mut w, &out)?;
    w.flush()?;
    let s = &out["service"];
    println!(
        "{}",
        json!({"identity": out["identity"], "matrix_sha256": matrix_sha, "case": case.id, "service": s["id"], "lines": s["lines"].as_array().map_or(0, |x| x.len()),
            "runs": s["runs"], "stops": s["stops"], "bus_km": s["bus_km"], "residents_within_s": s["residents_within_s"],
            "walk_edges": out["walk"].as_array().map_or(0, |x| x.len()), "bike_edges": out["bike"].as_array().map_or(0, |x| x.len()),
            "doors": out["doors"].as_array().map_or(0, |x| x.len()), "profiles": out["profiles"], "design": s["design"]["chains"]})
    );
    Ok(())
}
