#![cfg(feature = "native-cli")]

use _metroflow_rust::run_qim_native;
use serde_json::Value;
use std::fs;
use std::path::Path;

#[test]
fn flagship_3600s_matches_c07_bit_exact_state_digest_with_scratch_reuse() {
    let man_path = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/sim/fabric_compact_river_s11/prep_1.25/manifest.sparse.json");
    let mm_path = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/sim/fabric_compact_river_s11/mm_1.25.json");
    if !man_path.exists() || !mm_path.exists() {
        return;
    }
    let manifest: Value = serde_json::from_slice(&fs::read(man_path).unwrap()).unwrap();
    let law = format!(
        "kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on;mm={}",
        mm_path.display()
    );
    let r = run_qim_native(manifest, 3600.0, &[1800.0, 3600.0], &law).expect("run 3600s");
    let d3600 = r["state_digests"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["sha256"]
        .as_str()
        .unwrap();
    // Exact SHA-256 established in C07 before QimStepScratch & SignalEdgeCache
    assert_eq!(
        d3600,
        "7fdcbe22c99732d39cdbae5de54c14ad3c9b9136d5e86ae9c40645881513677e",
        "QimStepScratch + SignalEdgeCache must preserve 100% bit-identical 3600s state digest"
    );
    eprintln!(
        "C08 flagship 3600s bit-identity PASS: sha256={d3600} sim_s={:.3}",
        r["timing_s"]["simulation"].as_f64().unwrap_or(0.0)
    );
}
