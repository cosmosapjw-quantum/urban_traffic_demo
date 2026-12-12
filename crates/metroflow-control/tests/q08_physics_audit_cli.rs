use serde_json::Value;
use std::process::Command;

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_metroflow"));
    cmd.args(["qim-converge", "physics-audit"]);
    cmd
}
#[test]
fn physics_audit_requires_grid_and_observations() {
    let r = command().output().unwrap();
    assert!(!r.status.success());
    assert!(r.stdout.is_empty());
    assert!(String::from_utf8_lossy(&r.stderr).contains("physics-audit GRID PROBE"));
    let r = command()
        .args(["missing-grid", "missing-probe"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(r.stdout.is_empty());
}
#[test]
#[ignore = "set METROFLOW_Q08_ROOT to the native campaign directory containing grid/ and probe/"]
fn native_campaign_retains_negative_grid_result_and_recomputes_mfd() {
    let root = std::path::PathBuf::from(std::env::var_os("METROFLOW_Q08_ROOT").unwrap());
    let out = command()
        .arg(root.join("grid"))
        .arg(root.join("probe"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{:?}", out);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{:?}", out));
    assert_eq!(v["pass"], false);
    assert_eq!(v["grid"]["summary"]["passed_pairs"], 13);
    assert_eq!(v["grid"]["summary"]["pairs"], 15);
    assert_eq!(v["grid"]["prefix_and_resources_verified"], true);
    assert_eq!(v["extended_pairs"].as_array().unwrap().len(), 2);
    assert_eq!(v["observations"].as_object().unwrap().len(), 8);
    for name in ["static", "dynamic"] {
        let q = &v["observations"][name];
        assert!(q["signed_area"].as_f64().unwrap() < 0.);
        assert_eq!(q["fifo_violations"], 0);
        assert_eq!(q["negative_occupancy_cells"], 0);
        assert_eq!(q["conservation_violations"], 0);
    }
}
