//! Q15 (v1.5.4) release gate CLI.
use metroflow_control::{q15_gate, qim_plan, require, Result};
use serde_json::json;
use std::path::Path;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    require(
        (args.len() == 2 || (args.len() == 3 && args[2] == "--require-approved"))
            && args[0] == "--root",
        "usage: metroflow-q15-release-gate --root DIR [--require-approved]",
    )?;
    let root = Path::new(&args[1]);
    let p = qim_plan::validate_repo(root)?;
    require(p["version"] == "1.5.4", "wrong plan version for q15 gate")?;
    let require_approved = args.len() == 3;
    let items = q15_gate::validate(root, &p, require_approved)?;
    println!(
        "{}",
        json!({
            "version": p["version"],
            "candidate": p["q15_evidence_sha256"],
            "status": p["production_release_status"],
            "release_accepted": p["release_accepted"],
            "candidate_items": items
        })
    );
    Ok(())
}
