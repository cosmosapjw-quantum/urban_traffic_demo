use serde_json::{json, Value};
use std::{fs, process::Command};

#[test]
fn corpus_verifier_checks_bytes_paths_and_attribution() {
    let root = std::env::temp_dir().join(format!("metroflow-corpus-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let raw = root.join("raw");
    fs::create_dir(&raw).unwrap();
    fs::write(raw.join("input"), b"abc").unwrap();
    fs::write(root.join("outside"), b"abc").unwrap();
    let manifest = root.join("manifest.json");
    let good = json!({"schema":"metroflow_external_corpus_v1",
        "osm_attribution":"© OpenStreetMap contributors, ODbL 1.0",
        "files":[{"path":"input","kind":"osm","bytes":3,"sha256":metroflow_control::sha(b"abc")}]});
    let verify = |value: &Value| {
        fs::write(&manifest, serde_json::to_vec(value).unwrap()).unwrap();
        Command::new(env!("CARGO_BIN_EXE_metroflow"))
            .args(["corpus", "verify", "--raw-dir"])
            .arg(&raw)
            .arg("--manifest")
            .arg(&manifest)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(verify(&good));
    for (field, value) in [
        ("path", json!("missing")),
        ("path", json!("../outside")),
        ("bytes", json!(2)),
        ("sha256", json!(metroflow_control::sha(b"abd"))),
    ] {
        let mut invalid = good.clone();
        invalid["files"][0][field] = value;
        assert!(!verify(&invalid), "{field}");
    }
    let mut invalid = good.clone();
    invalid["osm_attribution"] = json!("");
    assert!(!verify(&invalid));
    fs::remove_dir_all(root).unwrap();
}
