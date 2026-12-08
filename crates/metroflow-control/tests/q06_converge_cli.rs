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

#[test]
fn c09_diagnose_mm_partitions_bridge_barrier_and_far_doors() {
    let tmp = std::env::temp_dir().join(format!("mf_c09_diag_mm_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let city_p = tmp.join("city.json");
    let mm_p = tmp.join("mm.json");
    let out_p = tmp.join("diag.json");

    // Nodes: n0 (stop) --200s-- n1 (door near) --bridge 140m (100s)-- n2 (door across river) --1500s-- n3 (door far)
    std::fs::write(
        &city_p,
        serde_json::to_vec(&json!({
            "roadmap": {
                "sections": [
                    {"id": "s0", "start": "n0", "end": "n1", "facility": "surface", "hierarchy": "local", "length_m": 280.0, "max_grade": 0.0},
                    {"id": "sb", "start": "n1", "end": "n2", "facility": "bridge", "hierarchy": "arterial", "length_m": 140.0, "max_grade": 0.0},
                    {"id": "s2", "start": "n2", "end": "n3", "facility": "surface", "hierarchy": "local", "length_m": 2100.0, "max_grade": 0.0}
                ]
            }
        }))
        .unwrap(),
    )
    .unwrap();
    // Active walk excludes the bridge edge (bridge_urban = false).
    // Walk tuples are `[u, v, length_m, walk_time_s]` where length_m != walk_time_s
    // (regression check against treating length_m as seconds).
    std::fs::write(
        &mm_p,
        serde_json::to_vec(&json!({
            "nodes": ["n0", "n1", "n2", "n3"],
            "walk": [
                [0, 1, 1120.0, 800.0],
                [2, 3, 2100.0, 1500.0]
            ],
            "doors": [["b0", 0], ["b1", 1], ["b2", 2], ["b3", 3]],
            "rules": {"access_walk_max_s": 900.0, "walk_mps": 1.4, "walk_grade_k": 3.0, "bridge_urban": false},
            "service": {"lines": [{"id": "l0", "stops": [0]}]}
        }))
        .unwrap(),
    )
    .unwrap();
    let man_p = tmp.join("manifest.json");
    std::fs::write(
        &man_p,
        serde_json::to_vec(&json!({
            "static": {
                "activities": [
                    ["\"h0\"", "b0", "n0"],
                    ["\"h2\"", "b2", "n2"],
                    ["\"w1\"", "b1", "n1"],
                    ["\"w3\"", "b3", "n3"]
                ]
            },
            "calendar": {
                "labels": ["null", "\"h0\"", "\"h2\"", "\"w1\"", "\"w3\"", "\"work\"", "\"bus\"", "\"interzonal\"", "\"intrazonal\"", "\"external\""],
                "constants": [0, 0, 7, 8, 9],
                "config": [100.0, 0.0, 0.0, 0.0, 1.0],
                "homes": [[1, 60.0, 0], [2, 40.0, 0]],
                "targets": [[5, 0, 0, 100.0, 100.0, false, [[3, 50.0], [4, 50.0]]]],
                "modes": [[6, 6, 1.0, 25.0, false]],
                "laws": []
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let args = vec![
        "diagnose-mm".to_owned(),
        city_p.display().to_string(),
        mm_p.display().to_string(),
        "--manifest".to_owned(),
        man_p.display().to_string(),
        "--out".to_owned(),
        out_p.display().to_string(),
    ];
    let doc = qim_converge::command(&args).unwrap();
    // n1 is 800s <= 900s (would falsely exceed 900s if length_m=1120 were read as seconds!).
    // n2 is 800s + 100s = 900s <= 900s with urban bridge (bridge_walk_barrier = 1).
    assert_eq!(doc["doors_total"], 4);
    assert_eq!(doc["doors_within_access_max"], 2);
    assert_eq!(doc["doors_bridge_walk_barrier"], 1);
    assert_eq!(doc["doors_beyond_access_max_even_with_urban_bridges"], 1);
    // Outward trips: h0->w1 (30, ok), h0->w3 (30, dest unreach), h2->w1 (20, orig unreach), h2->w3 (20, both unreach)
    let attr = &doc["manifest_bus_attribution"];
    assert_eq!(attr["bus_outward_requested"], 100);
    assert_eq!(attr["bus_outward_origin_unreach_only"], 20);
    assert_eq!(attr["bus_outward_dest_unreach_only"], 30);
    assert_eq!(attr["bus_outward_both_unreach"], 20);
    assert_eq!(attr["bus_outward_no_stop_within_access"], 70);
    assert_eq!(attr["bus_total_no_stop_unreachable"], 140);
    assert!(out_p.is_file());

    // Regression test for `calendar.destination_choice` (`ChoiceRow = (home, purpose, [(dest, weight)])`):
    // Shift h0's work trips from 50/50 (w1/w3) to 80/20 (preserving stock sum 100.0):
    // h0->w1 becomes 48 (reachable), h0->w3 becomes 12 (dest unreach); h2 stays 20/20.
    let man_dc = tmp.join("manifest_dc.json");
    let out_dc = tmp.join("diag_dc.json");
    std::fs::write(
        &man_dc,
        serde_json::to_vec(&json!({
            "static": {
                "activities": [
                    ["\"h0\"", "b0", "n0"],
                    ["\"h2\"", "b2", "n2"],
                    ["\"w1\"", "b1", "n1"],
                    ["\"w3\"", "b3", "n3"]
                ]
            },
            "calendar": {
                "labels": ["null", "\"h0\"", "\"h2\"", "\"w1\"", "\"w3\"", "\"work\"", "\"bus\"", "\"interzonal\"", "\"intrazonal\"", "\"external\""],
                "constants": [0, 0, 7, 8, 9],
                "config": [100.0, 0.0, 0.0, 0.0, 1.0],
                "homes": [[1, 60.0, 0], [2, 40.0, 0]],
                "targets": [[5, 0, 0, 100.0, 100.0, false, [[3, 50.0], [4, 50.0]]]],
                "modes": [[6, 6, 1.0, 25.0, false]],
                "laws": [],
                "destination_choice": [[1, 5, [[3, 80.0], [4, 20.0]]]]
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let doc_dc = qim_converge::command(&[
        "diagnose-mm".to_owned(),
        city_p.display().to_string(),
        mm_p.display().to_string(),
        "--manifest".to_owned(),
        man_dc.display().to_string(),
        "--out".to_owned(),
        out_dc.display().to_string(),
    ])
    .unwrap();
    let attr_dc = &doc_dc["manifest_bus_attribution"];
    assert_eq!(attr_dc["bus_outward_requested"], 100);
    assert_eq!(attr_dc["bus_outward_origin_unreach_only"], 20);
    assert_eq!(attr_dc["bus_outward_dest_unreach_only"], 12);
    assert_eq!(attr_dc["bus_outward_both_unreach"], 20);
    assert_eq!(attr_dc["bus_outward_no_stop_within_access"], 52);
    assert_eq!(attr_dc["bus_total_no_stop_unreachable"], 104);
    let _ = std::fs::remove_dir_all(&tmp);
}
