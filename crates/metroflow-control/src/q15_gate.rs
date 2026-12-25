//! Q15 (v1.5.4) release gate (C01 skeleton; expanded with full raw
//! re-aggregation, 6+7 audit checks, and non-circular inventory in C10).
//!
//! Preserves v1.5.3 (`artifacts/q15_release/PLAN_1_5_3.json`) and Q14/Q13
//! retained chains verbatim while keeping candidate verification strictly
//! separate from `--require-approved` production approval (`V03`).
use crate::{file_sha, q10_gate::read_strict_json, q14_gate, require, Result};
use serde_json::{json, Value};
use std::path::Path;

pub const A: &str = "artifacts/q15_release";
pub const Q: &str = "results/q15_release";
pub const PRIOR: &str = "artifacts/q15_release/PLAN_1_5_3.json";
pub const PREVIOUS_SHA: &str =
    "d29205d21650dbe771c45129b5a47d249270a30142c68a8a1f3f0445e79776d4";
pub const CANDIDATE_FILE: &str = "artifacts/q15_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q15_release/approval.json";
pub const DAG_FILE: &str = "docs/qim/q15_release_20261221/DAG.tsv";
pub const EVENTS_FILE: &str = "results/q15_release/events.tsv";

pub fn validate_plan(root: &Path, p: &Value, require_approved: bool) -> Result<()> {
    require(
        read_strict_json(&root.join(crate::qim_plan::AUTHORITY))? == *p,
        "PLAN differs from strict JSON",
    )?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS_SHA,
        "missing or altered PLAN_1_5_3 baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.4");
    expected["q15_prior_plan"] = json!(PRIOR);
    expected["q15_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q15_evidence") {
        expected["q15_evidence"] = ev.clone();
        expected["q15_evidence_sha256"] = p
            .get("q15_evidence_sha256")
            .cloned()
            .ok_or("missing q15_evidence_sha256")?;
    }
    if accepted {
        let ap_path = root.join(APPROVAL_FILE);
        let approval_sha = file_sha(&ap_path)?;
        expected["q15_approval_sha256"] = json!(approval_sha);
        let approval = read_strict_json(&ap_path)?;
        let pin = p["q15_evidence_sha256"]
            .as_str()
            .ok_or("approved v1.5.4 requires q15_evidence_sha256")?;
        require(
            approval["version"] == "1.5.4"
                && approval["candidate"] == pin
                && approval["status"] == "APPROVED",
            "invalid Q15 approval record",
        )?;
    }
    require(expected == *p, "v1.5.4 PLAN diverged from retained PLAN_1_5_3")?;
    if require_approved && !accepted {
        return Err("Q15 release requires V03 approval (approval missing)".into());
    }
    q14_gate::validate_retained(root)?;
    Ok(())
}

pub fn validate(root: &Path, p: &Value, require_approved: bool) -> Result<usize> {
    validate_plan(root, p, require_approved)?;
    let mut missing = Vec::new();
    let cand_path = root.join(CANDIDATE_FILE);
    if !cand_path.is_file() {
        missing.push("artifacts/q15_release/candidate.sha256 (freeze at C10)");
    }
    if p.get("q15_evidence_sha256").is_none() {
        missing.push("docs/qim/PLAN.json q15_evidence_sha256 (freeze at C10)");
    }
    if !missing.is_empty() {
        return Err(format!("Q15 candidate incomplete: {}", missing.join("; ")));
    }
    Err("Q15 full candidate validator pending C10".into())
}
