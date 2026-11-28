//! Static original service proof and separate paired service-layer scenario.
use metroflow_headless::service_feasibility;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() == 2 && a[0] == "--summary" {
        let raw = std::fs::read(&a[1]).map_err(|e| e.to_string())?;
        let r = service_feasibility::summarize(&raw)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if a.len() != 2 {
        return Err(
            "usage: metroflow-akm2-g06 ORIGINAL_MANIFEST NATIVE_CENSUS | --summary RECEIPT".into(),
        );
    }
    let m = std::fs::read(&a[0]).map_err(|e| e.to_string())?;
    let n = std::fs::read(&a[1]).map_err(|e| e.to_string())?;
    let r = service_feasibility::receipt(&m, &n)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
    );
    Ok(())
}
