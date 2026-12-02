//! Prior-day transit plan (`transit_plan`): chains to upgrade on the next day from a completed
//! day's run report and its multimodal input. usage: metroflow-qim-transit-plan REPORT MM_INPUT RULE
mod qim_day_tables;
use _metroflow_rust::transit_plan::{chain_stats, mean_headway, select, service_id};
use serde_json::Value;
use std::fs::File;
use std::io::BufReader;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if let Some(mode @ ("--transit-table" | "--access-adapter")) = a.get(1).map(String::as_str) {
        return qim_day_tables::report(mode, &a[2..]);
    }
    if a.len() != 4 {
        return Err("usage: metroflow-qim-transit-plan REPORT MM_INPUT RULE".into());
    }
    let report: Value = serde_json::from_reader(BufReader::new(File::open(&a[1])?))?;
    let mm: Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
    let periods: Vec<(f64, f64, f64)> = serde_json::from_value(mm["service"]["design"]["periods"].clone())?;
    let stats = chain_stats(&report).map_err(|e| e.to_string())?;
    let (chains, mut rec) = select(&a[3], &stats, mean_headway(&periods)).map_err(|e| e.to_string())?;
    rec["service"] = serde_json::json!(service_id(&chains));
    println!("{}", serde_json::to_string(&rec)?);
    Ok(())
}
