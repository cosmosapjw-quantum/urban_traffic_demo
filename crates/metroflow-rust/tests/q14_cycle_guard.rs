//! C06 public API regression tests for `CycleGuard::Causal`.
//!
//! Derives a cyclic mixed-lane manifest directly from `artifacts/q13_route_certification/diamond9.json`
//! so the full `metroflow_native_declaration_v1` parser, `run_qim_native`, `qim_save_state`, and
//! `qim_resume_state` paths are exercised without duplicating boilerplate schemas.
use _metroflow_rust::{qim_resume_state, qim_save_state, run_qim_native, run_qim_native_with_drain};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn diamond9() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../artifacts/q13_route_certification/diamond9.json");
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}

fn tight_diamond_cycle_manifest() -> Value {
    // Tighten loop cells (f1f2, f2a, ac, cb, bz, zo) in diamond9 so mixed 5 m cars + 12 m buses
    // circulate through constrained 24 m storage cells, exercising CycleGuard::Causal through
    // the full public manifest parser and save/resume binary codec.
    let mut m = diamond9();
    if let Some(groups) = m["static"]["groups"].as_array_mut() {
        for (i, g) in groups.iter_mut().enumerate() {
            if i == 1 || i == 3 || i == 4 || i == 5 {
                g[4] = json!(24.0);
            }
        }
    }
    m
}

#[test]
fn c06_public_api_cycle_guard_wire_compat_and_cross_mode_resume_rejection() {
    let spec_default = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors";
    let spec_causal = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors;cycle_guard=causal";
    let spec_off = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors;cycle_guard=off";

    // 1. Acyclic diamond9: default `CycleGuard::Causal` matches `;cycle_guard=off` in all
    //    physical outputs (vehicles, persons, totals, ledger) with 0 holds, while encode() bit 12
    //    intentionally distinguishes `off` (1) from default `causal` (0) to block cross-mode resume.
    let d9 = diamond9();
    let cont = run_qim_native(d9.clone(), 120.0, &[60.0, 120.0], spec_default).unwrap();
    let cont_off = run_qim_native(d9.clone(), 120.0, &[60.0, 120.0], spec_off).unwrap();
    assert_eq!(cont["vehicles"], cont_off["vehicles"]);
    assert_eq!(cont["persons"], cont_off["persons"]);
    assert_eq!(cont["road_totals"], cont_off["road_totals"]);
    assert_eq!(cont["road_ledger_by_class"], cont_off["road_ledger_by_class"]);
    assert_ne!(
        cont["state_digests"][1]["sha256"],
        cont_off["state_digests"][1]["sha256"],
        "encode() mode bit 12 must distinguish default causal from cycle_guard=off"
    );
    assert_eq!(cont["cycle_guard"]["policy"].as_str(), Some("causal-scc-pigeonhole-v1"));
    assert_eq!(cont["cycle_guard"]["holds"].as_u64(), Some(0));
    assert_eq!(cont_off["cycle_guard"]["policy"].as_str(), Some("off"));
    assert!(!cont["run_spec"].as_str().unwrap().contains("cycle_guard"));
    assert!(cont_off["run_spec"].as_str().unwrap().contains(";cycle_guard=off"));

    // 2. Explicit `cycle_guard=causal` produces identical state digests to implicit default.
    let cont_exp = run_qim_native(d9.clone(), 120.0, &[60.0, 120.0], spec_causal).unwrap();
    assert_eq!(
        cont["state_digests"][1]["sha256"],
        cont_exp["state_digests"][1]["sha256"]
    );
    assert!(cont_exp["run_spec"].as_str().unwrap().contains(";cycle_guard=causal"));

    // 3. Constrained-storage diamond9 manifest runs cleanly through full 7,200 s return window.
    let tight = tight_diamond_cycle_manifest();
    let rep_tight = run_qim_native(tight, 7200.0, &[7200.0], spec_default).unwrap();
    let on_road = rep_tight["vehicles"]["on_road"].as_u64().unwrap();
    let pending = rep_tight["vehicles"]["pending_entry"].as_u64().unwrap();
    let offered: u64 = rep_tight["vehicles"]["offered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap())
        .sum();
    let exited = rep_tight["road_totals"][1].as_f64().unwrap().round() as u64;
    assert_eq!(offered, exited + on_road + pending);
    assert_eq!(on_road + pending, 0, "tight diamond9 must fully drain");
    assert_eq!(
        rep_tight["cycle_guard"]["active_holds_end"].as_u64(),
        Some(0)
    );
    assert_eq!(
        rep_tight["state_digests"][0]["stuck_census"]["physical_gridlock_cycles"].as_u64(),
        Some(0)
    );

    // 4. Save/resume round-trip bit-identity & cross-mode (`causal` vs `off`) rejection.
    let tmp = std::env::temp_dir().join(format!("q14-c06-resume-{}.bin", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let _save = qim_save_state(d9.clone(), 60.0, spec_default, tmp.to_str().unwrap()).unwrap();
    let res_ok = qim_resume_state(d9.clone(), tmp.to_str().unwrap(), 120.0, spec_default).unwrap();
    assert_eq!(
        res_ok["state_digests"][0]["sha256"],
        cont["state_digests"][1]["sha256"]
    );
    let res_cross = qim_resume_state(d9.clone(), tmp.to_str().unwrap(), 120.0, spec_off);
    assert!(res_cross.is_err(), "cross-mode causal vs off checkpoint resume must fail");

    let _ = fs::remove_file(&tmp);
    let _save_off = qim_save_state(d9.clone(), 60.0, spec_off, tmp.to_str().unwrap()).unwrap();
    let res_cross2 = qim_resume_state(d9, tmp.to_str().unwrap(), 120.0, spec_default);
    assert!(res_cross2.is_err(), "cross-mode off vs causal checkpoint resume must fail");
    let _ = fs::remove_file(&tmp);
}

#[test]
fn c08_frozen_demand_drain_preserves_end_s_digest_and_drains_cohort() {
    let spec = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors";
    let d9 = tight_diamond_cycle_manifest();
    let plain = run_qim_native(d9.clone(), 1200.0, &[1200.0], spec).unwrap();
    let (with_drain, drain) = run_qim_native_with_drain(d9, 1200.0, &[1200.0], spec, 7200.0).unwrap();
    assert_eq!(plain["state_digests"][0]["sha256"], with_drain["state_digests"][0]["sha256"]);
    assert_eq!(plain["vehicles"], with_drain["vehicles"]);
    assert_eq!(plain["persons"], with_drain["persons"]);
    assert_eq!(drain["schema"].as_str(), Some("metroflow_q14_frozen_demand_drain_v1"));
    assert_eq!(drain["conservation_ok"].as_bool(), Some(true));
    assert_eq!(drain["qim_check_ok"].as_bool(), Some(true));
    assert_eq!(drain["permanently_blocked"].as_u64(), Some(0));
    assert_eq!(drain["physical_cycles_at_drain_end"].as_u64(), Some(0));
    let total = drain["cohort_86400_total"].as_u64().unwrap();
    let exited = drain["exited_by_drain_end"].as_u64().unwrap();
    let rem_r = drain["still_on_road_at_drain_end"].as_u64().unwrap();
    let rem_p = drain["still_pending_at_drain_end"].as_u64().unwrap();
    assert_eq!(total, exited + rem_r + rem_p);
}
