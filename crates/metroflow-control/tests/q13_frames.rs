//! Public spatial audit exercises all frames, including a non-sampled delta.
use serde_json::{json, Value};
use std::{fs, process::Command};

#[test]
fn replay_checks_every_frame_and_requires_censor_marker() {
    let dir = std::env::temp_dir().join(format!("q13-frame-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut sp = json!({"link_count":1,"frames":[],"unobserved_digest_times_s":[86400.0]});
    let mut day = json!({"series_per_minute":[],"state_digests":[],"transit_row_parent_links":[0],"transit_row_orig_cells":1});
    for i in 1..=95 {
        let time = i as f64 * 900.;
        let (encoding, rows) = if i == 1 {
            ("dense", json!([[2, 0, 2, 0, 0.0]]))
        } else {
            ("delta", json!([]))
        };
        sp["frames"].as_array_mut().unwrap().push(json!({"time_s":time,"total_atoms":2,"total_pending":0,"encoding":encoding,"rows":rows}));
        day["series_per_minute"]
            .as_array_mut()
            .unwrap()
            .push(json!([time, 2, 0]));
        day["state_digests"].as_array_mut().unwrap().push(json!({"time_s":time,"cells":{"mass":[1,1],"pending":[0,0],"entered":[1,1],"exited":[0,0]}}));
    }
    let audit = |s: &Value, d: &Value| {
        fs::write(dir.join("sp"), s.to_string()).unwrap();
        fs::write(dir.join("day"), d.to_string()).unwrap();
        Command::new(env!("CARGO_BIN_EXE_metroflow-q10-product-integration"))
            .current_dir(&dir)
            .args(["--audit-frames", "sp", "day", "folded"])
            .output()
            .unwrap()
    };
    let ok = audit(&sp, &day);
    assert!(ok.status.success(), "{:?}", ok.stderr);
    assert_eq!(
        serde_json::from_slice::<Value>(&ok.stdout).unwrap()["ledger_frames_verified"],
        95
    );
    let mut bad = day.clone();
    bad["state_digests"][12]["cells"]["entered"][1] = json!(2);
    assert!(!audit(&sp, &bad).status.success());
    let mut repeated = sp.clone();
    repeated["frames"][13]["rows"] = json!([[0, [2, 0, 2, 0, 0.0]], [0, [2, 0, 2, 0, 0.0]]]);
    assert!(!audit(&repeated, &day).status.success());
    sp["unobserved_digest_times_s"] = json!([]);
    assert!(!audit(&sp, &day).status.success());
    fs::remove_dir_all(dir).unwrap();
}
