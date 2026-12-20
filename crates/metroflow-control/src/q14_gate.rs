//! Q14 (v1.5.3) release gate.
//!
//! Preserves v1.5.2 (`artifacts/q14_release/PLAN_1_5_2.json`) and Q13 historical
//! receipts verbatim while keeping candidate verification strictly separate from
//! `--require-approved` production approval (`V03`).
use crate::{
    file_sha,
    q10_gate::read_strict_json,
    q13_gate, require, Result,
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path};

pub const A: &str = "artifacts/q14_release";
pub const Q: &str = "results/q14_release";
pub const PRIOR: &str = "artifacts/q14_release/PLAN_1_5_2.json";
pub const PREVIOUS_SHA: &str =
    "3716cc3a0000babb2a0e1cd4cc8dd944be93ebda725800dbe197eaaa12b58a5e";
pub const CANDIDATE_FILE: &str = "artifacts/q14_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q14_release/approval.json";

pub fn inventory(root: &Path, path: &Path) -> Result<usize> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q14 inventory")?;
        require(
            sha.len() == 64
                && sha
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                && !name.is_empty()
                && found.insert(name)
                && file_sha(&root.join(name))? == sha,
            &format!("duplicate or changed Q14 evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty Q14 inventory")?;
    Ok(found.len())
}

pub fn validate_plan(root: &Path, p: &Value, require_approved: bool) -> Result<()> {
    require(
        read_strict_json(&root.join(crate::qim_plan::AUTHORITY))? == *p,
        "PLAN differs from strict JSON",
    )?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS_SHA,
        "missing or altered PLAN_1_5_2 baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.3");
    expected["q14_prior_plan"] = json!(PRIOR);
    expected["q14_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q14_evidence") {
        expected["q14_evidence"] = ev.clone();
        expected["q14_evidence_sha256"] = p
            .get("q14_evidence_sha256")
            .cloned()
            .ok_or("missing q14_evidence_sha256")?;
    }
    if accepted {
        let ap_path = root.join(APPROVAL_FILE);
        let approval_sha = file_sha(&ap_path)?;
        expected["q14_approval_sha256"] = json!(approval_sha);
        let approval = read_strict_json(&ap_path)?;
        let pin = p["q14_evidence_sha256"]
            .as_str()
            .ok_or("approved v1.5.3 requires q14_evidence_sha256")?;
        require(
            approval["version"] == "1.5.3"
                && approval["candidate"] == pin
                && approval["status"] == "APPROVED",
            "invalid Q14 approval record",
        )?;
    }
    require(expected == *p, "v1.5.3 PLAN diverged from retained PLAN_1_5_2")?;
    if require_approved && !accepted {
        return Err("Q14 release requires V03 approval (approval missing)".into());
    }
    q13_gate::validate_retained(root)?;
    Ok(())
}

/// Checks full Q14 candidate/release readiness and returns explicit incomplete reasons
/// when called before C10 freezes `candidate.sha256` and downstream evidence.
pub fn validate(root: &Path, p: &Value, require_approved: bool) -> Result<usize> {
    validate_plan(root, p, require_approved)?;
    let mut missing = Vec::new();
    let cand_path = root.join(CANDIDATE_FILE);
    if !cand_path.is_file() {
        missing.push("artifacts/q14_release/candidate.sha256 (freeze at C10)");
    }
    if p.get("q14_evidence_sha256").is_none() {
        missing.push("docs/qim/PLAN.json q14_evidence_sha256 (freeze at C10)");
    }
    if !missing.is_empty() {
        return Err(format!("Q14 candidate incomplete: {}", missing.join("; ")));
    }
    let pin = p["q14_evidence_sha256"]
        .as_str()
        .ok_or("invalid q14_evidence_sha256")?;
    require(
        p["q14_evidence"] == CANDIDATE_FILE && file_sha(&cand_path)? == pin,
        "wrong Q14 candidate pin",
    )?;
    let n = inventory(root, &cand_path)?;
    Ok(n)
}
