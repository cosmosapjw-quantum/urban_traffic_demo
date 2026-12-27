//! Permanent Q16 C03 regression suite (`A07`): strict Rust vehicle modes,
//! `replica_scale`, per-cell `entered - exited == mass` conservation & monotonicity,
//! complete `stuck_census` schema, and `road_ledger_by_class` agreement.
use metroflow_control::qim_exec_replay::validate_day_receipt;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn census(t: f64, gridlock: u64, cyc_cells: u64, cycles: Value) -> Value {
    json!({
        "t": t,
        "admission": "whole-footprint",
        "law": "kinematic-wave-holes-finite-response",
        "heads_waiting_physical": 0,
        "heads_waiting_reservation": 0,
        "heads_claimed_in_service": 0,
        "heads_partly_served_unclaimed": 0,
        "physical_gridlock_cycles": gridlock,
        "cells_in_physical_cycles": cyc_cells,
        "cycles": cycles,
        "reservation_examples": [],
        "held_total_m": 0.0
    })
}

fn base_receipt() -> Value {
    let sha = "a".repeat(64);
    json!({
        "admission": "whole-footprint",
        "replica_scale": 1,
        "road_totals": [12.0, 10.0],
        "road_ledger_by_class": [[8.0, 7.0], [2.0, 2.0], [2.0, 1.0]],
        "vehicles": {
            "modes": ["car", "freight", "bus"],
            "offered": [8, 2, 2],
            "completed": [7, 2, 0],
            "on_road": 2,
            "pending_entry": 0
        },
        "cycle_guard": {"holds": 1, "policy": "causal-scc-pigeonhole-v1"},
        "state_digests": [
            {
                "time_s": 3600.0,
                "sha256": sha,
                "cells": {"mass": [1, 0], "pending": [0, 0], "entered": [5, 2], "exited": [4, 2], "speed": [5.0, 5.0]},
                "totals": [5.0, 4.0],
                "ledger": [[3.0, 2.0], [1.0, 1.0], [1.0, 1.0]],
                "stuck_census": census(3600.0, 0, 0, json!([]))
            },
            {
                "time_s": 7200.0,
                "sha256": sha,
                "cells": {"mass": [1, 1], "pending": [0, 0], "entered": [12, 6], "exited": [11, 5], "speed": [5.0, 5.0]},
                "totals": [12.0, 10.0],
                "ledger": [[8.0, 7.0], [2.0, 2.0], [2.0, 1.0]],
                "stuck_census": census(7200.0, 0, 0, json!([]))
            }
        ]
    })
}

fn check(dir: &Path, name: &str, v: &Value) -> Result<Value, String> {
    let p = dir.join(format!("{name}.json"));
    fs::write(&p, serde_json::to_vec(v).unwrap()).unwrap();
    validate_day_receipt(&p, 7200.0, &[3600.0, 7200.0])
}

#[test]
fn valid_active_and_zero_demand_pass() {
    let d = std::env::temp_dir().join(format!("q16-c03-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();

    let ok = check(&d, "ok", &base_receipt()).unwrap();
    assert_eq!(ok["vehicles_offered"], 12);
    assert_eq!(ok["vehicles_completed"], 9);
    assert_eq!(ok["vehicles_post_exit"], 1);
    assert_eq!(ok["physical_gridlock_cycles"], 0);

    // Zero-demand receipt with valid complete stuck_census passes cleanly.
    let mut z = base_receipt();
    z["road_totals"] = json!([0.0, 0.0]);
    z["road_ledger_by_class"] = json!([[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]]);
    z["vehicles"]["offered"] = json!([0, 0, 0]);
    z["vehicles"]["completed"] = json!([0, 0, 0]);
    z["vehicles"]["on_road"] = json!(0);
    z["state_digests"][0]["cells"] = json!({"mass": [0, 0], "pending": [0, 0], "entered": [0, 0], "exited": [0, 0], "speed": [5.0, 5.0]});
    z["state_digests"][1]["cells"] = json!({"mass": [0, 0], "pending": [0, 0], "entered": [0, 0], "exited": [0, 0], "speed": [5.0, 5.0]});
    z["state_digests"][1]["totals"] = json!([0.0, 0.0]);
    z["state_digests"][1]["ledger"] = json!([[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]]);
    let z_ok = check(&d, "zero", &z).unwrap();
    assert_eq!(z_ok["vehicles_offered"], 0);
    assert_eq!(z_ok["physical_gridlock_cycles"], 0);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn rejects_all_a07_mutations() {
    let d = std::env::temp_dir().join(format!("q16-c03-neg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();

    let mut cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("completed_999", Box::new(|v| v["vehicles"]["completed"][0] = json!(999))),
        ("modes_all_car", Box::new(|v| v["vehicles"]["modes"] = json!(["car", "car", "car"]))),
        ("modes_perm", Box::new(|v| v["vehicles"]["modes"] = json!(["car", "bus", "freight"]))),
        ("modes_missing", Box::new(|v| { v["vehicles"].as_object_mut().unwrap().remove("modes"); })),
        ("last_mass_12345", Box::new(|v| v["state_digests"][1]["cells"]["mass"][0] = json!(12345))),
        ("telescoping_swap", Box::new(|v| {
            v["state_digests"][1]["cells"]["mass"][0] = json!(2);
            v["state_digests"][1]["cells"]["mass"][1] = json!(0);
        })),
        ("non_monotonic_entered", Box::new(|v| {
            v["state_digests"][1]["cells"]["entered"][1] = json!(1);
            v["state_digests"][1]["cells"]["exited"][1] = json!(0);
        })),
        ("fractional_mass", Box::new(|v| {
            v["state_digests"][1]["cells"]["mass"][0] = json!(0.5);
            v["state_digests"][1]["cells"]["entered"][0] = json!(11.5);
        })),
        ("on_road_cell_mismatch", Box::new(|v| {
            v["state_digests"][1]["cells"]["entered"][0] = json!(13);
            v["state_digests"][1]["cells"]["mass"][0] = json!(2);
        })),
        ("empty_stuck_census", Box::new(|v| v["state_digests"][1]["stuck_census"] = json!({}))),
        ("contradictory_stuck_census", Box::new(|v| {
            v["state_digests"][1]["stuck_census"] = census(7200.0, 1, 0, json!([]));
        })),
        ("stuck_census_bad_cell_idx", Box::new(|v| {
            v["state_digests"][1]["stuck_census"] = census(7200.0, 1, 1, json!([[99]]));
        })),
        ("stuck_census_wrong_time", Box::new(|v| {
            v["state_digests"][1]["stuck_census"] = census(100.0, 0, 0, json!([]));
        })),
        ("missing_replica_scale", Box::new(|v| { v.as_object_mut().unwrap().remove("replica_scale"); })),
        ("zero_replica_scale", Box::new(|v| v["replica_scale"] = json!(0))),
        ("road_ledger_mismatch", Box::new(|v| v["road_ledger_by_class"][0][0] = json!(99.0))),
    ];
    for (name, mf) in cases.drain(..) {
        let mut r = base_receipt();
        mf(&mut r);
        assert!(check(&d, name, &r).is_err(), "A07 mutation `{name}` unexpectedly passed!");
    }
    let _ = fs::remove_dir_all(&d);
}
