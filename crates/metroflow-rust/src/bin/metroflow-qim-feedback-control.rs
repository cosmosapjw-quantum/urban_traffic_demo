//! Native analysis of full-denominator LUTI scores.
#[path = "qim_feedback/campaign.rs"]
mod campaign;
#[path = "qim_feedback/fit.rs"]
mod fit;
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
        [op,s0,a0,s1,a1] if op=="pair"=>{
            let a=input::Day::read(Path::new(s0),Path::new(a0))?;
            let b=input::Day::read(Path::new(s1),Path::new(a1))?;
            serde_json::to_value(fit::compare(&a,&b)?).map_err(|e|e.to_string())
        }
        [op,dir,workers,names @ ..] if op=="scan" => {
            serde_json::to_value(campaign::scan(Path::new(dir), workers.parse().map_err(|_|"invalid worker count")?,names)?).map_err(|e|e.to_string())
        }
        _ => Err("usage: metroflow-qim-feedback-control inspect STATE ACCESS | pair S0 A0 S1 A1 | scan LUTI_DIR WORKERS CAMPAIGN...".into())
    }
}
fn main() -> Result<(), String> {
    let out = run(&std::env::args().skip(1).collect::<Vec<_>>())?;
    serde_json::to_writer(std::io::stdout().lock(), &out).map_err(|e| e.to_string())?;
    println!();
    Ok(())
}
