#![cfg(feature = "native-cli")]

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

/// Self-contained 7-link diamond manifest (`o -> a -> {c, d} -> b -> z`, return `z -> o`)
/// sharing entry link `oa` and exit link `bz` so dynamic departure & en-route routing
/// actively evaluates and switches from `[oa, ac, cb, bz]` onto `[oa, ad, db, bz]` during
/// the closure on `ac`, exercising C07 heap reuse, borrowed-slice gates, and OD observers.
fn dynamic_diamond_manifest() -> Value {
    let base: Value = serde_json::from_slice(
        &fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/native_declaration.json"))
            .unwrap(),
    )
    .unwrap();
    let mut m = base;
    m["calendar"]["profiles"] = json!([[[0, 60, 1]], [[120, 180, 1]], [[10, 20, 1]]]);
    m["calendar"]["targets"] = json!([[3, 0, 1, 40, 1000, false, [[2, 1000]]]]);
    m["static"]["activities"] = json!([
        ["\"home\"", "home", "o", "o", [[0, 1]], [[0, 1]], 0],
        ["\"job\"", "job", "z", "z", [[0, 1]], [[0, 1]], 0]
    ]);
    m["static"]["depot_node_or_None"] = json!("o");
    // Links: 0=oa, 1=ac (fast 10s, closed [15,95)), 2=cb (10s), 3=ad (25s), 4=db (25s), 5=bz, 6=zo
    m["static"]["link_ids"] = json!(["oa", "ac", "cb", "ad", "db", "bz", "zo"]);
    m["static"]["route_arcs"] = json!([
        ["oa", "o", "a"],
        ["ac", "a", "c"],
        ["cb", "c", "b"],
        ["ad", "a", "d"],
        ["db", "d", "b"],
        ["bz", "b", "z"],
        ["zo", "z", "o"]
    ]);
    m["static"]["route_costs"] = json!([
        ["oa", 10.0],
        ["ac", 10.0],
        ["cb", 10.0],
        ["ad", 25.0],
        ["db", 25.0],
        ["bz", 10.0],
        ["zo", 15.0]
    ]);
    m["static"]["allowed_turns"] = json!([
        ["oa", "ac"],
        ["oa", "ad"],
        ["ac", "cb"],
        ["cb", "bz"],
        ["ad", "db"],
        ["db", "bz"],
        ["bz", "zo"],
        ["zo", "oa"]
    ]);
    m["static"]["groups"] = json!([
        [100.0, 10.0, 2.0, 2.0, 200.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 200.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 200.0, 1.0],
        [250.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [250.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 200.0, 1.0],
        [150.0, 10.0, 2.0, 2.0, 300.0, 1.0]
    ]);
    m["static"]["signals"] = json!([null, null, null, null, null, null, null]);
    m["static"]["incoming"] = json!([[6], [0], [1], [3], [2, 4], [5]]);
    // Close link 1 (`ac`) during [15, 95) so dynamic routing switches to `[oa, ad, db, bz]`.
    m["static"]["windows"] = json!([[1, 15.0, 95.0, 0.0]]);
    m["static"]["corridor_routes"] = json!([["out", ["oa", "ad", "db", "bz"]], ["back", ["zo"]]]);
    m
}

#[test]
fn self_contained_dynamic_routing_c07_ablation_threads_and_restart_parity() {
    let bin = env!("CARGO_BIN_EXE_metroflow-qim-run");
    let tmp = std::env::temp_dir().join(format!("q06_c07_self_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let man_p = tmp.join("diamond.json");
    fs::write(&man_p, serde_json::to_vec(&dynamic_diamond_manifest()).unwrap()).unwrap();
    let law = "kinematic-wave;w=5;admission=whole;holes=event;source=event;merge=fair;admit=offer;routing=dynamic;route_update=10;route_rel=0.1;route_abs=10;route_max=2;route_gap=10;enroute=on";

    let run = |extra: &[&str], out: &Path, envs: &[(&str, &str)]| -> Value {
        let mut cmd = Command::new(bin);
        cmd.env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08")
            .env("METROFLOW_QIM_OD_TIMES", "60,180");
        for &(k, v) in envs {
            cmd.env(k, v);
        }
        cmd.args(extra)
            .arg(&man_p)
            .arg("240")
            .arg(out)
            .arg("120,240")
            .arg(law);
        let output = cmd.output().expect("spawn metroflow-qim-run");
        assert!(
            output.status.success(),
            "metroflow-qim-run failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&fs::read(out).unwrap()).unwrap()
    };

    let r_opt_t1 = run(&[], &tmp.join("opt_t1.json"), &[]);
    let r_opt_t4 = run(&["--threads=4"], &tmp.join("opt_t4.json"), &[]);
    let r_abl_c07 = run(&[], &tmp.join("abl_c07.json"), &[("METROFLOW_QIM_ABLATE_C07", "1")]);

    assert_eq!(r_opt_t1["threads"], 1);
    assert_eq!(r_opt_t4["threads"], 4);
    assert_eq!(r_abl_c07["ablation_flags"], json!(["C07"]));
    assert_eq!(r_opt_t1["state_digests"], r_abl_c07["state_digests"], "C07 optimization must match ablated C07 bit-for-bit");
    assert_eq!(r_opt_t1["state_digests"], r_opt_t4["state_digests"], "threads=4 zero-copy scratch must match threads=1 bit-for-bit");
    assert_eq!(r_opt_t1["route_choice"]["counters"], r_abl_c07["route_choice"]["counters"]);
    assert_eq!(r_opt_t1["route_choice"]["counters"], r_opt_t4["route_choice"]["counters"]);
    assert!(
        r_opt_t1["route_choice"]["counters"]["departure_switches"].as_u64().unwrap_or(0) > 0,
        "diamond closure must exercise at least one dynamic route switch: {:?}",
        r_opt_t1["route_choice"]["counters"]
    );

    // Mid-run save/resume at 120s -> 240s via CLI
    let ckpt = tmp.join("mid_120.qim");
    let save_out = tmp.join("save.json");
    let res_out = tmp.join("resume.json");
    let st_save = Command::new(bin)
        .env_remove("METROFLOW_THREADS")
        .env_remove("RAYON_NUM_THREADS")
        .env_remove("METROFLOW_QIM_ABLATE_C06")
        .env_remove("METROFLOW_QIM_ABLATE_C07")
        .env_remove("METROFLOW_QIM_ABLATE_C08")
        .args(["--save", man_p.to_str().unwrap(), "120", law, ckpt.to_str().unwrap(), save_out.to_str().unwrap()])
        .output()
        .expect("save");
    assert!(st_save.status.success(), "{}", String::from_utf8_lossy(&st_save.stderr));
    let st_res = Command::new(bin)
        .env_remove("METROFLOW_THREADS")
        .env_remove("RAYON_NUM_THREADS")
        .env_remove("METROFLOW_QIM_ABLATE_C06")
        .env_remove("METROFLOW_QIM_ABLATE_C07")
        .env_remove("METROFLOW_QIM_ABLATE_C08")
        .args(["--resume", man_p.to_str().unwrap(), ckpt.to_str().unwrap(), "240", law, res_out.to_str().unwrap()])
        .output()
        .expect("resume");
    assert!(st_res.status.success(), "{}", String::from_utf8_lossy(&st_res.stderr));
    let r_res: Value = serde_json::from_slice(&fs::read(&res_out).unwrap()).unwrap();
    assert_eq!(
        r_res["state_digests"].as_array().unwrap().last().unwrap()["sha256"],
        r_opt_t1["state_digests"].as_array().unwrap().last().unwrap()["sha256"],
        "120s->240s save/resume must match uninterrupted dynamic-routing digest"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires METROFLOW_Q06_RAW_DIR flagship corpus"]
fn flagship_dynamic_routing_and_parallel_observers_are_bit_identical() {
    let raw_dir = require_raw_dir();
    let man_path = raw_dir.join("sim/fabric_compact_river_s11/prep_1.25/manifest.sparse.json");
    let mm_path = raw_dir.join("sim/fabric_compact_river_s11/mm_1.25.json");
    assert!(man_path.is_file(), "missing flagship manifest: {}", man_path.display());
    assert!(mm_path.is_file(), "missing flagship mm sidecar: {}", mm_path.display());

    let bin = env!("CARGO_BIN_EXE_metroflow-qim-run");
    let law = format!(
        "kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on;mm={}",
        mm_path.display()
    );

    let tmp = std::env::temp_dir().join(format!("q06_c07_obs_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let r1_p = tmp.join("r1_t1.json");
    let r4_p = tmp.join("r4_t4.json");
    let acc1 = tmp.join("acc1.json");
    let acc4 = tmp.join("acc4.json");
    let ckpt = tmp.join("state_1800.bin");
    let save_p = tmp.join("save_1800.json");
    let res_p = tmp.join("resume_3600.json");

    let run_obs = |threads: usize, out: &Path, acc: &Path| -> Value {
        let output = Command::new(bin)
            .env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08")
            .env("METROFLOW_QIM_OD_TIMES", "1800,3600")
            .env("METROFLOW_QIM_ACCESS_TIMES", "1800,3600")
            .env("METROFLOW_QIM_ACCESS_OUT", acc)
            .args([
                &format!("--threads={threads}"),
                man_path.to_str().unwrap(),
                "3600",
                out.to_str().unwrap(),
                "1800,3600",
                &law,
            ])
            .output()
            .expect("spawn metroflow-qim-run");
        assert!(
            output.status.success(),
            "threads={threads} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&fs::read(out).unwrap()).unwrap()
    };

    // Explicitly verify 1-thread sequential observer vs 4-thread Rayon parallel observer.
    let r1 = run_obs(1, &r1_p, &acc1);
    let r4 = run_obs(4, &r4_p, &acc4);

    assert_eq!(r1["threads"], 1);
    assert_eq!(r4["threads"], 4);
    assert_eq!(r1["state_digests"], r4["state_digests"]);
    assert_eq!(r1["route_choice"]["counters"], r4["route_choice"]["counters"]);
    let b1 = fs::read(&acc1).expect("acc1 written");
    let b4 = fs::read(&acc4).expect("acc4 written");
    assert_eq!(b1, b4, "mm_access_due output JSON must be byte-identical across threads=1 vs threads=4");

    let st_s = Command::new(bin)
        .env_remove("METROFLOW_THREADS")
        .env_remove("RAYON_NUM_THREADS")
        .env_remove("METROFLOW_QIM_ABLATE_C06")
        .env_remove("METROFLOW_QIM_ABLATE_C07")
        .env_remove("METROFLOW_QIM_ABLATE_C08")
        .args(["--save", man_path.to_str().unwrap(), "1800", &law, ckpt.to_str().unwrap(), save_p.to_str().unwrap()])
        .output()
        .expect("save");
    assert!(st_s.status.success(), "{}", String::from_utf8_lossy(&st_s.stderr));
    let st_r = Command::new(bin)
        .env_remove("METROFLOW_THREADS")
        .env_remove("RAYON_NUM_THREADS")
        .env_remove("METROFLOW_QIM_ABLATE_C06")
        .env_remove("METROFLOW_QIM_ABLATE_C07")
        .env_remove("METROFLOW_QIM_ABLATE_C08")
        .args(["--resume", man_path.to_str().unwrap(), ckpt.to_str().unwrap(), "3600", &law, res_p.to_str().unwrap()])
        .output()
        .expect("resume");
    assert!(st_r.status.success(), "{}", String::from_utf8_lossy(&st_r.stderr));
    let res: Value = serde_json::from_slice(&fs::read(&res_p).unwrap()).unwrap();
    let d1 = r1["state_digests"].as_array().unwrap().last().unwrap()["sha256"].as_str().unwrap();
    let d_res = res["state_digests"].as_array().unwrap().last().unwrap()["sha256"].as_str().unwrap();
    assert_eq!(d1, d_res, "save/resume at 1800s->3600s must match uninterrupted digest");

    let _ = fs::remove_dir_all(&tmp);
}
