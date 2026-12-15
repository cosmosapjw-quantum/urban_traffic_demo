use metroflow_headless::marked_transport::g08;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() == 2 && a[0] == "--summary" {
        let raw = std::fs::read(&a[1]).map_err(|e| e.to_string())?;
        println!(
            "{}",
            serde_json::to_string(&g08::summarize(&raw)?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if a.len() != 1 {
        return Err("usage: metroflow-akm2-g08 G05_ARCHIVE | --summary RECEIPT".into());
    }
    let raw = std::fs::read(&a[0]).map_err(|e| e.to_string())?;
    let r = g08::execute(&raw)?;
    println!("{}", serde_json::to_string(&r).map_err(|e| e.to_string())?);
    Ok(())
}
