use metroflow_control::read_json;
use serde_json::Value;
use std::{fs, path::PathBuf};

fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("results/q08_dag_closeout_20261213")
}

#[test]
fn q08_validate_proof_shape_artifacts_match_governance_and_invariants() {
    let dir = out_dir();
    let m15: Value = read_json(&dir.join("VALIDATE/matrix15.json")).expect("matrix15.json");
    let reg: Value = read_json(&dir.join("VALIDATE/regimes.json")).expect("regimes.json");
    let pr: Value = read_json(&dir.join("PROOF/property_results.json")).expect("property_results.json");
    let ce: Value = read_json(&dir.join("PROOF/counterexamples.json")).expect("counterexamples.json");
    let pmd = fs::read_to_string(dir.join("PROOF/proof_scope.md")).expect("proof_scope.md");
    let folds: Value = read_json(&dir.join("SHAPE/folds.json")).expect("folds.json");
    let smd = fs::read_to_string(dir.join("SHAPE/shape_decision.md")).expect("shape_decision.md");

    for txt in [
        m15.to_string(),
        reg.to_string(),
        pr.to_string(),
        ce.to_string(),
        pmd.clone(),
        folds.to_string(),
        smd.clone(),
    ] {
        assert!(!txt.contains("/home/"), "leaked /home/ in Stage 3 artifact");
    }

    // VALIDATE assertions
    assert_eq!(m15["governance_status"], "BLOCKED_ON_UGD_2");
    assert_eq!(m15["plan_json_mutated"], false);
    assert_eq!(m15["matrix_pairs_total"], 15);
    assert_eq!(m15["matrix_pairs_passed"], 13);
    assert_eq!(m15["matrix_pairs_failed"], 2);
    assert_eq!(m15["matrix_pass"], false);
    assert_eq!(m15["physical_invariant_totals"]["fifo_violations"], 0);
    assert_eq!(m15["physical_invariant_totals"]["negative_occupancy_cells"], 0);
    assert_eq!(m15["physical_invariant_totals"]["conservation_violations"], 0);
    assert_eq!(m15["grid3_full_day_s65_197"]["refinement_1.25_vs_0.625_passed"], true);
    assert_eq!(m15["grid3_full_day_s65_197"]["refinement_0.625_vs_0.3125_passed"], true);
    assert_eq!(reg["wardrop_unilateral_regret_status"], "UNIDENTIFIED");
    assert_eq!(reg["bridge_closure_b833_13394_observations"]["both_clockwise_hysteresis"], true);
    let art = &reg["arterial_closure_s65_197_regimes"];
    assert_eq!(art["adaptive_cost_reduction_supported"], false);
    assert!(art["fixed_anchors_outward_mean_s"].as_f64().unwrap() > 7000.0);
    assert!(art["adaptive_enroute_off_outward_mean_s"].as_f64().unwrap() > 30000.0);
    assert!(art["adaptive_enroute_on_outward_mean_s"].as_f64().unwrap() > 45000.0);
    assert_eq!(art["causal_outer_step_lock_detected_in_LOCK"]["control_locked_end"], 11348);
    assert_eq!(
        art["causal_outer_step_lock_detected_in_LOCK"]["cycle_classification"],
        "permanent_storage_deadlock_under_fixed_route"
    );

    // PROOF assertions
    assert_eq!(pr["cluster_count"], 11);
    assert_eq!(pr["trials_per_cluster"], 1200);
    assert_eq!(pr["total_trials"], 13200);
    assert_eq!(pr["total_failures"], 0);
    assert_eq!(pr["all_property_clusters_passed"], true);
    assert_eq!(pr["mechanized_formal_theorems_verified"], 0);
    assert_eq!(pr["mechanized_formal_theorems_required"], 5);
    assert_eq!(ce["counterexamples"].as_array().unwrap().len(), 5);
    assert!(pmd.contains("UNVERIFIED_FORMAL_PROOF"));

    // SHAPE assertions
    assert_eq!(folds["governance_status"], "BLOCKED_ON_UGD_1");
    assert_eq!(folds["rule8_generator_invariance"]["generators_mutated"], false);
    assert_eq!(folds["loto_coverage"]["towns"], 109);
    assert_eq!(folds["loto_coverage"]["total_city_evaluations"], 218);
    assert_eq!(folds["summary_gaps"]["gridiron_elongation_pass"], false);
    assert_eq!(folds["summary_gaps"]["density_gap_pass"], false);
    assert!(smd.contains("BLOCKED_ON_UGD_1"));
}
