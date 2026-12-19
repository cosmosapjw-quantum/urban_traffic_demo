//! C10 v1.5.1 Release Gate positive + 9 negative fail-closed tamper tests.
//! Verifies candidate check mode, `--require-approved` separation, off-host cleanroom
//! `HOME=/nonexistent_cleanroom_home`, and rejection of all 8+ tamper classes.
use metroflow_control::{file_sha, q10_gate, qim_plan, read_json};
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
            fs::copy(&s, &d).expect("copy file");
        }
    }
}

fn copy_file(root: &Path, dst: &Path, rel: &str) {
    let s = root.join(rel);
    let d = dst.join(rel);
    if let Some(parent) = d.parent() {
        fs::create_dir_all(parent).expect("mkdir parent");
    }
    fs::copy(&s, &d).expect("copy file");
}

fn mirror_repo_for_v1_5_1(tag: &str) -> TempRepo {
    let root = repo_root();
    let dst = std::env::temp_dir().join(format!(
        "metroflow-q10-gate-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dst).expect("mkdir mirror");
    for rel in [
        "docs/v1/PLAN.json",
        "scenarios/v1/release_matrix.json",
        "crates/metroflow-control/src/q09_gate.rs",
        "crates/metroflow-rust/src/atlas_fabric.rs",
        "crates/metroflow-rust/src/atlas_grow.rs",
        "formal/metroflow_qim_theorems/MetroflowQim/Theorems.lean",
        "formal/metroflow_qim_theorems/MetroflowQim/Q10Theorems.lean",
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
        "artifacts/q10_release_recovery_20261214",
        "results/q08_queue_research_20261212",
        "results/q08_event_cost_20261212",
        "results/q08_clock_20261213",
        "results/q08_perf_20261213",
        "results/q08_dag_closeout_20261213",
        "results/q09_production_release_20261213",
        "results/q10_release_recovery",
    ] {
        copy_tree(&root.join(dir), &dst.join(dir));
    }
    fs::copy(root.join("artifacts/q13_route_certification/PLAN_1_5_1.json"),dst.join("docs/qim/PLAN.json")).unwrap();
    TempRepo(dst)
}

fn reseal_gate_and_plan(root: &Path, gate: &Value) {
    let gate_p = root.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
    fs::write(&gate_p, serde_json::to_vec_pretty(gate).unwrap()).unwrap();
    let gate_sha = file_sha(&gate_p).unwrap();
    let plan_p = root.join("docs/qim/PLAN.json");
    let mut plan = read_json(&plan_p).unwrap();
    plan["q10_evidence_sha256"] = json!(gate_sha);
    plan["production_release_status"] = gate["production_release_status"].clone();
    plan["release_accepted"] = gate["release_accepted"].clone();
    fs::write(&plan_p, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
}

#[test]
fn q10_v1_5_1_cleanroom_plan_and_gate_pass_and_enforce_approval_boundary() {
    let m = mirror_repo_for_v1_5_1("clean");
    let res = qim_plan::command(&m.0, "validate").expect("in-process validate v1.5.1");
    assert_eq!(res["version"], "1.5.1");
    assert_eq!(res["status"], "ACTIVE_CONTRACT_VALIDATED");

    // Off-host CLI with nonexistent HOME must pass `metroflow plan validate`.
    let bin = env!("CARGO_BIN_EXE_metroflow");
    let out = Command::new(bin)
        .env("HOME", "/nonexistent_cleanroom_home")
        .args(["plan", "validate", "--root"])
        .arg(&m.0)
        .output()
        .expect("run metroflow plan validate");
    assert!(
        out.status.success(),
        "off-host metroflow plan validate failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Explicitly check candidate-mode vs `--require-approved` separation on a CANDIDATE_READY mirror.
    let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
    let mut cand_gate = read_json(&gate_p).unwrap();
    cand_gate["production_release_status"] = json!("CANDIDATE_READY");
    cand_gate["release_accepted"] = json!(false);
    cand_gate.as_object_mut().unwrap().remove("approval_evidence");
    reseal_gate_and_plan(&m.0, &cand_gate);

    let plan = read_json(&m.0.join("docs/qim/PLAN.json")).unwrap();
    let rep = q10_gate::validate_with_mode(&m.0, &plan, false)
        .expect("candidate mode must accept CANDIDATE_READY");
    assert_eq!(rep["gate_passed"], true);
    assert_eq!(rep["core_evidence_verified"], 22);
    assert_eq!(rep["blockers_verified"], 9);
    assert_eq!(rep["witnesses_verified"], 5);
    assert!(
        q10_gate::validate_with_mode(&m.0, &plan, true).is_err(),
        "--require-approved MUST reject unapproved CANDIDATE_READY state"
    );
}

#[test]
fn q10_v1_5_1_rejects_all_8_tamper_and_forgery_classes() {
    // 1. Missing receipt fails closed.
    {
        let m = mirror_repo_for_v1_5_1("missing");
        let gate = read_json(&m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json")).unwrap();
        let c08_rel = gate["evidence"]["C08"]["path"].as_str().unwrap();
        fs::remove_file(m.0.join(c08_rel)).unwrap();
        assert!(qim_plan::validate(&m.0).is_err(), "missing receipt must fail");
    }

    // 2. Duplicate JSON key inside PLAN.json fails closed.
    {
        let m = mirror_repo_for_v1_5_1("dupkey");
        let plan_p = m.0.join("docs/qim/PLAN.json");
        let raw = fs::read_to_string(&plan_p).unwrap();
        let dup = raw.replacen("\"schema\": 1,", "\"schema\": 1,\n  \"schema\": 1,", 1);
        fs::write(&plan_p, dup).unwrap();
        assert!(qim_plan::validate(&m.0).is_err(), "duplicate JSON key must fail");
    }

    // 3. Foreign candidate hash mismatch (1-byte change to C09 receipt without matching gate).
    {
        let m = mirror_repo_for_v1_5_1("foreign");
        let gate = read_json(&m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json")).unwrap();
        let c09_rel = gate["evidence"]["C09"]["path"].as_str().unwrap();
        let p = m.0.join(c09_rel);
        let mut bytes = fs::read(&p).unwrap();
        bytes.push(b' ');
        fs::write(&p, bytes).unwrap();
        assert!(qim_plan::validate(&m.0).is_err(), "hash mismatch must fail");
    }

    // 4. Empty / zero test count in blocker resolution fails closed even when resealed!
    {
        let m = mirror_repo_for_v1_5_1("empty-tests");
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        gate["blockers_resolution"]["B02_FOUR_GRID_13_OF_15"]["verified_tests_count"] = json!(0);
        reseal_gate_and_plan(&m.0, &gate);
        assert!(qim_plan::validate(&m.0).is_err(), "zero verified_tests_count must fail");
    }

    // 5. Inheriting Q09 APPROVED status without Q10 V01/V02/V03 approval_evidence fails closed!
    {
        let m = mirror_repo_for_v1_5_1("inherit-q09-approved");
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        gate["production_release_status"] = json!("APPROVED");
        gate["release_accepted"] = json!(true);
        gate.as_object_mut().unwrap().remove("approval_evidence");
        reseal_gate_and_plan(&m.0, &gate);
        assert!(
            qim_plan::validate(&m.0).is_err(),
            "APPROVED without bound Q10 V01/V02/V03 approval_evidence must fail"
        );
    }

    // 6. Forced `PROVEN_REDUCTION` verdict on overlapping C06 R04 intervals (even when resealed!) fails closed!
    {
        let m = mirror_repo_for_v1_5_1("forced-verdict");
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        let c06_rel = gate["evidence"]["C06"]["path"].as_str().unwrap().to_owned();
        let c06_p = m.0.join(&c06_rel);
        let mut c06 = read_json(&c06_p).unwrap();
        c06["fresh_q10_c04_engine_evaluation"]["interval_dominance"]
            ["spillback_enroute_on_vs_fixed"]["outward_28613"]["verdict"] =
            json!("PROVEN_REDUCTION");
        fs::write(&c06_p, serde_json::to_vec_pretty(&c06).unwrap()).unwrap();
        let new_c06_sha = file_sha(&c06_p).unwrap();
        gate["evidence"]["C06"]["sha256"] = json!(new_c06_sha);
        gate["production_release_status"] = json!("CANDIDATE_READY");
        gate["release_accepted"] = json!(false);
        gate.as_object_mut().unwrap().remove("approval_evidence");
        reseal_gate_and_plan(&m.0, &gate);
        let err = qim_plan::validate(&m.0).unwrap_err();
        assert!(
            err.contains("INCONCLUSIVE"),
            "forced PROVEN_REDUCTION on overlapping R04 intervals must fail citing INCONCLUSIVE, got: {err}"
        );
    }

    // 7. B01 resealed `920.534734 s` timing.csv row (testing BOTH meets_600s_target=false and true) fails closed!
    for meets_flag in ["false", "true"] {
        let m = mirror_repo_for_v1_5_1(&format!("resealed-920s-{meets_flag}"));
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        let csv_rel = gate["evidence"]["C05_CSV"]["path"].as_str().unwrap().to_owned();
        let c05_rel = gate["evidence"]["C05"]["path"].as_str().unwrap().to_owned();
        let csv_p = m.0.join(&csv_rel);
        let csv_orig = fs::read_to_string(&csv_p).unwrap();
        let mut lines: Vec<String> = csv_orig.lines().map(str::to_owned).collect();
        let header: Vec<&str> = lines[0].split(',').collect();
        let wall_idx = header.iter().position(|&h| h == "wall_s").expect("wall_s column");
        let meets_idx = header
            .iter()
            .position(|&h| h == "meets_600s_target")
            .expect("meets_600s_target column");
        assert_eq!(wall_idx, 10);
        assert_eq!(meets_idx, 24);
        let idx = lines
            .iter()
            .position(|l| l.contains(",B_fast,") && l.contains(",coarse,"))
            .expect("find coarse B_fast row");
        let mut cols: Vec<String> = lines[idx].split(',').map(str::to_owned).collect();
        cols[wall_idx] = "920.534734".into();
        cols[meets_idx] = meets_flag.into();
        lines[idx] = cols.join(",");
        fs::write(&csv_p, lines.join("\n") + "\n").unwrap();
        let new_csv_sha = file_sha(&csv_p).unwrap();
        let c05_p = m.0.join(&c05_rel);
        let mut c05 = read_json(&c05_p).unwrap();
        c05["timing_csv_sha256"] = json!(new_csv_sha);
        fs::write(&c05_p, serde_json::to_vec_pretty(&c05).unwrap()).unwrap();
        let new_c05_sha = file_sha(&c05_p).unwrap();
        gate["evidence"]["C05_CSV"]["sha256"] = json!(new_csv_sha);
        gate["evidence"]["C05"]["sha256"] = json!(new_c05_sha);
        gate["production_release_status"] = json!("CANDIDATE_READY");
        gate["release_accepted"] = json!(false);
        gate.as_object_mut().unwrap().remove("approval_evidence");
        reseal_gate_and_plan(&m.0, &gate);
        let err = qim_plan::validate(&m.0).unwrap_err();
        assert!(
            err.contains("600.0") || err.contains("meets_600s_target"),
            "resealed 920.534734 s timing.csv ({meets_flag}) must fail raw-row 600 s re-aggregation, got: {err}"
        );
    }

    // 8. Host path leak (`/home/` or `/mnt/`) fails closed even when resealed!
    {
        let m = mirror_repo_for_v1_5_1("host-path-leak");
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        gate["blockers_resolution"]["B03_Q04_ARCHIVE_MISSING_1671"]["summary"] =
            json!(concat!("leaked ", "/", "mnt/extdrive/secret"));
        reseal_gate_and_plan(&m.0, &gate);
        assert!(qim_plan::validate(&m.0).is_err(), "leaked /mnt/ host path must fail");
    }

    // 9. R04 strictly separated regression (`cand=[20, 25] > ctrl=[5, 10]`) requires `PROVEN_REGRESSION`
    //    and rejects stale `PROVEN_WORSENING` or `INCONCLUSIVE` even when resealed!
    for (verdict, expect_ok) in [
        ("PROVEN_REGRESSION", true),
        ("PROVEN_WORSENING", false),
        ("INCONCLUSIVE", false),
    ] {
        let m = mirror_repo_for_v1_5_1(&format!("r04-reg-{verdict}"));
        let gate_p = m.0.join("artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json");
        let mut gate = read_json(&gate_p).unwrap();
        let c06_rel = gate["evidence"]["C06"]["path"].as_str().unwrap().to_owned();
        let c06_p = m.0.join(&c06_rel);
        let mut c06 = read_json(&c06_p).unwrap();
        let entry = &mut c06["fresh_q10_c04_engine_evaluation"]["interval_dominance"]
            ["spillback_enroute_on_vs_fixed"]["outward_28613"];
        entry["candidate_interval_s"] = json!([20.0, 25.0]);
        entry["control_interval_s"] = json!([5.0, 10.0]);
        entry["verdict"] = json!(verdict);
        fs::write(&c06_p, serde_json::to_vec_pretty(&c06).unwrap()).unwrap();
        let new_c06_sha = file_sha(&c06_p).unwrap();
        gate["evidence"]["C06"]["sha256"] = json!(new_c06_sha);
        gate["production_release_status"] = json!("CANDIDATE_READY");
        gate["release_accepted"] = json!(false);
        gate.as_object_mut().unwrap().remove("approval_evidence");
        reseal_gate_and_plan(&m.0, &gate);
        let res = qim_plan::validate(&m.0);
        if expect_ok {
            assert!(res.is_ok(), "PROVEN_REGRESSION on [20,25] vs [5,10] must pass, got: {res:?}");
        } else {
            let err = res.unwrap_err();
            assert!(
                err.contains("PROVEN_REGRESSION"),
                "verdict `{verdict}` on [20,25] vs [5,10] must fail citing PROVEN_REGRESSION, got: {err}"
            );
        }
    }
}
