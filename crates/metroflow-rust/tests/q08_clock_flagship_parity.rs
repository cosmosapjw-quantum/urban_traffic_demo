#![cfg(feature = "native-cli")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn check_cell(manifest: &Path, spec: &str, end_s: u32, label: &str) {
    let runner = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/research/q08_release_matrix_runner.py");
    let output = std::env::temp_dir().join(format!("q08-{label}-{}", std::process::id()));
    let status = Command::new("python3")
        .arg(runner)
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
