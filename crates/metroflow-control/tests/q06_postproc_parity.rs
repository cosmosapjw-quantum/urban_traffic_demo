use metroflow_control::qim_converge;
use serde_json::json;

#[test]
fn c03_day_summary_and_link_volumes_use_independent_fixtures() {
    let tmp = std::env::temp_dir().join(format!("mf_c03_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // 1. Independent day summary (including unfinished/NaN gridlock trip!)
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
    // Hand-derived from the four outward rows. The fourth is still on the road.
    let rs: serde_json::Value = serde_json::from_slice(&std::fs::read(&rust_sum).unwrap()).unwrap();
    assert_eq!(rs["cars_entering_per_5_min"], json!([3, 1, 0, 0, 0, 0]));
    assert_eq!(rs["cars_leaving_per_5_min"], json!([1, 0, 1, 1, 0, 0]));
    assert_eq!(rs["cars_on_road_at_5_min_ends"], json!([2, 3, 2, 1, 1, 1]));
    let trips = &rs["car_trips"];
    let mut bins = vec![0; 121];
    for i in [4, 20, 30] {
        bins[i] = 1;
    }
    assert_eq!(trips["road_time_histogram_30s"], json!(bins));
    assert_eq!(trips["count"], 4);
    assert_eq!(trips["unfinished"], 1);
    // The historical ledger uses any scheduled door arrival following a
    // physical road exit. Also distinguish observed completion by H.
    let h_csv = tmp.join("horizon.csv");
    let h_sum = tmp.join("horizon.json");
    let shifted = trips_csv
        .replace(",140.0,", ",1800.0,")
        .replace(",970.0,", ",1800.5,");
    std::fs::write(&h_csv, shifted).unwrap();
    qim_converge::qim_day_summary(&[
        rec_p.display().to_string(),
        h_csv.display().to_string(),
        reg_p.display().to_string(),
        h_sum.display().to_string(),
    ])
    .unwrap();
    let shifted: serde_json::Value =
        serde_json::from_slice(&std::fs::read(h_sum).unwrap()).unwrap();
    assert_eq!(shifted["car_trips"]["unfinished"], 1);
    assert_eq!(shifted["car_trips"]["scheduled_after_horizon"], 1);
    assert_eq!(shifted["car_trips"]["unfinished_at_horizon"], 2);
    assert_eq!(
        shifted["cars_on_road_at_5_min_ends"],
        rs["cars_on_road_at_5_min_ends"]
    );
    assert_eq!(trips["switched_at_departure"], 1);
    assert_eq!(trips["switched_en_route"], 1);
    // For exactly three ordered observations, the upper quantiles are
    // convex combinations of the second and third values.
    for (name, [a, b, c]) in [
        ("road_offer_to_exit_s", [120., 600., 900.]),
        ("release_to_completion_s", [130., 610., 920.]),
        ("delay_over_free_s", [20., 400., 600.]),
        ("road_time_over_free_time", [1.2, 3., 3.]),
    ] {
        let observed = &trips[name];
        assert_eq!(observed["n"], 3);
        for (stat, expected) in [
            ("mean", (a + b + c) / 3.),
            ("p50", b),
            ("p90", (b + 4. * c) / 5.),
            ("p95", (b + 9. * c) / 10.),
            ("p99", (b + 49. * c) / 50.),
            ("max", c),
        ] {
            let actual = observed[stat].as_f64().unwrap();
            assert!(
                (actual - expected).abs() < 1e-12,
                "{name}.{stat}: {actual} vs {expected}"
            );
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
    assert!(
        ok && cmp_doc["trips_identical"] == true
            && cmp_doc["receipts_identical_on_compared_sections"] == true
    );
    // Changing a physical field must fail the same comparison.
    std::fs::write(
        tmp.join("real.trips.csv"),
        real_csv.replace("135.0", "136.0"),
    )
    .unwrap();
    let (changed, ok) = qim_converge::qim_realization_compare(&[
        tmp.join("dense").display().to_string(),
        tmp.join("real").display().to_string(),
    ])
    .unwrap();
    assert!(!ok);
    assert_eq!(
        changed["vehicle_trips"]["rows_differing_by_column"],
        json!({"exit":1})
    );
    assert_eq!(
        changed["vehicle_trips"]["largest_absolute_difference"]["exit"],
        1.
    );

    // 3. Directed link volumes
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
    let content = std::fs::read_to_string(&rust_vol).unwrap();
    assert_eq!(
        content.lines().collect::<Vec<_>>(),
        [
            "link,section,hierarchy,facility,x0,y0,x1,y1,entered_per_day",
            "s0|0,s0,arterial,surface,1.2,2.4,10.0,20.0,12",
            "s0|1,s0,arterial,surface,10.0,20.0,1.2,2.4,5",
        ]
    );
    // Exact halfway ties must round to even. The section name requires
    // both CSV quoting and escaping, regardless of the numeric columns.
    let mut exotic = city.clone();
    exotic["roadmap"]["nodes"][0]["xyz"] = json!([1.25, -1.25, 0.0]);
    exotic["roadmap"]["sections"][0]["id"] = json!("s,\"quoted\"");
    std::fs::write(&city_p, serde_json::to_vec(&exotic).unwrap()).unwrap();
    qim_converge::qim_link_volumes(&[
        city_p.display().to_string(),
        man_p.display().to_string(),
        rec_p.display().to_string(),
        rust_vol.display().to_string(),
    ])
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(&rust_vol)
            .unwrap()
            .lines()
            .nth(1)
            .unwrap(),
        r#"s0|0,"s,""quoted""",arterial,surface,1.2,-1.2,10.0,20.0,12"#
    );
    let _ = std::fs::remove_dir_all(tmp);
}
