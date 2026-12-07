//! Regime verdict of a QIM day receipt (`metroflow_qim_receipt_v1`).
//!
//! A day either clears, ends with traffic still moving, or ends in an absorbing physical
//! gridlock (a closed cycle of full links; the model has no rule that opens it). Travel
//! statistics of a gridlocked day describe when and where the network froze, not how
//! traffic moved, so a campaign must not report such a day as a routing or accessibility
//! result. The verdict reads only the engine's own census and ledgers.
use crate::core_error::{CoreError, CoreResult};
use serde_json::{json, Value};

fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s)
}
/// Classify one day receipt. Verdicts: `cleared`, `unfinished`, `absorbing_gridlock`, and
/// `undetermined` for a receipt without census and hourly ledger (a resumed run) that still
/// has vehicles on the road or waiting.
pub fn classify(day: &Value) -> CoreResult<Value> {
    let need = |v: &Value, name: &str| v.as_f64().ok_or_else(|| bad(format!("receipt field {name} missing")));
    let total = |v: &Value, name: &str| {
        v.as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).sum::<f64>())
            .ok_or_else(|| bad(format!("receipt field {name} missing")))
    };
    let digest = day["state_digests"]
        .as_array()
        .and_then(|d| d.last())
        .ok_or_else(|| bad("receipt has no state digest"))?;
    let horizon = need(&digest["time_s"], "state_digests[-1].time_s")?;
    let census = &digest["stuck_census"];
    let cycles = census["physical_gridlock_cycles"].as_f64();
    let on_road = need(&day["vehicles"]["on_road"], "vehicles.on_road")?;
    let pending = need(&day["vehicles"]["pending_entry"], "vehicles.pending_entry")?;
    let requested = total(&day["persons"]["requested"], "persons.requested")?;
    let completed = total(&day["persons"]["completed"], "persons.completed")?;
    // Clock hours with vehicles on the road and no admission, transfer or exit anywhere.
    let mut frozen: Vec<u64> = vec![];
    let mut last_exit: Option<u64> = None;
    let mut last_hour: Option<u64> = None;
    let hourly = day["hourly"].as_array();
    for row in hourly.into_iter().flatten() {
        let hour = row["hour"].as_u64().ok_or_else(|| bad("hourly.hour missing"))?;
        let value = |name: &str| need(&row[name], name);
        let (moved, exits) = (value("transfers")? + value("admissions")?, value("sinks")?);
        if exits > 0. {
            last_exit = Some(hour);
        }
        if value("max_atoms_on_road")? > 0. && moved == 0. && exits == 0. {
            frozen.push(hour);
        }
        last_hour = Some(hour);
    }
    let frozen_at_end = on_road > 0. && last_hour.is_some() && frozen.last() == last_hour.as_ref();
    let verdict = if cycles.is_some_and(|c| c > 0.) || frozen_at_end {
        "absorbing_gridlock"
    } else if on_road + pending == 0. {
        "cleared"
    } else if cycles.is_none() && hourly.is_none_or(|h| h.is_empty()) {
        "undetermined"
    } else {
        "unfinished"
    };
    Ok(json!({
        "schema": "metroflow_qim_regime_v1",
        "verdict": verdict,
        "horizon_s": horizon,
        "physical_gridlock_cycles": cycles,
        "cells_in_physical_cycles": census["cells_in_physical_cycles"],
        "heads_waiting_physical": census["heads_waiting_physical"],
        "vehicles_on_road_at_end": on_road,
        "vehicles_pending_entry_at_end": pending,
        "persons_requested": requested,
        "persons_completed": completed,
        "person_completion_share": if requested > 0. { completed / requested } else { f64::NAN },
        "frozen_hours_with_vehicles_on_road": frozen,
        "last_hour_with_exits": last_exit,
        "rule": "absorbing_gridlock: a closed cycle of full links at the last digest, or the last clock hour has vehicles on the road and no admission, transfer or exit; unfinished: vehicles on the road or waiting to enter at the horizon without that evidence; cleared: neither",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn receipt(cycles: u64, on_road: u64, pending: u64, last: (f64, f64, f64, f64)) -> Value {
        json!({
            "state_digests": [{"time_s": 86400.0, "stuck_census": {"physical_gridlock_cycles": cycles, "cells_in_physical_cycles": 6 * cycles, "heads_waiting_physical": 9 * cycles}}],
            "vehicles": {"on_road": on_road, "pending_entry": pending},
            "persons": {"requested": [100, 10], "completed": [100 - on_road.min(100), 10]},
            "hourly": [
                {"hour": 7, "admissions": 50.0, "transfers": 400.0, "sinks": 40.0, "max_atoms_on_road": 30.0},
                {"hour": 23, "admissions": last.0, "transfers": last.1, "sinks": last.2, "max_atoms_on_road": last.3}
            ]
        })
    }
    #[test]
    fn three_verdicts() {
        let verdict = |v: Value| classify(&v).unwrap()["verdict"].as_str().unwrap().to_owned();
        assert_eq!(verdict(receipt(0, 0, 0, (0., 0., 0., 0.))), "cleared");
        assert_eq!(verdict(receipt(0, 5, 2, (1., 9., 3., 12.))), "unfinished");
        // A closed cycle of full links.
        assert_eq!(verdict(receipt(1, 60, 20, (0., 0., 0., 60.))), "absorbing_gridlock");
        // No cycle reported, yet the last hour has vehicles on the road and nothing moves.
        assert_eq!(verdict(receipt(0, 60, 20, (0., 0., 0., 60.))), "absorbing_gridlock");
        // Vehicles on the road in the last hour, still moving: not gridlock.
        assert_eq!(verdict(receipt(0, 60, 0, (0., 3., 0., 60.))), "unfinished");
    }
    #[test]
    fn shares_and_missing_fields() {
        let out = classify(&receipt(0, 50, 0, (0., 4., 1., 50.))).unwrap();
        assert!((out["person_completion_share"].as_f64().unwrap() - 60. / 110.).abs() < 1e-12);
        assert_eq!(out["last_hour_with_exits"], 23);
        assert!(classify(&json!({"vehicles": {"on_road": 0, "pending_entry": 0}})).is_err());
        // A resumed run's receipt carries neither census nor hourly ledger.
        let resumed = json!({"state_digests": [{"time_s": 86400.0}], "vehicles": {"on_road": 7, "pending_entry": 0}, "persons": {"requested": [10], "completed": [3]}});
        assert_eq!(classify(&resumed).unwrap()["verdict"], "undetermined");
    }
}
