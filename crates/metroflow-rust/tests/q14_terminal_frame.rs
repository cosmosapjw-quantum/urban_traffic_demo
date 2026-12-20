//! C07 terminal spatial observation test: verifies moving final interval,
//! stationary final interval, checkpoint deduplication, and resume final digest
//! all carry full `cells`, `totals`, and `ledger` bound to `sha256`.
use _metroflow_rust::{qim_resume_state, qim_save_state, run_qim_native};
use serde_json::Value;
use std::fs;
use std::path::Path;

fn diamond9() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../artifacts/q13_route_certification/diamond9.json");
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}

#[test]
fn c07_terminal_and_resume_digests_emit_full_cells_totals_ledger_without_duplication() {
    let spec = "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors";

    // Moving + duplicate endpoint checkpoint request: 60 s and 120 s (requested twice).
    let rep_mov = run_qim_native(diamond9(), 120.0, &[60.0, 120.0, 120.0], spec).unwrap();
    let digs = rep_mov["state_digests"].as_array().unwrap();
    assert_eq!(digs.len(), 2, "duplicate terminal checkpoint must be deduplicated");
    assert_eq!(digs[0]["time_s"], 60.0);
    assert_eq!(digs[1]["time_s"], 120.0);
    for d in digs {
        for key in ["cells", "totals", "ledger", "sha256", "jam_census", "stuck_census"] {
            assert!(d.get(key).is_some(), "missing {key} in digest at {}", d["time_s"]);
        }
        for col in ["mass", "entered", "exited", "speed", "pending"] {
            assert!(d["cells"].get(col).and_then(Value::as_array).is_some());
        }
    }

    // Stationary tail: by 2,000 s diamond9 is empty/stationary through 2,900 s.
    let rep_stat = run_qim_native(diamond9(), 2900.0, &[2000.0, 2900.0], spec).unwrap();
    let sdigs = rep_stat["state_digests"].as_array().unwrap();
    assert_eq!(sdigs.len(), 2);
    assert_eq!(sdigs[0]["time_s"], 2000.0);
    assert_eq!(sdigs[1]["time_s"], 2900.0);
    assert_eq!(sdigs[0]["cells"], sdigs[1]["cells"], "stationary tail expected identical cells");
    assert!(sdigs[1]["totals"].is_array() && sdigs[1]["ledger"].is_array());

    // Save/resume terminal digest must also emit full cells, totals, ledger and match continuous SHA.
    let tmp = std::env::temp_dir().join(format!("q14-c07-resume-{}.bin", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let _save = qim_save_state(diamond9(), 60.0, spec, tmp.to_str().unwrap()).unwrap();
    let resumed = qim_resume_state(diamond9(), tmp.to_str().unwrap(), 120.0, spec).unwrap();
    let _ = fs::remove_file(&tmp);
    let rdigs = resumed["state_digests"].as_array().unwrap();
    assert_eq!(rdigs.len(), 1);
    assert_eq!(rdigs[0]["time_s"], 120.0);
    assert_eq!(rdigs[0]["sha256"], digs[1]["sha256"]);
    assert_eq!(rdigs[0]["cells"], digs[1]["cells"]);
    assert_eq!(rdigs[0]["totals"], digs[1]["totals"]);
    assert_eq!(rdigs[0]["ledger"], digs[1]["ledger"]);
}
