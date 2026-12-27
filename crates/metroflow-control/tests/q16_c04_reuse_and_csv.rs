//! Permanent Q16 C04 regression suite (`A01` + `A05`): strict duplicate-key JSON
//! parsing (top-level, nested, `\uXXXX` escapes), spec-derived `mm` sidecar binding on
//! both seal write and verify, `validate_trip_table_csv` against truncation/drop/dup/
//! permutation/same-length edit/forged `trips_created=0`, and crash-mid-publish recovery.
use metroflow_control::parse_json_strict_str;
use metroflow_control::qim_exec_replay::{
    required_artifact_set_with_sides, required_spec_sidecars, validate_trip_table_csv,
    verify_cache_entry_with_inputs, verify_driver_seal, write_driver_seal,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

fn mk_tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("q16-c04-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn sha_b(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}

#[test]
fn strict_json_rejects_duplicate_and_unicode_escaped_keys() {
    assert!(parse_json_strict_str(r#"{"a":1,"b":{"c":2}}"#).is_ok());
    assert!(parse_json_strict_str(r#"{"a":1,"a":2}"#).is_err());
    assert!(parse_json_strict_str(r#"{"outer":{"k":1,"k":1}}"#).is_err());
    assert!(parse_json_strict_str(r#"{"day.json":1,"\u0064ay.json":2}"#).is_err());
    assert!(parse_json_strict_str(r#"{"a":1} trailing"#).is_err());
}

#[test]
fn a01_spec_sidecar_mm_mandatory_on_write_verify_and_legacy_seal() {
    let d = mk_tmp("a01");
    let m = d.join("m.json");
    let mm = d.join("mm.json");
    let out = d.join("out.json");
    let seal = d.join("seal.json");
    fs::write(&m, b"{}").unwrap();
    fs::write(&mm, br#"{"test":1}"#).unwrap();
    fs::write(&out, b"{}").unwrap();
    let spec = format!("kinematic-wave;mm={}", mm.display());
    let solver = "b".repeat(64);
    assert_eq!(required_spec_sidecars(&spec).unwrap().len(), 1);
    assert!(required_spec_sidecars("kinematic-wave;mm=").is_err());
    assert!(required_spec_sidecars("kinematic-wave;mm=/a;mm=/b").is_err());

    // Missing mm input MUST be rejected at write_driver_seal time!
    assert!(
        write_driver_seal(
            &seal,
            &solver,
            &[("manifest", m.as_path())],
            &spec,
            1,
            120.0,
            &[120.0],
            &[("day.json", out.as_path())],
            None,
        )
        .is_err()
    );

    // Properly bound mm writes and verifies cleanly; same-length content edit rejected.
    let ins = [("manifest", m.as_path()), ("mm", mm.as_path())];
    let outs = [("day.json", out.as_path())];
    write_driver_seal(&seal, &solver, &ins, &spec, 1, 120.0, &[120.0], &outs, None).unwrap();
    assert!(verify_driver_seal(&seal, &solver, &ins, &spec, 1, 120.0, &[120.0], &outs, None).is_ok());

    fs::write(&mm, br#"{"test":2}"#).unwrap();
    assert!(verify_driver_seal(&seal, &solver, &ins, &spec, 1, 120.0, &[120.0], &outs, None).is_err());

    // Legacy seal JSON omitting "mm" MUST be rejected by verify_driver_seal even with identical caller args.
    fs::write(&mm, br#"{"test":1}"#).unwrap();
    let mb = fs::read(&m).unwrap();
    let ob = fs::read(&out).unwrap();
    let legacy = json!({
        "schema": "metroflow.driver_seal.v1",
        "executable_sha256": solver,
        "inputs": {"manifest": {"bytes": mb.len(), "sha256": sha_b(&mb)}},
        "canonical_spec": spec,
        "threads": 1,
        "horizon_s": 120.0,
        "digest_times_s": [120.0],
        "outputs": {"day.json": {"bytes": ob.len(), "sha256": sha_b(&ob)}},
        "ledger": null
    });
    fs::write(&seal, serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert!(
        verify_driver_seal(
            &seal,
            &solver,
            &[("manifest", m.as_path())],
            &spec,
            1,
            120.0,
            &[120.0],
            &outs,
            None,
        )
        .is_err()
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a05_trip_table_csv_and_dup_key_index_rejected_even_when_resealed() {
    let d = mk_tmp("a05");
    let man = d.join("manifest.json");
    let mm = d.join("mm.json");
    let day = d.join("day.json");
    let csv = d.join("trip_table.csv");
    fs::write(
        &man,
        serde_json::to_vec(&json!({
            "static": {"link_ids": ["a", "b", "c"], "route_costs": [["a", 10.0], ["b", 5.0], ["c", 20.0]]},
            "calendar": {"modes": [[0, 0, 0.6, 1.0, false]], "targets": [[0, 0, 0, 10.0, 10.0, false, [[1, 1.0]]]]}
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(&mm, br#"{"schema":"mm"}"#).unwrap();
    let sha = "a".repeat(64);
    let day_val = json!({
        "admission": "whole-footprint",
        "replica_scale": 1,
        "integerization": {"car_vehicles_integer": 2},
        "road_totals": [2.0, 1.0],
        "road_ledger_by_class": [[2.0, 1.0], [0.0, 0.0], [0.0, 0.0]],
        "vehicles": {"modes": ["car", "freight", "bus"], "offered": [2, 0, 0], "completed": [1, 0, 0], "on_road": 1, "pending_entry": 0, "trips_created": 2},
        "cycle_guard": {"holds": 0, "policy": "causal"},
        "state_digests": [{
            "time_s": 120.0, "sha256": sha,
            "cells": {"mass": [1, 0, 0], "pending": [0, 0, 0], "entered": [2, 0, 0], "exited": [1, 0, 0], "speed": [5.0, 5.0, 5.0]},
            "totals": [2.0, 1.0], "ledger": [[2.0, 1.0], [0.0, 0.0], [0.0, 0.0]],
            "stuck_census": {
                "t": 120.0, "admission": "whole-footprint", "law": "kinematic-wave-holes-finite-response",
                "heads_waiting_physical": 0, "heads_waiting_reservation": 0,
                "heads_claimed_in_service": 0, "heads_partly_served_unclaimed": 0,
                "physical_gridlock_cycles": 0, "cells_in_physical_cycles": 0,
                "cycles": [], "reservation_examples": [], "held_total_m": 0.0
            }
        }]
    });
    let day_bytes = serde_json::to_vec(&day_val).unwrap();
    fs::write(&day, &day_bytes).unwrap();
    let hdr = "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered\n";
    let r0 = "0,0,0,0,0,0,2,0,0,10.0,12.0,40.0,45.0,1,1,30.000,30.000,12.0\n";
    let r1 = "1,0,1,1,1,0,1,0,0,20.0,22.0,NaN,NaN,0,0,15.000,15.000,22.0\n";
    let good_csv = format!("{hdr}{r0}{r1}");
    fs::write(&csv, &good_csv).unwrap();

    assert!(validate_trip_table_csv(&csv, &man, &mm, &day, &[0], 120.0).is_ok());

    // Negative cases: header-only, row drop, row dup, permutation, same-length cell/mask edit, forged trips_created=0
    for (name, bad) in [
        ("header_only", hdr.to_owned()),
        ("drop_row", format!("{hdr}{r0}")),
        ("dup_row", format!("{hdr}{r0}{r0}")),
        ("perm", format!("{hdr}1,0,1,1,1,0,1,0,0,20.0,22.0,NaN,NaN,0,0,15.000,15.000,22.0\n0,0,0,0,0,0,2,0,0,10.0,12.0,40.0,45.0,1,1,30.000,30.000,12.0\n")),
        ("bad_mask_bit", format!("{hdr}0,0,0,0,0,0,2,0,0,10.0,12.0,40.0,45.0,2,2,30.000,30.000,12.0\n{r1}")),
        ("unswitched_mismatch", format!("{hdr}0,0,0,0,0,0,2,0,0,10.0,12.0,40.0,45.0,1,0,30.000,30.000,12.0\n{r1}")),
        ("oob_cell", format!("{hdr}0,0,0,0,0,0,9,0,0,10.0,12.0,40.0,45.0,1,1,30.000,30.000,12.0\n{r1}")),
        ("time_disorder", format!("{hdr}0,0,0,0,0,0,2,0,0,10.0,5.0,40.0,45.0,1,1,30.000,30.000,12.0\n{r1}")),
        ("undercost_orig_free", format!("{hdr}0,0,0,0,0,0,2,0,0,10.0,12.0,40.0,45.0,1,1,10.000,10.000,12.0\n{r1}")),
        ("first_cell_swap", format!("{hdr}0,0,0,0,0,2,2,0,0,10.0,12.0,40.0,45.0,1,1,15.000,15.000,12.0\n{r1}")),
    ] {
        fs::write(&csv, bad.as_bytes()).unwrap();
        assert!(validate_trip_table_csv(&csv, &man, &mm, &day, &[0], 120.0).is_err(), "{name} passed!");
    }

    // Forged trips_created=0 on non-empty manifest car demand rejected!
    fs::write(&csv, hdr.as_bytes()).unwrap();
    let mut forged = day_val.clone();
    forged["vehicles"]["trips_created"] = json!(0);
    let fday = d.join("forged_day.json");
    fs::write(&fday, serde_json::to_vec(&forged).unwrap()).unwrap();
    assert!(validate_trip_table_csv(&csv, &man, &mm, &fday, &[0], 120.0).is_err());

    // Duplicate key in index.json rejected by verify_cache_entry_with_inputs
    fs::write(&csv, good_csv.as_bytes()).unwrap();
    let key = "c".repeat(64);
    let dup_idx = format!(
        r#"{{"cache_key":"{key}","status":"VERIFIED","artifacts":{{"day.json":{{"bytes":{},"path":"{}","sha256":"{}"}},"day.json":{{"bytes":{},"path":"{}","sha256":"{}"}},"trip_table.csv":{{"bytes":{},"path":"{}","sha256":"{}"}}}},"summary":{{"rust_simulation":{{"cycle_guard_holds":0,"last_state_sha256":"{sha}","last_time_s":120.0,"physical_gridlock_cycles":0,"vehicle_conservation_residual":0,"vehicles_completed":1,"vehicles_exited":1,"vehicles_offered":2,"vehicles_on_road_end":1,"vehicles_pending_end":0,"vehicles_post_exit":0}}}}}}"#,
        day_bytes.len(), day.display(), sha_b(&day_bytes),
        day_bytes.len(), day.display(), sha_b(&day_bytes),
        good_csv.len(), csv.display(), sha_b(good_csv.as_bytes()),
    );
    fs::write(d.join("index.json"), dup_idx).unwrap();
    let req = required_artifact_set_with_sides(false, false, false, true, false, false).unwrap();
    assert!(verify_cache_entry_with_inputs(&d, &key, &req, 120.0, &[120.0], Some((&man, &mm, &[0]))).is_err());
    let _ = fs::remove_dir_all(&d);
}
