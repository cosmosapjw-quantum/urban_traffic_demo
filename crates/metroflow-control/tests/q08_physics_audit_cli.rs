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

#[test]
fn closure_evidence_distinguishes_clock_from_arrival() {
    let results = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../results/q08_release_candidate_20261209/s3");
    let load = |file: &str| -> Value {
        serde_json::from_slice(&std::fs::read(results.join(file)).unwrap()).unwrap()
    };
    let index = load("inventory.json");
    let records = index["executions"].as_object().unwrap();
    assert_eq!(records.len(), 56);
    assert_eq!(
        records
            .values()
            .filter(|v| v["duration_s"] == 86400)
            .count(),
        29
    );
    let coarse = load("gain300.json");
    let fine = load("fine-gain300.json");
    for (group, pair, missing) in [("gain300", &coarse, 0_u64), ("fine-gain300", &fine, 5148)] {
        assert_eq!(pair["all"]["dynamic_censored"], missing);
        assert_eq!(pair["all"]["n"], 28613);
        assert_eq!(
            pair["arms"]["dynamic"]["receipt_sha256"],
            records[&format!("{group}/dynamic.execution.json")]["receipt_sha256"]
        );
        assert_eq!(
            pair["arms"]["dynamic"]["outward_completed_only"]["count"]
                .as_u64()
                .unwrap()
                + missing,
            28613
        );
        assert_eq!(pair["arms"]["dynamic"]["fifo_violations"], 0);
        assert_eq!(pair["arms"]["dynamic"]["conservation_errors"], 0);
        assert_eq!(pair["arms"]["dynamic"]["negative_occupancy"], 0);
    }
    assert_eq!(fine["all"]["static_censored"], 9045);
    assert!(
        index["connected"]["fine-gain300"]["mean_additional_s_per_unfinished_to_tie_static"]
            .is_null()
    );
    let checks = index["closure_refinements_fixed_denominator"]
        .as_object()
        .unwrap();
    assert_eq!(checks.len(), 4);
    for (key, v) in checks {
        let s = v["curve"]["cumulative_sinks"].as_array().unwrap();
        assert_eq!(s.len(), 2);
        let diffs: Vec<f64> = (0..24)
            .map(|i| s[1][i].as_f64().unwrap() - s[0][i].as_f64().unwrap())
            .collect();
        assert_eq!(
            diffs.iter().position(|x| x.abs() > 63884. * 0.02).unwrap() + 1,
            if key == "static" { 12 } else { 11 }
        );
        assert_eq!(
            v["hourly_cumulative_fine_minus_coarse"],
            serde_json::json!(diffs)
        );
        assert_eq!(v["passed"], false);
    }
    let standard = load("connected_pair.json");
    let a = &standard["arms"];
    let m = &standard["all"]["mean_cost_s"];
    assert!(
        a["dynamic"]["outward_completed_only"]["mean"]
            .as_f64()
            .unwrap()
            < a["static"]["outward_completed_only"]["mean"]
                .as_f64()
                .unwrap()
    );
    assert!(m["dynamic"].as_f64().unwrap() > m["static"].as_f64().unwrap());
}
