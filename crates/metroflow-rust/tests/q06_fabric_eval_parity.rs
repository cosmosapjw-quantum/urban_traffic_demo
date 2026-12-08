#![cfg(feature = "native-cli")]

use _metroflow_rust::{atlas_morph, fabric_eval};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn find_scipy_python() -> Option<PathBuf> {
    let raw_venv = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/venv/bin/python");
    if raw_venv.exists() {
        return Some(raw_venv.to_path_buf());
    }
    None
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
    let va = a.as_array().unwrap_or_else(|| panic!("{label}: rust not array"));
    let vb = b.as_array().unwrap_or_else(|| panic!("{label}: py not array"));
    assert_eq!(va.len(), vb.len(), "{label}: length mismatch {} vs {}", va.len(), vb.len());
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
fn fabric_city_determinism_and_python_parity() {
    let (city, _receipt) = atlas_morph::generate("fabric-compact", "flat", 4000.0, 11, 20_000, 1.0)
        .expect("generate fabric-compact");

    let r1 = fabric_eval::fabric_city(&city).expect("fabric_city run 1");
    let r2 = fabric_eval::fabric_city(&city).expect("fabric_city run 2");
    assert_eq!(r1, r2, "parallel fabric_city must be deterministic");
    assert_eq!(r1["schema"].as_str(), Some("metroflow_street_fabric_v2"));
    assert!(r1["mask"]["km2"].as_f64().unwrap() > 0.5);
    assert!(r1["town"]["blocks"]["n"].as_u64().unwrap() > 10);
    assert_eq!(r1["town"]["blocks"]["face_q"].as_array().unwrap().len(), 20);

    let Some(py) = find_scipy_python() else {
        return;
    };
    let tmp = std::env::temp_dir().join(format!("q06_c05_city_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let city_path = tmp.join("city.json");
    let py_out = tmp.join("py_fab.json");
    fs::write(&city_path, serde_json::to_vec(&city).unwrap()).unwrap();

    let script = repo_root().join("tools/research/street_fabric_v2.py");
    let status = Command::new(&py)
        .arg(&script)
        .arg("city")
        .arg(&city_path)
        .arg(&py_out)
        .status()
        .expect("run street_fabric_v2.py");
    assert!(status.success(), "street_fabric_v2.py failed");

    let p: Value = serde_json::from_slice(&fs::read(&py_out).unwrap()).unwrap();
    let _ = fs::remove_dir_all(&tmp);

    // Mask parity
    assert_close("mask.km2", r1["mask"]["km2"].as_f64().unwrap(), p["mask"]["km2"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_close("mask.R_m", r1["mask"]["R_m"].as_f64().unwrap(), p["mask"]["R_m"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_eq!(r1["mask"]["touches_window_edge"], p["mask"]["touches_window_edge"]);
    assert_vec_close("mask.centre_offset_m", &r1["mask"]["centre_offset_m"], &p["mask"]["centre_offset_m"], 1e-9, 1e-9);

    // Exact graph/degree/segments/junctions parity
    assert_eq!(r1["town"]["degree"]["nodes"], p["town"]["degree"]["nodes"]);
    assert_eq!(r1["town"]["segments"]["n"], p["town"]["segments"]["n"]);
    for k in ["dead_end_share", "three_way_share", "four_way_share", "more_way_share", "dead_ends_per_km2", "junctions_per_km2"] {
        assert_close(&format!("degree.{k}"), r1["town"]["degree"][k].as_f64().unwrap(), p["town"]["degree"][k].as_f64().unwrap(), 1e-9, 1e-9);
    }
    assert_vec_close("junction.through_deflection_q", &r1["town"]["junction"]["through_deflection_q"], &p["town"]["junction"]["through_deflection_q"], 1e-6, 1e-6);
    assert_vec_close("junction.stem_off_perpendicular_q", &r1["town"]["junction"]["stem_off_perpendicular_q"], &p["town"]["junction"]["stem_off_perpendicular_q"], 1e-6, 1e-6);
    assert_close("junction.share_through_within_15", r1["town"]["junction"]["share_through_within_15"].as_f64().unwrap(), p["town"]["junction"]["share_through_within_15"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_vec_close("segments.length_q", &r1["town"]["segments"]["length_q"], &p["town"]["segments"]["length_q"], 1e-6, 1e-6);
    assert_close("segments.street_km_per_km2", r1["town"]["segments"]["street_km_per_km2"].as_f64().unwrap(), p["town"]["segments"]["street_km_per_km2"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_close("segments.main_km_per_km2", r1["town"]["segments"]["main_km_per_km2"].as_f64().unwrap(), p["town"]["segments"]["main_km_per_km2"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_close("orientation.psi4", r1["town"]["orientation"]["psi4"].as_f64().unwrap(), p["town"]["orientation"]["psi4"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_close("orientation.axis_deg", r1["town"]["orientation"]["axis_deg"].as_f64().unwrap(), p["town"]["orientation"]["axis_deg"].as_f64().unwrap(), 1e-6, 1e-6);
    assert_eq!(r1["town"]["main_crossings"], p["town"]["main_crossings"]);

    // Exact 2 m raster + parabolic EDT + 4-connected blocks parity
    assert_eq!(r1["town"]["blocks"]["n"], p["town"]["blocks"]["n"], "exact block count mismatch");
    assert_vec_close("blocks.net_q", &r1["town"]["blocks"]["net_q"], &p["town"]["blocks"]["net_q"], 1e-6, 1e-6);
    assert_vec_close("blocks.face_q", &r1["town"]["blocks"]["face_q"], &p["town"]["blocks"]["face_q"], 1e-6, 1e-6);
    assert_vec_close("blocks.elong_q", &r1["town"]["blocks"]["elong_q"], &p["town"]["blocks"]["elong_q"], 1e-6, 1e-6);
    assert_vec_close("blocks.face_elong_q", &r1["town"]["blocks"]["face_elong_q"], &p["town"]["blocks"]["face_elong_q"], 1e-6, 1e-6);
    assert_vec_close("blocks.depth_q", &r1["town"]["blocks"]["depth_q"], &p["town"]["blocks"]["depth_q"], 1e-5, 1e-5);
    assert_eq!(r1["town"].get("main_cells").is_some(), p["town"].get("main_cells").is_some());
    if r1["town"].get("main_cells").is_some() {
        assert_eq!(r1["town"]["main_cells"]["n"], p["town"]["main_cells"]["n"]);
        assert_vec_close("main_cells.face_ha_q", &r1["town"]["main_cells"]["face_ha_q"], &p["town"]["main_cells"]["face_ha_q"], 1e-6, 1e-6);
    }
    assert_eq!(r1["tiles"].as_array().unwrap().len(), p["tiles"].as_array().unwrap().len());
}

#[test]
fn fabric_city_matches_python_on_flagship_if_present() {
    let city_path = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/sim/fabric_compact_river_s11/city.json");
    let Some(py) = find_scipy_python() else { return };
    if !city_path.exists() {
        return;
    }
    let city: Value = serde_json::from_slice(&fs::read(city_path).unwrap()).unwrap();
    let t0 = std::time::Instant::now();
    let r = fabric_eval::fabric_city(&city).expect("rust fabric_city flagship");
    let rust_s = t0.elapsed().as_secs_f64();

    let tmp = std::env::temp_dir().join(format!("q06_c05_flagship_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let py_out = tmp.join("py_flagship.json");
    let script = repo_root().join("tools/research/street_fabric_v2.py");
    let t1 = std::time::Instant::now();
    let status = Command::new(&py)
        .arg(&script)
        .arg("city")
        .arg(city_path)
        .arg(&py_out)
        .status()
        .expect("run street_fabric_v2.py flagship");
    let py_s = t1.elapsed().as_secs_f64();
    assert!(status.success());
    let p: Value = serde_json::from_slice(&fs::read(&py_out).unwrap()).unwrap();
    let _ = fs::remove_dir_all(&tmp);

    eprintln!(
        "C05 flagship fabric_city: rust={rust_s:.3}s py={py_s:.3}s speedup={:.2}x blocks={} main_cells={}",
        py_s / rust_s.max(1e-9),
        r["town"]["blocks"]["n"],
        r["town"]["main_cells"]["n"]
    );
    assert_close("flagship.mask.km2", r["mask"]["km2"].as_f64().unwrap(), p["mask"]["km2"].as_f64().unwrap(), 1e-9, 1e-9);
    assert_eq!(r["town"]["blocks"]["n"], p["town"]["blocks"]["n"]);
    assert_vec_close("flagship.blocks.face_q", &r["town"]["blocks"]["face_q"], &p["town"]["blocks"]["face_q"], 1e-6, 1e-6);
    assert_vec_close("flagship.blocks.face_elong_q", &r["town"]["blocks"]["face_elong_q"], &p["town"]["blocks"]["face_elong_q"], 1e-6, 1e-6);
    assert_eq!(r["town"]["main_cells"]["n"], p["town"]["main_cells"]["n"]);
    assert_vec_close("flagship.main_cells.face_ha_q", &r["town"]["main_cells"]["face_ha_q"], &p["town"]["main_cells"]["face_ha_q"], 1e-6, 1e-6);
    assert_eq!(r["tiles"].as_array().unwrap().len(), p["tiles"].as_array().unwrap().len());
}

#[test]
fn fabric_calibrate_and_validate_parity() {
    let tmp = std::env::temp_dir().join(format!("q06_c05_cal_{}", std::process::id()));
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
        fs::write(fab_dir.join(format!("{key}.json")), serde_json::to_vec(&fab).unwrap()).unwrap();
    }

    let cal_r = fabric_eval::fabric_calibrate(&fab_dir, &["us_synth2".to_owned()]).expect("fabric_calibrate");
    assert_eq!(cal_r["schema"].as_str(), Some("metroflow_fabric_calibration_v2"));
    assert_eq!(cal_r["families"]["compact"]["towns"], serde_json::json!(["kr_synth1", "kr_synth2"]));
    assert_eq!(cal_r["families"]["gridiron"]["towns"], serde_json::json!(["us_synth1"]));

    if let Some(py) = find_scipy_python() {
        let py_cal_path = tmp.join("py_cal.json");
        let script = repo_root().join("tools/research/fabric_calibration.py");
        let status = Command::new(&py)
            .arg(&script)
            .arg(&fab_dir)
            .arg(&py_cal_path)
            .arg("--exclude")
            .arg("us_synth2")
            .status()
            .expect("run fabric_calibration.py");
        assert!(status.success(), "fabric_calibration.py failed");
        let cal_p: Value = serde_json::from_slice(&fs::read(&py_cal_path).unwrap()).unwrap();
        for fam in ["compact", "gridiron"] {
            assert_eq!(cal_r["families"][fam]["towns"], cal_p["families"][fam]["towns"]);
            assert_vec_close(&format!("{fam}.face_q"), &cal_r["families"][fam]["face_q"], &cal_p["families"][fam]["face_q"], 1e-3, 1e-4);
            assert_vec_close(&format!("{fam}.face_elong_q"), &cal_r["families"][fam]["face_elong_q"], &cal_p["families"][fam]["face_elong_q"], 1e-3, 1e-4);
            assert_close(&format!("{fam}.density_per_km2"), cal_r["families"][fam]["density_per_km2"].as_f64().unwrap(), cal_p["families"][fam]["density_per_km2"].as_f64().unwrap(), 1e-3, 1e-4);
            for tk in ["dead_end_share", "three_way_share", "four_way_share", "junctions_per_km2", "street_km_per_km2", "psi4"] {
                assert_close(
                    &format!("{fam}.targets.{tk}"),
                    cal_r["families"][fam]["targets"][tk].as_f64().unwrap(),
                    cal_p["families"][fam]["targets"][tk].as_f64().unwrap(),
                    1e-4,
                    1e-4,
                );
            }
        }
    }

    // Smoke-test pure-Rust parallel LOTO validator (zero Python)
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
    assert!(val["families"]["compact"]["stats"]["block_face_m2"]["generated"].as_f64().unwrap().is_finite());

    // Regression test (C10 review MINOR #1): injecting a tile with axis_deg=null must skip
    // only that tile and preserve exact finite axis_alignment in Rust fabric_calibrate.
    let null_dir = tmp.join("fab2_null_tile");
    fs::create_dir_all(&null_dir).unwrap();
    let mut k1: Value = serde_json::from_slice(&fs::read(fab_dir.join("kr_synth1.json")).unwrap()).unwrap();
    if let Some(tiles) = k1["tiles"].as_array_mut() {
        if let Some(mut extra) = tiles.first().cloned() {
            extra["axis_deg"] = Value::Null;
            tiles.push(extra);
        }
    }
    fs::write(null_dir.join("kr_synth1.json"), serde_json::to_vec(&k1).unwrap()).unwrap();
    fs::copy(fab_dir.join("kr_synth2.json"), null_dir.join("kr_synth2.json")).unwrap();
    let cal_null = fabric_eval::fabric_calibrate(&null_dir, &[]).expect("calibrate with null axis_deg tile");
    assert_eq!(
        cal_null["families"]["compact"]["axis_alignment"],
        cal_r["families"]["compact"]["axis_alignment"],
        "null axis_deg tile must be skipped without dropping town axis_alignment"
    );

    // Also test full 109-town real OSM calibration parity if raw osm/fab2 exists
    let real_fab2 = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/osm/fab2");
    if real_fab2.exists() {
        if let Some(py) = find_scipy_python() {
            let t0 = std::time::Instant::now();
            let real_r = fabric_eval::fabric_calibrate(real_fab2, &["kr_gongju".to_owned()]).expect("real calibrate");
            let rust_cal_s = t0.elapsed().as_secs_f64();
            let py_real_path = tmp.join("py_real_cal.json");
            let script = repo_root().join("tools/research/fabric_calibration.py");
            let t1 = std::time::Instant::now();
            let status = Command::new(&py)
                .arg(&script)
                .arg(real_fab2)
                .arg(&py_real_path)
                .arg("--exclude")
                .arg("kr_gongju")
                .status()
                .expect("run real fabric_calibration.py");
            let py_cal_s = t1.elapsed().as_secs_f64();
            assert!(status.success());
            let real_p: Value = serde_json::from_slice(&fs::read(&py_real_path).unwrap()).unwrap();
            eprintln!("C05 109-town fabric_calibrate: rust={rust_cal_s:.3}s py={py_cal_s:.3}s speedup={:.2}x", py_cal_s / rust_cal_s.max(1e-9));
            for fam in ["compact", "finegrain", "estates", "gridiron", "mixed"] {
                assert_eq!(real_r["families"][fam]["towns"], real_p["families"][fam]["towns"]);
                assert_vec_close(&format!("real.{fam}.face_q"), &real_r["families"][fam]["face_q"], &real_p["families"][fam]["face_q"], 1e-2, 1e-4);
                assert_vec_close(&format!("real.{fam}.face_elong_q"), &real_r["families"][fam]["face_elong_q"], &real_p["families"][fam]["face_elong_q"], 1e-4, 1e-4);
                assert_close(&format!("real.{fam}.density_per_km2"), real_r["families"][fam]["density_per_km2"].as_f64().unwrap(), real_p["families"][fam]["density_per_km2"].as_f64().unwrap(), 1e-2, 1e-4);
                assert_close(&format!("real.{fam}.axis_alignment"), real_r["families"][fam]["axis_alignment"].as_f64().unwrap(), real_p["families"][fam]["axis_alignment"].as_f64().unwrap(), 1e-4, 1e-4);
            }
        }
    }

    let _ = fs::remove_dir_all(&tmp);
}
