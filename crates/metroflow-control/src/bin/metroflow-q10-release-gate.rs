//! Q10 v1.5.1 release gate CLI (`metroflow-q10-release-gate`).
//!
//! Strictly separates candidate verification (`CANDIDATE_READY`, `release_accepted == false`)
//! from final release approval verification (`--require-approved`: `APPROVED`, `release_accepted == true`
//! with bound `V01`, `V02`, `V03` receipts and complete `results/q10_release_recovery/SHA256SUMS`).
use metroflow_control::{file_sha, q10_gate, qim_plan, require, Result};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut root = PathBuf::from(".");
    let mut require_approved = false;
    let mut emit_c10: Option<(PathBuf, String)> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("--root requires a directory");
                    std::process::exit(2);
                }
                root = PathBuf::from(&args[i]);
            }
            "--require-approved" => require_approved = true,
            "--emit-c10-receipt" => {
                if i + 2 >= args.len() {
                    eprintln!("--emit-c10-receipt requires OUT_JSON INPUT_COMMIT");
                    std::process::exit(2);
                }
                emit_c10 = Some((PathBuf::from(&args[i + 1]), args[i + 2].clone()));
                i += 2;
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    match run(&root, require_approved, emit_c10) {
        Ok(report) => {
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
        }
        Err(e) => {
            eprintln!("metroflow-q10-release-gate FAILED: {e}");
            std::process::exit(1);
        }
    }
}

fn run(
    root: &PathBuf,
    require_approved: bool,
    emit_c10: Option<(PathBuf, String)>,
) -> Result<serde_json::Value> {
    let plan = q10_gate::read_strict_json(&root.join(qim_plan::AUTHORITY))?;
    require(
        plan["version"] == "1.5.1",
        "metroflow-q10-release-gate requires docs/qim/PLAN.json version 1.5.1",
    )?;
    // Full qim_plan contract check + Q10 strict re-aggregation report.
    let _ = qim_plan::validate(root)?;
    let report = q10_gate::validate_with_mode(root, &plan, require_approved)?;

    if let Some((out_path, input_commit)) = emit_c10 {
        let c09_sha = file_sha(&root.join("results/q10_release_recovery/C09/2/combined.json"))?;
        let plan_sha = file_sha(&root.join(qim_plan::AUTHORITY))?;
        let gate_sha = file_sha(
            &root.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json"),
        )?;
        let receipt = json!({
            "schema": "metroflow.q10.node_receipt.v1",
            "node": "C10",
            "title": "출시 판정기",
            "attempt": 2,
            "status": "VERIFIED",
            "input_commit": input_commit,
            "upstream_receipts": {
                "C09": {
                    "path": "results/q10_release_recovery/C09/2/combined.json",
                    "sha256": c09_sha
                }
            },
            "version_namespace": {
                "active_plan_version": "1.5.1",
                "prior_plan_snapshot": q10_gate::PRIOR_1_5_0_PATH,
                "prior_plan_snapshot_sha256": q10_gate::PRIOR_1_5_0_SHA,
                "active_plan_sha256": plan_sha,
                "release_gate_sha256": gate_sha,
                "candidate_starts_unapproved": plan["release_accepted"] == false
                    && plan["production_release_status"] == "CANDIDATE_READY",
                "cli_validator_binary": "metroflow-q10-release-gate",
                "prior_v1_5_0_reproduction_gate": "crates/metroflow-control/src/q09_gate.rs (byte-intact)",
                "supported_flags": [
                    "default (kinematic-wave;admit=offer;wait_clock=offer;transfers=live)",
                    "cfl=dyadic",
                    "route_spillback=causal",
                    "transit_row=dedicated",
                    "combined (cfl=dyadic + route_spillback=causal + transit_row=dedicated)"
                ]
            },
            "negative_tamper_tests_suite": "crates/metroflow-control/tests/q10_release_gate.rs",
            "negative_tamper_classes_tested": [
                "missing_receipt",
                "duplicate_json_key",
                "foreign_candidate_hash_mismatch",
                "zero_empty_test_count",
                "inherited_q09_approved_without_q10_v02",
                "forced_proven_reduction_on_overlapping_r04_intervals",
                "resealed_920s_timing_csv_with_updated_sha256",
                "host_path_leak_home_or_mnt",
                "require_approved_rejects_candidate_ready",
                "r04_proven_regression_vs_proven_worsening_tamper"
            ],
            "gate_validation_report": report,
            "diff_identifier": "C10-attempt2-hardened-release-gate-and-tamper-tests"
        });
        let text = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())? + "\n";
        require(
            !text.contains(concat!("/", "home/")) && !text.contains(concat!("/", "mnt/")),
            "C10 receipt leaked host path",
        )?;
        if let Some(p) = out_path.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::write(&out_path, text).map_err(|e| e.to_string())?;
    }
    Ok(report)
}
