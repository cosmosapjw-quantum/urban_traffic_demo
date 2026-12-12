#![cfg(feature = "native-cli")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn check_cell(manifest: &Path, spec: &str, end_s: u32, label: &str) {
    let output = std::env::temp_dir().join(format!("q08-{label}-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_metroflow-q08-matrix"))
        .args(["--bin", env!("CARGO_BIN_EXE_metroflow-qim-run")])
        .arg("--manifest")
        .arg(manifest)
        .args(["--spec", spec, "--end-s", &end_s.to_string()])
        .arg("--out")
        .arg(&output)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "{label}: receipts in {}",
        output.display()
    );
    let result: serde_json::Value =
        serde_json::from_slice(&std::fs::read(output.join("parity.json")).unwrap()).unwrap();
    let version = if spec.split(';').any(|token| token == "transfers=live") {
        "QIMSTAT5"
    } else {
        "QIMSTAT4"
    };
    assert_eq!(result["checkpoint_format"], version);
    let states = result["state_digests"].as_array().unwrap();
    assert_eq!(states.len(), 2);
    assert_eq!(states[0][0], end_s / 2);
    assert_eq!(states[1][0], end_s);
    for (arm, threads) in [("t1", 1), ("t8", 8), ("save", 1), ("resume", 8)] {
        assert_eq!(result["runs"][arm]["threads"], threads);
    }
    std::fs::remove_dir_all(output).unwrap();
}

#[test]
fn clock_threads_and_restart_match_on_declared_network() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/native_declaration.json");
    for law in ["kinematic-wave", "point-queue"] {
        for clock in ["events", "anchors"] {
            let mut spec = format!("{law};source=causal;admit=offer;clock={clock}");
            if clock == "anchors" {
                spec.push_str(";routing=dynamic;enroute=on;adaptive=finite");
            }
            check_cell(&manifest, &spec, 180, &format!("{law}-{clock}"));
        }
    }
}

#[test]
#[ignore = "24-hour external signalized city; use a release build"]
fn flagship_qimstat5_threads_and_restart_match() {
    let dir = PathBuf::from(std::env::var_os("METROFLOW_Q06_RAW_DIR").unwrap())
        .join("sim/fabric_compact_river_s11");
    for clock in ["events", "anchors"] {
        let mm = dir.join("signals.mm.json");
        let spec = format!(
            "kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock={clock};transfers=live;mm={}",
            mm.display()
        );
        check_cell(
            &dir.join("signals.manifest.sparse.json"),
            &spec,
            86400,
            clock,
        );
    }
}
