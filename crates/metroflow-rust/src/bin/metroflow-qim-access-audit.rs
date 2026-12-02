//! Native archived LUTI access observer.
use _metroflow_rust::qim_access_audit::scan;
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::Path,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if !(a.len() == 3 || a.len() == 4) {
        return Err("usage: metroflow-qim-access-audit LUTI_DIR OUTPUT.json [WORKERS]".into());
    }
    let workers = a.get(3).map(|s| s.parse()).transpose()?.unwrap_or(1);
    let results = scan(Path::new(&a[1]), workers)?;
    let mut writer = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&a[2])?,
    );
    serde_json::to_writer(&mut writer, &results)?;
    writer.flush()?;
    println!(
        "records {} rows {} violations {}",
        results.records, results.rows, results.violations
    );
    if results.violations > 0 {
        return Err("access ledger violations".into());
    }
    Ok(())
}
