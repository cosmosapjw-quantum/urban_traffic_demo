//! Morphology-typed city generator and morphology metrics (research identity).
//! usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN]
//!        metroflow-morph-city generate-with CALIBRATION_JSON STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON
//!        metroflow-morph-city metrics CITY_JSON METRICS_JSON
//!        metroflow-morph-city audit CITY_JSON [LABEL] [--out OUT_JSON]
//!        metroflow-morph-city fabric-city CITY_JSON OUT_JSON
//!        metroflow-morph-city fabric-calibrate FAB2_DIR OUT_JSON [--exclude TOWN ...]
//!        metroflow-morph-city fabric-validate FAB2_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--size 8000] [--population 100000] [--families f1,f2]
//!        metroflow-morph-city styles
//!        metroflow-morph-city feeder-platforms CITY_JSON NEW_CITY_JSON
//! `generate-with` runs the fabric generator (fabric-* styles) from another calibration table,
//! such as a held-out fold of tools/research/fabric_calibration.py.
use _metroflow_rust::atlas_morph;
use std::{
    fs::{File, OpenOptions},
    io::{BufReader, BufWriter, Write},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let create = |path: &str| OpenOptions::new().create_new(true).write(true).open(path).map(BufWriter::new);
    let report = |receipt: &serde_json::Value| {
        println!(
            "{}",
            serde_json::json!({"identity":receipt["identity"],"sections":receipt["sections"],"blocks":receipt["blocks"],"bridges":receipt["bridges"],
                "city":receipt["morphology"]["city"],"checks":receipt["morphology"]["checks"],"wall_s":receipt["wall_s"]})
        )
    };
    match a.get(1).map(String::as_str) {
        Some("feeder-platforms") if a.len() == 4 => {
            let city = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
            let result = _metroflow_rust::qim_mm_prepare::with_bridge_platforms(city)?;
            let mut out = create(&a[3])?;
            serde_json::to_writer(&mut out, &result)?;
            out.flush()?;
        }
        Some("generate") if a.len() == 9 || a.len() == 10 => {
            let size: f64 = a[4].parse()?;
            let grain: f64 = a.get(9).map_or(Ok(1.), |x| x.parse())?;
            if !size.is_finite() || !grain.is_finite() {
                return Err("invalid size or grain".into());
            }
            let (city, receipt) = atlas_morph::generate(&a[2], &a[3], size, a[5].parse()?, a[6].parse()?, grain)?;
            serde_json::to_writer(create(&a[7])?, &city)?;
            serde_json::to_writer_pretty(create(&a[8])?, &receipt)?;
            report(&receipt);
        }
        Some("generate-with") if a.len() == 10 => {
            let size: f64 = a[5].parse()?;
            if !size.is_finite() {
                return Err("invalid size".into());
            }
            let name = a[3].strip_prefix("fabric-").ok_or("generate-with takes a fabric-* style")?;
            let table = std::fs::read_to_string(&a[2])?;
            let (city, receipt) = _metroflow_rust::atlas_fabric::generate_with(&table, name, &a[4], size, a[6].parse()?, a[7].parse()?, 1.)?;
            serde_json::to_writer(create(&a[8])?, &city)?;
            serde_json::to_writer_pretty(create(&a[9])?, &receipt)?;
            report(&receipt);
        }
        Some("metrics") if a.len() == 4 => {
            let city: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
            serde_json::to_writer_pretty(create(&a[3])?, &atlas_morph::metrics(&city)?)?;
        }
        Some("audit") if (3..=6).contains(&a.len()) => {
            let city: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
            let mut label: Option<&str> = None;
            let mut out_path: Option<&str> = None;
            let mut i = 3usize;
            while i < a.len() {
                if a[i] == "--out" {
                    if i + 1 >= a.len() {
                        return Err("--out requires a path".into());
                    }
                    out_path = Some(&a[i + 1]);
                    i += 2;
                } else if label.is_none() {
                    label = Some(&a[i]);
                    i += 1;
                } else {
                    return Err("unexpected audit argument".into());
                }
            }
            let res = atlas_morph::fabric_audit(&city, label)?;
            if let Some(p) = out_path {
                serde_json::to_writer_pretty(create(p)?, &res)?;
            }
            println!("{}", serde_json::to_string(&res)?);
        }
        Some("fabric-city") if a.len() == 4 => {
            let t0 = std::time::Instant::now();
            let city: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
            let res = _metroflow_rust::fabric_eval::fabric_city(&city)?;
            serde_json::to_writer_pretty(create(&a[3])?, &res)?;
            println!(
                "{}",
                serde_json::json!({
                    "schema": res["schema"],
                    "mask_km2": res["mask"]["km2"],
                    "blocks_n": res["town"]["blocks"]["n"],
                    "tiles_n": res["tiles"].as_array().map(Vec::len).unwrap_or(0),
                    "wall_s": t0.elapsed().as_secs_f64()
                })
            );
        }
        Some("fabric-calibrate") if a.len() >= 4 => {
            let mut exclude = Vec::<String>::new();
            let mut i = 4usize;
            while i < a.len() {
                if a[i] == "--exclude" {
                    i += 1;
                    while i < a.len() && !a[i].starts_with("--") {
                        exclude.push(a[i].clone());
                        i += 1;
                    }
                } else {
                    return Err(format!("unexpected fabric-calibrate argument: {}", a[i]).into());
                }
            }
            let res = _metroflow_rust::fabric_eval::fabric_calibrate(std::path::Path::new(&a[2]), &exclude)?;
            serde_json::to_writer_pretty(create(&a[3])?, &res)?;
            println!("{}", serde_json::json!({"schema": res["schema"], "families": res["families"].as_object().map(|m| m.len()).unwrap_or(0), "excluded": exclude}));
        }
        Some("fabric-validate") if a.len() >= 4 => {
            let mut seeds: Vec<u64> = vec![11, 12];
            let mut terrain = "flat".to_owned();
            let mut size_m = 8000.0_f64;
            let mut population = 100_000_u64;
            let mut families: Option<Vec<String>> = None;
            let mut i = 4usize;
            while i < a.len() {
                match a[i].as_str() {
                    "--seeds" => {
                        i += 1;
                        let s = a.get(i).ok_or("--seeds requires a value")?;
                        seeds = s.split(',').filter(|x| !x.is_empty()).map(|x| x.parse::<u64>()).collect::<Result<Vec<_>, _>>()?;
                        i += 1;
                    }
                    "--terrain" => {
                        i += 1;
                        terrain = a.get(i).ok_or("--terrain requires a value")?.clone();
                        i += 1;
                    }
                    "--size" => {
                        i += 1;
                        size_m = a.get(i).ok_or("--size requires a value")?.parse()?;
                        i += 1;
                    }
                    "--population" => {
                        i += 1;
                        population = a.get(i).ok_or("--population requires a value")?.parse()?;
                        i += 1;
                    }
                    "--families" => {
                        i += 1;
                        let s = a.get(i).ok_or("--families requires a value")?;
                        families = Some(s.split(',').filter(|x| !x.is_empty()).map(str::to_owned).collect());
                        i += 1;
                    }
                    other => return Err(format!("unexpected fabric-validate argument: {other}").into()),
                }
            }
            let t0 = std::time::Instant::now();
            let res = _metroflow_rust::fabric_eval::fabric_validate(
                std::path::Path::new(&a[2]),
                &seeds,
                &terrain,
                size_m,
                population,
                families.as_deref(),
            )?;
            serde_json::to_writer_pretty(create(&a[3])?, &res)?;
            println!(
                "{}",
                serde_json::json!({
                    "schema": res["schema"],
                    "requested": res["requested"],
                    "built": res["built"],
                    "failed": res["failed"].as_array().map(Vec::len).unwrap_or(0),
                    "wall_s": t0.elapsed().as_secs_f64()
                })
            );
        }
        Some("styles") if a.len() == 2 => println!(
            "{} {} {}",
            atlas_morph::STYLES.join(" "),
            _metroflow_rust::atlas_grow::STYLES.join(" "),
            _metroflow_rust::atlas_fabric::STYLES.join(" ")
        ),
        _ => {
            return Err("usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN] | generate-with CALIBRATION_JSON STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON | feeder-platforms CITY_JSON NEW_CITY_JSON | metrics CITY_JSON METRICS_JSON | audit CITY_JSON [LABEL] [--out OUT_JSON] | fabric-city CITY_JSON OUT_JSON | fabric-calibrate FAB2_DIR OUT_JSON [--exclude TOWN ...] | fabric-validate FAB2_DIR OUT_JSON [...] | styles".into())
        }
    }
    Ok(())
}
