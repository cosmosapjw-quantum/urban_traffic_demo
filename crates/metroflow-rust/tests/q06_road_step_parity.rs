#![cfg(feature = "native-cli")]

use _metroflow_rust::run_qim_native;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn signalized_fixture_manifest() -> Value {
    let mut m: Value = serde_json::from_slice(
        &fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/native_declaration.json"))
            .unwrap(),
    )
    .unwrap();
    // Non-null signals on both links (different cycles, greens, and offsets) plus a
    // partial-capacity window so SignalEdgeCache and QimStepScratch are actively exercised.
    m["static"]["signals"] = json!([[30.0, 15.0, 0.0], [40.0, 18.0, 7.0]]);
    m["static"]["windows"] = json!([[0, 20.0, 50.0, 0.5]]);
    m
}

#[test]
fn self_contained_multi_law_and_signalized_c08_ablation_parity() {
    let bin = env!("CARGO_BIN_EXE_metroflow-qim-run");
    let tmp = std::env::temp_dir().join(format!("q06_c08_self_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let man_p = tmp.join("signalized.json");
    fs::write(&man_p, serde_json::to_vec(&signalized_fixture_manifest()).unwrap()).unwrap();

    let laws = [
        ("kw_event", "kinematic-wave;w=5;admission=whole;holes=event;source=event;merge=fair;admit=offer"),
        ("kw_weighted", "kinematic-wave;w=5;admission=whole;holes=event;source=weighted;admit=offer"),
        ("spatial_queue", "spatial-queue;admission=whole;source=event;admit=offer"),
        ("point_queue", "point-queue;admission=whole;source=event;admit=offer"),
    ];

    let run = |out: &Path, law: &str, ablate_c08: bool| -> Value {
        let mut cmd = Command::new(bin);
        cmd.env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08");
        if ablate_c08 {
            cmd.env("METROFLOW_QIM_ABLATE_C08", "1");
        }
        cmd.arg(&man_p)
            .arg("180")
            .arg(out)
            .arg("90,180")
            .arg(law);
        let output = cmd.output().expect("spawn metroflow-qim-run");
        assert!(
            output.status.success(),
            "law={law} ablate={ablate_c08} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&fs::read(out).unwrap()).unwrap()
    };

    for (label, law) in laws {
        let opt = run(&tmp.join(format!("{label}_opt.json")), law, false);
        let abl = run(&tmp.join(format!("{label}_abl.json")), law, true);
        assert_eq!(opt["threads"], 1);
        assert_eq!(abl["ablation_flags"], json!(["C08"]));
        assert_eq!(
            opt["state_digests"], abl["state_digests"],
            "law={label}: QimStepScratch + SignalEdgeCache must match fresh-scratch C08 ablation bit-for-bit"
        );
        assert_eq!(opt["vehicles"], abl["vehicles"], "law={label}: vehicle ledger mismatch");
        assert_eq!(opt["persons"], abl["persons"], "law={label}: person ledger mismatch");

        // Verify mid-run save/resume at 90s -> 180s matches uninterrupted digest on active signals
        let ckpt = tmp.join(format!("{label}_90.qim"));
        let save_p = tmp.join(format!("{label}_save.json"));
        let res_p = tmp.join(format!("{label}_resume.json"));
        let st_s = Command::new(bin)
            .env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08")
            .args(["--save", man_p.to_str().unwrap(), "90", law, ckpt.to_str().unwrap(), save_p.to_str().unwrap()])
            .output()
            .expect("save");
        assert!(st_s.status.success(), "{}", String::from_utf8_lossy(&st_s.stderr));
        let st_r = Command::new(bin)
            .env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08")
            .args(["--resume", man_p.to_str().unwrap(), ckpt.to_str().unwrap(), "180", law, res_p.to_str().unwrap()])
            .output()
            .expect("resume");
        assert!(st_r.status.success(), "{}", String::from_utf8_lossy(&st_r.stderr));
        let res: Value = serde_json::from_slice(&fs::read(&res_p).unwrap()).unwrap();
        assert_eq!(
            res["state_digests"].as_array().unwrap().last().unwrap()["sha256"],
            opt["state_digests"].as_array().unwrap().last().unwrap()["sha256"],
            "law={label}: 90s->180s signalized save/resume must match uninterrupted digest"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires METROFLOW_Q06_RAW_DIR flagship corpus"]
fn flagship_3600s_matches_c07_bit_exact_state_digest_with_scratch_reuse() {
    let raw_dir = require_raw_dir();
    let man_path = raw_dir.join("sim/fabric_compact_river_s11/prep_1.25/manifest.sparse.json");
    let mm_path = raw_dir.join("sim/fabric_compact_river_s11/mm_1.25.json");
    assert!(man_path.is_file(), "missing flagship manifest: {}", man_path.display());
    assert!(mm_path.is_file(), "missing flagship mm sidecar: {}", mm_path.display());

    let manifest: Value = serde_json::from_slice(&fs::read(&man_path).unwrap()).unwrap();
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
    assert_eq!(
        d3600,
        "7fdcbe22c99732d39cdbae5de54c14ad3c9b9136d5e86ae9c40645881513677e",
        "QimStepScratch + SignalEdgeCache must preserve 100% bit-identical 3600s state digest"
    );
}
