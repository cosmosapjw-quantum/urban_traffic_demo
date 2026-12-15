use metroflow_control::qim_zones;
use serde_json::json;

#[test]
fn c04_zones_and_city_layer_match_independent_grid_geometry() {
    // Two blocks joined across a local street (n1-n5) + a third block separated by an arterial (n2-n6)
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
    // Hand-counted 100 m squares. The west pair share an interior edge,
    // so their boundary has six segments. Equal areas break ties by use name.
    let west = json!({
        "id":"Z1", "blocks":["b0","b1"], "area_m2":20000.0,
        "mix":[["mixed",0.5],["residential",0.5]],
        "residents":200,"jobs":60,"use":"mixed","label_xy":[100.0,50.0],
        "outline":[["n0","n1"],["n0","n4"],["n1","n2"],["n2","n6"],["n4","n5"],["n5","n6"]],
        "district":{"class":"residential","band":"inner","donor_town":"kr_seoul","receipt_zone":0}
    });
    let east = json!({
        "id":"Z2","blocks":["b2"],"area_m2":10000.0,"mix":[["commercial",1.0]],
        "residents":0,"jobs":150,"use":"commercial","label_xy":[250.0,50.0],
        "outline":[["n2","n3"],["n2","n6"],["n3","n7"],["n6","n7"]],
        "district":{"class":"commercial","band":"middle","donor_town":"es_madrid","receipt_zone":1}
    });
    let zones = qim_zones::city_zones_value(&city, Some(&receipt)).unwrap();
    assert_eq!(zones, [west, east]);
    let bare = qim_zones::city_zones_value(&city, None).unwrap();
    assert_eq!(bare.len(), 2);
    assert!(bare.iter().all(|z| z["district"].is_null()));
    for field in ["identity", "schema"] {
        let mut invalid = receipt.clone();
        invalid[field] = json!("other");
        assert!(qim_zones::city_zones_value(&city, Some(&invalid)).is_err());
    }
    let layer = qim_zones::city_layer_value(&city, Some(&receipt)).unwrap();
    assert_eq!(layer["blocks"].as_array().unwrap().len(), 3);
    assert_eq!(layer["zones"].as_array().unwrap().len(), 2);
    assert_eq!(layer["zones"][0]["label_xy"], json!([100.0, -50.0]));
    assert_eq!(layer["zones"][1]["label_xy"], json!([250.0, -50.0]));
}

#[test]
fn zone_summary_counts_placed_residents_and_rejects_bad_ledgers() {
    let mut city = json!({
        "identity":"city",
        "requested_population":205, "unplaced_residents":5,
        "blocks":[
            {"id":"a","boundary":[],"area_m2":1.0,"residents":120},
            {"id":"b","boundary":[],"area_m2":1.0,"residents":80}
        ]
    });
    let summary = qim_zones::city_summary_value(&city, None).unwrap();
    assert_eq!(summary["residents"], 200);
    assert_eq!(
        summary["zones"],
        json!(qim_zones::city_zones_value(&city, None).unwrap())
    );
    assert!(
        qim_zones::city_summary_value(&json!({"identity":"city"}), None).unwrap()["residents"]
            .is_null()
    );
    assert_eq!(
        qim_zones::city_summary_value(&json!({"blocks":[]}), None).unwrap()["residents"],
        0
    );
    assert!(qim_zones::city_summary_value(&json!({"blocks":null}), None).is_err());
    let large = json!({"blocks":[{"boundary":[],"area_m2":1.0,"residents":9007199254740993u64}]});
    let exact = qim_zones::city_summary_value(&large, None).unwrap();
    assert_eq!(exact["residents"], 9007199254740993u64);
    assert_eq!(exact["zones"][0]["residents"], exact["residents"]);
    let other = json!({"schema":qim_zones::FABRIC_RECEIPT,"identity":"other"});
    assert!(qim_zones::city_summary_value(&city, Some(&other)).is_err());
    city["unplaced_residents"] = json!(4);
    assert!(qim_zones::city_summary_value(&city, None).is_err());
    city["unplaced_residents"] = json!(u64::MAX);
    assert!(qim_zones::city_summary_value(&city, None).is_err());
    city.as_object_mut().unwrap().remove("requested_population");
    city.as_object_mut().unwrap().remove("unplaced_residents");
    for x in [json!(-1), json!(1.5), json!(null), json!(u64::MAX)] {
        city["blocks"][0]["residents"] = x;
        assert!(qim_zones::city_summary_value(&city, None).is_err());
    }
}

#[test]
fn zone_cli_rejects_mixed_views() {
    let err =
        qim_zones::command(&["no-city".into(), "--summary".into(), "--layer".into()]).unwrap_err();
    assert!(err.contains("view"));
}
