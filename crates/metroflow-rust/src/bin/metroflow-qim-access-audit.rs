//! Native archived LUTI access observer.
use _metroflow_rust::qim_access_audit::{scan_with_calendar, CalendarCheck};
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::Path,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("factorial") {
        if a.len() != 8 {
            return Err("usage: metroflow-qim-access-audit factorial BLOCK_A BLOCK_B ACCESS_00 ACCESS_10 ACCESS_01 ACCESS_11".into());
        }
        let out = _metroflow_rust::qim_access_audit::evaluate_factorial(
            [&a[2], &a[3]],
            [&a[4], &a[5], &a[6], &a[7]],
        )?;
        serde_json::to_writer(std::io::stdout().lock(), &out)?;
        println!();
        return Ok(());
    }
    if a.get(1).map(String::as_str) == Some("trajectory") {
        let summary = _metroflow_rust::qim_access_audit::trajectory(&a[2..])?;
        serde_json::to_writer(std::io::stdout().lock(), &summary)?;
        println!();
        return Ok(());
    }
    if a.get(1).map(String::as_str) == Some("pair") {
        if a.len() != 4 {
            return Err(
                "usage: metroflow-qim-access-audit pair ACCESS_0.json ACCESS_1.json".into(),
            );
        }
        let open = |path: &str| std::fs::File::open(path).map(std::io::BufReader::new);
        let pair = _metroflow_rust::qim_access_audit::compare_access(open(&a[2])?, open(&a[3])?)?;
        serde_json::to_writer(std::io::stdout().lock(), &pair)?;
        println!();
        return Ok(());
    }
    if !(3..=5).contains(&a.len()) {
        return Err("usage: metroflow-qim-access-audit LUTI_DIR OUTPUT.json [WORKERS [auto|intrinsic|weekday|weekend]]".into());
    }
    let workers = a.get(3).map(|s| s.parse()).transpose()?.unwrap_or(1);
    let calendar = CalendarCheck::parse(a.get(4).map_or("auto", String::as_str))?;
    let results = scan_with_calendar(Path::new(&a[1]), workers, calendar)?;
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
