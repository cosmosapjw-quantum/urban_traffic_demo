use metroflow_control::sha;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn fixture() -> Value {
    json!({
        "schema":"metroflow_qim_receipt_v1","time_s":300.0,"step_s":5.0,
        "manifest_sha256":"a".repeat(64),"executable_sha256":"b".repeat(64),
        "model_identity":"qim-test","original_identity":"fixture","run_spec":"kw",
        "product":{"person_legs":{"unsupported_requested":7,"completed":[0,1,0,0]}},
        "persons":{"requested":[3,1,0,7]},"vehicles":{"offered":[9,0,0],"completed":[3,0,0]},
        "cargo_kg":{"requested":0.0,"delivered":0.0},
        "hourly":[{"hour":0,"max_atoms_on_road":12.0,"max_pending":8.0,"transfers":123.0,"sinks":3.0,"admissions":9.0,"max_node_iterations":1.0,"node_iterations":8.0,"wall_s":0.1}],
        "series_per_minute":[[60,3,1,0,0,0,1],[120,12,0,1,0,0,1],[180,2,8,0,0,0,1],[240,0,0,0,0,0,1],[300,7,2,0,0,0,1]],
        "ignored":{"huge":[1,2,3]}
    })
}
fn invoke(raw: &[u8], bins: &str, parallel: bool, expected: Option<&str>) -> Output {
    let p: PathBuf = std::env::temp_dir().join(format!(
        "metroflow-replay-{}-{}.json",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&p, raw).unwrap();
    let digest = sha(raw);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_metroflow"));
    cmd.arg("qim-replay")
        .arg(&p)
        .arg(expected.unwrap_or(&digest))
        .arg(bins);
    if parallel {
        cmd.arg("--parallel");
    }
    cmd.env("RAYON_NUM_THREADS", "2");
    let out = cmd.output().unwrap();
    fs::remove_file(p).unwrap();
    out
}
fn run(v: &Value, bins: &str, parallel: bool) -> Value {
    let out = invoke(&serde_json::to_vec(v).unwrap(), bins, parallel, None);
    assert!(
        out.status.success(),
        "native replay failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn preserves_peak_and_native_ledger() {
    let v = fixture();
    let out = run(&v, "2", false);
    assert_eq!(out["schema"], "metroflow_qim_replay_v1");
    assert_eq!(out["sample_count"], 5);
    assert_eq!(out["bins"][0]["samples"], 2);
    assert_eq!(out["bins"][0]["atoms_max"], 12);
    assert_eq!(out["bins"][1]["samples"], 3);
    assert_eq!(out["bins"][1]["pending_max"], 8);
    assert_eq!(out["bins"][1]["last_s"], 300.0);
    assert_eq!(out["hourly"], v["hourly"]);
    assert_eq!(out["ledger"]["product"], v["product"]);
    assert_eq!(out["ledger"]["persons"], v["persons"]);
    assert_eq!(out["ledger"]["vehicles"], v["vehicles"]);
    assert_eq!(out["ledger"]["cargo_kg"], v["cargo_kg"]);
    assert!(out.get("ignored").is_none());
    assert!(out.get("release_accepted").is_none());
    assert_eq!(out, run(&v, "2", true));
}
#[test]
fn rejects_invalid_time_digest_and_duplicate_fields() {
    let mut v = fixture();
    v["series_per_minute"][1][0] = json!(180);
    let out = invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let raw = serde_json::to_vec(&fixture()).unwrap();
    assert!(!invoke(&raw, "2", false, Some(&"0".repeat(64)))
        .status
        .success());
    assert!(!invoke(&raw, "0", false, None).status.success());
    let s = String::from_utf8(raw).unwrap();
    let dup = s.replacen("\"hour\":0", "\"hour\":0,\"hour\":1", 1);
    assert_ne!(s, dup);
    assert!(!invoke(dup.as_bytes(), "2", false, None).status.success());
    let dup = format!("{{\"schema\":\"wrong\",{}", &s[1..]);
    assert!(!invoke(dup.as_bytes(), "2", false, None).status.success());
}
#[test]
fn empty_and_single_sample_boundaries() {
    let mut v = fixture();
    v["time_s"] = json!(30.0);
    v["series_per_minute"] = json!([]);
    let out = run(&v, "1440", false);
    assert_eq!(out["bins"], json!([]));
    v["time_s"] = json!(60.0);
    v["series_per_minute"] = json!([[60, 3, 1, 0, 0, 0, 1]]);
    let out = run(&v, "1440", false);
    assert_eq!(out["bins"].as_array().unwrap().len(), 1);
    assert_eq!(out["bins"][0]["samples"], 1);
    assert_eq!(out["bins"][0]["atoms_min"], 3);
}

#[test]
fn rejects_schema_nonintegral_and_missing_grid() {
    let mut v = fixture();
    v["schema"] = json!("metroflow_qim_restart_receipt_v1");
    assert!(!invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None)
        .status
        .success());
    let mut v = fixture();
    v["series_per_minute"][0][1] = json!(1.5);
    assert!(!invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None)
        .status
        .success());
    let mut v = fixture();
    v["hourly"][0]["max_atoms_on_road"] = json!(9007199254740993u64);
    v["series_per_minute"][0][1] = json!(9007199254740993u64);
    assert!(!invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None)
        .status
        .success());
    let mut v = fixture();
    v["series_per_minute"].as_array_mut().unwrap().pop();
    assert!(!invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None)
        .status
        .success());
    let mut v = fixture();
    v["hourly"][0]["max_atoms_on_road"] = json!(5);
    assert!(!invoke(&serde_json::to_vec(&v).unwrap(), "2", false, None)
        .status
        .success());
}
