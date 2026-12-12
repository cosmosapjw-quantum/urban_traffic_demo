#![cfg(feature = "native-cli")]

use _metroflow_rust::{atlas_morph, fabric_eval};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn require_raw_dir() -> PathBuf {
    let raw = std::env::var("METROFLOW_Q06_RAW_DIR").unwrap_or_else(|_| {
        panic!("METROFLOW_Q06_RAW_DIR must be set when running ignored flagship corpus tests")
    });
    let path = PathBuf::from(&raw);
    assert!(
        path.is_dir(),
        "METROFLOW_Q06_RAW_DIR does not exist or is not a directory: {}",
        path.display()
    );
    path
}

fn assert_close(label: &str, a: f64, b: f64, abs_tol: f64, rel_tol: f64) {
    let diff = (a - b).abs();
    let lim = abs_tol.max(rel_tol * a.abs().max(b.abs()));
    assert!(
        diff <= lim,
        "{label}: rust={a} py={b} diff={diff} > lim={lim}"
    );
}

fn assert_vec_close(label: &str, a: &Value, b: &Value, abs_tol: f64, rel_tol: f64) {
    let va = a
        .as_array()
        .unwrap_or_else(|| panic!("{label}: rust not array"));
    let vb = b
        .as_array()
        .unwrap_or_else(|| panic!("{label}: py not array"));
    assert_eq!(
        va.len(),
        vb.len(),
        "{label}: length mismatch {} vs {}",
        va.len(),
        vb.len()
    );
    for (i, (x, y)) in va.iter().zip(vb.iter()).enumerate() {
        assert_close(
            &format!("{label}[{i}]"),
            x.as_f64().unwrap(),
            y.as_f64().unwrap(),
            abs_tol,
            rel_tol,
        );
    }
}

#[test]
fn fabric_city_determinism_and_invariants() {
    let (city, _receipt) = atlas_morph::generate("fabric-compact", "flat", 4000.0, 11, 20_000, 1.0)
        .expect("generate fabric-compact");

    let r1 = fabric_eval::fabric_city(&city).expect("fabric_city run 1");
    let r2 = fabric_eval::fabric_city(&city).expect("fabric_city run 2");
    assert_eq!(r1, r2, "parallel fabric_city must be deterministic");
    assert_eq!(r1["schema"].as_str(), Some("metroflow_street_fabric_v2"));
    assert!(r1["mask"]["km2"].as_f64().unwrap() > 0.5);
    assert!(r1["town"]["blocks"]["n"].as_u64().unwrap() > 10);
    assert_eq!(r1["town"]["blocks"]["face_q"].as_array().unwrap().len(), 20);
    assert_eq!(
        r1["town"]["blocks"]["face_elong_q"]
            .as_array()
            .unwrap()
            .len(),
        20
    );
    assert!(r1["town"]["degree"]["nodes"].as_u64().unwrap() > 20);
    assert!(r1["town"]["segments"]["n"].as_u64().unwrap() > 20);
    assert!(!r1["tiles"].as_array().unwrap().is_empty());
}

#[test]
fn fabric_calibrate_and_validate_self_contained() {
    let tmp = std::env::temp_dir().join(format!("q06_c05_cal_self_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let fab_dir = tmp.join("fab2");
    fs::create_dir_all(&fab_dir).unwrap();

    let synth_lu = serde_json::json!({
        "block_cover_mean": 1.0,
        "mapped_block_area_share": 0.85,
        "unmapped_counted_as": "residential",
        "shares": {"residential": 0.6, "commercial": 0.15, "industrial": 0.1, "civic": 0.05, "open": 0.1},
        "district_dominant_by_band": [
            {"residential": 0.5, "commercial": 0.5},
            {"residential": 0.8, "commercial": 0.2},
            {"residential": 0.9, "open": 0.1}
        ],
        "block_mix_by_district_class": {
            "residential": {"residential": 0.85, "commercial": 0.1, "open": 0.05},
            "commercial": {"commercial": 0.6, "residential": 0.3, "civic": 0.1},
            "open": {"open": 0.7, "residential": 0.3}
        }
    });

    for (key, style, seed) in [
        ("kr_synth1", "fabric-compact", 11u64),
        ("kr_synth2", "fabric-compact", 12u64),
        ("us_synth1", "fabric-gridiron", 11u64),
        ("us_synth2", "fabric-gridiron", 12u64),
    ] {
        let (city, _) = atlas_morph::generate(style, "flat", 4400.0, seed, 24_000, 1.0).unwrap();
        let mut fab = fabric_eval::fabric_city(&city).unwrap();
        fab["key"] = Value::String(key.to_owned());
        fab["population"] = serde_json::json!(24_000.0);
        let km2 = fab["mask"]["km2"].as_f64().unwrap();
        fab["population_per_mask_km2"] = serde_json::json!(24_000.0 / km2);
        fab["town"]["landuse"] = synth_lu.clone();
        fs::write(
            fab_dir.join(format!("{key}.json")),
            serde_json::to_vec(&fab).unwrap(),
        )
        .unwrap();
    }

    let cal_r = fabric_eval::fabric_calibrate(&fab_dir, &["us_synth2".to_owned()])
        .expect("fabric_calibrate");
    assert_eq!(
        cal_r["schema"].as_str(),
        Some("metroflow_fabric_calibration_v2")
    );
    assert_eq!(
        cal_r["families"]["compact"]["towns"],
        serde_json::json!(["kr_synth1", "kr_synth2"])
    );
    assert_eq!(
        cal_r["families"]["gridiron"]["towns"],
        serde_json::json!(["us_synth1"])
    );

    let val = fabric_eval::fabric_validate(
        &fab_dir,
        &[11],
        "flat",
        4000.0,
        24_000,
        Some(&["compact".to_owned()]),
    )
    .expect("fabric_validate");
    assert_eq!(val["python_runtime_dependency"].as_str(), Some("none"));
    assert_eq!(val["requested"].as_u64(), Some(2));
    assert_eq!(val["built"].as_u64(), Some(2), "failed={:?}", val["failed"]);
    assert!(
        val["families"]["compact"]["stats"]["block_face_m2"]["generated"]
            .as_f64()
            .unwrap()
            .is_finite()
    );

    // Regression test: injecting a tile with axis_deg=null must skip only that tile
    // and preserve exact finite axis_alignment in Rust fabric_calibrate.
    let null_dir = tmp.join("fab2_null_tile");
    fs::create_dir_all(&null_dir).unwrap();
    let mut k1: Value =
        serde_json::from_slice(&fs::read(fab_dir.join("kr_synth1.json")).unwrap()).unwrap();
    if let Some(tiles) = k1["tiles"].as_array_mut() {
        if let Some(mut extra) = tiles.first().cloned() {
            extra["axis_deg"] = Value::Null;
            tiles.push(extra);
        }
    }
    fs::write(
        null_dir.join("kr_synth1.json"),
        serde_json::to_vec(&k1).unwrap(),
    )
    .unwrap();
    fs::copy(
        fab_dir.join("kr_synth2.json"),
        null_dir.join("kr_synth2.json"),
    )
    .unwrap();
    let cal_null =
        fabric_eval::fabric_calibrate(&null_dir, &[]).expect("calibrate with null axis_deg tile");
    assert_eq!(
        cal_null["families"]["compact"]["axis_alignment"],
        cal_r["families"]["compact"]["axis_alignment"],
        "null axis_deg tile must be skipped without dropping town axis_alignment"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires METROFLOW_Q06_RAW_DIR flagship and frozen reference JSON"]
fn fabric_city_and_109_town_calibration_match_python_oracle() {
    let raw_dir = require_raw_dir();
    let city_path = raw_dir.join("sim/fabric_compact_river_s11/city.json");
    assert!(
        city_path.is_file(),
        "missing flagship city: {}",
        city_path.display()
    );
    let real_fab2 = raw_dir.join("osm/fab2");
    assert!(
        real_fab2.is_dir(),
        "missing 109-town osm/fab2 dir: {}",
        real_fab2.display()
    );

    let city: Value = serde_json::from_slice(&fs::read(&city_path).unwrap()).unwrap();
    let r = fabric_eval::fabric_city(&city).expect("rust fabric_city flagship");

    let reference = raw_dir.join("q06_c09");
    let p = archived(
        &reference.join("py_fab.json"),
        "0d6c44a33a99d2e6bf79f28a7895f82128296b7c756b09515df9451cf9932daa",
    );
    assert_eq!(p["identity"], city["identity"]);
    let audit = archived(
        &reference.join("py_audit.json"),
        "8e8d0ac4d1f3abed62d0218cdfe9cda6d3602d595fa5bc72638257d4481d7a64",
    );
    assert_eq!(atlas_morph::fabric_audit(&city, None).unwrap(), audit);

    assert_close(
        "flagship.mask.km2",
        r["mask"]["km2"].as_f64().unwrap(),
        p["mask"]["km2"].as_f64().unwrap(),
        1e-9,
        1e-9,
    );
    assert_eq!(r["town"]["blocks"]["n"], p["town"]["blocks"]["n"]);
    assert_vec_close(
        "flagship.blocks.face_q",
        &r["town"]["blocks"]["face_q"],
        &p["town"]["blocks"]["face_q"],
        1e-6,
        1e-6,
    );
    assert_vec_close(
        "flagship.blocks.face_elong_q",
        &r["town"]["blocks"]["face_elong_q"],
        &p["town"]["blocks"]["face_elong_q"],
        1e-6,
        1e-6,
    );
    assert_eq!(r["town"]["main_cells"]["n"], p["town"]["main_cells"]["n"]);
    assert_vec_close(
        "flagship.main_cells.face_ha_q",
        &r["town"]["main_cells"]["face_ha_q"],
        &p["town"]["main_cells"]["face_ha_q"],
        1e-6,
        1e-6,
    );
    assert_eq!(
        r["tiles"].as_array().unwrap().len(),
        p["tiles"].as_array().unwrap().len()
    );

    // These are independent pre-migration outputs. Running the compatibility
    // launcher here would compare the native implementation against itself.
    let full = archived(
        &reference.join("py_cal.json"),
        "807bcf273a172c48c9e1ae4d3825baa559b9f35853dea50de2974143f57db146",
    );
    let fold = archived(
        &raw_dir.join("fab_v2/loto_f_all/b22e6fde419e8a04/kr_gongju/calibration.json"),
        "0ebb9823136d71e202495f47e93417bebfe37f120a378c4194716938122f27a3",
    );
    assert!(
        fabric_eval::fabric_calibrate(&real_fab2, &[]).unwrap() == full,
        "109-town table differs"
    );
    let excluded = fabric_eval::fabric_calibrate(&real_fab2, &["kr_gongju".to_owned()]).unwrap();
    assert!(excluded == fold, "held-out table differs");
}

fn archived(path: &Path, sha: &str) -> Value {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        sha,
        "{}",
        path.display()
    );
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn audit_preserves_first_tied_minimum_and_decimal_half_even() {
    let city = serde_json::json!({
        "identity":"synthetic","blocks":[{"area_m2":10.25}],
        "roadmap":{"sections":[
            {"start":"z","end":"p","length_m":1.0,"points":[[0.0,0.0],[1.0,0.0]]},
            {"start":"z","end":"q","length_m":1.25,"points":[[0.0,0.0],[0.0,1.25]]},
            {"start":"a","end":"r","length_m":1.0,"points":[[2.0,0.0],[3.0,0.0]]},
            {"start":"a","end":"s","length_m":1.0,"points":[[2.0,0.0],[2.0,1.0]]}
        ]}
    });
    let result = atlas_morph::fabric_audit(&city, None).unwrap();
    assert_eq!(result["worst_node"], "z");
    assert_eq!(result["corner_min_deg"], 90.0);
    assert_eq!(result["corridor_ground_m"], 2.2);
    assert_eq!(result["smallest_face_m2"], 10.2);
}
