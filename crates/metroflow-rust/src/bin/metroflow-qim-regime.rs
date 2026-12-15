//! Regime verdict of QIM day receipts: cleared, unfinished or absorbing gridlock.
//! usage: metroflow-qim-regime [--require-cleared] DAY_JSON...
//! Prints one JSON line per receipt. With --require-cleared the exit status is 2 when any
//! receipt is an absorbing gridlock and 3 when any is unfinished (2 wins).
use _metroflow_rust::qim_regime::classify;
use std::{fs::File, io::BufReader};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let strict = args.first().is_some_and(|a| a == "--require-cleared");
    if strict {
        args.remove(0);
    }
    if args.is_empty() {
        return Err("usage: metroflow-qim-regime [--require-cleared] DAY_JSON...".into());
    }
    let mut status = 0;
    for path in &args {
        let day: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(path)?))?;
        let mut out = classify(&day)?;
        out["receipt"] = serde_json::json!(path);
        status = match out["verdict"].as_str() {
            Some("absorbing_gridlock") => 2,
            Some("unfinished") if status != 2 => 3,
            _ => status,
        };
        println!("{out}");
    }
    if strict && status != 0 {
        std::process::exit(status);
    }
    Ok(())
}
