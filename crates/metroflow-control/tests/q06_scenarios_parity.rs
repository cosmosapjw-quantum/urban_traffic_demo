use metroflow_control::qim_converge;
use serde_json::json;

fn toy_city_and_manifest() -> (serde_json::Value, serde_json::Value) {
    // 4-way junction J surrounded by N, E, S, W plus two river bridges:
    // b_far (peripheral, 0 flow) and b_main (active, high flow) + a 3-link directed cycle on east bank.
    let city = json!({
        "schema": "metroflow_city_v1",
        "roadmap": {
            "nodes": [
                {"id": "J", "xyz": [0.0, 0.0, 0.0]},
                {"id": "N", "xyz": [0.0, 100.0, 0.0]},
                {"id": "S", "xyz": [0.0, -100.0, 0.0]},
                {"id": "W", "xyz": [-100.0, 0.0, 0.0]},
                {"id": "E", "xyz": [100.0, 0.0, 0.0]},
                {"id": "E2", "xyz": [200.0, 0.0, 0.0]},
                {"id": "E3", "xyz": [150.0, 80.0, 0.0]},
                {"id": "F1", "xyz": [10.0, 5.0, 0.0]},
                {"id": "F2", "xyz": [20.0, 5.0, 0.0]}
            ],
            "sections": [
                {"id": "s_jn", "start": "J", "end": "N", "hierarchy": "arterial", "facility": "surface"},
                {"id": "s_js", "start": "J", "end": "S", "hierarchy": "arterial", "facility": "surface"},
                {"id": "s_jw", "start": "J", "end": "W", "hierarchy": "collector", "facility": "surface"},
                {"id": "b_main", "start": "J", "end": "E", "hierarchy": "arterial", "facility": "bridge"},
                {"id": "b_zero", "start": "F1", "end": "F2", "hierarchy": "local", "facility": "bridge"},
                {"id": "s_e12", "start": "E", "end": "E2", "hierarchy": "collector", "facility": "surface"},
                {"id": "s_e23", "start": "E2", "end": "E3", "hierarchy": "collector", "facility": "surface"},
                {"id": "s_e31", "start": "E3", "end": "E", "hierarchy": "collector", "facility": "surface"}
            ]
        },
        "blocks": [
            {"id": "blk0", "housing_capacity": 100.0, "job_capacity": 50.0, "area_m2": 10000.0, "xy": [15.0, 5.0]}
        ]
    });
    let mut link_ids = Vec::new();
    let mut route_arcs = Vec::new();
    let mut groups = Vec::new();
    for s in city["roadmap"]["sections"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let u = s["start"].as_str().unwrap();
        let v = s["end"].as_str().unwrap();
        for (d, a, b) in [(0, u, v), (1, v, u)] {
            let lid = format!("{id}|{d}");
            link_ids.push(json!(lid));
            route_arcs.push(json!([lid, a, b]));
            groups.push(json!([100.0, 10.0, 1.0, 1.0, 100.0, 1.0]));
        }
    }
    let n = link_ids.len();
    let manifest = json!({
        "schema": "metroflow_native_declaration_v1",
        "calendar": {"city_identity": "toy", "schedule_identity": "sched0"},
        "static": {
            "schema": "native_calendar_static_v1",
            "identity": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "link_ids": link_ids,
            "route_arcs": route_arcs,
            "groups": groups,
            "signals": vec![serde_json::Value::Null; n],
            "windows": []
        }
    });
    (city, manifest)
}

#[test]
fn c02_check_analytic_signals_and_distance_or_flow_ranked_closures() {
    let tmp = std::env::temp_dir().join(format!("mf_c02_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let (city, manifest) = toy_city_and_manifest();
    let city_p = tmp.join("city.json");
    let man_p = tmp.join("manifest.json");
    std::fs::write(&city_p, serde_json::to_vec(&city).unwrap()).unwrap();
    std::fs::write(&man_p, serde_json::to_vec(&manifest).unwrap()).unwrap();

    // 1. Realization changes only the declared calendar field
    let rust_real = tmp.join("rust_real.json");
    let r_res =
        qim_converge::qim_realize(&[man_p.display().to_string(), rust_real.display().to_string()])
            .unwrap();
    assert_eq!(r_res["realization"], "systematic_integer_v1");
    let rust_m: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&rust_real).unwrap()).unwrap();
    let mut expected = manifest.clone();
    expected["calendar"]["realization"] = json!("systematic_integer_v1");
    assert_eq!(rust_m, expected);
    assert!(qim_converge::qim_realize(&[
        man_p.display().to_string(),
        rust_real.display().to_string()
    ])
    .is_err());

    // 2. Signal identity and geometry
    let rust_sig = tmp.join("rust_sig.json");
    let sig_res = qim_converge::qim_scenario(&[
        "signals".into(),
        city_p.display().to_string(),
        man_p.display().to_string(),
        rust_sig.display().to_string(),
    ])
    .unwrap();
    // Legacy identity preimage uses the exact source identity plus
    // :signals+{"rule": "two-phase fixed-time at main junctions", "cycle_s": 60.0, "green_s": 27.5}
    assert_eq!(
        sig_res["new_identity"],
        "7b2ac379510fc7400b257ee6ad0ac735cef1ed71817d1c1c1bed55d33bb61a17"
    );
    assert_eq!(sig_res["signalised_junctions"], 2);
    assert_eq!(sig_res["signalised_links"], 7);
    // J has N/S as its lead axis, E has horizontal as its lead. First
    // SHA-256 octets of their names are 0x6d and 0xa9, on 24 phase slots.
    let mut expected = manifest.clone();
    for (link, offset) in [
        (1, 32.5),
        (3, 32.5),
        (5, 2.5),
        (7, 2.5),
        (6, 2.5),
        (11, 2.5),
        (14, 32.5),
    ] {
        expected["static"]["signals"][link] = json!([60.0, 27.5, offset]);
    }
    expected["static"]["identity"] = sig_res["new_identity"].clone();
    let rm: serde_json::Value = serde_json::from_slice(&std::fs::read(&rust_sig).unwrap()).unwrap();
    assert_eq!(rm, expected);

    // 3. Closure ranking by distance
    let rust_cl = tmp.join("rust_cl.json");
    let cl_res = qim_converge::qim_scenario(&[
        "closure".into(),
        city_p.display().to_string(),
        man_p.display().to_string(),
        rust_cl.display().to_string(),
        "25200".into(),
        "36000".into(),
        "0".into(),
        "0".into(),
    ])
    .unwrap();
    // Legacy identity preimage suffix is :windows+[[8, 25200.0, 36000.0, 0.0], [9, 25200.0, 36000.0, 0.0]]
    assert_eq!(
        cl_res["new_identity"],
        "17ae3cb42c269380935192c32371cee74f0a519987ea7187d1022ce9682c674d"
    );
    let mut expected = manifest.clone();
    expected["static"]["identity"] = cl_res["new_identity"].clone();
    expected["static"]["windows"] = json!([[8, 25200., 36000., 0.], [9, 25200., 36000., 0.]]);
    let closed: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&rust_cl).unwrap()).unwrap();
    assert_eq!(closed, expected);
    assert_eq!(cl_res["bridges"], json!(["b_zero"])); // centroid distance picks zero-flow bridge!

    // 4. R02.3 --flow-receipt picks active b_main and computes east-bank 3-link storage cycle girth (60 cars)
    let flow_rec = tmp.join("flow.json");
    let n = manifest["static"]["link_ids"].as_array().unwrap().len();
    let mut entered = vec![0.0; n];
    // b_main is section index 3 -> links 6, 7
    entered[6] = 4200.0;
    entered[7] = 3800.0;
    std::fs::write(
        &flow_rec,
        serde_json::to_vec(&json!({"cell_entered_end": entered})).unwrap(),
    )
    .unwrap();
    let rust_flow_cl = tmp.join("rust_flow_cl.json");
    let fcl = qim_converge::qim_scenario(&[
        "closure".into(),
        city_p.display().to_string(),
        man_p.display().to_string(),
        rust_flow_cl.display().to_string(),
        "25200".into(),
        "36000".into(),
        "0".into(),
        "0".into(),
        "--flow-receipt".into(),
        flow_rec.display().to_string(),
    ])
    .unwrap();
    assert_eq!(fcl["bridges"], json!(["b_main"]));
    assert_eq!(fcl["chosen_baseline_daily_flows"], json!([8000.0]));
    assert_eq!(fcl["storage_cycle_girth"]["min_cycle_links"], 3);
    assert_eq!(fcl["storage_cycle_girth"]["min_cycle_car_footprints"], 60);

    let _ = std::fs::remove_dir_all(&tmp);
}
