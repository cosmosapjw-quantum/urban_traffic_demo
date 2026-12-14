use _metroflow_rust::q10_event_skip::{
    run_q10_strict_negative_suite, run_q10_strict_positive_suite,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn c04_positive_strict_elision_branch_is_exercised_and_sound() {
    let rep = run_q10_strict_positive_suite(2_000);
    assert_eq!(rep["trials"], 2_000);
    assert_eq!(rep["strict_candidates"], 2_000);
    assert_eq!(rep["eligible_count"], 2_000);
    assert!(
        rep["strict_holds"].as_u64().unwrap() > 500,
        "expected > 500 strict holds: {rep}"
    );
    assert!(
        rep["strict_extra_elisions"].as_u64().unwrap() > 200,
        "expected > 200 strict extra elisions: {rep}"
    );
    assert_eq!(
        rep["missed_sink_events"], 0,
        "strict elision missed sink events: {rep}"
    );
    assert_eq!(
        rep["basic_implies_strict_violations"], 0,
        "basic => strict monotonicity violated: {rep}"
    );
    assert_eq!(rep["qim_check_failures"], 0, "qim_check failed: {rep}");
}

#[test]
fn c04_negative_premises_ulp_guard_and_observer_fault_injection() {
    let rep = run_q10_strict_negative_suite();
    assert_eq!(rep["no_clock_events_rejected"], true, "{rep}");
    assert_eq!(
        rep["no_clock_events_legacy_basic_false_positive"], true,
        "closed endpoint witness must show legacy basic check returns true: {rep}"
    );
    assert!(
        rep["no_clock_events_closed_endpoint_sinks_emitted"]
            .as_u64()
            .unwrap()
            >= 1,
        "closed endpoint witness must actually emit a sink when !clock_events: {rep}"
    );
    assert!(
        rep["observer_fault_injection_missed_sinks"]
            .as_u64()
            .unwrap()
            >= 1,
        "observer must catch missed sink on unsound predicate: {rep}"
    );
    assert_eq!(rep["no_clock_anchors_rejected"], true, "{rep}");
    assert_eq!(rep["dt_zero_rejected"], true, "{rep}");
    assert_eq!(rep["dt_neg_rejected"], true, "{rep}");
    assert_eq!(rep["dt_nan_rejected"], true, "{rep}");
    assert_eq!(rep["dt_sub_ulp_rejected"], true, "{rep}");
    assert_eq!(rep["v03_bulk_rejected"], true, "{rep}");
    assert_eq!(rep["fractional_v2_rejected"], true, "{rep}");
    assert_eq!(rep["ulp_upward_rounding_guard_rejected_sink"], true, "{rep}");
}

fn synthetic_c04_manifest() -> Value {
    // Self-contained 7-link fixture based on `fixtures/native_declaration.json` with a red/green
    // signal [20s cycle, 5s green] on sink link `bz` and demand spanning both halves of the day
    // around t = 43,200 s so `strict_extra_elisions > 0` fires in the real `metroflow-qim-run`
    // engine and save/resume crosses live queued traffic at 43,200 s.
    let mut m: Value = serde_json::from_slice(
        &fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/native_declaration.json"),
        )
        .expect("read native_declaration.json"),
    )
    .expect("parse native_declaration.json");
    m["calendar"]["config"] = json!([86400, 0, 0, 10, 86400]);
    m["calendar"]["homes"] = json!([[1, 200, 0]]);
    m["calendar"]["freight"] = json!([]);
    m["calendar"]["profiles"] = json!([
        [[43000, 43400, 1]],
        [[43500, 43900, 1]],
        [[43100, 43500, 1]]
    ]);
    m["calendar"]["targets"] = json!([[3, 0, 1, 40, 1000, false, [[2, 1000]]]]);
    m["static"]["step_s"] = json!(1.0);
    m["static"]["event_budget"] = json!(200000);
    m["static"]["record_budget"] = json!(200000);
    m["static"]["activities"] = json!([
        ["\"home\"", "home", "o", "o", [[0, 1]], [[0, 1]], 0],
        ["\"job\"", "job", "z", "z", [[0, 1]], [[0, 1]], 0]
    ]);
    m["static"]["depot_node_or_None"] = json!("o");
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
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [250.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [250.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [100.0, 10.0, 2.0, 2.0, 400.0, 1.0],
        [150.0, 10.0, 2.0, 2.0, 400.0, 1.0]
    ]);
    m["static"]["signals"] = json!([null, null, null, null, null, [20.0, 5.0, 0.0], null]);
    m["static"]["incoming"] = json!([[6], [0], [1], [3], [2, 4], [5]]);
    m["static"]["windows"] = json!([]);
    m["static"]["corridor_routes"] = json!([["out", ["oa", "ac", "cb", "bz"]], ["back", ["zo"]]]);
    m
}

fn run_qim_cli(
    manifest: &PathBuf,
    args: &[&str],
    fast: bool,
) -> Value {
    let bin = env!("CARGO_BIN_EXE_metroflow-qim-run");
    let mut cmd = Command::new(bin);
    cmd.env_remove("METROFLOW_QIM_EVENT_FAST");
    if fast {
        cmd.env("METROFLOW_QIM_EVENT_FAST", "1");
    }
    cmd.args(args);
    let out = cmd.output().expect("spawn metroflow-qim-run");
    assert!(
        out.status.success(),
        "metroflow-qim-run failed (manifest={}): stdout={} stderr={}",
        manifest.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("parse metroflow-qim-run json")
}

#[test]
fn c04_engine_cli_plain_fast_threads_and_43200s_resume_parity() {
    let tmp = std::env::temp_dir().join(format!(
        "metroflow_c04_parity_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&tmp).expect("create temp dir");
    let manifest_path = tmp.join("manifest.json");
    fs::write(
        &manifest_path,
        serde_json::to_vec(&synthetic_c04_manifest()).unwrap(),
    )
    .expect("write manifest");

    let spec = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors";
    let m_str = manifest_path.to_str().unwrap();

    let plain_t1_out = tmp.join("plain_t1.json");
    let fast_t1_out = tmp.join("fast_t1.json");
    let fast_t8_out = tmp.join("fast_t8.json");
    let ckpt_path = tmp.join("mid_43200.qim");
    let save_out = tmp.join("save_43200.json");
    let resume_out = tmp.join("resume_86400.json");

    let plain_t1 = run_qim_cli(
        &manifest_path,
        &[
            "--threads=1",
            m_str,
            "86400",
            plain_t1_out.to_str().unwrap(),
            "43200,86400",
            spec,
        ],
        false,
    );
    let fast_t1 = run_qim_cli(
        &manifest_path,
        &[
            "--threads=1",
            m_str,
            "86400",
            fast_t1_out.to_str().unwrap(),
            "43200,86400",
            spec,
        ],
        true,
    );
    let fast_t8 = run_qim_cli(
        &manifest_path,
        &[
            "--threads=8",
            m_str,
            "86400",
            fast_t8_out.to_str().unwrap(),
            "43200,86400",
            spec,
        ],
        true,
    );
    let _save_half = run_qim_cli(
        &manifest_path,
        &[
            "--threads=1",
            "--save",
            m_str,
            "43200",
            spec,
            ckpt_path.to_str().unwrap(),
            save_out.to_str().unwrap(),
        ],
        true,
    );
    let _resume_half = run_qim_cli(
        &manifest_path,
        &[
            "--threads=1",
            "--resume",
            m_str,
            ckpt_path.to_str().unwrap(),
            "86400",
            spec,
            resume_out.to_str().unwrap(),
        ],
        true,
    );

    let read_val = |p: &PathBuf| -> Value {
        serde_json::from_slice(&fs::read(p).expect("read out json")).expect("parse out json")
    };
    let d_plain_t1 = read_val(&plain_t1_out);
    let d_fast_t1 = read_val(&fast_t1_out);
    let d_fast_t8 = read_val(&fast_t8_out);
    let d_save = read_val(&save_out);
    let d_resume = read_val(&resume_out);

    // 1. State digest parity across plain t1, fast t1, fast t8, and 43,200 s save/resume!
    assert_eq!(d_plain_t1["state_digests"], d_fast_t1["state_digests"]);
    assert_eq!(d_plain_t1["state_digests"], d_fast_t8["state_digests"]);
    assert_eq!(
        d_plain_t1["state_digests"][0]["sha256"],
        d_save["sha256"],
        "43200s save sha256 mismatch"
    );
    assert_eq!(
        d_save["sha256"], d_resume["resumed_state_sha256"],
        "resumed sha256 mismatch"
    );
    assert_eq!(
        d_plain_t1["state_digests"][1]["sha256"],
        d_resume["state_digests"][0]["sha256"],
        "86400s resumed end sha256 mismatch"
    );
    // 2. Scientific ledger & logical clock parity!
    assert_eq!(d_plain_t1["ledger"], d_fast_t1["ledger"]);
    assert_eq!(d_plain_t1["ledger"], d_fast_t8["ledger"]);
    assert_eq!(d_plain_t1["ledger"], d_resume["ledger"]);
    assert_eq!(
        d_plain_t1["clock_event_audit"]["boundary_visits"],
        d_fast_t1["clock_event_audit"]["boundary_visits"]
    );
    assert_eq!(
        d_plain_t1["clock_event_audit"]["prefix_replays"],
        d_fast_t1["clock_event_audit"]["prefix_replays"]
    );
    assert_eq!(d_plain_t1["threads"], 1);
    assert_eq!(d_fast_t1["threads"], 1);
    assert_eq!(d_fast_t8["threads"], 8);
    assert_eq!(d_save["event_fast_active"], true);
    let _ = (plain_t1, fast_t1, fast_t8);

    // 3. Genuine strict_extra_elisions > 0 and missed_sink_events == 0 in the real engine!
    let ew_full = &d_fast_t1["event_work"];
    assert!(d_plain_t1.get("event_work").is_none());
    assert!(
        ew_full["strict_candidates"].as_u64().unwrap() > 0,
        "expected strict_candidates > 0: {ew_full}"
    );
    assert!(
        ew_full["strict_holds"].as_u64().unwrap() > 0,
        "expected strict_holds > 0: {ew_full}"
    );
    assert!(
        ew_full["strict_extra_elisions"].as_u64().unwrap() > 0,
        "expected strict_extra_elisions > 0 in real engine run: {ew_full}"
    );
    assert_eq!(
        ew_full["missed_sink_events"].as_u64().unwrap(),
        0,
        "missed_sink_events must be 0: {ew_full}"
    );

    // 4. Exact interval additivity across 43,200 s save/resume!
    let ew_1 = &d_save["event_work"];
    let ew_2 = &d_resume["event_work"];
    for k in [
        "visits",
        "replays",
        "skipped_settlements",
        "direct_steps",
        "road_evaluations",
        "snapshots",
        "strict_candidates",
        "strict_holds",
        "strict_extra_elisions",
        "missed_sink_events",
    ] {
        assert_eq!(
            ew_1[k].as_u64().unwrap() + ew_2[k].as_u64().unwrap(),
            ew_full[k].as_u64().unwrap(),
            "save/resume additivity failed for {k}: half1={ew_1} half2={ew_2} full={ew_full}"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}
