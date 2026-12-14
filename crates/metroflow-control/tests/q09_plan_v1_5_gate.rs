use metroflow_control::{file_sha, qim_plan, read_json};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct TempRepo(PathBuf);
impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("mkdir");
    for entry in fs::read_dir(src).expect("read_dir") {
        let entry = entry.expect("dir entry");
        let ty = entry.file_type().expect("file_type");
        let s = entry.path();
        let d = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_tree(&s, &d);
        } else if ty.is_file() {
            if fs::hard_link(&s, &d).is_err() {
                fs::copy(&s, &d).expect("copy file");
            }
        }
    }
}

fn copy_file(root: &Path, dst: &Path, rel: &str) {
    let s = root.join(rel);
    let d = dst.join(rel);
    if let Some(parent) = d.parent() {
        fs::create_dir_all(parent).expect("mkdir parent");
    }
    if fs::hard_link(&s, &d).is_err() {
        fs::copy(&s, &d).expect("copy file");
    }
}

fn mirror_repo_for_v1_5(tag: &str) -> TempRepo {
    let root = repo_root();
    let dst = std::env::temp_dir().join(format!(
        "metroflow-q09-plan-v15-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dst).expect("create temp mirror");
    for rel in [
        "docs/v1/PLAN.json",
        "scenarios/v1/release_matrix.json",
        "crates/metroflow-rust/src/atlas_fabric.rs",
        "crates/metroflow-rust/src/atlas_grow.rs",
        "formal/metroflow_qim_theorems/MetroflowQim/Theorems.lean",
    ] {
        copy_file(&root, &dst, rel);
    }
    for dir in [
        "docs/qim",
        "artifacts/qim_kw_primary_20261202",
        "artifacts/qim_q03_closure_20261203",
        "artifacts/qim_q04_entry_closure_20261204",
        "artifacts/q05_integration_20261205",
        "artifacts/q09_production_release_20261213",
        "results/q09_production_release_20261213",
    ] {
        copy_tree(&root.join(dir), &dst.join(dir));
    }
    // Preserve pinned v1.5.0 baseline reproduction when active PLAN.json has advanced to v1.5.1.
    let retained_1_5 = root.join("artifacts/q10_release_recovery_20261214/PLAN_1_5_0.json");
    if retained_1_5.is_file()
        && read_json(&root.join("docs/qim/PLAN.json"))
            .ok()
            .is_some_and(|v| v["version"] != "1.5.0")
    {
        let target = dst.join("docs/qim/PLAN.json");
        let _ = fs::remove_file(&target);
        fs::copy(&retained_1_5, &target).expect("restore retained PLAN_1_5_0.json for v1.5.0 gate test");
    }
    TempRepo(dst)
}

#[test]
fn q09_plan_v1_5_validates_off_host_cleanroom_with_nonexistent_home() {
    let mirror = mirror_repo_for_v1_5("cleanroom");
    let res = qim_plan::command(&mirror.0, "validate").expect("in-process validate v1.5.0");
    assert_eq!(res["version"], "1.5.0");
    assert_eq!(res["status"], "ACTIVE_CONTRACT_VALIDATED");

    let repo_res = qim_plan::command(&mirror.0, "validate-repo").expect("validate-repo v1.5.0");
    assert_eq!(repo_res["version"], "1.5.0");
    assert_eq!(repo_res["status"], "REPO_ARTIFACTS_VALIDATED");

    // Also run the compiled `metroflow` CLI binary under HOME=/nonexistent_cleanroom_home
    // so zero host-local archive paths can ever be consulted.
    let bin = env!("CARGO_BIN_EXE_metroflow");
    let out = Command::new(bin)
        .env("HOME", "/nonexistent_cleanroom_home")
        .args(["plan", "validate", "--root"])
        .arg(&mirror.0)
        .output()
        .expect("run metroflow plan validate");
    assert!(
        out.status.success(),
        "off-host metroflow plan validate failed: rc={:?} stderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).expect("parse cli json");
    assert_eq!(parsed["version"], "1.5.0");
    assert_eq!(parsed["status"], "ACTIVE_CONTRACT_VALIDATED");
}

#[test]
fn q09_plan_v1_5_fails_closed_on_evidence_tamper_premature_approval_and_host_path() {
    // 1. 1-byte mutation to a bound N07 receipt fails closed.
    let m1 = mirror_repo_for_v1_5("tamper");
    let p = m1.0.join("results/q09_production_release_20261213/N07_SHAPE/sweep_50_prod.json");
    let mut b = fs::read(&p).unwrap();
    b.push(b' ');
    fs::remove_file(&p).unwrap(); // unlink hardlink before mutating
    fs::write(&p, b).unwrap();
    assert!(
        qim_plan::validate(&m1.0).is_err(),
        "1-byte N07 tamper must fail closed"
    );

    // 2. Flipping release_accepted=true without APPROVED + valid AUDIT/release_verdict.json fails closed.
    let m2 = mirror_repo_for_v1_5("premature");
    let plan_p = m2.0.join("docs/qim/PLAN.json");
    let mut plan = read_json(&plan_p).unwrap();
    plan["release_accepted"] = json!(true);
    plan["production_release_status"] = json!("CANDIDATE_READY");
    fs::remove_file(&plan_p).unwrap();
    fs::write(&plan_p, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
    assert!(
        qim_plan::validate(&m2.0).is_err(),
        "release_accepted=true under CANDIDATE_READY must fail closed"
    );

    // 3. Flipping both to APPROVED without AUDIT/release_verdict.json fails closed.
    let m3 = mirror_repo_for_v1_5("no-verdict");
    let verdict_p = m3.0.join("results/q09_production_release_20261213/AUDIT/release_verdict.json");
    if verdict_p.exists() {
        fs::remove_file(&verdict_p).unwrap();
    }
    let gate_p = m3.0.join("artifacts/q09_production_release_20261213/Q09_PRODUCTION_RELEASE_GATE.json");
    let mut gate = read_json(&gate_p).unwrap();
    gate["production_release_status"] = json!("APPROVED");
    gate["release_accepted"] = json!(true);
    fs::remove_file(&gate_p).unwrap();
    fs::write(&gate_p, serde_json::to_vec_pretty(&gate).unwrap()).unwrap();
    let new_gate_sha = file_sha(&gate_p).unwrap();
    let plan_p3 = m3.0.join("docs/qim/PLAN.json");
    let mut plan3 = read_json(&plan_p3).unwrap();
    plan3["production_release_status"] = json!("APPROVED");
    plan3["release_accepted"] = json!(true);
    plan3["q09_evidence_sha256"] = json!(new_gate_sha);
    fs::remove_file(&plan_p3).unwrap();
    fs::write(&plan_p3, serde_json::to_vec_pretty(&plan3).unwrap()).unwrap();
    assert!(
        qim_plan::validate(&m3.0).is_err(),
        "APPROVED without AUDIT/release_verdict.json must fail closed"
    );

    // 4. Injecting a /home/ path into PLAN.json fails closed.
    let m4 = mirror_repo_for_v1_5("hostpath");
    let plan_p4 = m4.0.join("docs/qim/PLAN.json");
    let mut plan4 = read_json(&plan_p4).unwrap();
    plan4["q04_archive_policy"] = json!("/home/leaked/archive");
    fs::remove_file(&plan_p4).unwrap();
    fs::write(&plan_p4, serde_json::to_vec_pretty(&plan4).unwrap()).unwrap();
    assert!(
        qim_plan::validate(&m4.0).is_err(),
        "/home/ path inside PLAN.json must fail closed"
    );
}
