//! Read-only Q10 theoretical verifier CLI (`r01`..`r10`).
use metroflow_control::{q10_theory, Result};
use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("metroflow-q10-theory error: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        return Err("usage: metroflow-q10-theory <r01|...> [raw_root]".to_owned());
    }
    let cmd = args[1].as_str();
    let raw_root = args.get(2).map(PathBuf::from);
    let out = match cmd {
        "r01" => {
            let r = raw_root.ok_or("r01 requires <raw_root>")?;
            q10_theory::audit_r01_domain(&r)?
        }
        "r02" => {
            let r = raw_root.ok_or("r02 requires <raw_root>")?;
            q10_theory::audit_r02_fifo(&r)?
        }
        "r03" => {
            let r = raw_root.ok_or("r03 requires <raw_root>")?;
            q10_theory::audit_r03_bounds(&r)?
        }
        other => return Err(format!("unknown theory command: {other}")),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
