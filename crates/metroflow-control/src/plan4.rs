//! AKM4 is a scoped research ledger, not an acceptance or execution oracle.
use crate::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::path::{Component, Path};
const PINS: &[(&str, &str)] = &[
    (
        "docs/v1/PLAN.json",
        "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313",
    ),
    (
        "scenarios/v1/release_matrix.json",
        "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
    ),
    (
        "docs/akm3/PLAN.json",
        "6005c5902d29a1faac37e0d62e232ffd0e8971240c0fd364ae063652bc5ceab3",
    ),
    (
        "docs/akm3/RESEARCH_SSOT_KO.md",
        "562bfb93fd4e2900b7825c9ae808ddb768ac72630c754b3792b614d3ce60d32d",
    ),
];
fn stage_id(i: usize) -> String {
    if i < 10 {
        format!("R{}", i + 1)
    } else {
        format!("C{}", i - 9)
    }
}
fn validate(p: &Value, root: &Path) -> Result<usize> {
    require(
        p["plan_id"] == "METROFLOW-AKM4" && p["version"] == "4.0.0",
        "AKM4 identity",
    )?;
    require(
        p["current_scheduler"] == "docs/akm4/PLAN.json"
            && p["current_scientific_authority"] == "docs/akm4/RESEARCH_SSOT_KO.md"
            && p["release_authority"] == "docs/v1/PLAN.json",
        "authority",
    )?;
    require(
        p["execution_authorized"] == true
            && p["release_accepted"] == false
            && p["automatic_restart"] == false
            && p["automatic_start"] == false,
        "authorization/no promotion",
    )?;
    require(
        p["architecture"]["scientific_runtime"] == "Rust"
            && p["architecture"]["scheduler"] == "Rust"
            && p["architecture"]["python_physics_fallback"] == false,
        "architecture",
    )?;
    require(
        file_sha(&root.join("docs/akm4/PLAN.proposed.json"))?
            == "2bc404d879a912ebd9da25e2e1d7a6333a5f3c1163fdba9f9299ca892f282727",
        "proposal changed",
    )?;
    let orig = read_json(&root.join("docs/akm4/PLAN.proposed.json"))?;
    for key in [
        "baseline",
        "constraints",
        "performance_targets",
        "proposed_numerical_targets",
        "experiments",
        "decision_axes",
        "architecture",
        "release_authority",
    ] {
        require(p[key] == orig[key], &format!("frozen contract {key}"))?;
    }
    for (path, sha) in PINS {
        require(
            p["protected_sha256"][*path] == *sha && file_sha(&root.join(path))? == *sha,
            &format!("protected: {path}"),
        )?;
    }
    let stages = p["stages"].as_array().ok_or("stages")?;
    require(stages.len() == 20, "exactly 20 stages")?;
    let mut n = 0;
    let mut pending = false;
    for (i, s) in stages.iter().enumerate() {
        require(s["id"] == stage_id(i), "stage sequence")?;
        let deps = if i == 0 {
            json!([])
        } else {
            json!([stage_id(i - 1)])
        };
        require(s["depends_on"] == deps, "stage dependency")?;
        let ev = s["evidence_refs"].as_array().ok_or("evidence refs")?;
        match (s["status"].as_str(), s["execution"].as_str()) {
            (Some("VERIFIED_SCOPED"), Some("COMPLETED_SCOPED")) => {
                require(
                    !pending && !ev.is_empty(),
                    "completion must be prefix with evidence",
                )?;
                for e in ev {
                    let path = e.as_str().ok_or("evidence path")?;
                    require(
                        !path.is_empty()
                            && Path::new(path)
                                .components()
                                .all(|x| matches!(x, Component::Normal(_)))
                            && root.join(path).is_file(),
                        "evidence missing/unsafe",
                    )?;
                }
                n += 1;
            }
            (Some("PLANNED"), Some("NOT_RUN")) => {
                require(ev.is_empty(), "pending evidence")?;
                pending = true;
            }
            _ => return Err("invalid stage status".into()),
        }
    }
    let ready = if n == 20 {
        json!([])
    } else {
        json!([stage_id(n)])
    };
    require(p["ready"] == ready, "ready mismatch")?;
    require(
        p["status"]
            == if n == 20 {
                "SCOPED_CYCLE_CLOSED_WITH_OPEN_OBLIGATIONS"
            } else {
                "ACTIVE_USER_AUTHORIZED"
            },
        "cycle status",
    )?;
    Ok(n)
}
pub fn command(root: &Path, action: &str) -> Result<Value> {
    let p = read_json(&root.join("docs/akm4/PLAN.json"))?;
    let n = validate(&p, root)?;
    match action {
        "validate" | "next" => Ok(
            json!({"plan_id":"METROFLOW-AKM4","version":"4.0.0","status":"LEDGER_VALIDATED_ONLY","scoped_completed":n,"total":20,"ready":p["ready"],"release_accepted":false,"automatic_start":false}),
        ),
        "render" => Ok(p),
        _ => Err("expected validate|next|render".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_promotion_skipped_stage_and_changed_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join("docs/akm4/PLAN.json")).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["status"] = json!("PLANNED");
        bad["stages"][0]["execution"] = json!("NOT_RUN");
        bad["stages"][0]["evidence_refs"] = json!([]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["proposed_numerical_targets"] = json!({});
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["../outside"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][10]["depends_on"] = json!([]);
        assert!(validate(&bad, &root).is_err());
    }
}
