#![cfg(feature = "native-cli")]

use _metroflow_rust::{frozen_city::Matrix, qim_mm_prepare, run_qim_native, v1_prepare_city};
use serde_json::Value;
use std::{fs, path::PathBuf};

#[test]
#[ignore = "24-hour external native network; run the release test under the simulation limits"]
fn day_with_midlink_service_preserves_passengers_and_meets_transit_gates() {
    let raw = PathBuf::from(std::env::var_os("METROFLOW_Q06_RAW_DIR").unwrap());
    let original: Value = serde_json::from_slice(
        &fs::read(raw.join("sim/fabric_compact_river_s11/city.json")).unwrap(),
    )
    .unwrap();
    let city = qim_mm_prepare::with_bridge_platforms(original.clone()).unwrap();
    assert_ne!(original["identity"], city["identity"]);
    for k in [
        "blocks",
        "portals",
        "requested_population",
        "unplaced_residents",
    ] {
        assert_eq!(original[k], city[k]);
    }
    let matrix_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/morph/matrix.json");
    let (matrix, _) = Matrix::load(&matrix_path).unwrap();
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "morph_weekday_a")
        .unwrap();
    let (manifest, _) =
        v1_prepare_city::prepare_snapshot(city.clone(), case, &matrix, 1.25).unwrap();
    let mm = qim_mm_prepare::prepare_snapshot(
        &matrix,
        case,
        &manifest,
        &city,
        qim_mm_prepare::Service::ArterialFeeder,
        true,
    )
    .unwrap();
    assert!(mm["service"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |l| l["stops"].as_array().unwrap().iter().any(|s| mm["nodes"]
                [s.as_u64().unwrap() as usize]
                .as_str()
                .unwrap()
                .starts_with("platform:"))
        ));
    for leg in mm["service"]["design"]["feeders"]["legs"]
        .as_array()
        .unwrap()
    {
        assert!((400.0..=600.0).contains(&leg["length_m"].as_f64().unwrap()));
    }
    let folder = std::env::temp_dir().join(format!("q08-horizon-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let path = folder.join("mm.json");
    fs::write(&path, serde_json::to_vec(&mm).unwrap()).unwrap();
    let law = format!(
        "kinematic-wave;admit=offer;routing=dynamic;mm={}",
        path.display()
    );
    let r = run_qim_native(manifest, 86400., &[86400.], &law).unwrap();
    let tr = &r["multimodal"]["by_mode"]["transit"];
    let n = |k: &str| tr[k].as_u64().unwrap();
    assert_eq!(n("requested"), 30020);
    assert_eq!(
        n("requested"),
        n("completed") + n("unreachable") + n("stranded") + n("in_transit")
    );
    assert!(n("completed") * 1000 >= n("requested") * 985);
    assert!(n("stranded") * 200 <= n("requested"));
    fs::remove_dir_all(folder).unwrap();
}
