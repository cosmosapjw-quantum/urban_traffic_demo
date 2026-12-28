//! MetroFlow Q17 (`v1.5.6`) contract regression suite (`CASES.tsv` lowercase top-level IDs).
//! Self-contained synthetic fixtures so CI runs every contract test without external mounts.
use metroflow_control::{
    file_sha,
    q17_error::Q17Error,
    q17_gate::{
        audit_negative_result, verify_evidence_bundle_closure, verify_installed_manifest,
        verify_mutations_semantic, verify_mutations_tsv_file, MutationRow,
    },
    qim_exec_replay::validate_day_receipt,
    sha,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn fresh_tmp(tag: &str) -> PathBuf {
    let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("mf-q17-c-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn gate_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_metroflow-q17-release-gate"))
}

fn make_pos_row(id: &str) -> MutationRow {
    MutationRow {
        id: id.into(),
        kind: "POS".into(),
        expect_code: "OK".into(),
        expect_stage: "any".into(),
        expect_field: "-".into(),
        observed_code: "OK".into(),
        observed_stage: "any".into(),
        observed_field: "-".into(),
        rc: 0,
        side_effect: 0,
        verdict: "PASS".into(),
    }
}

fn make_neg_row(id: &str, code: &str, stage: &str, field: &str) -> MutationRow {
    MutationRow {
        id: id.into(),
        kind: "NEG".into(),
        expect_code: code.into(),
        expect_stage: stage.into(),
        expect_field: field.into(),
        observed_code: code.into(),
        observed_stage: stage.into(),
        observed_field: field.into(),
        rc: 2,
        side_effect: 0,
        verdict: "PASS".into(),
    }
}

fn write_q17_mutations_tsv(path: &Path, rows: &[MutationRow]) {
    let mut s = String::from("id\tkind\texpect_code\texpect_stage\texpect_field\tobserved_code\tobserved_stage\tobserved_field\trc\tside_effect\tverdict\n");
    for r in rows {
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.id,
            r.kind,
            r.expect_code,
            r.expect_stage,
            r.expect_field,
            r.observed_code,
            r.observed_stage,
            r.observed_field,
            r.rc,
            r.side_effect,
            r.verdict
        ));
    }
    fs::write(path, s).unwrap();
}

/// Builds a synthetic 1-node evidence bundle under `root/results/q17_release/V02/1/`.
/// Returns `(attempt_dir_rel, audit_tsv_rel, audit_tsv_sha256)`.
fn build_synthetic_evidence_bundle(root: &Path, mut_rows: &[MutationRow]) -> (String, String, String) {
    let rel = "results/q17_release/V02/1".to_owned();
    let dir = root.join(&rel);
    fs::create_dir_all(&dir).unwrap();
    let mp = dir.join("mutations.tsv");
    write_q17_mutations_tsv(&mp, mut_rows);
    let m_sha = file_sha(&mp).unwrap();
    let m_len = fs::metadata(&mp).unwrap().len();
    let ev = json!({
        "schema": "metroflow.q17.evidence.v1",
        "node": "V02",
        "attempt": 1,
        "issue": "NODE",
        "scope": "synthetic",
        "source": {"branch": "test"},
        "parents": "-",
        "inputs": [],
        "method": "synthetic",
        "expected": "all pass",
        "observed": "all pass",
        "verdict": "PASS",
        "artifacts": [{
            "file": "mutations.tsv",
            "bytes": m_len,
            "sha256": m_sha,
            "producer_attempt": "V02/1",
            "verifier_attempt": "V02/1",
            "logical_type": "mutations"
        }]
    });
    let ep = dir.join("NODE.json");
    fs::write(&ep, serde_json::to_vec_pretty(&ev).unwrap()).unwrap();
    let e_sha = file_sha(&ep).unwrap();
    let ap = dir.join("audit.tsv");
    fs::write(&ap, format!("issue\tevidence\tsha256\nNODE\tNODE.json\t{e_sha}\n")).unwrap();
    let a_sha = file_sha(&ap).unwrap();
    (rel, "results/q17_release/V02/1/audit.tsv".to_owned(), a_sha)
}

fn synthetic_diamond9_day(times: &[f64], completed_car: u64, omit_last_census: bool) -> Value {
    let mut digests = Vec::new();
    for (idx, &t) in times.iter().enumerate() {
        let h = format!("{:064x}", idx + 1);
        let mut d = json!({
            "time_s": t,
            "sha256": h,
            "cells": {
                "mass": [0, 0],
                "pending": [0, 0],
                "entered": [8, 0],
                "exited": [8, 0],
                "speed": [10.0, 10.0]
            },
            "ledger": [[8, 8, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0]],
            "totals": [8, 8, 0.0, 0.0, 0.0, 0.0, 0.0]
        });
        if !(omit_last_census && idx + 1 == times.len()) {
            d["stuck_census"] = json!({
                "t": t,
                "admission": "whole-footprint",
                "law": "offer",
                "heads_waiting_physical": 0,
                "heads_waiting_reservation": 0,
                "heads_claimed_in_service": 0,
                "heads_partly_served_unclaimed": 0,
                "physical_gridlock_cycles": 0,
                "cells_in_physical_cycles": 0,
                "held_total_m": 0.0,
                "cycles": [],
                "reservation_examples": []
            });
        }
        digests.push(d);
    }
    json!({
        "replica_scale": 1,
        "admission": "whole-footprint",
        "road_totals": [8, 8],
        "vehicles": {
            "modes": ["car", "freight", "bus"],
            "offered": [8, 0, 0],
            "completed": [completed_car, 0, 0],
            "on_road": 0,
            "pending_entry": 0
        },
        "state_digests": digests
    })
}

// ======================= C01: D01 (1 POS + 11 NEG) =======================

#[test]
fn d01_p01() {
    let tmp = fresh_tmp("d01_p01");
    let rows = vec![make_pos_row("M01"), make_neg_row("M02", "EVIDENCE_MISSING", "gate_closure", "artifacts.file")];
    let (rel, arel, asha) = build_synthetic_evidence_bundle(&tmp, &rows);
    let n = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&asha)).unwrap();
    assert_eq!(n, 3);
    let cli = Command::new(gate_bin())
        .args(["verify-mutations", &tmp.join(&rel).join("mutations.tsv").to_string_lossy()])
        .output()
        .unwrap();
    assert_eq!(cli.status.code(), Some(0));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n01() {
    let tmp = fresh_tmp("d01_n01");
    let rows: Vec<_> = (1..=36).map(|i| make_neg_row(&format!("M{i:02}"), "EVIDENCE_HASH", "gate_hash", "artifact_sha256")).collect();
    let (rel, arel, asha) = build_synthetic_evidence_bundle(&tmp, &rows);
    // Flip all 36 PASS->FAIL WITHOUT updating NODE.json hash
    let mp = tmp.join(&rel).join("mutations.tsv");
    let tampered = fs::read_to_string(&mp).unwrap().replace("\tPASS\n", "\tFAIL\n");
    fs::write(&mp, tampered).unwrap();
    let err = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&asha)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.rc), ("EVIDENCE_HASH", "gate_hash", 2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n02() {
    let tmp = fresh_tmp("d01_n02");
    let mut r2 = make_neg_row("M02", "EVIDENCE_HASH", "gate_hash", "artifact_sha256");
    r2.verdict = "FAIL".into();
    let rows = vec![make_pos_row("M01"), r2];
    let (rel, arel, asha) = build_synthetic_evidence_bundle(&tmp, &rows);
    let err = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&asha)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.rc), ("MUTATION_FAILED", "gate_semantic", 2));
    let cli = Command::new(gate_bin())
        .args(["verify-mutations", &tmp.join(&rel).join("mutations.tsv").to_string_lossy()])
        .output()
        .unwrap();
    assert_eq!(cli.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&cli.stderr).contains("MUTATION_FAILED"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n03() {
    let tmp = fresh_tmp("d01_n03");
    let rows: Vec<_> = (1..=36)
        .map(|i| {
            let mut r = make_neg_row(&format!("M{i:02}"), "EVIDENCE_HASH", "gate_hash", "artifact_sha256");
            r.verdict = "FAIL".into();
            r
        })
        .collect();
    let (rel, arel, asha) = build_synthetic_evidence_bundle(&tmp, &rows);
    let err = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&asha)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.rc), ("MUTATION_FAILED", "gate_semantic", 2));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n04() {
    let rows = vec![make_pos_row("M01")];
    let req: BTreeSet<String> = ["M01", "M02"].into_iter().map(str::to_owned).collect();
    let err = verify_mutations_semantic(&rows, &req).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("MUTATION_MISSING", "gate_semantic", "mutations.id"));
}

#[test]
fn d01_n05() {
    // Replace M02 with duplicate M01 keeping row count == 2; MUST return MUTATION_DUPLICATE before MUTATION_MISSING!
    let rows = vec![make_pos_row("M01"), make_pos_row("M01")];
    let req: BTreeSet<String> = ["M01", "M02"].into_iter().map(str::to_owned).collect();
    let err = verify_mutations_semantic(&rows, &req).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("MUTATION_DUPLICATE", "gate_semantic", "mutations.id"));
}

#[test]
fn d01_n06() {
    let tmp = fresh_tmp("d01_n06");
    let rows = vec![make_pos_row("M01")];
    let (rel, arel, _) = build_synthetic_evidence_bundle(&tmp, &rows);
    // Append nonexistent child artifact to NODE.json and reseal audit.tsv
    let ep = tmp.join(&rel).join("NODE.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&ep).unwrap()).unwrap();
    doc["artifacts"].as_array_mut().unwrap().push(json!({
        "file": "ghost.tsv", "bytes": 1, "sha256": "0".repeat(64),
        "producer_attempt": "V02/1", "verifier_attempt": "V02/1", "logical_type": "ghost"
    }));
    fs::write(&ep, serde_json::to_vec(&doc).unwrap()).unwrap();
    let e_sha = file_sha(&ep).unwrap();
    let ap = tmp.join(&arel);
    fs::write(&ap, format!("issue\tevidence\tsha256\nNODE\tNODE.json\t{e_sha}\n")).unwrap();
    let a_sha = file_sha(&ap).unwrap();
    let err = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&a_sha)).unwrap_err();
    assert_eq!(err.code, "EVIDENCE_MISSING");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n07() {
    let tmp = fresh_tmp("d01_n07");
    let rows = vec![make_pos_row("M01")];
    let (rel, arel, asha) = build_synthetic_evidence_bundle(&tmp, &rows);
    let mp = tmp.join(&rel).join("mutations.tsv");
    let ext = tmp.join("external_mutations.tsv");
    fs::copy(&mp, &ext).unwrap();
    fs::remove_file(&mp).unwrap();
    symlink(&ext, &mp).unwrap();
    let err = verify_evidence_bundle_closure(&tmp, &rel, &arel, Some(&asha)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str()), ("EVIDENCE_PATH", "gate_closure"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n08() {
    let tmp = fresh_tmp("d01_n08");
    let prior_sha = "20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7";
    let prior_plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/q17_release/PLAN_1_5_5.json");
    fs::create_dir_all(tmp.join("artifacts/q17_release")).unwrap();
    fs::create_dir_all(tmp.join("docs/qim")).unwrap();
    fs::copy(&prior_plan, tmp.join("artifacts/q17_release/PLAN_1_5_5.json")).unwrap();
    let mut p: Value = serde_json::from_slice(&fs::read(&prior_plan).unwrap()).unwrap();
    p["version"] = json!("1.5.6");
    p["q17_prior_plan"] = json!("artifacts/q17_release/PLAN_1_5_5.json");
    p["q17_prior_plan_sha256"] = json!(prior_sha);
    p["q17_evidence"] = json!("artifacts/q17_release/candidate.sha256");
    p["q17_evidence_sha256"] = json!("a".repeat(64));
    p["release_accepted"] = json!(true);
    p["production_release_status"] = json!("APPROVED");
    // Write a stale v1.5.5 approval receipt for v1.5.6 candidate
    let ap = tmp.join("artifacts/q17_release/approval.json");
    fs::write(&ap, serde_json::to_vec(&json!({
        "version": "1.5.5",
        "candidate": "a".repeat(64),
        "status": "APPROVED",
        "rollback_version": "1.5.4"
    })).unwrap()).unwrap();
    p["q17_approval_sha256"] = json!(file_sha(&ap).unwrap());
    fs::write(tmp.join("docs/qim/PLAN.json"), serde_json::to_vec(&p).unwrap()).unwrap();
    let err = metroflow_control::q17_gate::validate_plan(&tmp, &p, true).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str()), ("CANDIDATE_MISMATCH", "gate_bind"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n09() {
    let tmp = fresh_tmp("d01_n09");
    let inst = tmp.join("installed.sha256");
    fs::write(&inst, "other-release-bytes\n").unwrap();
    let pin = "1".repeat(64);
    let err = verify_installed_manifest(&inst, &pin).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("INSTALL_MANIFEST_MISMATCH", "gate_bind", "installed.sha256"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n10() {
    let tmp = fresh_tmp("d01_n10");
    let cand_file = tmp.join("branches.tsv");
    fs::write(&cand_file, "mask\tP\tprevention_proved\n0\t1\t0\n").unwrap();
    let orig_sha = file_sha(&cand_file).unwrap();
    fs::write(&cand_file, "mask\tP\tprevention_proved\n0\t1\t0\n\n").unwrap();
    let got_sha = file_sha(&cand_file).unwrap();
    assert_ne!(orig_sha, got_sha);
    // Validate via q17_gate full inventory check
    let prior_sha = "20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7";
    let prior_plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/q17_release/PLAN_1_5_5.json");
    fs::create_dir_all(tmp.join("artifacts/q17_release")).unwrap();
    fs::create_dir_all(tmp.join("docs/qim")).unwrap();
    fs::copy(&prior_plan, tmp.join("artifacts/q17_release/PLAN_1_5_5.json")).unwrap();
    let mut p: Value = serde_json::from_slice(&fs::read(&prior_plan).unwrap()).unwrap();
    p["version"] = json!("1.5.6");
    p["q17_prior_plan"] = json!("artifacts/q17_release/PLAN_1_5_5.json");
    p["q17_prior_plan_sha256"] = json!(prior_sha);
    p["release_accepted"] = json!(false);
    p["production_release_status"] = json!("CANDIDATE_READY");
    let cpath = tmp.join("artifacts/q17_release/candidate.sha256");
    fs::write(&cpath, format!("{orig_sha}  branches.tsv\n")).unwrap();
    let err = metroflow_control::q17_gate::inventory_entries(&tmp, &cpath).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("CANDIDATE_HASH", "gate_hash", "candidate.sha256"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d01_n11() {
    let tmp = fresh_tmp("d01_n11");
    let rows1 = vec![make_pos_row("M01")];
    let (_rel1, _arel1, pinned_root) = build_synthetic_evidence_bundle(&tmp, &rows1);
    // Completely rewrite and internally reseal the entire bundle with altered content
    let rows2 = vec![make_pos_row("M01"), make_neg_row("M02", "EVIDENCE_HASH", "gate_hash", "artifact_sha256")];
    let (rel2, arel2, new_root) = build_synthetic_evidence_bundle(&tmp, &rows2);
    assert_ne!(pinned_root, new_root);
    let err = verify_evidence_bundle_closure(&tmp, &rel2, &arel2, Some(&pinned_root)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("EVIDENCE_ROOT", "gate_root", "evidence_root_sha256"));
    let _ = fs::remove_dir_all(&tmp);
}

// ======================= C01: D08 (2 POS + 9 NEG) =======================

#[test]
fn d08_p01() {
    let tmp = fresh_tmp("d08_p01");
    let p = tmp.join("dia.json");
    fs::write(&p, serde_json::to_vec(&synthetic_diamond9_day(&[3600.0, 7200.0], 8, false)).unwrap()).unwrap();
    assert!(validate_day_receipt(&p, 7200.0, &[3600.0, 7200.0]).is_ok());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d08_p02() {
    let rows = vec![
        make_pos_row("D08_P01"),
        make_neg_row("D08_N01", "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed"),
        make_neg_row("D08_N02", "CENSUS_MISSING", "ledger_census", "state_digests.stuck_census"),
    ];
    let req: BTreeSet<String> = rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(verify_mutations_semantic(&rows, &req).unwrap(), 3);
}

#[test]
fn d08_n01() {
    let tmp = fresh_tmp("d08_n01");
    let p = tmp.join("dia_999.json");
    fs::write(&p, serde_json::to_vec(&synthetic_diamond9_day(&[3600.0, 7200.0], 999, false)).unwrap()).unwrap();
    let msg = validate_day_receipt(&p, 7200.0, &[3600.0, 7200.0]).unwrap_err();
    assert!(msg.contains("999") && msg.contains("exited 8"), "unexpected msg: {msg}");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d08_n02() {
    let tmp = fresh_tmp("d08_n02");
    let p = tmp.join("dia_nocensus.json");
    fs::write(&p, serde_json::to_vec(&synthetic_diamond9_day(&[3600.0, 7200.0], 8, true)).unwrap()).unwrap();
    let msg = validate_day_receipt(&p, 7200.0, &[3600.0, 7200.0]).unwrap_err();
    assert!(msg.contains("missing stuck_census"), "unexpected msg: {msg}");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d08_n03() {
    let tmp = fresh_tmp("d08_n03");
    let p = tmp.join("dia.json");
    fs::write(&p, serde_json::to_vec(&synthetic_diamond9_day(&[3600.0, 7200.0], 8, false)).unwrap()).unwrap();
    let msg = validate_day_receipt(&p, 7200.0, &[1800.0, 3600.0, 7200.0]).unwrap_err();
    assert!(msg.contains("RESTART-TIME mismatch"), "unexpected msg: {msg}");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d08_n04() {
    // M32 shadowed by DIGEST_TIMES error cited as COMPLETED_GT_EXITED -> REASON_MISMATCH
    let obs = Q17Error::new("DIGEST_TIMES", "ledger_time", "digest_times_s", "3 times vs 2");
    let err = audit_negative_result(true, 1, "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("REASON_MISMATCH", "audit_meta", "observed_reason"));
}

#[test]
fn d08_n05() {
    let obs = Q17Error::new("COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", "999 > 8");
    let err = audit_negative_result(true, 1, "", "ledger_mode", "vehicles.completed", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("EXPECTATION_EMPTY", "audit_meta", "expect"));
    let tmp = fresh_tmp("d08_n05");
    let legacy = tmp.join("legacy.tsv");
    fs::write(&legacy, "id\tcategory\ttarget\texpected_substr\tobserved_rc\tmatched\tverdict\nM26\tj01\tunexplored\t\t1\ttrue\tPASS\n").unwrap();
    let err2 = verify_mutations_tsv_file(&legacy, None).unwrap_err();
    assert_eq!(err2.code, "EXPECTATION_EMPTY");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d08_n06() {
    let mut obs = Q17Error::new("COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", "SIGSEGV");
    obs.rc = 139;
    let err = audit_negative_result(true, 1, "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("ABNORMAL_TERMINATION", "audit_meta", "rc"));
}

#[test]
fn d08_n07() {
    let obs = Q17Error::new("COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", "none");
    let err = audit_negative_result(true, 0, "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("NO_TEST_EXECUTED", "audit_meta", "count"));
    let req = BTreeSet::new();
    let err2 = verify_mutations_semantic(&[], &req).unwrap_err();
    assert_eq!(err2.code, "NO_TEST_EXECUTED");
}

#[test]
fn d08_n08() {
    let obs = Q17Error::new("COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", "999 > 8");
    let err = audit_negative_result(false, 1, "COMPLETED_GT_EXITED", "ledger_mode", "vehicles.completed", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("POSITIVE_CONTROL_FAILED", "audit_meta", "pos_control"));
}

#[test]
fn d08_n09() {
    // Per R01/3 & R10/1: DIGEST_TIMES rejection cited as M33 CENSUS_MISSING -> REASON_MISMATCH!
    let obs = Q17Error::new("DIGEST_TIMES", "ledger_time", "digest_times_s", "3 times vs 2");
    let err = audit_negative_result(true, 1, "CENSUS_MISSING", "ledger_census", "state_digests.stuck_census", &obs, 0).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str(), err.field.as_str()), ("REASON_MISMATCH", "audit_meta", "observed_reason"));
    // Also record live qim-ledger M33 + 3-times precedence (CENSUS_MISSING fires before RESTART-TIME)
    let tmp = fresh_tmp("d08_n09");
    let p = tmp.join("dia_nocensus_3t.json");
    fs::write(&p, serde_json::to_vec(&synthetic_diamond9_day(&[3600.0, 7200.0], 8, true)).unwrap()).unwrap();
    let msg = validate_day_receipt(&p, 7200.0, &[1800.0, 3600.0, 7200.0]).unwrap_err();
    assert!(msg.contains("missing stuck_census"), "expected CENSUS_MISSING precedence, got: {msg}");
    let _ = fs::remove_dir_all(&tmp);
    let _ = sha(b"");
}

// ======================= C02: D02 (2 POS + 15 NEG) =======================

fn causal_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_metroflow-q17-causal"))
}

fn perf_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_metroflow-q17-perf"))
}

fn make_12_edges(p_b: bool) -> Vec<Value> {
    let cells = metroflow_control::q17_causal::TARGET_CYCLE_CELLS;
    let occ = if p_b { 99.0 } else { 50.0 };
    (0..12)
        .map(|k| {
            let f = cells[k];
            let t = cells[(k + 1) % 12];
            json!({
                "from": f, "to": t,
                "head_id": 100 + k, "head_dest": t, "head_req_m": 5.0,
                "from_head_claim": false,
                "to_storage_m": 100.0, "to_occ_m": occ, "to_reserved_m": 0.0, "to_holes_m": 0.0,
                "to_available_a_m": 100.0 - occ, "to_upper_b_m": 100.0 - occ
            })
        })
        .collect()
}

fn make_valid_trace(ambig: u64) -> Value {
    let e0 = make_12_edges(false);
    let e1 = make_12_edges(true);
    let t0 = 40199.0_f64;
    let t1 = 40200.0_f64;
    let s0 = json!({"seq": 0, "when": "pre", "trigger": "hole_mature", "t_s": t0, "t_bits": t0.to_bits(), "phase": 0, "p_b": false, "p_h0": false, "edges": e0});
    let s1 = json!({"seq": 1, "when": "post", "trigger": "road_move", "t_s": t1, "t_bits": t1.to_bits(), "phase": 1, "p_b": true, "p_h0": true, "edges": e1});
    json!({
        "schema": "metroflow.q17.cycle_trace.v1",
        "target_cycle_cells": metroflow_control::q17_causal::TARGET_CYCLE_CELLS,
        "dropped_snapshots": 0,
        "crosscheck_ok": true,
        "boundary_ambiguous_count": ambig,
        "end_state_sha256": "a".repeat(64),
        "p_b_at_end": true,
        "p_h0_at_end": true,
        "snapshots": [s0, s1.clone()],
        "final_snapshot": s1
    })
}

/// Builds a synthetic 3-bit causal bundle matching Q16 formula: Y=0 iff bit0(u0=1) or bit2(u2=4) AND bit1(u1=2).
/// Wait: for exact Q16 fixture (8-bit or 3-bit): with 3 bits (0=u1=26702, 1=u5=27132, 2=u7=26923):
/// F = {m | (m & 2 != 0) && (m & 5 != 0)} = {3, 6, 7}; min_break=min_prev={3, 6}, inc_suff={2, 5}, min_suff={2}.
fn write_synthetic_causal_bundle(dir: &Path, fired_override: Option<(u64, u64)>, y_ph0_contra: bool, bad_sha: bool, drop_drain: bool, drop_inc_suff_5: bool, drop_decisions: bool, bad_vid: bool, bad_release: bool, drop_heads: bool) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    fs::create_dir_all(dir).unwrap();
    let pref_sha = "1".repeat(64);
    let exe_sha = "2".repeat(64);
    let man_sha = "3".repeat(64);
    let cells = metroflow_control::q17_causal::TARGET_CYCLE_CELLS;
    let mut heads: Vec<Value> = (0..12)
        .map(|k| json!({"from": cells[k], "to": cells[(k+1)%12], "head_id": 500 + k}))
        .collect();
    if drop_heads {
        heads.pop();
    }
    let ents = json!([
        {"u_idx": 0, "vehicle_id": 26702, "offset": 3, "from_cell": 149, "to_cell": 113},
        {"u_idx": 1, "vehicle_id": 27132, "offset": 2, "from_cell": 148, "to_cell": 130},
        {"u_idx": 2, "vehicle_id": 26923, "offset": 4, "from_cell": 147, "to_cell": 135}
    ]);
    let mut decs = ents.clone();
    if bad_vid {
        decs[1]["vehicle_id"] = json!(99999);
    }
    let mut dom = json!({
        "prefix_state_sha256": pref_sha,
        "executable_sha256": exe_sha,
        "manifest_sha256": man_sha,
        "factual_entries": ents,
        "factual_40500_blocked_heads": heads
    });
    if !drop_decisions {
        dom["decisions"] = decs;
    }
    let pref = json!({
        "prefix_t_s": 40191.25,
        "state_sha256": pref_sha,
        "executable_sha256": exe_sha,
        "manifest_sha256": man_sha,
        "p_b_at_prefix": false
    });
    let mut br = String::from(metroflow_control::q17_causal::BRANCHES_HEADER);
    br.push('\n');
    for m in 0u64..8 {
        let y = if (m & 2 != 0) && (m & 5 != 0) { 0 } else { 1 };
        let ph0 = if y_ph0_contra && m == 3 { 1 } else { y };
        let prev = if y == 0 { 1 } else { 0 };
        let fired = match fired_override {
            Some((fm, fv)) if fm == m => fv,
            _ => m & 6, // valid proper subset demonstration on bit 0
        };
        let sha40500 = if bad_sha && m == 1 { String::new() } else { format!("{:064x}", 100 + m) };
        let (s86, tc, lk, or8, db, dc) = if y == 0 && !drop_drain {
            (format!("{:064x}", 200 + m), "100", "0", "0", "0", "true")
        } else {
            (String::new(), "", "", "", "", "")
        };
        br.push_str(&format!(
            "{m}\t{}\t{fired}\t{y}\t{ph0}\t{prev}\t{sha40500}\ttrue\t{s86}\t{tc}\t{lk}\t{or8}\t{db}\t{dc}\t\n",
            m.count_ones()
        ));
    }
    let inc_suf = if drop_inc_suff_5 { json!([2]) } else { json!([2, 5]) };
    let min_doc = json!({
        "release_t_s": if bad_release { 40190.0 } else { 40205.91841669115 },
        "prefix_state_sha256": pref_sha,
        "executable_sha256": exe_sha,
        "manifest_sha256": man_sha,
        "unexplored_count": 0,
        "f_count": 3,
        "preventing_count": 3,
        "min_breaking_masks": [3, 6],
        "inclusion_minimal_breaking_masks": [3, 6],
        "min_preventing_masks": [3, 6],
        "inclusion_minimal_preventing_masks": [3, 6],
        "min_sufficient_masks": [2],
        "inclusion_minimal_sufficient_masks": inc_suf
    });
    let dp = dir.join("domain.json");
    let pp = dir.join("prefix.json");
    let bp = dir.join("branches.tsv");
    let mp = dir.join("minimum.json");
    fs::write(&dp, serde_json::to_vec(&dom).unwrap()).unwrap();
    fs::write(&pp, serde_json::to_vec(&pref).unwrap()).unwrap();
    fs::write(&bp, br).unwrap();
    fs::write(&mp, serde_json::to_vec(&min_doc).unwrap()).unwrap();
    (dp, pp, bp, mp)
}

#[test]
fn d02_p01() {
    let tmp = fresh_tmp("d02_p01");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, false, false, false, false, false);
    let fam = metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap();
    assert_eq!(fam.min_sufficient, vec![2]);
    assert_eq!(fam.inclusion_minimal_sufficient, vec![2, 5]);
    assert_eq!(fam.min_breaking, vec![3, 6]);
    let cli = Command::new(causal_bin())
        .args(["verify", "--domain", &dp.to_string_lossy(), "--prefix", &pp.to_string_lossy(), "--branches", &bp.to_string_lossy(), "--minimum", &mp.to_string_lossy()])
        .output().unwrap();
    assert_eq!(cli.status.code(), Some(0));
    let tp = tmp.join("trace.json");
    fs::write(&tp, serde_json::to_vec(&make_valid_trace(0)).unwrap()).unwrap();
    let cli2 = Command::new(causal_bin()).args(["verify-trace", "--trace", &tp.to_string_lossy()]).output().unwrap();
    assert_eq!(cli2.status.code(), Some(0));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_p02() {
    // fired_mask = m & 6 is a legal proper subset of selected mask m on odd m (lost opportunity).
    let tmp = fresh_tmp("d02_p02");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, Some((7, 2)), false, false, false, false, false, false, false, false);
    assert!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).is_ok());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n01() {
    let tmp = fresh_tmp("d02_n01");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, false, false, true, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "DECISION_IDENTITY");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n02() {
    let tmp = fresh_tmp("d02_n02");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, false, false, false, true, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "RELEASE_BEFORE_PREFIX");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n03() {
    let tmp = fresh_tmp("d02_n03");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, false, false, false, false, true);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "HEADS_MISSING");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n04() {
    let tmp = fresh_tmp("d02_n04");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, Some((3, 4)), false, false, false, false, false, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "FIRED_NOT_SELECTED");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n05() {
    let tmp = fresh_tmp("d02_n05");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, true, false, false, false, false, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "PREDICATE_CONTRADICTION");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n06() {
    let tmp = fresh_tmp("d02_n06");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, true, false, false, false, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "STATE_SHA_INVALID");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n07() {
    let mut tr = make_valid_trace(0);
    tr["snapshots"] = json!([]);
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "TRACE_EMPTY");
}

#[test]
fn d02_n08() {
    let tr = make_valid_trace(1);
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "BOUNDARY_UNRESOLVED");
}

#[test]
fn d02_n09() {
    // Compound case: empty snapshots AND boundary_ambiguous_count==1 -> MUST report TRACE_EMPTY first!
    let mut tr = make_valid_trace(1);
    tr["snapshots"] = json!([]);
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "TRACE_EMPTY");
}

#[test]
fn d02_n10() {
    let mut tr = make_valid_trace(0);
    tr["final_snapshot"] = Value::Null;
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "TRACE_END_MISSING");
}

#[test]
fn d02_n11() {
    let tmp = fresh_tmp("d02_n11");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, false, true, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "DECISIONS_MISSING");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n12() {
    let mut tr = make_valid_trace(0);
    // Drop edge 113->589 (index 9)
    tr["snapshots"][0]["edges"].as_array_mut().unwrap().remove(9);
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "RING_INCOMPLETE");
}

#[test]
fn d02_n13() {
    let mut tr = make_valid_trace(0);
    let t = 40200.0_f64;
    tr["snapshots"][0]["t_s"] = json!(t);
    tr["snapshots"][0]["t_bits"] = json!(t.to_bits());
    tr["snapshots"][0]["phase"] = json!(1); // hole_mature inverted to phase 1!
    assert_eq!(metroflow_control::q17_causal::verify_cycle_trace_q17(&tr).unwrap_err().code, "EVENT_ORDER");
}

#[test]
fn d02_n14() {
    // Drop inclusion-minimal sufficient mask (synthetic analogue of Q16 mask 130) while keeping cardinality-min!
    let tmp = fresh_tmp("d02_n14");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, false, true, false, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "MINIMAL_FAMILY_INCOMPLETE");
    // Also test real Q16 8-bit formula: F = {m | (m & 32 != 0) && (m & 130 != 0)} => min_suff=[32], inc_suff=[32, 130]
    let rows_q16: Vec<metroflow_control::q17_causal::Q17BranchRow> = (0u64..256)
        .map(|m| {
            let y = if (m & 32 != 0) && (m & 130 != 0) { 0 } else { 1 };
            metroflow_control::q17_causal::Q17BranchRow {
                mask: m, popcount: m.count_ones(), fired_mask: m,
                y_p_b_40500: y, p_h0_40500: y, prevention_proved: 0,
                state_40500_sha256: format!("{m:064x}"), heads_passed_40500: y == 0,
                state_86400_sha256: None, transit_completed_86400: None, locked_end_86400: None,
                on_road_end_86400: None, drain_blocked_108000: None, drain_conservation_ok: None, fail_reason: String::new(),
            }
        })
        .collect();
    let fam = metroflow_control::q17_causal::compute_exact_families_q17(8, &rows_q16).unwrap();
    assert_eq!(fam.min_sufficient, vec![32]);
    assert_eq!(fam.inclusion_minimal_sufficient, vec![32, 130]);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d02_n15() {
    let tmp = fresh_tmp("d02_n15");
    let (dp, pp, bp, mp) = write_synthetic_causal_bundle(&tmp, None, false, false, true, false, false, false, false, false);
    assert_eq!(metroflow_control::q17_causal::verify_causal_bundle_q17(&dp, &pp, &bp, &mp).unwrap_err().code, "DRAIN_EVIDENCE_MISSING");
    let _ = fs::remove_dir_all(&tmp);
}

// ======================= C06: D07 (2 POS + 8 NEG) =======================

fn make_perf_lane() -> Value {
    let bin_a = "a".repeat(64);
    let bin_b = "b".repeat(64);
    let digs = json!([
        ["28800.000", "1".repeat(64)],
        ["43200.000", "2".repeat(64)],
        ["64800.000", "3".repeat(64)],
        ["86400.000", "4".repeat(64)]
    ]);
    let mut attempts = Vec::new();
    for slot in ["0A", "1B", "2B", "3A", "4A", "5B", "6P"] {
        let arm = &slot[1..2];
        let bsha = if arm == "A" { &bin_a } else { &bin_b };
        attempts.push(json!({
            "slot": slot, "arm": arm, "attempt": 1, "exit_code": 0,
            "wall_s": 100.0, "solver_wall_s": 95.0, "idle_fraction": 0.9,
            "peak_rss_bytes": 100_000_000u64, "state_digests_sha": digs,
            "accepted": true, "discard_reason": null, "binary_sha256": bsha,
            "spec": "s", "out_rel": slot
        }));
    }
    json!({
        "bin_a_sha256": bin_a, "bin_b_sha256": bin_b,
        "sample_min_idle": 0.75, "max_wall_s": 600.0, "max_rss_bytes": 4_294_967_296u64,
        "python_used": false,
        "summary": {"total_attempts": 7, "discarded_count": 0, "a_eq_b_state_parity": true},
        "attempts": attempts
    })
}

#[test]
fn d07_p01() {
    let tmp = fresh_tmp("d07_p01");
    let lane = make_perf_lane();
    let p = tmp.join("lane.json");
    fs::write(&p, serde_json::to_vec(&lane).unwrap()).unwrap();
    let cli = Command::new(perf_bin()).args(["reaggregate", &p.to_string_lossy()]).output().unwrap();
    assert_eq!(cli.status.code(), Some(0));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d07_p02() {
    // Lane with 1 discarded low-idle retry + 1 accepted retry on 0A
    let tmp = fresh_tmp("d07_p02");
    let mut lane = make_perf_lane();
    let mut bad = lane["attempts"][0].clone();
    bad["attempt"] = json!(1);
    bad["idle_fraction"] = json!(0.50);
    bad["accepted"] = json!(false);
    bad["discard_reason"] = json!("low_idle");
    lane["attempts"][0]["attempt"] = json!(2);
    lane["attempts"].as_array_mut().unwrap().insert(0, bad);
    lane["summary"]["total_attempts"] = json!(8);
    lane["summary"]["discarded_count"] = json!(1);
    let raw = tmp.join("attempts.jsonl");
    let lines: Vec<String> = lane["attempts"].as_array().unwrap().iter().map(|v| v.to_string()).collect();
    fs::write(&raw, lines.join("\n") + "\n").unwrap();
    let out = metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, Some(&raw), true).unwrap();
    assert_eq!(out["discarded_count"], 1);
    assert_eq!(out["total_attempts"], 8);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d07_n01() {
    let mut lane = make_perf_lane();
    for a in lane["attempts"].as_array_mut().unwrap() {
        a["state_digests_sha"] = json!([]);
    }
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_OBSERVATION_COUNT");
}

#[test]
fn d07_n02() {
    let mut lane = make_perf_lane();
    lane["attempts"][0]["binary_sha256"] = json!("X");
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_BINARY_FORMAT");
}

#[test]
fn d07_n03() {
    let mut lane = make_perf_lane();
    for a in lane["attempts"].as_array_mut().unwrap() {
        if a["arm"] == "B" {
            a["arm"] = json!("A");
        }
    }
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_SLOT_ARM");
}

#[test]
fn d07_n04() {
    let mut lane = make_perf_lane();
    lane["attempts"].as_array_mut().unwrap().retain(|a| a["arm"] != "B");
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_ARM_MISSING");
}

#[test]
fn d07_n05() {
    let mut lane = make_perf_lane();
    lane["attempts"][1]["binary_sha256"] = json!("f".repeat(64));
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_BINARY_BINDING");
}

#[test]
fn d07_n06() {
    let mut lane = make_perf_lane();
    lane["attempts"][0]["accepted"] = json!(false);
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_IDLE_DECISION");
}

#[test]
fn d07_n07() {
    let mut lane = make_perf_lane();
    lane["attempts"][1]["state_digests_sha"][1][1] = json!("9".repeat(64));
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, None, true).unwrap_err().code, "PERF_PARITY_MISMATCH");
}

#[test]
fn d07_n08() {
    let tmp = fresh_tmp("d07_n08");
    let lane = make_perf_lane();
    let raw = tmp.join("attempts.jsonl");
    let mut lines: Vec<String> = lane["attempts"].as_array().unwrap().iter().map(|v| v.to_string()).collect();
    // Raw file retains an extra discarded attempt dropped from summary
    let mut disc = lane["attempts"][0].clone();
    disc["idle_fraction"] = json!(0.2);
    disc["accepted"] = json!(false);
    lines.push(disc.to_string());
    fs::write(&raw, lines.join("\n") + "\n").unwrap();
    assert_eq!(metroflow_control::q17_perf::verify_perf_lane_q17(&lane, &metroflow_control::q17_perf::DEFAULT_PERF_TIMES, Some(&raw), true).unwrap_err().code, "PERF_ATTEMPT_LOSS");
    let _ = fs::remove_dir_all(&tmp);
}

// ======================= C03: D06 (3 POS + 9 NEG) =======================

fn make_q17_day(replica: u64, spec_r: Option<u64>, totals_override: Option<Value>, cycles: Value, gridlock: u64, cells_in: u64, empty_mass: bool) -> Value {
    let m0 = if empty_mass { 0 } else { 1 };
    let m1 = if empty_mass { 0 } else { 1 };
    let on_road = m0 + m1;
    let ex = 8 - on_road;
    let mut sc = json!({
        "t": 7200.0,
        "admission": "whole-footprint",
        "law": "offer",
        "heads_waiting_physical": 0,
        "heads_waiting_reservation": 0,
        "heads_claimed_in_service": 0,
        "heads_partly_served_unclaimed": 0,
        "physical_gridlock_cycles": gridlock,
        "cells_in_physical_cycles": cells_in,
        "held_total_m": 0.0,
        "cycles": cycles,
        "reservation_examples": []
    });
    if gridlock > 0 && !empty_mass {
        sc["cycle_head_dests"] = json!({"0": 1, "1": 0});
    }
    let sc0 = json!({
        "t": 3600.0,
        "admission": "whole-footprint",
        "law": "offer",
        "heads_waiting_physical": 0,
        "heads_waiting_reservation": 0,
        "heads_claimed_in_service": 0,
        "heads_partly_served_unclaimed": 0,
        "physical_gridlock_cycles": 0,
        "cells_in_physical_cycles": 0,
        "held_total_m": 0.0,
        "cycles": [],
        "reservation_examples": []
    });
    let totals1 = totals_override.unwrap_or_else(|| json!([8, ex, 0.0, 0.0, 0.0, 0.0, 0.0]));
    let mut day = json!({
        "replica_scale": replica,
        "integerization": {"replica_scale": spec_r.unwrap_or(replica)},
        "run_spec": format!("kinematic-wave;replica={}", spec_r.unwrap_or(replica)),
        "admission": "whole-footprint",
        "road_totals": [8, ex],
        "vehicles": {
            "modes": ["car", "freight", "bus"],
            "offered": [8, 0, 0],
            "completed": [ex, 0, 0],
            "on_road": on_road,
            "pending_entry": 0
        },
        "state_digests": [
            {
                "time_s": 3600.0, "sha256": format!("{:064x}", 1),
                "cells": {"mass": [0, 0], "pending": [0, 0], "entered": [4, 0], "exited": [4, 0], "speed": [10.0, 10.0]},
                "ledger": [[4, 4, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0]],
                "totals": [4, 4, 0.0, 0.0, 0.0, 0.0, 0.0],
                "stuck_census": sc0
            },
            {
                "time_s": 7200.0, "sha256": format!("{:064x}", 2),
                "cells": {"mass": [m0, m1], "pending": [0, 0], "entered": [8, 4], "exited": [8 - m0, 4 - m1], "speed": [10.0, 10.0]},
                "ledger": [[8, ex, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0], [0, 0, 0.0, 0.0, 0.0]],
                "totals": totals1,
                "stuck_census": sc
            }
        ]
    });
    let _ = &mut day;
    day
}

#[test]
fn d06_p01() {
    let tmp = fresh_tmp("d06_p01");
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(1, None, None, json!([]), 0, 0, true)).unwrap()).unwrap();
    assert!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], Some(1), None, Some(8)).is_ok());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_p02() {
    let tmp = fresh_tmp("d06_p02");
    let p = tmp.join("d_active.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(1, None, None, json!([]), 0, 0, false)).unwrap()).unwrap();
    let res = metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], Some(1), None, Some(6)).unwrap();
    assert_eq!(res["vehicles_on_road_end"], 2);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_p03() {
    let tmp = fresh_tmp("d06_p03");
    for r in [2u64, 64u64] {
        let p = tmp.join(format!("d_r{r}.json"));
        fs::write(&p, serde_json::to_vec(&make_q17_day(r, Some(r), None, json!([]), 0, 0, true)).unwrap()).unwrap();
        let res = metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], Some(r), None, Some(8)).unwrap();
        assert_eq!(res["replica_scale"], r);
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n01() {
    // Empty road with cycles=[[0,0]] MUST trigger CYCLE_ON_EMPTY_ROAD strictly BEFORE duplicate-vertex!
    let tmp = fresh_tmp("d06_n01");
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(1, None, None, json!([[0, 0]]), 1, 2, true)).unwrap()).unwrap();
    let err = metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str()), ("CYCLE_ON_EMPTY_ROAD", "ledger_cycle"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n02() {
    let tmp = fresh_tmp("d06_n02");
    let mut day = make_q17_day(1, None, None, json!([]), 0, 0, true);
    day["state_digests"][0]["ledger"][0][0] = json!(999999);
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&day).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err().code, "INTERMEDIATE_LEDGER");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n03() {
    // Truncated totals length 2 -> TOTALS_DIMENSION!
    let tmp = fresh_tmp("d06_n03");
    let mut day = make_q17_day(1, None, None, json!([]), 0, 0, true);
    day["state_digests"][0]["totals"] = json!([4, 4]);
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&day).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err().code, "TOTALS_DIMENSION");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n04() {
    let tmp = fresh_tmp("d06_n04");
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(65, Some(65), None, json!([]), 0, 0, true)).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err().code, "REPLICA_RANGE");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n05() {
    let tmp = fresh_tmp("d06_n05");
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(2, Some(1), None, json!([]), 0, 0, true)).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], Some(1), None, None).unwrap_err().code, "REPLICA_BINDING");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n06() {
    let tmp = fresh_tmp("d06_n06");
    let p = tmp.join("d.json");
    fs::write(&p, serde_json::to_vec(&make_q17_day(1, None, None, json!([]), 0, 0, true)).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, Some(7)).unwrap_err().code, "COMPLETION_MISMATCH");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n07() {
    let tmp = fresh_tmp("d06_n07");
    let p = tmp.join("d.json");
    let mut turns = std::collections::BTreeSet::new();
    turns.insert((0usize, 1usize)); // missing (1, 0) return edge!
    fs::write(&p, serde_json::to_vec(&make_q17_day(1, None, None, json!([[0, 1]]), 1, 2, false)).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, Some(&turns), None).unwrap_err().code, "CYCLE_EDGE_INVALID");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n08() {
    let tmp = fresh_tmp("d06_n08");
    let p = tmp.join("d.json");
    let mut day = make_q17_day(1, None, None, json!([[0, 1]]), 1, 2, false);
    day["state_digests"][1]["stuck_census"]["cycle_head_dests"] = json!({"0": 99, "1": 0});
    fs::write(&p, serde_json::to_vec(&day).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err().code, "CYCLE_HEAD_MISMATCH");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d06_n09() {
    let tmp = fresh_tmp("d06_n09");
    let p = tmp.join("d.json");
    let day = make_q17_day(1, None, Some(json!([8, 999, 0.0, 0.0, 0.0, 0.0, 0.0])), json!([]), 0, 0, true);
    fs::write(&p, serde_json::to_vec(&day).unwrap()).unwrap();
    assert_eq!(metroflow_control::q17_io::validate_day_receipt_q17(&p, 7200.0, &[3600.0, 7200.0], None, None, None).unwrap_err().code, "TOTALS_VALUE");
    let _ = fs::remove_dir_all(&tmp);
}

// ======================= C04: D05 (2 POS + 7 NEG) =======================

const CSV_HDR: &str = "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered\n";

fn write_csv_row(p: &Path, body: &str) {
    fs::write(p, format!("{CSV_HDR}{body}")).unwrap();
}

#[test]
fn d05_p01() {
    let tmp = fresh_tmp("d05_p01");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,15.0\n");
    let mut exp = std::collections::BTreeMap::new();
    exp.insert(0, metroflow_control::q17_io::StaticTripExpect { id: 0, mode: 0, leg: 0, first_cell: 0, last_cell: 1, raw_entered_s: Some(15.0) });
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, Some(&exp)).unwrap(), 1);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_p02() {
    // Legal UnsupportedNaN when src_enter_active==false (fixed route contract)
    let tmp = fresh_tmp("d05_p02");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,NaN\n");
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, false, true, None).unwrap(), 1);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n01() {
    let tmp = fresh_tmp("d05_n01");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,-1\n");
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, None).unwrap_err().code, "ENTERED_NEGATIVE");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n02() {
    let tmp = fresh_tmp("d05_n02");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,9,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,15.0\n");
    let mut exp = std::collections::BTreeMap::new();
    exp.insert(0, metroflow_control::q17_io::StaticTripExpect { id: 0, mode: 0, leg: 0, first_cell: 0, last_cell: 1, raw_entered_s: Some(15.0) });
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, Some(&exp)).unwrap_err().code, "LEG_MISMATCH");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n03() {
    let tmp = fresh_tmp("d05_n03");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,50.0\n");
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, None).unwrap_err().code, "TRIP_EVENT_ORDER");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n04() {
    let tmp = fresh_tmp("d05_n04");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,NaN\n");
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, None).unwrap_err().code, "TRIP_EVENT_MISSING");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n05() {
    let tmp = fresh_tmp("d05_n05");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "");
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, None).unwrap_err().code, "TRIP_ROW_COUNT");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n06() {
    let tmp = fresh_tmp("d05_n06");
    let p = tmp.join("t.csv");
    write_csv_row(&p, "0,0,0,0,0,0,1,0,0,10.0,12.0,40.0,45.0,0,0,10.0,10.0,20.0\n");
    let mut exp = std::collections::BTreeMap::new();
    exp.insert(0, metroflow_control::q17_io::StaticTripExpect { id: 0, mode: 0, leg: 0, first_cell: 0, last_cell: 1, raw_entered_s: Some(15.0) });
    assert_eq!(metroflow_control::q17_io::validate_trip_table_q17(&p, 1, 4, true, true, Some(&exp)).unwrap_err().code, "TRIP_EVENT_MISMATCH");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn d05_n07() {
    // Real Rust std::sync::Barrier TOCTOU test: swap same-length mm bytes between snapshot & seal check!
    use std::sync::{Arc, Barrier};
    let tmp = fresh_tmp("d05_n07");
    let mm = tmp.join("mm.json");
    let snap_dir = tmp.join("snaps");
    fs::write(&mm, br#"{"k":"AAAA"}"#).unwrap();
    let snap = metroflow_control::q17_io::create_input_snapshot_q17(&[("mm", mm.as_path())], &snap_dir).unwrap();
    let b1 = Arc::new(Barrier::new(2));
    let b2 = Arc::new(Barrier::new(2));
    let mm_c = mm.clone();
    let b1_c = Arc::clone(&b1);
    let b2_c = Arc::clone(&b2);
    let h = std::thread::spawn(move || {
        b1_c.wait();
        fs::write(&mm_c, br#"{"k":"BBBB"}"#).unwrap(); // exact same length!
        b2_c.wait();
    });
    b1.wait();
    b2.wait();
    h.join().unwrap();
    assert_eq!(metroflow_control::q17_io::verify_inputs_unchanged_q17(&snap).unwrap_err().code, "INPUT_CHANGED");
    let _ = fs::remove_dir_all(&tmp);
}

// ======================= C05: D04 (2 POS + 6 NEG) =======================

fn make_sp_day_anchor(times: &[f64]) -> (Value, Value, Vec<(f64, String)>) {
    let mut frames = Vec::new();
    let mut digests = Vec::new();
    let mut anchor = Vec::new();
    for (i, &t) in times.iter().enumerate() {
        let s = format!("{:064x}", i + 10);
        frames.push(json!({
            "time_s": t, "state_sha256": s, "total_atoms": 0, "total_pending": 0,
            "nonempty_links": 0, "max_atoms": 0, "encoding": "dense",
            "rows": [[0, 0, 0, 0, 5.0]]
        }));
        digests.push(json!({
            "time_s": t, "sha256": s,
            "cells": {"mass": [0], "pending": [0], "entered": [0], "exited": [0], "speed": [5.0]}
        }));
        anchor.push((t, s));
    }
    (json!({"link_count": 1, "unobserved_digest_times_s": [], "frames": frames}), json!({"state_digests": digests}), anchor)
}

fn make_valid_temporal(times: &[f64]) -> Value {
    let bins: Vec<Value> = times
        .iter()
        .map(|&t| json!({"samples": 1, "first_s": t, "last_s": t, "atoms_min": 0, "atoms_max": 0, "pending_min": 0, "pending_max": 0}))
        .collect();
    json!({"schema": "metroflow_qim_replay_v1", "time_s": times.last().copied().unwrap_or(0.0), "sample_count": times.len(), "bin_count": times.len(), "bins": bins})
}

#[test]
fn d04_p01() {
    let ts = [30.0, 90.0, 120.0];
    let (sp, day, anc) = make_sp_day_anchor(&ts);
    let tp = make_valid_temporal(&ts);
    assert!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 120.0, Some(&anc)).is_ok());
    assert_eq!(metroflow_control::q17_io::validate_temporal_q17(&tp, &ts).unwrap(), 3);
}

#[test]
fn d04_p02() {
    let ts: Vec<f64> = (1..=96).map(|i| 900.0 * i as f64).collect();
    let (sp, day, anc) = make_sp_day_anchor(&ts);
    let tp = make_valid_temporal(&ts);
    assert!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 86400.0, Some(&anc)).is_ok());
    assert_eq!(metroflow_control::q17_io::validate_temporal_q17(&tp, &ts).unwrap(), 96);
}

#[test]
fn d04_n01() {
    let ts = [30.0, 90.0, 120.0];
    let (mut sp, day, anc) = make_sp_day_anchor(&ts);
    sp["frames"][0]["state_sha256"] = json!("0".repeat(64));
    assert_eq!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 120.0, Some(&anc)).unwrap_err().code, "FRAME_STATE_MISMATCH");
}

#[test]
fn d04_n02() {
    // Dual swap both raw and display SHA to 0^64 -> caught by external anchor!
    let ts = [30.0, 90.0, 120.0];
    let (mut sp, mut day, anc) = make_sp_day_anchor(&ts);
    sp["frames"][0]["state_sha256"] = json!("0".repeat(64));
    day["state_digests"][0]["sha256"] = json!("0".repeat(64));
    assert_eq!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 120.0, Some(&anc)).unwrap_err().code, "OBSERVATION_ANCHOR_MISMATCH");
}

#[test]
fn d04_n03() {
    assert_eq!(metroflow_control::q17_io::validate_temporal_q17(&json!({}), &[30.0, 90.0, 120.0]).unwrap_err().code, "TEMPORAL_SCHEMA");
}

#[test]
fn d04_n04() {
    let ts = [30.0, 90.0, 120.0];
    let tp = make_valid_temporal(&[30.0, 120.0]);
    assert_eq!(metroflow_control::q17_io::validate_temporal_q17(&tp, &ts).unwrap_err().code, "TEMPORAL_COVERAGE");
}

#[test]
fn d04_n05() {
    let ts: Vec<f64> = (1..=96).map(|i| 900.0 * i as f64).collect();
    let (mut sp, mut day, anc) = make_sp_day_anchor(&ts);
    sp["frames"].as_array_mut().unwrap().pop();
    day["state_digests"].as_array_mut().unwrap().pop();
    assert_eq!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 86400.0, Some(&anc)).unwrap_err().code, "FRAME_COVERAGE");
}

#[test]
fn d04_n06() {
    let ts = [30.0, 90.0, 120.0];
    let (sp, day, _) = make_sp_day_anchor(&ts);
    assert_eq!(metroflow_control::q17_io::audit_spatial_with_anchor_q17(&sp, &day, 120.0, None).unwrap_err().code, "OBSERVATION_ANCHOR_MISSING");
}

// ======================= C07: D03 (3 POS + 7 NEG) =======================

fn base_hold_ev(held: bool) -> metroflow_control::q17_causal::HoldEventRecord {
    metroflow_control::q17_causal::HoldEventRecord {
        t_s: 40195.0,
        release_t_s: 40205.91841669115,
        expected_offset: 3,
        actual_offset: 3,
        space_m: 6.0,
        required_m: 5.0,
        is_winner: true,
        committed_before_hold: false,
        fifo_overtake: false,
        held,
        prefix_diverged: false,
    }
}

#[test]
fn d03_p01() {
    let mut ev = base_hold_ev(false);
    ev.t_s = 40191.25;
    ev.space_m = 4.592083455756747;
    assert!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).is_ok());
}

#[test]
fn d03_p02() {
    assert!(metroflow_control::q17_causal::verify_hold_event_q17(&base_hold_ev(true)).is_ok());
}

#[test]
fn d03_p03() {
    assert!(metroflow_control::q17_causal::verify_hold_event_q17(&base_hold_ev(false)).is_ok());
}

#[test]
fn d03_n01() {
    let mut ev = base_hold_ev(true);
    ev.t_s = 40191.25;
    ev.space_m = 4.592083455756747;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "HOLD_INELIGIBLE");
}

#[test]
fn d03_n02() {
    let mut ev = base_hold_ev(true);
    ev.is_winner = false;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "HOLD_NOT_WINNER");
}

#[test]
fn d03_n03() {
    let mut ev = base_hold_ev(true);
    ev.committed_before_hold = true;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "HOLD_AFTER_COMMIT");
}

#[test]
fn d03_n04() {
    let mut ev = base_hold_ev(true);
    ev.actual_offset = 7;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "HOLD_WRONG_OCCURRENCE");
}

#[test]
fn d03_n05() {
    let mut ev = base_hold_ev(true);
    ev.fifo_overtake = true;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "FIFO_OVERTAKE");
}

#[test]
fn d03_n06() {
    let mut ev = base_hold_ev(true);
    ev.t_s = 40205.91841669115;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "HOLD_EXPIRED");
}

#[test]
fn d03_n07() {
    let mut ev = base_hold_ev(false);
    ev.prefix_diverged = true;
    assert_eq!(metroflow_control::q17_causal::verify_hold_event_q17(&ev).unwrap_err().code, "PREFIX_DIVERGENCE");
}
