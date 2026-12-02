//! Summarize published growth transitions using the native scientific backend.
#[path = "qim_feedback/input.rs"]
mod input;
use serde_json::json;
use std::path::Path;

fn run(args: &[String]) -> Result<serde_json::Value, String> {
    match args {
        [op, state, access] if op == "inspect" => {
            let day = input::Day::read(Path::new(state), Path::new(access))?;
            Ok(json!({"epoch":day.epoch,"blocks":day.blocks.len(),"access_sha256":day.access_sha}))
        }
        _ => Err("usage: metroflow-qim-feedback-control inspect STATE ACCESS".into()),
    }
}
fn main() -> Result<(), String> {
    let out = run(&std::env::args().skip(1).collect::<Vec<_>>())?;
    serde_json::to_writer(std::io::stdout().lock(), &out).map_err(|e| e.to_string())?;
    println!();
    Ok(())
}
