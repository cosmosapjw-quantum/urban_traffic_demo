//! Public spatial audit exercises all 96 frames (and opt-in legacy 95-frame mode),
//! including speed/state_sha256 tamper rejection, stationary final frames, and duplicate deltas.
use serde_json::{json, Value};
use std::{fs, process::Command};

fn make_fixture(count: usize, stationary_tail: bool) -> (Value, Value) {
    let unobserved = if count == 95 { json!([86400.0]) } else { json!([]) };
    let mut sp = json!({"link_count":1,"frames":[],"unobserved_digest_times_s":unobserved});
    let mut day = json!({"series_per_minute":[],"state_digests":[],"transit_row_parent_links":[0],"transit_row_orig_cells":1});
    for i in 1..=count {
        let time = i as f64 * 900.;
        let sha = format!("{:064x}", i);
        let (encoding, rows, m1, v1, e1, o1) = if i == 1 {
            ("dense", json!([[2, 0, 2, 0, 6.0]]), 1u64, 5.0_f64, 1u64, 0u64)
        } else if i == count && !stationary_tail {
            // Moving final interval: physical link + busrow change between 85,500 and 86,400 s.
            ("delta", json!([[0, [1, 0, 3, 2, 8.0]]]), 1u64, 8.0_f64, 2u64, 1u64)
        } else {
            ("delta", json!([]), 1u64, 5.0_f64, 1u64, 0u64)
        };
        let (m0, v0, e0, o0) = if i == count && !stationary_tail {
            (0u64, 0.0_f64, 1u64, 1u64)
        } else {
            (1u64, 7.0_f64, 1u64, 0u64)
        };
        let total = m0 + m1;
        sp["frames"].as_array_mut().unwrap().push(json!({
            "time_s": time,
            "state_sha256": sha,
            "total_atoms": total,
            "total_pending": 0,
            "max_atoms": total,
            "nonempty_links": usize::from(total > 0),
            "encoding": encoding,
            "rows": rows
        }));
        day["series_per_minute"].as_array_mut().unwrap().push(json!([time, total, 0]));
        day["state_digests"].as_array_mut().unwrap().push(json!({
            "time_s": time,
            "sha256": sha,
            "cells": {
                "mass": [m0, m1],
                "pending": [0, 0],
                "entered": [e0, e1],
                "exited": [o0, o1],
                "speed": [v0, v1]
            }
        }));
    }
    (sp, day)
}

#[test]
fn replay_checks_all_96_frames_tamper_and_legacy_95_gate() {
    let dir = std::env::temp_dir().join(format!("q14-frame-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let audit = |s: &Value, d: &Value, legacy: bool| {
        fs::write(dir.join("sp"), s.to_string()).unwrap();
        fs::write(dir.join("day"), d.to_string()).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_metroflow-q10-product-integration"));
        cmd.current_dir(&dir).args(["--audit-frames", "sp", "day", "folded"]);
        if legacy {
            cmd.arg("--legacy-95");
        }
        cmd.output().unwrap()
    };

    // Moving final interval (85,500 != 86,400) passes strict 96-frame audit.
    let (sp_mov, day_mov) = make_fixture(96, false);
    let ok = audit(&sp_mov, &day_mov, false);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let out_v: Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(out_v["ledger_frames_verified"], 96);
    assert!(out_v["checked_frames"]["last_86400s"].is_object());

    // Stationary final interval (85,500 == 86,400, empty delta) also passes.
    let (sp_stat, day_stat) = make_fixture(96, true);
    let ok_stat = audit(&sp_stat, &day_stat, false);
    assert!(ok_stat.status.success(), "{}", String::from_utf8_lossy(&ok_stat.stderr));

    // Speed-only tamper at frame 95 must fail.
    let mut bad_spd = sp_mov.clone();
    bad_spd["frames"][95]["rows"][0][1][4] = json!(8.5);
    assert!(!audit(&bad_spd, &day_mov, false).status.success());

    // Hash-only tamper at frame 95 must fail.
    let mut bad_sha = sp_mov.clone();
    bad_sha["frames"][95]["state_sha256"] = json!("f".repeat(64));
    assert!(!audit(&bad_sha, &day_mov, false).status.success());

    // Cloned penultimate frame (replacing 86,400 s state with 85,500 s) must fail.
    let mut cloned = sp_mov.clone();
    cloned["frames"][95]["rows"] = json!([]);
    cloned["frames"][95]["total_atoms"] = json!(2);
    assert!(!audit(&cloned, &day_mov, false).status.success());

    // Ledger mismatch and duplicate delta link must fail.
    let mut bad_day = day_mov.clone();
    bad_day["state_digests"][12]["cells"]["entered"][1] = json!(2);
    assert!(!audit(&sp_mov, &bad_day, false).status.success());
    let mut repeated = sp_mov.clone();
    repeated["frames"][13]["rows"] = json!([[0, [2, 0, 2, 0, 6.0]], [0, [2, 0, 2, 0, 6.0]]]);
    assert!(!audit(&repeated, &day_mov, false).status.success());

    // Legacy 95-frame payload fails closed by default, passes ONLY with --legacy-95.
    let (mut sp95, day95) = make_fixture(95, true);
    assert!(!audit(&sp95, &day95, false).status.success());
    let ok95 = audit(&sp95, &day95, true);
    assert!(ok95.status.success(), "{}", String::from_utf8_lossy(&ok95.stderr));
    assert_eq!(serde_json::from_slice::<Value>(&ok95.stdout).unwrap()["ledger_frames_verified"], 95);
    sp95["unobserved_digest_times_s"] = json!([]);
    assert!(!audit(&sp95, &day95, true).status.success());

    let _ = fs::remove_dir_all(dir);
}
