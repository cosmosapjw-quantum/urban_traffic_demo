use metroflow_control::qim_zones;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn c04_zones_and_city_layer_match_python_frontend_exactly() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tmp = std::env::temp_dir().join(format!("mf_c04_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // Two blocks joined across a local street (n1-n4) + a third block separated by an arterial (n2-n5)
    let city = json!({
        "schema": "metroflow_city_v1",
        "identity": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "roadmap": {
            "style": "fabric:compact",
            "nodes": [
                {"id": "n0", "xyz": [0.0, 0.0, 0.0]},
                {"id": "n1", "xyz": [100.0, 0.0, 0.0]},
                {"id": "n2", "xyz": [200.0, 0.0, 0.0]},
                {"id": "n3", "xyz": [300.0, 0.0, 0.0]},
                {"id": "n4", "xyz": [0.0, 100.0, 0.0]},
                {"id": "n5", "xyz": [100.0, 100.0, 0.0]},
                {"id": "n6", "xyz": [200.0, 100.0, 0.0]},
                {"id": "n7", "xyz": [300.0, 100.0, 0.0]}
            ],
            "sections": [
                {"id": "s01", "start": "n0", "end": "n1", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[0.0,0.0,0.0],[100.0,0.0,0.0]]},
                {"id": "s12", "start": "n1", "end": "n2", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[100.0,0.0,0.0],[200.0,0.0,0.0]]},
                {"id": "s23", "start": "n2", "end": "n3", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[200.0,0.0,0.0],[300.0,0.0,0.0]]},
                {"id": "s45", "start": "n4", "end": "n5", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[0.0,100.0,0.0],[100.0,100.0,0.0]]},
                {"id": "s56", "start": "n5", "end": "n6", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[100.0,100.0,0.0],[200.0,100.0,0.0]]},
                {"id": "s67", "start": "n6", "end": "n7", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[200.0,100.0,0.0],[300.0,100.0,0.0]]},
                {"id": "s04", "start": "n0", "end": "n4", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[0.0,0.0,0.0],[0.0,100.0,0.0]]},
                {"id": "s15", "start": "n1", "end": "n5", "hierarchy": "local", "facility": "surface", "length_m": 100.0, "points": [[100.0,0.0,0.0],[100.0,100.0,0.0]]},
                {"id": "s26", "start": "n2", "end": "n6", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[200.0,0.0,0.0],[200.0,100.0,0.0]]},
                {"id": "s37", "start": "n3", "end": "n7", "hierarchy": "arterial", "facility": "surface", "length_m": 100.0, "points": [[300.0,0.0,0.0],[300.0,100.0,0.0]]}
            ]
        },
        "blocks": [
            {"id": "b0", "boundary": ["n0","n1","n5","n4"], "xy": [50.0, 50.0], "area_m2": 10000.0, "use": "residential", "residents": 120, "jobs": 0},
            {"id": "b1", "boundary": ["n1","n2","n6","n5"], "xy": [150.0, 50.0], "area_m2": 10000.0, "use": "mixed", "residents": 80, "jobs": 60},
            {"id": "b2", "boundary": ["n2","n3","n7","n6"], "xy": [250.0, 50.0], "area_m2": 10000.0, "use": "commercial", "residents": 0, "jobs": 150}
        ]
    });
    let receipt = json!({
        "schema": "metroflow_fabric_city_receipt_v1",
        "identity": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "zones": [
            {"id": 0, "class": "residential", "band": 0, "donor_town": "kr_seoul", "ring": [[-10.0,-10.0],[210.0,-10.0],[210.0,110.0],[-10.0,110.0]]},
            {"id": 1, "class": "commercial", "band": 1, "donor_town": "es_madrid", "ring": [[205.0,-10.0],[310.0,-10.0],[310.0,110.0],[205.0,110.0]]}
        ]
    });
    let city_p = tmp.join("city.json");
    let rec_p = tmp.join("rec.json");
    std::fs::write(&city_p, serde_json::to_vec(&city).unwrap()).unwrap();
    std::fs::write(&rec_p, serde_json::to_vec(&receipt).unwrap()).unwrap();

    let rust_zones = serde_json::Value::Array(qim_zones::city_zones_value(&city, Some(&receipt)).unwrap());
    let py_code = format!(
        "import json, sys; sys.path.insert(0, {:?}); from metroflow_frontend.zones import city_zones; print(json.dumps(city_zones(json.load(open({:?})), json.load(open({:?})))))",
        root.join("frontend/src").to_str().unwrap(),
        city_p.to_str().unwrap(),
        rec_p.to_str().unwrap()
    );
    let py_out = Command::new("python3").args(["-c", &py_code]).output().unwrap();
    assert!(py_out.status.success(), "{}", String::from_utf8_lossy(&py_out.stderr));
    let py_zones: serde_json::Value = serde_json::from_slice(&py_out.stdout).unwrap();
    assert_eq!(rust_zones, py_zones);

    // Also verify pre-projected city_layer has expected blocks & segments with inverted Y
    let layer = qim_zones::city_layer_value(&city, Some(&receipt)).unwrap();
    assert_eq!(layer["blocks"].as_array().unwrap().len(), 3);
    assert_eq!(layer["zones"].as_array().unwrap().len(), 2);
    assert_eq!(layer["zones"][0]["label_xy"], json!([100.0, -50.0]));

    let _ = std::fs::remove_dir_all(&tmp);
}
