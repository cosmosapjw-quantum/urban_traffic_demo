use metroflow_control::{file_sha, q14_gate, qim_plan, read_json};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

#[test]
fn v153_plan_preserves_retained_v152_and_fails_closed_before_approval() {
    let r = root();
    let plan_path = r.join("docs/qim/PLAN.json");
    let before = file_sha(&plan_path).unwrap();
    let p = qim_plan::validate_repo(&r).expect("v1.5.3 repo plan should validate");
    assert_eq!(p["version"], "1.5.3");
    q14_gate::validate_plan(&r, &p, false).expect("retained v1.5.2 chain must validate");

    let accepted = p["release_accepted"] == true;
    let out = Command::new(env!("CARGO_BIN_EXE_metroflow-q14-release-gate"))
        .args(["--root"])
        .arg(&r)
        .arg("--require-approved")
        .output()
        .unwrap();
    assert_eq!(out.status.success(), accepted, "stderr={}", String::from_utf8_lossy(&out.stderr));
    if !accepted {
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("approval missing"), "unexpected err: {err}");
        let cand_out = Command::new(env!("CARGO_BIN_EXE_metroflow-q14-release-gate"))
            .args(["--root"])
            .arg(&r)
            .output()
            .unwrap();
        let cand_err = String::from_utf8_lossy(&cand_out.stderr);
        if r.join(q14_gate::CANDIDATE_FILE).is_file() {
            assert!(cand_out.status.success(), "candidate stderr: {cand_err}");
        } else {
            assert!(!cand_out.status.success());
            assert!(cand_err.contains("Q14 candidate incomplete"), "unexpected: {cand_err}");
        }
    }
    assert_eq!(before, file_sha(&plan_path).unwrap());
    assert_eq!(
        file_sha(&r.join(q14_gate::PRIOR)).unwrap(),
        q14_gate::PREVIOUS_SHA
    );
    let _ = read_json(&plan_path).unwrap();
}
