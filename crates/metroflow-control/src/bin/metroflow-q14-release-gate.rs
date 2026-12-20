//! Q14 (v1.5.3) release gate CLI.
//! In C01 this enforces retained v1.5.2 chain preservation and strict
//! CANDIDATE_READY vs `--require-approved` separation; C10 expands this binary
//! with full raw re-aggregation across C04, C08, C09, and C10.
use metroflow_control::{q14_gate, qim_plan, require, Result};
use serde_json::json;
use std::path::Path;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    require(
        (args.len() == 2 || (args.len() == 3 && args[2] == "--require-approved"))
            && args[0] == "--root",
        "usage: metroflow-q14-release-gate --root DIR [--require-approved]",
    )?;
    let root = Path::new(&args[1]);
    let p = qim_plan::validate_repo(root)?;
    require(p["version"] == "1.5.3", "wrong plan version for q14 gate")?;
    let require_approved = args.len() == 3;
    let items = q14_gate::validate(root, &p, require_approved)?;
    println!(
        "{}",
        json!({
            "version": p["version"],
            "candidate": p["q14_evidence_sha256"],
            "status": p["production_release_status"],
            "release_accepted": p["release_accepted"],
            "candidate_items": items
        })
    );
    Ok(())
}
