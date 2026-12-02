//! Active QIM development contract. Historic PLAN bytes remain immutable.
use crate::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::path::Path;

pub const AUTHORITY: &str = "docs/qim/PLAN.json";
pub const MATRIX: &str = "scenarios/v1/release_matrix.json";
pub const DEFAULT_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer";
pub const CANDIDATE_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live";
pub const CASES: [&str; 3] = [
    "river_weekday_s17",
    "coastal_weekend_s41",
    "valley_weekday_s7",
];
pub const WALL_S: u64 = 7200;
pub const BYTES: u64 = 8 * 1024u64.pow(3);
pub const MATRIX_SHA: &str = "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
const HISTORICAL_SHA: &str = "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313";

pub fn validate(root: &Path) -> Result<Value> {
    let p = read_json(&root.join(AUTHORITY))?;
    require(
        p["schema"] == 1 && p["version"] == "1.0.0" && p["plan_id"] == "METROFLOW-QIM-KW-PRIMARY",
        "QIM plan identity",
    )?;
    require(
        p["scientific_authority"] == "docs/qim/RESEARCH_SSOT_KO.md"
            && root.join("docs/qim/RESEARCH_SSOT_KO.md").is_file()
            && p["release_authority"] == AUTHORITY,
        "QIM authority",
    )?;
    require(
        p["historical_exact"]
            == json!({
                "status":"SUPERSEDED", "plan":"docs/v1/PLAN.json", "plan_sha256":HISTORICAL_SHA,
                "last_exact_frontier_s":25760, "full_days":"0/9", "refinements":"0/3"
            })
            && file_sha(&root.join("docs/v1/PLAN.json"))? == HISTORICAL_SHA,
        "historical exact record changed",
    )?;
    require(
        p["matrix"] == MATRIX
            && p["matrix_sha256"] == MATRIX_SHA
            && file_sha(&root.join(MATRIX))? == MATRIX_SHA
            && p["cases"] == json!(CASES),
        "frozen matrix changed",
    )?;
    require(
        p["population"] == 100000
            && p["physical_horizon_s"] == 86400
            && p["repeat"] == 3
            && p["step_s"] == 5
            && p["wall_s"] == WALL_S
            && p["peak_rss_bytes"] == BYTES
            && p["address_space_bytes"] == BYTES
            && p["threads"] == 1
            && p["service"] == "arterial-high"
            && p["refinement"]
                == json!({"horizon_s":28800,"steps_s":[10,5,2.5],
            "mean_abs_s":1,"mean_rel":0.02,"cumulative_completion_demand_fraction":0.02,"mean_fields":["outward_release_to_completion","return_release_to_completion","road_offer_to_exit"],"hourly_sink_bins":[0,1,2,3,4,5,6,7],"curve_denominator":"full_dt5_vehicle_trips_offered","undefined_mean_policy":"outward_required; empty_both_other_metrics_NA; one_empty_or_malformed_FAIL"})
            && p["checkpoint_s"] == 28800,
        "QIM numerical and resource contract",
    )?;
    require(
        p["default_spec"] == DEFAULT_SPEC && p["candidate_spec"] == CANDIDATE_SPEC,
        "QIM spec identity",
    )?;
    require(
        p["release_accepted"] == false && p["automatic_restart"] == false,
        "release requires separate user approval",
    )?;
    let nodes = p["nodes"].as_array().ok_or("QIM nodes")?;
    require(nodes.len() == 5, "QIM node count")?;
    for (i, node) in nodes.iter().enumerate() {
        require(
            node["id"] == format!("Q{:02}", i + 1)
                && node["title"].as_str().is_some_and(|s| !s.trim().is_empty())
                && matches!(
                    node["status"].as_str(),
                    Some("READY" | "PLANNED" | "VERIFIED_SCOPED" | "BLOCKED")
                ),
            "QIM node identity/status",
        )?;
    }
    let state = p["acceptance_status"]
        .as_str()
        .ok_or("QIM acceptance state")?;
    require(
        matches!(state, "PENDING" | "VERIFIED_SCOPED" | "FAILED"),
        "QIM acceptance state",
    )?;
    if state != "PENDING" {
        let file = p["acceptance_evidence"]
            .as_str()
            .ok_or("acceptance evidence path required")?;
        require(
            !file.is_empty()
                && Path::new(file)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))),
            "invalid evidence path",
        )?;
        let e = read_json(&root.join(file))?;
        require(
            e["schema"] == "metroflow_qim_acceptance_v1"
                && e["release_accepted"] == false
                && e["scope"] == "all"
                && e["matrix_sha256"] == MATRIX_SHA
                && e["candidate_spec"] == CANDIDATE_SPEC
                && e["status"] == state,
            "acceptance evidence scope/state",
        )?;
        validate_acceptance(&e)?;
    }
    Ok(p)
}

pub fn command(root: &Path, action: &str) -> Result<Value> {
    let p = validate(root)?;
    if action == "render" {
        return Ok(p);
    }
    require(
        matches!(action, "validate" | "next"),
        "usage: metroflow plan [validate|next|render] --root REPO",
    )?;
    let next = p["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| (n["status"] == "READY").then(|| n["id"].clone()))
        .collect::<Vec<_>>();
    Ok(
        json!({"plan_id":p["plan_id"],"version":p["version"],"status":"ACTIVE_CONTRACT_VALIDATED",
        "nodes":p["nodes"].as_array().unwrap().len(),"next":next,"plan_authority":AUTHORITY,
        "acceptance_status":p["acceptance_status"],"release_accepted":false,
        "original_v03":"SUPERSEDED_HISTORICAL_BLOCKED","historical_full_days":"0/9",
        "historical_refinements":"0/3","automatic_restart":false}),
    )
}

fn positive_bound(value: &Value, max: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|v| v.is_finite() && v > 0. && v <= max)
}
fn hash(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// Check the acceptance conjunction and the evidence inventory. Data-file digests are
/// established by the native campaign and remain in its raw archive for independent audit.
pub fn validate_acceptance(e: &Value) -> Result<()> {
    let cases = e["cases"].as_array().ok_or("missing acceptance cases")?;
    require(
        cases.len() == CASES.len()
            && CASES
                .iter()
                .all(|id| cases.iter().filter(|c| c["case"] == *id).count() == 1),
        "acceptance needs each frozen case exactly once",
    )?;
    require(
        e["original_exact_credit"] == 0
            && hash(&e["plan_sha256"])
            && [
                "metroflow-frozen-prepare",
                "metroflow-qim-mm-prepare",
                "metroflow-qim-run",
                "metroflow-qim-access-audit",
            ]
            .iter()
            .all(|bin| hash(&e["executables"][bin])),
        "acceptance campaign identity missing",
    )?;
    let passed = |c: &Value| -> Result<()> {
        let runs = c["full_runs"].as_array().ok_or("full day records")?;
        require(
            runs.len() == 3
                && runs.iter().enumerate().all(|(i, r)| {
                    r["repeat"] == i
                        && r["passed"] == true
                        && r["time_s"] == 86400
                        && positive_bound(&r["wall_s"], WALL_S as f64)
                        && positive_bound(&r["peak_rss_bytes"], BYTES as f64)
                        && hash(&r["day_sha256"])
                        && hash(&r["access_sha256"])
                        && r["state_hashes"]
                            .as_array()
                            .is_some_and(|h| h.len() == 3 && h.iter().all(hash))
                        && r["state_hashes"] == runs[0]["state_hashes"]
                        && r["access_sha256"] == runs[0]["access_sha256"]
                }),
            "missing/failed or nonreproducible full-day acceptance records",
        )?;
        require(
            c["access_audit"]["passed"] == true
                && c["access_audit"]["records"] == 3
                && c["access_audit"]["violations"] == 0
                && hash(&c["access_audit"]["sha256"]),
            "access audit missing or failed",
        )?;
        let pairs = c["refinement"]["pairs"]
            .as_array()
            .ok_or("refinement pairs")?;
        require(
            c["refinement"]["passed"] == true
                && pairs.len() == 2
                && pairs.iter().all(|p| {
                    p["passed"] == true
                        && [
                            "outward_release_to_completion",
                            "return_release_to_completion",
                            "road_offer_to_exit",
                        ]
                        .iter()
                        .all(|k| p["means"][k]["passed"] == true)
                        && p["curve"]["passed"] == true
                        && p["curve"]["max_absolute_fraction"]
                            .as_f64()
                            .is_some_and(|x| x.is_finite() && (0.0..=0.02).contains(&x))
                }),
            "refinement gate incomplete or failed",
        )?;
        require(
            c["restart"]["passed"] == true
                && c["restart"]["checkpoint_s"] == 28800
                && c["restart"]["end_s"] == 86400
                && c["restart"]["checkpoint_sha256"] == runs[0]["state_hashes"][0]
                && c["restart"]["final_state_sha256"] == runs[0]["state_hashes"][2]
                && hash(&c["restart"]["save_receipt_sha256"])
                && hash(&c["restart"]["resume_receipt_sha256"]),
            "restart equivalence missing",
        )?;
        Ok(())
    };
    for c in cases {
        require(
            matches!(c["status"].as_str(), Some("VERIFIED_SCOPED" | "FAILED")),
            "unknown case status",
        )?;
        if c["status"] == "VERIFIED_SCOPED" {
            passed(c)?;
        }
    }
    let conjunction = e["input_identity_unchanged"] == true
        && cases.iter().all(|c| c["status"] == "VERIFIED_SCOPED");
    require(
        (e["status"] == "VERIFIED_SCOPED") == conjunction,
        "acceptance status does not match its predicates",
    )
}

#[cfg(test)]
mod acceptance_tests {
    use super::*;
    #[test]
    fn status_only_or_incomplete_acceptance_is_rejected() {
        assert!(validate_acceptance(&json!({"status":"VERIFIED_SCOPED","cases":[]})).is_err());
        let exe = "a".repeat(64);
        let e = json!({"status":"VERIFIED_SCOPED","cases":CASES.iter().map(|id|json!({"case":id,"status":"VERIFIED_SCOPED"})).collect::<Vec<_>>(),
            "input_identity_unchanged":true,"plan_sha256":exe,"original_exact_credit":0,
            "executables":{"metroflow-frozen-prepare":exe,"metroflow-qim-mm-prepare":exe,"metroflow-qim-run":exe,"metroflow-qim-access-audit":exe}});
        assert!(validate_acceptance(&e).is_err());
    }
}
