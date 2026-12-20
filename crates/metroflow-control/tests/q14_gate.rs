use metroflow_control::{file_sha, q14_gate, qim_plan, read_json};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_recursive(&sp, &dp);
        } else if sp.is_file() {
            fs::copy(&sp, &dp).unwrap();
        }
    }
}

/// Builds a tiny isolated clone of `results/q14_release` + symlinked `docs/qim/q14_release_20261220`
/// for fast negative tamper testing of `q14_gate::validate_evidence_files`.
fn staged_results_copy(tag: &str) -> PathBuf {
    let r = root();
    let dir = std::env::temp_dir().join(format!("q14-gate-tamper-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs/qim")).unwrap();
    fs::create_dir_all(dir.join("artifacts/q14_release")).unwrap();
    symlink(
        r.join("docs/qim/q14_release_20261220"),
        dir.join("docs/qim/q14_release_20261220"),
    )
    .unwrap();
    copy_dir_recursive(&r.join("results/q14_release"), &dir.join("results/q14_release"));
    dir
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
    assert_eq!(
        out.status.success(),
        accepted,
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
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

#[test]
fn rejects_raw_transit_completion_below_threshold_with_pass_status() {
    let dir = staged_results_copy("low-transit");
    let p = dir.join("results/q14_release/C08/2/service.tsv");
    let txt = fs::read_to_string(&p).unwrap();
    let tampered = txt.replace("\t30020\t30020\t0\t6564.941993", "\t30020\t29000\t0\t6564.941993");
    assert_ne!(txt, tampered, "expected mixed_closure coarse row match");
    fs::write(&p, tampered).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("transit completion below threshold"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_wrong_transit_denominator() {
    let dir = staged_results_copy("bad-denom");
    let p = dir.join("results/q14_release/C08/2/service.tsv");
    let txt = fs::read_to_string(&p).unwrap();
    let tampered = txt.replacen("\t30020\t30020\t", "\t30019\t30019\t", 1);
    assert_ne!(txt, tampered);
    fs::write(&p, tampered).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("wrong transit denominator"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_legacy_off_negative_control_not_locked() {
    let dir = staged_results_copy("ctrl-unlocked");
    let p = dir.join("results/q14_release/C08/2/service.tsv");
    let txt = fs::read_to_string(&p).unwrap();
    let tampered = txt.replace("\t11102\t30020\t4813\t", "\t0\t30020\t4813\t");
    assert_ne!(txt, tampered);
    fs::write(&p, tampered).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("negative control failed to lock"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_95_frame_spatial_regression() {
    let dir = staged_results_copy("95-frames");
    let p = dir.join("results/q14_release/C09/1/combined.json");
    let mut doc: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
    doc["spatial_replay_and_python_frontend_audit"]["default_product"]["python_stdlib_audit"]["frames_observed"] = json!(95);
    doc["spatial_replay_and_python_frontend_audit"]["default_product"]["python_stdlib_audit"]["unobserved_digest_times_s"] = json!([86400.0]);
    fs::write(&p, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("spatial 96-frame audit failed"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_stale_dag_after_c06_reopen() {
    let dir = staged_results_copy("stale-reopen");
    let rep_dir = dir.join("results/q14_release/C06/4");
    fs::create_dir_all(&rep_dir).unwrap();
    let rep_path = rep_dir.join("report.md");
    fs::write(&rep_path, "# C06 4 REOPEN\n\nsynthetic tamper test\n").unwrap();
    let sha = file_sha(&rep_path).unwrap();
    let ev_path = dir.join("results/q14_release/events.tsv");
    let mut ev = fs::read_to_string(&ev_path).unwrap();
    ev.push_str(&format!("C06\t4\tREOPEN\t{sha}\n"));
    fs::write(&ev_path, ev).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("missing active PASS in events.tsv for C06"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_tampered_and_circular_candidate_inventory() {
    let dir = std::env::temp_dir().join(format!("q14-gate-inv-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let sample = dir.join("a.txt");
    fs::write(&sample, "hello\n").unwrap();
    let sha = file_sha(&sample).unwrap();

    // Tampered file hash
    let inv_bad = dir.join("bad.sha256");
    fs::write(&sample, "tampered\n").unwrap();
    fs::write(&inv_bad, format!("{sha}  a.txt\n")).unwrap();
    assert!(q14_gate::inventory(&dir, &inv_bad).is_err());

    // Forbidden circular self-reference
    let circ_dir = dir.join("artifacts/q14_release");
    fs::create_dir_all(&circ_dir).unwrap();
    let cand = circ_dir.join("candidate.sha256");
    fs::write(&cand, format!("{sha}  artifacts/q14_release/candidate.sha256\n")).unwrap();
    let err = q14_gate::inventory(&dir, &cand).unwrap_err();
    assert!(err.contains("circular/post-freeze entry forbidden"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_leaked_host_path_in_results() {
    let dir = staged_results_copy("host-path");
    let leak = dir.join("results/q14_release/C10/1/note.txt");
    fs::create_dir_all(leak.parent().unwrap()).unwrap();
    fs::write(&leak, "leaked path /home/alice/secret\n").unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("host path leaked"), "unexpected err: {err}");

    fs::write(&leak, "leaked mount /mnt/extdrive/scratch\n").unwrap();
    let err2 = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err2.contains("host path leaked"), "unexpected err2: {err2}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_tampered_approval_report_binding() {
    let dir = std::env::temp_dir().join(format!("q14-gate-appr-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("artifacts/q14_release")).unwrap();
    let good = "a".repeat(64);
    let bad = "b".repeat(64);
    fs::write(
        dir.join("artifacts/q14_release/approval.json"),
        serde_json::to_vec_pretty(&json!({
            "version": "1.5.3",
            "candidate": good,
            "status": "APPROVED",
            "reports": { "C10": good, "V01": bad, "V02": good }
        }))
        .unwrap(),
    )
    .unwrap();
    let mut active = BTreeMap::new();
    active.insert("C10".into(), (1, good.clone()));
    active.insert("V01".into(), (1, good.clone()));
    active.insert("V02".into(), (1, good.clone()));
    let err = q14_gate::check_approval_reports(&dir, &active).unwrap_err();
    assert!(err.contains("approval.json report SHA mismatch for V01"), "unexpected err: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_c10_profile_low_idle_and_wall_budget_exceeded() {
    let dir = staged_results_copy("c10-budget");
    let p = dir.join("results/q14_release/C10/1/profile.json");
    let orig = fs::read_to_string(&p).unwrap();

    // Low idle fraction on 0A
    let mut doc: Value = serde_json::from_str(&orig).unwrap();
    doc["lanes"]["coarse"]["runs"][0]["idle_fraction"] = json!(0.70);
    fs::write(&p, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let err = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err.contains("idle") && err.contains("< 0.75"), "unexpected err: {err}");

    // Wall budget exceeded on 1B
    let mut doc2: Value = serde_json::from_str(&orig).unwrap();
    doc2["lanes"]["coarse"]["runs"][1]["wall_s"] = json!(601.0);
    fs::write(&p, serde_json::to_vec_pretty(&doc2).unwrap()).unwrap();
    let err2 = q14_gate::validate_evidence_files(&dir).unwrap_err();
    assert!(err2.contains("exceeded design budget"), "unexpected err: {err2}");

    let _ = fs::remove_dir_all(&dir);
}
