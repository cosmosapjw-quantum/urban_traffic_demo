//! Morphology-typed city generator and morphology metrics (research identity).
//! usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN]
//!        metroflow-morph-city generate-with CALIBRATION_JSON STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON
//!        metroflow-morph-city metrics CITY_JSON METRICS_JSON
//!        metroflow-morph-city styles
//! `generate-with` runs the fabric generator (fabric-* styles) from another calibration table,
//! such as a held-out fold of tools/research/fabric_calibration.py.
use _metroflow_rust::atlas_morph;
use std::{
    fs::{File, OpenOptions},
    io::{BufReader, BufWriter},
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
        Some("styles") if a.len() == 2 => println!(
            "{} {} {}",
            atlas_morph::STYLES.join(" "),
            _metroflow_rust::atlas_grow::STYLES.join(" "),
            _metroflow_rust::atlas_fabric::STYLES.join(" ")
        ),
        _ => {
            return Err("usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN] | generate-with CALIBRATION_JSON STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON | metrics CITY_JSON METRICS_JSON | styles".into())
        }
    }
    Ok(())
}
