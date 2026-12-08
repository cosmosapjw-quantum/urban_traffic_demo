#![cfg(feature = "native-cli")]

use _metroflow_rust::{qim_resume_state, qim_save_state, run_qim_native};
use serde_json::Value;
use std::fs;
use std::path::Path;

#[test]
fn flagship_dynamic_routing_and_parallel_observers_are_bit_identical() {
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

    let tmp = std::env::temp_dir().join(format!("q06_c07_obs_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let acc1 = tmp.join("acc1.json");
    let acc2 = tmp.join("acc2.json");
    let ckpt = tmp.join("state_1800.bin");

    // Run 1 with both parallel OD observer & parallel multimodal car access observer
    std::env::set_var("METROFLOW_QIM_OD_TIMES", "1800,3600");
    std::env::set_var("METROFLOW_QIM_ACCESS_TIMES", "1800,3600");
    std::env::set_var("METROFLOW_QIM_ACCESS_OUT", &acc1);
    let r1 = run_qim_native(manifest.clone(), 3600.0, &[1800.0, 3600.0], &law).expect("run 1");

    // Run 2 repeat
    std::env::set_var("METROFLOW_QIM_ACCESS_OUT", &acc2);
    let r2 = run_qim_native(manifest.clone(), 3600.0, &[1800.0, 3600.0], &law).expect("run 2");

    std::env::remove_var("METROFLOW_QIM_OD_TIMES");
    std::env::remove_var("METROFLOW_QIM_ACCESS_TIMES");
    std::env::remove_var("METROFLOW_QIM_ACCESS_OUT");

    assert_eq!(r1["state_digests"], r2["state_digests"], "parallel observers must preserve bit-identical state digests");
    assert_eq!(r1["route_choice"]["counters"], r2["route_choice"]["counters"], "route counters must match");
    let b1 = fs::read(&acc1).expect("acc1 written");
    let b2 = fs::read(&acc2).expect("acc2 written");
    assert_eq!(b1, b2, "parallel mm_access_due output JSON must be byte-identical across runs");

    // Verify save at 1800 s + resume to 3600 s matches uninterrupted run bit-for-bit
    let _save = qim_save_state(manifest.clone(), 1800.0, &law, ckpt.to_str().unwrap()).expect("save");
    let res = qim_resume_state(manifest, ckpt.to_str().unwrap(), 3600.0, &law).expect("resume");
    let d1 = r1["state_digests"].as_array().unwrap().last().unwrap()["sha256"].as_str().unwrap();
    let d_res = res["state_digests"].as_array().unwrap().last().unwrap()["sha256"].as_str().unwrap();
    assert_eq!(d1, d_res, "save/resume at 1800s->3600s must match uninterrupted digest");

    eprintln!(
        "C07 flagship 3600s dynamic+OD+MM access: sha256={d1} acc_bytes={} wall1={:.3}s wall2={:.3}s",
        b1.len(),
        r1["wall_s"].as_f64().unwrap_or(0.0),
        r2["wall_s"].as_f64().unwrap_or(0.0)
    );
    let _ = fs::remove_dir_all(&tmp);
}
