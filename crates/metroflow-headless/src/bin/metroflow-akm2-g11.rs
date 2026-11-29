use metroflow_headless::terminal_synthesis;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() == 2 && a[0] == "--summary" {
        let raw = std::fs::read(&a[1]).map_err(|e| e.to_string())?;
        let r = terminal_synthesis::summarize(&raw)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if a.len() != 1 {
        return Err("usage: metroflow-akm2-g11 REPO_ROOT | --summary RECEIPT".into());
    }
    let r = terminal_synthesis::synthesize(std::path::Path::new(&a[0]))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
    );
    Ok(())
}
