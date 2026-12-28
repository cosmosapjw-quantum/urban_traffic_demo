//! Active QIM development contract. Historic PLAN bytes remain immutable.
use crate::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::path::Path;
#[path = "q04_gate.rs"]
mod q04_gate;
#[path = "q05_gate.rs"]
mod q05_gate;
#[path = "q09_gate.rs"]
mod q09_gate;

pub const AUTHORITY: &str = "docs/qim/PLAN.json";
pub const MATRIX: &str = "scenarios/v1/release_matrix.json";
pub const DEFAULT_SPEC: &str = CANDIDATE_SPEC;
pub const CANDIDATE_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live";
pub const CASES: [&str; 3] = [
    "river_weekday_s17",
    "coastal_weekend_s41",
    "valley_weekday_s7",
];
pub const WALL_S: u64 = 7200;
pub const BYTES: u64 = 8 * 1024u64.pow(3);
pub const MATRIX_SHA: &str = "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
pub const COASTAL_CASE: &str = "coastal_weekend_s41";
const HISTORICAL_SHA: &str = "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313";

/// Version 1.1 observes Coastal at noon because its frozen weekend calendar
/// provides no completed car trips at 8 h. Other numerical predicates are unchanged.
pub fn refinement_horizon(version: &str, case: &str) -> u64 {
    if matches!(version, "1.1.0" | "1.2.0" | "1.3.0" | "1.4.0" | "1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6") && case == COASTAL_CASE {
        43200
    } else {
        28800
    }
}

pub fn validate(root: &Path) -> Result<Value> {
    validate_inner(root, true)
}

/// Validate all committed repository-internal plan and evidence SHA-256 chains
/// without requiring external host-local Q04 raw archive files.
pub fn validate_repo(root: &Path) -> Result<Value> {
    validate_inner(root, false)
}

fn validate_inner(root: &Path, check_external_q04_raw: bool) -> Result<Value> {
    let p = read_json(&root.join(AUTHORITY))?;
    let revised = matches!(
        p["version"].as_str(),
        Some("1.1.0" | "1.2.0" | "1.3.0" | "1.4.0" | "1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")
    );
    require(
        p["schema"] == 1
            && (p["version"] == "1.0.0" || revised)
            && p["plan_id"] == "METROFLOW-QIM-KW-PRIMARY",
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
    let mut expected_refinement = json!({"horizon_s":28800,"steps_s":[10,5,2.5],
            "mean_abs_s":1,"mean_rel":0.02,"cumulative_completion_demand_fraction":0.02,
            "mean_fields":["outward_release_to_completion","return_release_to_completion","road_offer_to_exit"],
            "hourly_sink_bins":[0,1,2,3,4,5,6,7],"curve_denominator":"full_dt5_vehicle_trips_offered",
            "undefined_mean_policy":"outward_required; empty_both_other_metrics_NA; one_empty_or_malformed_FAIL"});
    if revised {
        expected_refinement["case_horizon_overrides"] = json!({
            "coastal_weekend_s41":{"horizon_s":43200,"hourly_sink_bins":[0,1,2,3,4,5,6,7,8,9,10,11]}
        });
    }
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
            && p["refinement"] == expected_refinement
            && p["checkpoint_s"] == 28800,
        "QIM numerical and resource contract",
    )?;
    require(
        p["default_spec"]
            == (if revised {
                CANDIDATE_SPEC
            } else {
                "kinematic-wave;admit=offer;wait_clock=offer"
            })
            && p["candidate_spec"] == CANDIDATE_SPEC,
        "QIM spec identity",
    )?;
    require(
        (matches!(p["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) || p["release_accepted"] == false)
            && p["automatic_restart"] == false,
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
        if revised {
            validate_amended_acceptance(root, &p, &e)?;
        }
    }
    require(
        !revised || state == "FAILED",
        "initial failed eight-hour record must remain",
    )?;
    if p["version"] == "1.2.0" {
        require(
            file_sha(&root.join(AUTHORITY))? == q04_gate::PRIOR_SHA,
            "retained Q03 plan identity",
        )?;
        crate::q03_gate::validate_retained(root, &p)?;
    } else if p["version"] == "1.3.0" {
        if check_external_q04_raw {
            q04_gate::validate(root, &p)?;
        } else {
            q04_gate::validate_retained_repo_only(root, &p)?;
        }
    } else if p["version"] == "1.4.0" {
        if check_external_q04_raw {
            q05_gate::validate(root, &p)?;
        } else {
            q05_gate::validate_repo_only(root, &p)?;
        }
    } else if p["version"] == "1.5.0" {
        q09_gate::validate(root, &p)?;
    } else if p["version"] == "1.5.1" {
        crate::q10_gate::validate(root, &p)?;
    } else if p["version"]=="1.5.2" {
        crate::q13_gate::validate(root, &p, false)?;
    } else if p["version"] == "1.5.3" {
        crate::q14_gate::validate_plan(root, &p, false)?;
    } else if p["version"] == "1.5.4" {
        crate::q15_gate::validate_plan(root, &p, false)?;
    } else if p["version"] == "1.5.5" {
        crate::q16_gate::validate_plan(root, &p, false)?;
    } else if p["version"] == "1.5.6" {
        crate::q17_gate::validate_plan(root, &p, false).map_err(|e| e.to_string())?;
    }
    Ok(p)
}

pub fn command(root: &Path, action: &str) -> Result<Value> {
    if action == "validate-repo" {
        let p = validate_repo(root)?;
        let next = p["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| (n["status"] == "READY").then(|| n["id"].clone()))
            .collect::<Vec<_>>();
        return Ok(json!({
            "plan_id": p["plan_id"],
            "version": p["version"],
            "status": "REPO_ARTIFACTS_VALIDATED",
            "scope": "committed_repo_artifacts_only",
            "external_q04_raw_verified": false,
            "nodes": p["nodes"].as_array().unwrap().len(),
            "next": next,
            "plan_authority": AUTHORITY,
            "acceptance_status": p["acceptance_status"],
            "amended_acceptance_status": p["amended_acceptance_status"],
            "release_accepted": p["release_accepted"],
            "production_release_status": p.get("production_release_status").cloned().unwrap_or(Value::Null),
            "original_v03": "SUPERSEDED_HISTORICAL_BLOCKED",
            "historical_full_days": "0/9",
            "historical_refinements": "0/3",
            "automatic_restart": false,
        }));
    }
    let p = validate(root)?;
    if action == "render" {
        return Ok(p);
    }
    require(
        matches!(action, "validate" | "next"),
        "usage: metroflow plan [validate|validate-repo|next|render] --root REPO",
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
        "acceptance_status":p["acceptance_status"],"amended_acceptance_status":p["amended_acceptance_status"],"release_accepted":p["release_accepted"],
        "production_release_status":p.get("production_release_status").cloned().unwrap_or(Value::Null),
        "original_v03":"SUPERSEDED_HISTORICAL_BLOCKED","historical_full_days":"0/9",
        "historical_refinements":"0/3","automatic_restart":false}),
    )
}

fn scoped_evidence(root: &Path, field: &Value) -> Result<(Value, String)> {
    let path = field.as_str().ok_or("required amended evidence path")?;
    require(
        !path.is_empty()
            && Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
        "invalid amended evidence path",
    )?;
    let location = root.join(path);
    Ok((read_json(&location)?, file_sha(&location)?))
}

/// The original 8 h result remains failed. This revision only changes the
/// Coastal observation horizon, reusing the independently identified full
/// and restart records. Validate the precise derivation of the amended report.
fn validate_amended_acceptance(root: &Path, p: &Value, initial: &Value) -> Result<()> {
    require(
        p["acceptance_status"] == "FAILED"
            && p["amended_acceptance_status"] == "VERIFIED_SCOPED"
            && p["development_status"] == "VERIFIED_SCOPED"
            && initial["status"] == "FAILED"
            && initial["input_identity_unchanged"] == true,
        "missing initial or amended status",
    )?;
    let (extension, extension_sha) = scoped_evidence(root, &p["refinement_extension_evidence"])?;
    let (amended, _) = scoped_evidence(root, &p["amended_acceptance_evidence"])?;
    require(
        extension["case"] == COASTAL_CASE
            && extension["horizon_s"] == 43200
            && extension["passed"] == true
            && extension["executable_sha256"] == initial["executables"]["metroflow-qim-run"],
        "extension identity or scope differs",
    )?;
    let old_case = initial["cases"]
        .as_array()
        .ok_or("initial cases")?
        .iter()
        .find(|c| c["case"] == COASTAL_CASE)
        .ok_or("initial Coastal result")?;
    require(
        old_case["status"] == "FAILED"
            && old_case["refinement"]["passed"] == false
            && old_case["refinement"]["pairs"]
                .as_array()
                .is_some_and(|pairs| {
                    pairs.len() == 2
                        && pairs.iter().all(|pair| {
                            pair["means"]["outward_release_to_completion"]["status"]
                                == "UNDEFINED_REQUIRED_MEAN"
                                && pair["means"]["outward_release_to_completion"]["counts"]
                                    == json!([0, 0])
                                && pair["curve"]["passed"] == true
                        })
                }),
        "Coastal original failure was not an empty comparison cohort",
    )?;
    let (initial_case, case_sha) = scoped_evidence(root, &p["initial_coastal_case_evidence"])?;
    require(
        initial_case == *old_case
            && extension["original_8h_case_receipt_sha256"] == case_sha
            && extension["schema"] == "qim_coastal_positive_exposure_refinement_v1"
            && extension["dt5_midday_prefix_is_full_run_checkpoint"] == true,
        "extension original Coastal binding",
    )?;
    let grids = extension["grids"]
        .as_array()
        .ok_or("no measured extension grids")?;
    require(grids.len() == 3, "full extension grid sequence required")?;
    for (i, (dt, suffix)) in [(10., "10"), (5., "5"), (2.5, "2_5")]
        .into_iter()
        .enumerate()
    {
        let g = &grids[i];
        let times = finite_array(&g["wall_user_sys_maxrssKiB"], 4)?;
        require(
            g["dt_s"].as_f64() == Some(dt)
                && g["horizon_s"] == 43200
                && g["executable_sha256"] == initial["executables"]["metroflow-qim-run"]
                && g["manifest_sha256"]
                    == old_case["inputs"][format!("manifest_dt{suffix}_sha256")]
                && g["mm_sha256"] == old_case["inputs"][format!("mm_dt{suffix}_sha256")]
                && g["address_space_bytes"] == BYTES
                && times[0] > 0.
                && times[0] <= WALL_S as f64
                && times[3] > 0.
                && times[3] * 1024. <= BYTES as f64
                && hash(&g["day_sha256"])
                && hash(&g["state_sha256"]),
            "extension observation exceeds resources or changes grid input",
        )?;
    }
    require(
        grids[1]["state_sha256"] == old_case["full_runs"][0]["state_hashes"][1],
        "noon dt5 prefix does not equal full-day checkpoint",
    )?;
    let denominator = &old_case["refinement"]["pairs"][0]["curve"]["denominator_full_day_vehicles"];
    require(
        extension["denominator_full_day_vehicles"].as_f64() == denominator.as_f64()
            && extension["pairs"].as_array().is_some_and(|pairs| {
                pairs.len() == 2
                    && pairs.iter().all(|p| {
                        p["curve"]["denominator_full_day_vehicles"].as_f64() == denominator.as_f64()
                    })
            }),
        "extension altered full-day completion denominator",
    )?;
    let mut expected = initial.clone();
    expected["contract_revision"] = json!("1.1.0");
    expected["status"] = json!("VERIFIED_SCOPED");
    let (_, initial_sha) = scoped_evidence(root, &p["acceptance_evidence"])?;
    expected["initial_acceptance_sha256"] = json!(initial_sha);
    expected["refinement_extension_sha256"] = json!(extension_sha);
    for c in expected["cases"].as_array_mut().ok_or("initial cases")? {
        if c["case"] == COASTAL_CASE {
            c["refinement"] = json!({"passed":true,"pairs":extension["pairs"],"horizon_s":43200});
            c["status"] = json!("VERIFIED_SCOPED");
        } else {
            require(
                c["status"] == "VERIFIED_SCOPED",
                "unchanged case did not pass original window",
            )?;
            c["refinement"]["horizon_s"] = json!(28800);
        }
    }
    require(
        amended == expected,
        "amended report changed original acceptance data",
    )?;
    validate_acceptance(&amended)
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

fn finite_array(v: &Value, len: usize) -> Result<Vec<f64>> {
    let a = v.as_array().ok_or("missing refinement observation array")?;
    require(a.len() == len, "refinement observation length")?;
    a.iter()
        .map(|v| {
            v.as_f64()
                .filter(|x| x.is_finite() && *x >= 0.)
                .ok_or("invalid refinement observation".into())
        })
        .collect()
}
fn validate_refinement_pair(p: &Value, hours: usize) -> Result<f64> {
    require(p["passed"] == true, "refinement pair failed")?;
    for key in [
        "outward_release_to_completion",
        "return_release_to_completion",
        "road_offer_to_exit",
    ] {
        let m = &p["means"][key];
        require(m["passed"] == true, "mean did not pass")?;
        let counts = finite_array(&m["counts"], 2)?;
        require(
            counts
                .iter()
                .all(|&x| x.fract() == 0. && x <= (1u64 << 53) as f64),
            "invalid completion counts",
        )?;
        if m["status"] == "NA_NO_COMPLETION_IN_BOTH" {
            require(
                key != "outward_release_to_completion" && counts == [0., 0.],
                "undefined mean used for required comparison",
            )?;
        } else {
            require(
                counts.iter().all(|&x| x > 0.),
                "mean comparison lacks observed completions",
            )?;
            let values = finite_array(&m["means_s"], 2)?;
            let difference = (values[0] - values[1]).abs();
            let tol = (0.02 * values[1]).max(1.);
            require(
                m["difference_s"].as_f64() == Some(difference)
                    && m["tolerance_s"].as_f64() == Some(tol)
                    && difference <= tol,
                "mean error arithmetic or threshold differs",
            )?;
        }
    }
    let c = &p["curve"];
    let denominator = c["denominator_full_day_vehicles"]
        .as_f64()
        .filter(|x| x.is_finite() && *x > 0. && x.fract() == 0. && *x <= (1u64 << 53) as f64)
        .ok_or("missing full-day vehicle demand")?;
    require(
        c["cumulative_sinks"]
            .as_array()
            .is_some_and(|a| a.len() == 2),
        "missing cumulative completion arms",
    )?;
    let a = finite_array(&c["cumulative_sinks"][0], hours)?;
    let b = finite_array(&c["cumulative_sinks"][1], hours)?;
    require(
        [&a, &b].iter().all(|x| {
            x.windows(2).all(|w| w[0] <= w[1])
                && x.iter().all(|&n| n <= denominator && n.fract() == 0.)
        }),
        "nonmonotone or invalid cumulative completion counts",
    )?;
    let error = a
        .iter()
        .zip(&b)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max)
        / denominator;
    require(
        c["passed"] == true
            && c["max_absolute_fraction"].as_f64() == Some(error)
            && c["tolerance"].as_f64() == Some(0.02)
            && error <= 0.02,
        "curve error arithmetic or threshold differs",
    )?;
    Ok(denominator)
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
    let revision = e["contract_revision"].as_str().unwrap_or("1.0.0");
    require(
        matches!(revision, "1.0.0" | "1.1.0" | "1.2.0"),
        "acceptance contract revision",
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
            c["refinement"]["passed"] == true && pairs.len() == 2,
            "refinement pair inventory",
        )?;
        let horizon = refinement_horizon(revision, c["case"].as_str().ok_or("case id")?);
        if matches!(revision, "1.1.0" | "1.2.0") {
            require(
                c["refinement"]["horizon_s"] == horizon,
                "case-specific refinement horizon",
            )?;
        }
        let first = validate_refinement_pair(&pairs[0], (horizon / 3600) as usize)?;
        let second = validate_refinement_pair(&pairs[1], (horizon / 3600) as usize)?;
        require(
            first == second,
            "refinement denominator changed across grid pairs",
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
    #[test]
    fn q05_revision_preserves_coastal_noon_and_weekday_horizons() {
        assert_eq!(
            super::refinement_horizon("1.4.0", super::COASTAL_CASE),
            43200
        );
        for case in ["valley_weekday_s7", "river_weekday_s17"] {
            assert_eq!(super::refinement_horizon("1.4.0", case), 28800);
        }
    }
    #[test]
    fn q04_revision_preserves_coastal_noon_and_weekday_horizons() {
        assert_eq!(
            super::refinement_horizon("1.3.0", super::COASTAL_CASE),
            43200
        );
        for case in ["valley_weekday_s7", "river_weekday_s17"] {
            assert_eq!(super::refinement_horizon("1.3.0", case), 28800);
        }
    }
    use super::*;
    #[test]
    fn q03_keeps_existing_coastal_observation_horizon() {
        assert_eq!(refinement_horizon("1.2.0", COASTAL_CASE), 43200);
        assert_eq!(refinement_horizon("1.2.0", "valley_weekday_s7"), 28800);
        assert_eq!(refinement_horizon("1.1.0", COASTAL_CASE), 43200);
    }
    #[test]
    fn refinement_receipt_recomputes_means_and_curves() {
        let m = json!({"passed":true,"counts":[3,4],"means_s":[101.,100.],"difference_s":1.,"tolerance_s":2.});
        let mut p = json!({"passed":true,"means":{"outward_release_to_completion":m,
            "return_release_to_completion":{"passed":true,"counts":[0,0],"status":"NA_NO_COMPLETION_IN_BOTH"},
            "road_offer_to_exit":m},"curve":{"passed":true,"denominator_full_day_vehicles":1000.,
            "cumulative_sinks":[[1,2,3,4,5,6,7,8],[1,2,3,4,5,6,7,8]],
            "max_absolute_fraction":0.,"tolerance":0.02}});
        assert_eq!(validate_refinement_pair(&p, 8).unwrap(), 1000.);
        p["means"]["outward_release_to_completion"]["difference_s"] = json!(500.);
        assert!(validate_refinement_pair(&p, 8).is_err());
        p["means"]["outward_release_to_completion"]["difference_s"] = json!(1.);
        p["curve"]["cumulative_sinks"][1] = json!([]);
        assert!(validate_refinement_pair(&p, 8).is_err());
    }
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
