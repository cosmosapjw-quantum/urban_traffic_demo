//! Morphology-typed city generator and morphology metrics (research identity).
//! usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN]
//!        metroflow-morph-city metrics CITY_JSON METRICS_JSON
//!        metroflow-morph-city styles
use _metroflow_rust::atlas_morph;
use std::{
    fs::{File, OpenOptions},
    io::{BufReader, BufWriter},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let create = |path: &str| OpenOptions::new().create_new(true).write(true).open(path).map(BufWriter::new);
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
            println!(
                "{}",
                serde_json::json!({"identity":receipt["identity"],"sections":receipt["sections"],"blocks":receipt["blocks"],"bridges":receipt["bridges"],
                    "city":receipt["morphology"]["city"],"checks":receipt["morphology"]["checks"],"wall_s":receipt["wall_s"]})
            );
        }
        Some("metrics") if a.len() == 4 => {
            let city: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
            serde_json::to_writer_pretty(create(&a[3])?, &atlas_morph::metrics(&city)?)?;
        }
        Some("styles") if a.len() == 2 => println!("{} {}", atlas_morph::STYLES.join(" "), _metroflow_rust::atlas_grow::STYLES.join(" ")),
        _ => {
            return Err("usage: metroflow-morph-city generate STYLE TERRAIN SIZE_M SEED POPULATION CITY_JSON RECEIPT_JSON [GRAIN] | metrics CITY_JSON METRICS_JSON | styles".into())
        }
    }
    Ok(())
}
