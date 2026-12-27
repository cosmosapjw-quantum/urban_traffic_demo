//! C09 falsification tests for strict `driver_seal.json` reuse verification.
use metroflow_control::{
    qim_exec_replay::{verify_driver_seal, write_driver_seal},
    sha,
};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mf-q15-c09-seal-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn valid_day(offered: u64, exited: u64, completed: u64, on_road: u64, pending: u64) -> String {
    serde_json::to_string_pretty(&json!({
        "time_s": 86400.0,
        "admission": "whole-footprint",
        "replica_scale": 1,
        "state_digests": [{
            "time_s": 86400.0,
            "sha256": sha(b"state"),
            "cells": {
                "mass": [on_road as f64],
                "pending": [pending as f64],
                "entered": [offered as f64],
                "exited": [exited as f64],
                "speed": [5.0]
            },
            "totals": [offered as f64, exited as f64],
            "ledger": [[offered as f64, exited as f64], [0.0, 0.0], [0.0, 0.0]],
            "stuck_census": {
                "t": 86400.0,
                "admission": "whole-footprint",
                "law": "kinematic-wave-holes-finite-response",
                "heads_waiting_physical": 0,
                "heads_waiting_reservation": 0,
                "heads_claimed_in_service": 0,
                "heads_partly_served_unclaimed": 0,
                "physical_gridlock_cycles": 0,
                "cells_in_physical_cycles": 0,
                "cycles": [],
                "reservation_examples": [],
                "held_total_m": 0.0
            }
        }],
        "vehicles": {
            "modes": ["car", "freight", "bus"],
            "offered": [offered, 0, 0],
            "completed": [completed, 0, 0],
            "on_road": on_road,
            "pending_entry": pending
        },
        "road_totals": [offered as f64, exited as f64],
        "road_ledger_by_class": [[offered as f64, exited as f64], [0.0, 0.0], [0.0, 0.0]]
    }))
    .unwrap()
}

#[test]
fn driver_seal_accepts_valid_and_rejects_partial_truncated_wrong_input_and_forged_ledger() {
    let d = tmp_dir("main");
    let man = d.join("manifest.json");
    let man_other = d.join("manifest_other.json");
    let mm = d.join("mm.json");
    let day = d.join("day.json");
    let locks = d.join("locks.json");
    let seal = d.join("driver_seal.json");

    fs::write(&man, b"{\"m\":1}").unwrap();
    fs::write(&man_other, b"{\"m\":2}").unwrap();
    fs::write(&mm, b"{\"mm\":1}").unwrap();
    fs::write(&day, valid_day(10, 10, 10, 0, 0)).unwrap();
    fs::write(&locks, b"{\"locked_end\":0}").unwrap();

    let exe_sha = sha(b"solver-v154");
    let spec = "kinematic-wave;admit=offer";
    let dts = [86400.0];
    let inputs = [("manifest", man.as_path()), ("mm", mm.as_path())];
    let outputs = [("day.json", day.as_path()), ("locks.json", locks.as_path())];

    // 0. Missing seal (e.g. partial copy / pre-C09 bare outputs) must fail
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_err());

    // 1. Valid seal succeeds
    write_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).unwrap();
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_ok());

    // 2. Different input with same executable_sha256 & time_s must fail
    let wrong_inputs = [("manifest", man_other.as_path()), ("mm", mm.as_path())];
    assert!(verify_driver_seal(&seal, &exe_sha, &wrong_inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_err());

    // 3. Altered spec or threads must fail
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, "kinematic-wave;cycle_guard=off", 1, 86400.0, &dts, &outputs, Some(&day)).is_err());
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, spec, 8, 86400.0, &dts, &outputs, Some(&day)).is_err());

    // 4. Partial directory (missing locks.json) must fail
    fs::remove_file(&locks).unwrap();
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_err());
    fs::write(&locks, b"{\"locked_end\":0}").unwrap();

    // 5. Truncated/corrupted output file must fail
    fs::write(&locks, b"{\"locked_").unwrap();
    assert!(verify_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_err());
    fs::write(&locks, b"{\"locked_end\":0}").unwrap();

    // 6. Forged conservation ledger (even if re-sealed) must fail
    fs::write(&day, valid_day(10, 9, 9, 0, 0)).unwrap();
    assert!(write_driver_seal(&seal, &exe_sha, &inputs, spec, 1, 86400.0, &dts, &outputs, Some(&day)).is_err());

    let _ = fs::remove_dir_all(&d);
}
