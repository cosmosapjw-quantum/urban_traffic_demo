//! C03 tests: TripRestart query_seal, public ExPostGraph/CertifiedTdspGraph replay_path
//! validation & permutation invariance, Rust integer ledger conservation, CACHE-SUM,
//! CACHE-SET, RESTART-TIME helpers.
use metroflow_control::q10_tdsp::{
    CertifiedTdspGraph, SolveBudget, TripQuery, TripRestart,
};
use metroflow_control::q10_theory::{
    ExPostGraph,
    PathDomain::{SimpleCell, Walk},
};
use metroflow_control::qim_exec_replay::{
    parse_digest_times, required_artifact_set, validate_day_receipt, verify_cache_entry_strict,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::PathBuf};

fn mk(edges: Vec<Vec<u32>>, free: Vec<f64>, delay: Option<(u32, f64)>) -> ExPostGraph {
    let n = free.len();
    let mut bins = vec![HashMap::new(); 1440];
    if let Some((id, d)) = delay {
        bins[0].insert(id, d);
    }
    ExPostGraph {
        n_cells: n,
        n_turns: edges.iter().map(Vec::len).sum(),
        succ: edges,
        car_free: free,
        v_car: 10.0,
        windows: vec![vec![]; n],
        bin_delays: bins,
        n_windows: 0,
        n_delay_entries: usize::from(delay.is_some()),
    }
}

#[test]
fn unsorted_turns_and_bad_endpoints_never_panic() {
    let raw = mk(vec![vec![2, 1], vec![], vec![]], vec![1.0; 3], None);
    let cg = CertifiedTdspGraph::from_expost(&raw).unwrap();
    assert_eq!(raw.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell).unwrap(), 2.0);
    assert_eq!(cg.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell).unwrap(), 2.0);
    assert!(raw.replay_path(&[1, 2], 1, 2, 0.0, SimpleCell).is_err());
    assert!(cg.replay_path(&[1, 2], 1, 2, 0.0, SimpleCell).is_err());

    let small = mk(vec![vec![1], vec![]], vec![1.0; 2], None);
    assert!(small.replay_path(&[2, 1], 2, 1, 0.0, SimpleCell).is_err());
    assert!(small.replay_path(&[0, 5], 0, 5, 0.0, SimpleCell).is_err());
    assert!(small.replay_path(&[0, 1], 0, 5, 0.0, SimpleCell).is_err());
    assert!(small.replay_path(&[], 0, 1, 0.0, SimpleCell).is_err());
    assert!(cg.replay_path(&[99, 2], 99, 2, 0.0, SimpleCell).is_err());
}

#[test]
fn trip_restart_rejects_domain_mutation_and_json_tamper_and_token_swap() {
    let raw = mk(
        vec![vec![1], vec![2, 3], vec![1], vec![]],
        vec![1.0, 1.0, 57.0, 1.0],
        Some((3, 100.0)),
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let q = TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 };
    let low = SolveBudget { max_expansions: 1, max_frontier: 50_000, max_time_ms: 0 };
    let full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };
    let row = g.solve_batch(&[q], SimpleCell, low).unwrap().remove(0);
    let mut tok = TripRestart::capture(&g, "case".into(), q, low, row.clone()).unwrap();
    assert_eq!(tok.restart(&g, "case", full).unwrap().upper_s, 103.0);

    // In-memory domain mutation rejected at runtime.
    let ser = serde_json::to_string(&tok).unwrap();
    tok.interrupted.domain = Walk;
    assert!(tok.restart(&g, "case", full).is_err());

    // Deserialization with mutated domain rejected by query_seal.
    let mut v: serde_json::Value = serde_json::from_str(&ser).unwrap();
    v["interrupted"]["domain"] = json!("Walk");
    assert!(serde_json::from_value::<TripRestart>(v).is_err());

    // R02.1: transient interrupted bounds are discarded on restart (matches q13_budget contract).
    // Note (Q16 C02): contradictory upper != replay_cost is rejected on serialize, whereas
    // internally consistent stale bounds (upper == replay_cost == 999) round-trip and are ignored.
    let mut tok_bounds: TripRestart = serde_json::from_str(&ser).unwrap();
    tok_bounds.interrupted.lower_s = 999.0;
    tok_bounds.interrupted.upper_s = 999.0;
    assert_eq!(tok_bounds.restart(&g, "case", full).unwrap().upper_s, 103.0);
    assert!(serde_json::to_vec(&tok_bounds).is_err());
    tok_bounds.interrupted.replay_cost_s = 999.0;
    let tok_bounds_rt: TripRestart =
        serde_json::from_slice(&serde_json::to_vec(&tok_bounds).unwrap()).unwrap();
    assert_eq!(tok_bounds_rt.restart(&g, "case", full).unwrap().upper_s, 103.0);

    // Every field of immutable R02.1 tuple Q must reject single-field mutation.
    let mut t_dig: TripRestart = serde_json::from_str(&ser).unwrap();
    t_dig.input_digest = "other".into();
    assert!(t_dig.restart(&g, "other", full).is_err());
    let mut t_bud: TripRestart = serde_json::from_str(&ser).unwrap();
    t_bud.previous_budget.max_expansions += 1;
    assert!(t_bud.restart(&g, "case", full).is_err());
    let mut t_tid: TripRestart = serde_json::from_str(&ser).unwrap();
    t_tid.interrupted.trip_id += 1;
    assert!(t_tid.restart(&g, "case", full).is_err());
    let mut t_st: TripRestart = serde_json::from_str(&ser).unwrap();
    t_st.interrupted.status = metroflow_control::q10_tdsp::SolveStatus::UnresolvedFrontierLimit;
    assert!(t_st.restart(&g, "case", full).is_err());
    for (field, bad_val) in [
        ("graph_digest", json!("0".repeat(64))),
        ("start", json!(1)),
        ("target", json!(2)),
        ("offer_bits", json!(1.0f64.to_bits())),
    ] {
        let mut jm: serde_json::Value = serde_json::from_str(&ser).unwrap();
        jm[field] = bad_val;
        assert!(serde_json::from_value::<TripRestart>(jm).is_err(), "expected {field} mutation rejected");
    }

    // Valid Walk query solves directly to 61.0 s (Exact) or restarts identically if unresolved.
    let row_w = g.solve_batch(&[q], Walk, low).unwrap().remove(0);
    if row_w.status.is_unresolved() {
        let tok_w = TripRestart::capture(&g, "case".into(), q, low, row_w).unwrap();
        assert_eq!(tok_w.restart(&g, "case", full).unwrap().upper_s, 61.0);
        assert!(tok_w.restart(&g, "other-case", full).is_err());
    } else {
        assert_eq!(row_w.upper_s, 61.0);
        // Capturing an already-Exact result is rightly rejected.
        assert!(TripRestart::capture(&g, "case".into(), q, low, row_w).is_err());
        // Input digest mismatch on original SimpleCell token rejected.
        let tok_orig: TripRestart = serde_json::from_str(&ser).unwrap();
        assert!(tok_orig.restart(&g, "other-case", full).is_err());
    }
}

fn sha_bytes(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}

fn mk_tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("q15-c03-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn full_census(t: f64) -> serde_json::Value {
    json!({
        "t": t,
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
    })
}

#[test]
fn rust_ledger_checks_active_conservation_and_rejects_bad_types() {
    let dir = mk_tmp("ledger");
    let sha64 = "a".repeat(64);
    let good = json!({
        "admission": "whole-footprint",
        "replica_scale": 1,
        "state_digests": [
            {"time_s": 30.0, "sha256": sha64, "cells": {"mass": [1, 0], "pending": [0, 0], "entered": [5, 2], "exited": [4, 2], "speed": [5.0, 5.0]}, "stuck_census": full_census(30.0)},
            {"time_s": 90.0, "sha256": sha64, "cells": {"mass": [1, 1], "pending": [0, 0], "entered": [10, 6], "exited": [9, 5], "speed": [5.0, 5.0]}, "stuck_census": full_census(90.0)},
            {
                "time_s": 120.0, "sha256": sha64,
                "cells": {"mass": [1, 1], "pending": [1, 0], "entered": [15, 8], "exited": [14, 7], "speed": [5.0, 5.0]},
                "totals": [15.0, 12.0],
                "ledger": [[10.0, 8.0], [5.0, 4.0], [0.0, 0.0]],
                "stuck_census": full_census(120.0)
            }
        ],
        "road_totals": [15.0, 12.0],
        "vehicles": {"modes": ["car", "freight", "bus"], "offered": [10, 5, 0], "completed": [8, 4, 0], "on_road": 2, "pending_entry": 1},
        "cycle_guard": {"holds": 3, "policy": "causal"}
    });
    let good_p = dir.join("good.json");
    fs::write(&good_p, serde_json::to_vec(&good).unwrap()).unwrap();
    let s = validate_day_receipt(&good_p, 120.0, &[30.0, 90.0, 120.0]).unwrap();
    assert_eq!(s["vehicles_offered"], 15);
    assert_eq!(s["vehicles_exited"], 12);
    assert_eq!(s["vehicles_completed"], 12);
    assert_eq!(s["vehicles_post_exit"], 0);
    assert_eq!(s["vehicle_conservation_residual"], 0);

    // Mid-day active egress: exited > completed is VALID when post_exit = exited - completed.
    let mut mid = good.clone();
    mid["vehicles"]["completed"] = json!([6, 4, 0]);
    let mid_p = dir.join("mid_egress.json");
    fs::write(&mid_p, serde_json::to_vec(&mid).unwrap()).unwrap();
    let sm = validate_day_receipt(&mid_p, 120.0, &[30.0, 90.0, 120.0]).unwrap();
    assert_eq!(sm["vehicles_exited"], 12);
    assert_eq!(sm["vehicles_completed"], 10);
    assert_eq!(sm["vehicles_post_exit"], 2);
    assert_eq!(sm["vehicle_conservation_residual"], 0);

    // Invalid: completed > exited rejected.
    let mut over_comp = good.clone();
    over_comp["vehicles"]["completed"] = json!([9, 4, 0]);
    let oc_p = dir.join("over_comp.json");
    fs::write(&oc_p, serde_json::to_vec(&over_comp).unwrap()).unwrap();
    assert!(validate_day_receipt(&oc_p, 120.0, &[]).is_err());

    // Invalid: ledger offered != vehicles.offered rejected.
    let mut bad_led = good.clone();
    bad_led["state_digests"][2]["ledger"][0][0] = json!(11.0);
    let bl_p = dir.join("bad_led.json");
    fs::write(&bl_p, serde_json::to_vec(&bad_led).unwrap()).unwrap();
    assert!(validate_day_receipt(&bl_p, 120.0, &[]).is_err());

    // Missing intermediate digest (RESTART-TIME).
    assert!(validate_day_receipt(&good_p, 120.0, &[30.0, 60.0, 90.0, 120.0]).is_err());

    // Conservation violation.
    let mut bad = good.clone();
    bad["vehicles"]["on_road"] = json!(3);
    let bad_p = dir.join("bad_cons.json");
    fs::write(&bad_p, serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(validate_day_receipt(&bad_p, 120.0, &[]).is_err());

    // Negative / fractional rejected.
    let mut frac = good.clone();
    frac["vehicles"]["completed"] = json!([8.5, 4, 0]);
    let frac_p = dir.join("frac.json");
    fs::write(&frac_p, serde_json::to_vec(&frac).unwrap()).unwrap();
    assert!(validate_day_receipt(&frac_p, 120.0, &[]).is_err());

    let mut neg = good.clone();
    neg["vehicles"]["pending_entry"] = json!(-1);
    let neg_p = dir.join("neg.json");
    fs::write(&neg_p, serde_json::to_vec(&neg).unwrap()).unwrap();
    assert!(validate_day_receipt(&neg_p, 120.0, &[]).is_err());

    // Unordered digest times rejected.
    let mut uord = good.clone();
    uord["state_digests"][0]["time_s"] = json!(95.0);
    let uord_p = dir.join("uord.json");
    fs::write(&uord_p, serde_json::to_vec(&uord).unwrap()).unwrap();
    assert!(validate_day_receipt(&uord_p, 120.0, &[]).is_err());

    // Pre-flight HTML & digest_times validation.
    assert!(required_artifact_set(false, false, true).is_err());
    assert_eq!(parse_digest_times("30,90,120", 120.0).unwrap(), vec![30.0, 90.0, 120.0]);
    assert!(parse_digest_times("30,30,120", 120.0).is_err());
    assert!(parse_digest_times("0,120", 120.0).is_err());
    assert!(parse_digest_times("150", 120.0).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cache_sum_and_cache_set_tampering_rejected() {
    let dir = mk_tmp("cache");
    let sha64 = "b".repeat(64);
    let day = json!({
        "admission": "whole-footprint",
        "replica_scale": 1,
        "state_digests": [
            {
                "time_s": 120.0, "sha256": sha64,
                "cells": {"mass": [2, 0], "pending": [1, 0], "entered": [10, 4], "exited": [8, 4], "speed": [5.0, 5.0]},
                "totals": [10.0, 7.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                "ledger": [[10.0, 7.0], [0.0, 0.0], [0.0, 0.0]],
                "stuck_census": full_census(120.0)
            }
        ],
        "road_totals": [10.0, 7.0],
        "vehicles": {"modes": ["car", "freight", "bus"], "offered": [10, 0, 0], "completed": [7, 0, 0], "on_road": 2, "pending_entry": 1},
        "cycle_guard": {"holds": 0, "policy": "causal"}
    });
    let day_bytes = serde_json::to_vec(&day).unwrap();
    let day_p = dir.join("day.json");
    fs::write(&day_p, &day_bytes).unwrap();
    let sum = validate_day_receipt(&day_p, 120.0, &[120.0]).unwrap();
    let key = "c".repeat(64);
    let idx = json!({
        "cache_key": key,
        "status": "VERIFIED",
        "artifacts": {
            "day.json": {"bytes": day_bytes.len(), "path": day_p.to_string_lossy(), "sha256": sha_bytes(&day_bytes)}
        },
        "summary": {"rust_simulation": sum}
    });
    fs::write(dir.join("index.json"), serde_json::to_vec(&idx).unwrap()).unwrap();
    let req = required_artifact_set(false, false, false).unwrap();
    assert!(verify_cache_entry_strict(&dir, &key, &req, 120.0, &[120.0]).unwrap().is_some());

    // CACHE-SUM: mutate vehicles_completed 7 -> 999
    let mut bad_sum = idx.clone();
    bad_sum["summary"]["rust_simulation"]["vehicles_completed"] = json!(999);
    fs::write(dir.join("index.json"), serde_json::to_vec(&bad_sum).unwrap()).unwrap();
    let e = verify_cache_entry_strict(&dir, &key, &req, 120.0, &[120.0]).unwrap_err();
    assert!(e.contains("CACHE-SUM"), "got: {e}");

    // CACHE-SUM: mutate vehicles_post_exit 0 -> 5
    let mut bad_pe = idx.clone();
    bad_pe["summary"]["rust_simulation"]["vehicles_post_exit"] = json!(5);
    fs::write(dir.join("index.json"), serde_json::to_vec(&bad_pe).unwrap()).unwrap();
    let e_pe = verify_cache_entry_strict(&dir, &key, &req, 120.0, &[120.0]).unwrap_err();
    assert!(e_pe.contains("CACHE-SUM"), "got: {e_pe}");

    // CACHE-SET: request expects checkpoint.bin + save_receipt.json, index only has day.json
    fs::write(dir.join("index.json"), serde_json::to_vec(&idx).unwrap()).unwrap();
    let req_ckpt = required_artifact_set(true, false, false).unwrap();
    let e2 = verify_cache_entry_strict(&dir, &key, &req_ckpt, 120.0, &[120.0]).unwrap_err();
    assert!(e2.contains("CACHE-SET"), "got: {e2}");
    let _ = fs::remove_dir_all(&dir);
}
