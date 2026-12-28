use metroflow_control::{file_sha, read_json};
use serde_json::Value;
use std::{fs, path::PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn out_dir() -> PathBuf {
    repo_root().join("results/q08_dag_closeout_20261213")
}

#[test]
fn q08_archive_and_port_invariants_and_redaction_hold() {
    let root = out_dir();
    let log = fs::read_to_string(root.join("ARCHIVE/validation.log")).expect("validation.log");
    assert!(!log.contains("/home/"), "leaked /home/ in ARCHIVE/validation.log");
    assert!(log.contains("exit_code=0"));
    assert!(log.contains("exit_code=2"));

    let missing: Value =
        read_json(&root.join("ARCHIVE/missing_inputs.json")).expect("missing_inputs.json");
    assert!(!missing.to_string().contains("/home/"));
    assert_eq!(missing["governance_status"], "BLOCKED_ON_UGD_3");
    assert_eq!(missing["plan_authority"]["acceptance_status"], "FAILED");
    assert_eq!(missing["plan_authority"]["release_accepted"], false);
    assert_eq!(missing["plan_authority"]["plan_promoted"], false);
    assert_eq!(missing["repo_internal_validation"]["exit_code"], 0);
    assert_eq!(missing["full_external_validation"]["exit_code"], 2);
    assert_eq!(missing["consumed_inventory_audit"]["raw_payload_bytes_verified"], false);
    assert_eq!(missing["consumed_inventory_audit"]["total"]["paths_required"], 3636);
    assert_eq!(missing["consumed_inventory_audit"]["total"]["paths_unlisted"], 1671);
    assert_eq!(missing["consumed_inventory_audit"]["total"]["unique_required"], 3059);
    assert_eq!(missing["consumed_inventory_audit"]["total"]["unique_unlisted"], 1410);

    let inv: Value =
        read_json(&root.join("PORT/backend_inventory.json")).expect("backend_inventory.json");
    assert!(!inv.to_string().contains("/home/"));
    assert_eq!(inv["frontend_python_boundary"]["banned_scientific_imports_found"], 0);
    assert_eq!(inv["external_corpus_verification"]["result"]["status"], "VERIFIED");
    assert_eq!(inv["external_corpus_verification"]["result"]["files_verified"], 294);
    assert_eq!(inv["local_osm_window_schema_audit"]["raw_geometry_committed"], false);

    let fold: Value = read_json(&root.join("PORT/fold_parity.json")).expect("fold_parity.json");
    assert!(!fold.to_string().contains("/home/"));
    assert_eq!(fold["status"], "VERIFIED");
    assert_eq!(fold["pinned_subset_check"]["pinned_towns_verified"], 20);
    assert_eq!(fold["pinned_subset_check"]["held_out_calibration_exclusions_verified"], 4);
    assert_eq!(fold["pinned_subset_check"]["workers_1_vs_4_vs_reuse_semantic_equal"], true);
    assert_eq!(fold["fail_closed_rejections"]["duplicate_seed_rejected"], true);
    assert_eq!(fold["fail_closed_rejections"]["unknown_family_rejected"], true);
    assert_eq!(fold["fail_closed_rejections"]["zero_jobs_rejected"], true);
    assert_eq!(fold["fail_closed_rejections"]["duplicate_town_key_rejected"], true);
    assert_eq!(fold["full_109_town_loto_audit"]["external_109_town_data_available"], true);
    assert_eq!(fold["full_109_town_loto_audit"]["towns_total"], 109);
    assert!(
        fold["full_109_town_loto_audit"]["rust_recomputed_max_spread_median_abs_diff"]
            .as_f64()
            .unwrap()
            <= 1e-12
    );

    // Ensure retained v1.4.0 PLAN bytes remain intact (either in PLAN.json or PLAN_1_4.json under v1.5.0).
    let active_plan = read_json(&repo_root().join("docs/qim/PLAN.json")).unwrap();
    let retained_plan = if matches!(active_plan["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) {
        repo_root().join("artifacts/q09_production_release_20261213/PLAN_1_4.json")
    } else {
        repo_root().join("docs/qim/PLAN.json")
    };
    assert_eq!(
        file_sha(&retained_plan).unwrap(),
        "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c"
    );
}
