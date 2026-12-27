//! Permanent Q16 C05 regression suite (`A03` + `A04`):
//! - 1-to-1 bijection between `state_digests` and `frames` (rejects extra 97th digest).
//! - Pre-fold raw cell integer, `entered - exited == mass`, and cross-frame monotonicity
//!   checks across dedicated bus rows before folding (`raw_balance`, `raw_fraction`).
//! - Simultaneous raw+display SHA forgery detection against external expected terminal SHA.
//! - Short-horizon (`120 s` `30,90,120`) `audit_spatial_any_horizon`.
use metroflow_control::qim_frame_audit::{audit_frames_strict, audit_spatial_any_horizon};
use serde_json::{json, Value};

fn folded_96() -> (Value, Value) {
    let mut sp = json!({
        "link_count": 2,
        "frames": [],
        "unobserved_digest_times_s": []
    });
    let mut day = json!({
        "transit_row_parent_links": [1],
        "transit_row_orig_cells": 2,
        "series_per_minute": [],
        "state_digests": []
    });
    for i in 1..=96 {
        let t = i as f64 * 900.0;
        let sha = format!("{i:064x}");
        // Link 0: mass 0, Link 1: mass 1 (entered 1, exited 0), Bus child (parent 1): mass 1 (entered 1, exited 0)
        // Folded Link 1 has mass 2, entered 2, exited 0.
        sp["frames"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "state_sha256": sha,
            "total_atoms": 2,
            "total_pending": 0,
            "nonempty_links": 1,
            "max_atoms": 2,
            "encoding": "dense",
            "rows": [[0, 0, 0, 0, 5.0], [2, 0, 2, 0, 6.0]]
        }));
        day["series_per_minute"].as_array_mut().unwrap().push(json!([t, 2, 0]));
        day["state_digests"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "sha256": sha,
            "cells": {"mass": [0, 1, 1], "pending": [0, 0, 0], "entered": [0, 1, 1], "exited": [0, 0, 0], "speed": [5.0, 6.0, 6.0]}
        }));
    }
    (sp, day)
}

#[test]
fn a04_rejects_duplicate_digest_raw_balance_raw_fraction_and_swaps() {
    let (sp0, day0) = folded_96();
    assert!(audit_frames_strict(&sp0, &day0, true, false).is_ok());

    // 1. duplicate_digest: 97th raw digest appended with distinct hash
    let (sp, mut day) = folded_96();
    let mut extra = day["state_digests"][95].clone();
    extra["sha256"] = json!("f".repeat(64));
    day["state_digests"].as_array_mut().unwrap().push(extra);
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 2. duplicate_digest with identical hash
    let (sp, mut day) = folded_96();
    let extra2 = day["state_digests"][95].clone();
    day["state_digests"].as_array_mut().unwrap().push(extra2);
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 3. raw_balance: raw entered [0, 0, 2] with mass [0, 1, 1] (folded sum unchanged == 2!)
    let (sp, mut day) = folded_96();
    day["state_digests"][95]["cells"]["entered"] = json!([0, 0, 2]);
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 4. raw_fraction: raw entered [0, 0.5, 1.5] with mass [0, 1, 1] (folded sum unchanged == 2!)
    let (sp, mut day) = folded_96();
    day["state_digests"][95]["cells"]["entered"] = json!([0, 0.5, 1.5]);
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 5. non-monotonic cumulative entered/exited across frames (valid single-frame balance!)
    let (mut sp, mut day) = folded_96();
    day["state_digests"][50]["cells"]["entered"] = json!([0, 2, 1]);
    day["state_digests"][50]["cells"]["exited"] = json!([0, 1, 0]);
    sp["frames"][50]["rows"] = json!([[0, 0, 0, 0, 5.0], [2, 0, 3, 1, 6.0]]);
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 6. swapped timestamps between frame 10 and frame 11
    let (mut sp, mut day) = folded_96();
    let t10 = sp["frames"][10]["time_s"].clone();
    let t11 = sp["frames"][11]["time_s"].clone();
    sp["frames"][10]["time_s"] = t11.clone();
    sp["frames"][11]["time_s"] = t10.clone();
    day["state_digests"][10]["time_s"] = t11;
    day["state_digests"][11]["time_s"] = t10;
    assert!(audit_frames_strict(&sp, &day, true, false).is_err());

    // 7. simultaneous raw + display SHA forgery rejected against external expected terminal SHA
    let (mut sp, mut day) = folded_96();
    let forged = "e".repeat(64);
    sp["frames"][95]["state_sha256"] = json!(forged);
    day["state_digests"][95]["sha256"] = json!(forged);
    assert!(audit_spatial_any_horizon(&sp, &day, 86400.0, &format!("{:064x}", 96)).is_err());
}

#[test]
fn a04_short_horizon_bijection_and_zero_occupancy_pass() {
    let sha1 = "1".repeat(64);
    let sha2 = "2".repeat(64);
    let sp = json!({
        "link_count": 2,
        "unobserved_digest_times_s": [],
        "frames": [
            {"time_s": 30.0, "state_sha256": sha1, "total_atoms": 0, "total_pending": 0, "nonempty_links": 0, "max_atoms": 0, "encoding": "dense", "rows": [[0,0,0,0,5.0],[0,0,0,0,5.0]]},
            {"time_s": 120.0, "state_sha256": sha2, "total_atoms": 0, "total_pending": 0, "nonempty_links": 0, "max_atoms": 0, "encoding": "delta", "rows": []}
        ]
    });
    let day = json!({
        "series_per_minute": [[60.0, 0, 0], [120.0, 0, 0]],
        "state_digests": [
            {"time_s": 30.0, "sha256": sha1, "cells": {"mass":[0,0],"pending":[0,0],"entered":[0,0],"exited":[0,0],"speed":[5.0,5.0]}},
            {"time_s": 120.0, "sha256": sha2, "cells": {"mass":[0,0],"pending":[0,0],"entered":[0,0],"exited":[0,0],"speed":[5.0,5.0]}}
        ]
    });
    let res = audit_spatial_any_horizon(&sp, &day, 120.0, &sha2).unwrap();
    assert_eq!(res["frames"], 2);
}
