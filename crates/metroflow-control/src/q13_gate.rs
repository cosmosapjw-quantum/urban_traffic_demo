//! Candidate and approval are distinct from the later GitHub publication.
use crate::{
    file_sha,
    q10_gate::{read_strict_json, validate_at},
    require, Result,
};
use serde_json::{json, Value};
use std::{fs, path::Path};
pub const A: &str = "artifacts/q13_route_certification";
pub const Q: &str = "results/q13_route_certification";
const PRIOR: &str = "artifacts/q13_route_certification/PLAN_1_5_1.json";
const PREVIOUS: &str = "59f5a367f39e20cd92943dfa41b1025b6b31701ecf2d23a06696d8f45af656e8";
pub const PIN: &str = "0e8423a50528e19e27a4820d70ebabb43cf8544db0a7f00f8c71041ba604de03";

pub fn inventory(root: &Path, path: &Path) -> Result<usize> {
    let s = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut found = std::collections::BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed inventory")?;
        require(
            found.insert(name) && file_sha(&root.join(name))? == sha,
            &format!("duplicate or changed evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty inventory")?;
    Ok(found.len())
}
pub fn validate(root: &Path, p: &Value, approved: bool) -> Result<usize> {
    require(
        read_strict_json(&root.join(crate::qim_plan::AUTHORITY))? == *p,
        "PLAN differs",
    )?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS,
        "missing production baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let historical = expected.clone();
    let accepted = p["release_accepted"] == true;
    for (k, v) in [
        ("version", json!("1.5.2")),
        ("q13_prior_plan", json!(PRIOR)),
        ("q13_prior_plan_sha256", json!(PREVIOUS)),
        ("q13_evidence", json!(format!("{A}/candidate.sha256"))),
        ("q13_evidence_sha256", json!(PIN)),
        ("release_accepted", json!(accepted)),
        (
            "production_release_status",
            json!(if accepted {
                "APPROVED"
            } else {
                "CANDIDATE_READY"
            }),
        ),
    ] {
        expected[k] = v;
    }
    let mut count = 0;
    if accepted {
        let authority = root.join(A).join("approval.json");
        let approval = read_strict_json(&authority)?;
        expected["q13_approval_sha256"] = json!(file_sha(&authority)?);
        require(
            approval["version"] == "1.5.2"
                && approval["candidate"] == PIN
                && approval["status"] == "APPROVED",
            "wrong approval",
        )?;
        for node in ["C10", "V01", "V02", "V03"] {
            let attempt = if node == "V03" { 1 } else { 3 };
            let dir = root.join(Q).join(node).join(attempt.to_string());
            let path = dir.join("receipt.json");
            let inputs = dir.join("inputs.sha256");
            let r = read_strict_json(&path)?;
            require(
                approval["receipts"][node] == file_sha(&path)?
                    && r["attempt"] == attempt
                    && r["inputs_and_predecessors_sha256"] == file_sha(&inputs)?
                    && r["exit"] == 0
                    && r["node"] == node
                    && r["status"] == "VERIFIED"
                    && r["candidate"] == PIN,
                "incomplete release validation",
            )?;
            inventory_retained(root, &inputs)?;
            count += 1;
        }
    }
    require(
        expected == *p && (!approved || accepted),
        "invalid plan or approval missing",
    )?;
    let path = root.join(A).join("candidate.sha256");
    require(file_sha(&path)? == PIN, "wrong candidate")?;
    inventory(root, &path)?;
    validate_at(root, &historical, true, PRIOR)?;
    for line in include_str!("../../../docs/qim/q13_route_certification_20261215/DAG.tsv")
        .lines()
        .skip(1)
        .take(21)
    {
        let id = line.split('\t').next().ok_or("DAG")?;
        let attempt = match id {
            "C02" | "C06" | "C09" => 3,
            "C03" | "C04" | "C05" => 4,
            _ => 1,
        };
        let r = read_strict_json(&root.join(format!("{Q}/{id}/{attempt}/receipt.json")))?;
        require(
            r["node"] == id && r["attempt"] == attempt && r["status"] == "VERIFIED",
            "invalid scientific receipt",
        )?;
        count += 1;
    }
    require(count == if accepted { 25 } else { 21 }, "missing node")?;
    Ok(count)
}

/// Exact v1.5.2 source files intentionally superseded by v1.5.3 (Q14).
/// Historical v1.5.2 artifacts, receipts, and raw archives remain strictly pinned.
pub const SUPERSEDED_Q13_SOURCES: [&str; 7] = [
    "crates/metroflow-control/src/bin/metroflow-q10-product-integration.rs",
    "crates/metroflow-control/src/q10_tdsp.rs",
    "crates/metroflow-control/src/q10_theory.rs",
    "crates/metroflow-control/src/q13_gate.rs",
    "crates/metroflow-control/src/qim_plan.rs",
    "crates/metroflow-control/tests/q13_gate.rs",
    "crates/metroflow-rust/src/v1_qim_engine.rs",
];

fn inventory_retained(root: &Path, path: &Path) -> Result<usize> {
    let s = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut found = std::collections::BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed inventory")?;
        require(found.insert(name), &format!("duplicate evidence {name}"))?;
        if SUPERSEDED_Q13_SOURCES.contains(&name) {
            require(
                root.join(name).is_file(),
                &format!("missing superseded source {name}"),
            )?;
            continue;
        }
        require(
            file_sha(&root.join(name))? == sha,
            &format!("changed evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty inventory")?;
    Ok(found.len())
}

/// Validates the frozen historical Q13 (v1.5.2) chain retained under v1.5.3.
pub fn validate_retained(root: &Path) -> Result<usize> {
    let plan_152_path = root.join(crate::q14_gate::PRIOR);
    require(
        file_sha(&plan_152_path)? == crate::q14_gate::PREVIOUS_SHA,
        "missing or altered retained PLAN_1_5_2",
    )?;
    let p = read_strict_json(&plan_152_path)?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS,
        "missing production baseline",
    )?;
    let historical = read_strict_json(&root.join(PRIOR))?;
    let authority = root.join(A).join("approval.json");
    let approval = read_strict_json(&authority)?;
    require(
        p["version"] == "1.5.2"
            && p["release_accepted"] == true
            && p["production_release_status"] == "APPROVED"
            && p["q13_prior_plan"] == PRIOR
            && p["q13_prior_plan_sha256"] == PREVIOUS
            && p["q13_evidence"] == format!("{A}/candidate.sha256")
            && p["q13_evidence_sha256"] == PIN
            && p["q13_approval_sha256"] == file_sha(&authority)?
            && approval["version"] == "1.5.2"
            && approval["candidate"] == PIN
            && approval["status"] == "APPROVED",
        "invalid retained Q13 approval or plan",
    )?;
    let mut count = 0;
    for node in ["C10", "V01", "V02", "V03"] {
        let attempt = if node == "V03" { 1 } else { 3 };
        let dir = root.join(Q).join(node).join(attempt.to_string());
        let path = dir.join("receipt.json");
        let inputs = dir.join("inputs.sha256");
        let r = read_strict_json(&path)?;
        require(
            approval["receipts"][node] == file_sha(&path)?
                && r["attempt"] == attempt
                && r["inputs_and_predecessors_sha256"] == file_sha(&inputs)?
                && r["exit"] == 0
                && r["node"] == node
                && r["status"] == "VERIFIED"
                && r["candidate"] == PIN,
            "incomplete retained Q13 release validation",
        )?;
        inventory_retained(root, &inputs)?;
        count += 1;
    }
    let path = root.join(A).join("candidate.sha256");
    require(file_sha(&path)? == PIN, "wrong candidate")?;
    inventory_retained(root, &path)?;
    let raw = root.join(A).join("raw");
    inventory(&raw, &raw.join("SHA256SUMS"))?;
    validate_at(root, &historical, true, PRIOR)?;
    for line in include_str!("../../../docs/qim/q13_route_certification_20261215/DAG.tsv")
        .lines()
        .skip(1)
        .take(21)
    {
        let id = line.split('\t').next().ok_or("DAG")?;
        let attempt = match id {
            "C02" | "C06" | "C09" => 3,
            "C03" | "C04" | "C05" => 4,
            _ => 1,
        };
        let r = read_strict_json(&root.join(format!("{Q}/{id}/{attempt}/receipt.json")))?;
        require(
            r["node"] == id && r["attempt"] == attempt && r["status"] == "VERIFIED",
            "invalid retained Q13 scientific receipt",
        )?;
        count += 1;
    }
    require(count == 25, "missing retained Q13 node")?;
    Ok(count)
}
