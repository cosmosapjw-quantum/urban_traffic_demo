use metroflow_control::qim_converge;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn c03_day_summary_compare_and_link_volumes_match_python_exactly() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tmp = std::env::temp_dir().join(format!("mf_c03_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // 1. qim-day-summary parity against morph_day_summary.py (including unfinished/NaN gridlock trip!)
    let receipt = json!({
        "run_spec": "kinematic-wave",
        "manifest_sha256": "a".repeat(64),
        "state_digests": [{"time_s": 1800.0, "sha256": "b".repeat(64)}],
        "step_s": 1.25,
        "wall_s": 1.5,
        "peak_rss_bytes": 1000000u64,
        "calendar_legs": 10,
        "unique_paths": 5,
        "persons": {"requested": [4, 0, 0, 0]},
        "vehicles": {"offered": [4, 0, 0]},
        "max_atoms_on_road": 3,
        "route_choice": {"counters": {"car_departures_seen": 4}},
        "hourly": [{"hour": 0, "admissions": 4, "sinks": 3, "transfers": 6, "max_atoms_on_road": 3, "max_pending": 0, "extra": 99}],
        "multimodal": {"by_mode": {"transit": {"requested": 10, "completed": 8, "unreachable": 2, "door_to_door_s": {"mean": 100.0}, "persons_denied_at_least_once": 1, "rides_per_completed_trip": {"mean": 1.2}, "realized_minus_planned_arrival_s": {"mean": 5.0}}}},
        "product": {"bus": {"runs": 10}},
        "freight": {"consignments": 2, "consignments_delivered": 2, "other": 1},
        "road_totals": [4.0, 3.0],
        "road_ledger_by_class": [[4.0]],
        "car_travel_time_s": {"mean": 120.0},
        "series_per_minute": [[60, 1, 0, 0, 0, 1, 1]],
        "calendar_totals_fluid": [4.0, 0.0, 0.0],
        "cell_entered_end": [12.0, 5.0]
    });
    let regime = json!({"verdict": "free_flow"});
    let trips_csv = "\
id,leg,mode,orig_tag,final_tag,dep_switch,enroute_switches,release,offered,entered,exit,complete,final_free_s
0,10,0,1,1,0,0,10.0,15.0,15.0,135.0,140.0,100.0
1,11,0,2,3,1,0,20.0,25.0,300.0,625.0,630.0,200.0
2,12,0,4,5,0,2,50.0,60.0,60.0,960.0,970.0,300.0
3,13,0,6,6,0,0,100.0,120.0,120.0,nan,nan,150.0
4,14,1,7,7,0,0,10.0,10.0,10.0,50.0,55.0,40.0
";
    let rec_p = tmp.join("dense.json");
    let reg_p = tmp.join("regime.json");
    let csv_p = tmp.join("dense.trips.csv");
    let rust_sum = tmp.join("rust_sum.json");
    let py_sum = tmp.join("py_sum.json");
    std::fs::write(&rec_p, serde_json::to_vec(&receipt).unwrap()).unwrap();
    std::fs::write(&reg_p, serde_json::to_vec(&regime).unwrap()).unwrap();
    std::fs::write(&csv_p, trips_csv).unwrap();

    qim_converge::qim_day_summary(&[
        rec_p.display().to_string(),
        csv_p.display().to_string(),
        reg_p.display().to_string(),
        rust_sum.display().to_string(),
    ])
    .unwrap();
    let py_out = Command::new("python3")
        .args([
            root.join("tools/research/morph_day_summary.py").to_str().unwrap(),
            rec_p.to_str().unwrap(),
            csv_p.to_str().unwrap(),
            reg_p.to_str().unwrap(),
            py_sum.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(py_out.status.success(), "{}", String::from_utf8_lossy(&py_out.stderr));
    let rs: serde_json::Value = serde_json::from_slice(&std::fs::read(&rust_sum).unwrap()).unwrap();
    let ps: serde_json::Value = serde_json::from_slice(&std::fs::read(&py_sum).unwrap()).unwrap();
    assert_eq!(rs["cars_entering_per_5_min"], ps["cars_entering_per_5_min"]);
    assert_eq!(rs["cars_leaving_per_5_min"], ps["cars_leaving_per_5_min"]);
    assert_eq!(rs["cars_on_road_at_5_min_ends"], ps["cars_on_road_at_5_min_ends"]);
    assert_eq!(rs["car_trips"]["road_time_histogram_30s"], ps["car_trips"]["road_time_histogram_30s"]);
    assert_eq!(rs["car_trips"]["count"], ps["car_trips"]["count"]);
    assert_eq!(rs["car_trips"]["unfinished"], ps["car_trips"]["unfinished"]);
    assert_eq!(rs["car_trips"]["switched_at_departure"], ps["car_trips"]["switched_at_departure"]);
    assert_eq!(rs["car_trips"]["switched_en_route"], ps["car_trips"]["switched_en_route"]);
    for k in ["road_offer_to_exit_s", "release_to_completion_s", "delay_over_free_s", "road_time_over_free_time"] {
        for stat in ["mean", "p50", "p90", "p95", "p99", "max"] {
            let a = rs["car_trips"][k][stat].as_f64().unwrap();
            let b = ps["car_trips"][k][stat].as_f64().unwrap();
            assert!((a - b).abs() < 1e-12, "mismatch {k}.{stat}: {a} vs {b}");
        }
    }

    // 2. qim-realization-compare: differs ONLY in index columns (`leg`, `orig_tag`, `final_tag`) -> identical!
    let real_csv = trips_csv.replace(",10,0,1,1,", ",0,0,99,99,");
    std::fs::write(tmp.join("real.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();
    std::fs::write(tmp.join("real.trips.csv"), &real_csv).unwrap();
    let (cmp_doc, ok) = qim_converge::qim_realization_compare(&[
        tmp.join("dense").display().to_string(),
        tmp.join("real").display().to_string(),
    ])
    .unwrap();
    assert!(ok && cmp_doc["trips_identical"] == true && cmp_doc["receipts_identical_on_compared_sections"] == true);

    // 3. qim-link-volumes parity against qim_link_volumes.py
    let city = json!({
        "roadmap": {
            "nodes": [{"id": "A", "xyz": [1.24, 2.36, 0.0]}, {"id": "B", "xyz": [10.0, 20.0, 0.0]}],
            "sections": [{"id": "s0", "start": "A", "end": "B", "hierarchy": "arterial", "facility": "surface"}]
        }
    });
    let man = json!({
        "static": {
            "link_ids": ["s0|0", "s0|1"],
            "route_arcs": [["s0|0", "A", "B"], ["s0|1", "B", "A"]]
        }
    });
    let city_p = tmp.join("city.json");
    let man_p = tmp.join("man.json");
    let rust_vol = tmp.join("rust_vol.csv");
    let py_vol = tmp.join("py_vol.csv");
    std::fs::write(&city_p, serde_json::to_vec(&city).unwrap()).unwrap();
    std::fs::write(&man_p, serde_json::to_vec(&man).unwrap()).unwrap();
    let vres = qim_converge::qim_link_volumes(&[
        city_p.display().to_string(),
        man_p.display().to_string(),
        rec_p.display().to_string(),
        rust_vol.display().to_string(),
    ])
    .unwrap();
    assert_eq!(vres["links"], 2);
    assert_eq!(vres["total_entries"], 17.0);
    let py_vout = Command::new("python3")
        .args([
            root.join("tools/research/qim_link_volumes.py").to_str().unwrap(),
            city_p.to_str().unwrap(),
            man_p.to_str().unwrap(),
            rec_p.to_str().unwrap(),
            py_vol.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(py_vout.status.success(), "{}", String::from_utf8_lossy(&py_vout.stderr));
    let rv_lines: Vec<String> = std::fs::read_to_string(&rust_vol).unwrap().lines().map(str::to_owned).collect();
    let pv_lines: Vec<String> = std::fs::read_to_string(&py_vol).unwrap().lines().map(str::to_owned).collect();
    assert_eq!(rv_lines.len(), pv_lines.len());
    assert_eq!(rv_lines[0], pv_lines[0]);
    // Verify identical link metadata & coordinates (numeric last column 12 vs 12.0 compared numerically)
    for (a, b) in rv_lines[1..].iter().zip(pv_lines[1..].iter()) {
        let ca: Vec<&str> = a.split(',').collect();
        let cb: Vec<&str> = b.split(',').collect();
        assert_eq!(ca[..8], cb[..8]);
        assert!((ca[8].parse::<f64>().unwrap() - cb[8].parse::<f64>().unwrap()).abs() < 1e-12);
    }

    let _ = std::fs::remove_dir_all(&tmp);
}
