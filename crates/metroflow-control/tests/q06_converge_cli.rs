use metroflow_control::qim_converge;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn c01_census_reports_python_targets_and_baseline_receipt() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tmp = std::env::temp_dir().join(format!("mf_c01_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let fake_receipt = tmp.join("day.json");
    let out_json = tmp.join("census.json");
    std::fs::write(
        &fake_receipt,
        serde_json::to_vec(&json!({
            "schema": "metroflow_qim_receipt_v1",
            "time_s": 86400.0,
            "step_s": 1.25,
            "wall_s": 46.429,
            "peak_rss_bytes": 164343808u64,
            "calendar_legs": 95081u64,
            "unique_paths": 36180u64,
            "timing_s": {"original_registry_build": 8.016, "simulation": 37.548},
            "original_identity": "native-whole-v1:test",
            "model_identity": "qim-engine-v2",
            "state_digests": [{"time_s": 86400.0, "state_bytes": 100, "sha256": "0".repeat(64)}],
            "route_choice": {"counters": {"car_departures_seen": 10}},
            "persons": {"requested": [1, 0, 0, 0]},
            "vehicles": {"offered": [1, 0, 0]},
            "multimodal": {"by_mode": {"transit": {"unreachable": 2440, "unreachable_reasons": {"no_stop_within_access": 1220}, "stranded": 867}}}
        }))
        .unwrap(),
    )
    .unwrap();

    let args = vec![
        "census".to_owned(),
        "--root".to_owned(),
        root.display().to_string(),
        "--baseline".to_owned(),
        format!("toy={}", fake_receipt.display()),
        "--out".to_owned(),
        out_json.display().to_string(),
    ];
    let doc = qim_converge::command(&args).unwrap();
    assert_eq!(doc["schema"], "metroflow_q06_converge_census_v1");
    assert_eq!(doc["python_runtime_dependency"], "none");
    let targets = doc["python_compute_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 10);
    assert!(targets.iter().all(|t| t["present"] == true));
    assert_eq!(doc["baselines"]["toy"]["transit_unreachable"], 2440);
    assert!(out_json.is_file());
    let _ = std::fs::remove_dir_all(&tmp);
}
