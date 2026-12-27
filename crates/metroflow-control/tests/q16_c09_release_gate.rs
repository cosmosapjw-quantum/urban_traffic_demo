//! Q16 (v1.5.5) release gate unit & tamper-resistance tests (`C09`).
use metroflow_control::{file_sha, q10_gate::read_strict_json, q14_gate, q15_gate, q16_gate, qim_plan};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn tmp_stage(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mf-q16-gate-test-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for ent in fs::read_dir(src).unwrap() {
        let ent = ent.unwrap();
        let ty = ent.file_type().unwrap();
        let to = dst.join(ent.file_name());
        if ty.is_dir() {
            copy_dir_all(&ent.path(), &to);
        } else if ty.is_file() {
            fs::copy(ent.path(), to).unwrap();
        }
    }
}

fn link_missing_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for ent in fs::read_dir(src).unwrap() {
        let ent = ent.unwrap();
        let name = ent.file_name();
        if matches!(
            name.to_str(),
            Some(".git" | "target" | ".venv" | "__pycache__" | ".mypy_cache")
        ) {
            continue;
        }
        let from = ent.path();
        let to = dst.join(&name);
        let ft = ent.file_type().unwrap();
        if ft.is_dir() {
            link_missing_tree(&from, &to);
        } else if ft.is_file() && fs::symlink_metadata(&to).is_err() && fs::hard_link(&from, &to).is_err() {
            fs::copy(&from, &to).unwrap();
        }
    }
}

#[test]
fn q16_plan_preserves_v154_chain_and_blocks_misuse() {
    let root = repo_root();
    let p = qim_plan::validate_repo(&root).unwrap();
    assert_eq!(file_sha(&root.join(q16_gate::PRIOR)).unwrap(), q16_gate::PREVIOUS_SHA);
    if p["version"] == "1.5.5" {
        q16_gate::validate_plan(&root, &p, false).unwrap();
        if p["release_accepted"] != true {
            assert!(q16_gate::validate_plan(&root, &p, true).is_err());
        }
        assert!(q15_gate::validate(&root, &p, false).is_err());
        assert!(q14_gate::validate(&root, &p, false).is_err());
    } else {
        assert_eq!(p["version"], "1.5.4");
        q15_gate::validate_retained(&root).unwrap();
        assert!(q16_gate::validate_plan(&root, &p, false).is_err());
    }
}

#[test]
fn q16_inventory_rejects_circular_dup_symlink_and_missing_required() {
    let src = repo_root();
    let dst = tmp_stage("inv");
    copy_dir_all(&src.join("artifacts/q16_release"), &dst.join("artifacts/q16_release"));
    let cand = dst.join(q16_gate::CANDIDATE_FILE);
    let prior_sha = file_sha(&dst.join(q16_gate::PRIOR)).unwrap();

    // Circular self-entry rejected
    fs::write(&cand, format!("{prior_sha}  artifacts/q16_release/candidate.sha256\n")).unwrap();
    assert!(q16_gate::inventory(&dst, &cand).is_err());

    // C10 ledger circular entry rejected
    fs::write(&cand, format!("{prior_sha}  results/q16_release/C10/1/NODE.json\n")).unwrap();
    assert!(q16_gate::inventory(&dst, &cand).is_err());

    // Duplicate entry rejected
    fs::write(
        &cand,
        format!("{prior_sha}  {}\n{prior_sha}  {}\n", q16_gate::PRIOR, q16_gate::PRIOR),
    )
    .unwrap();
    assert!(q16_gate::inventory(&dst, &cand).is_err());

    // Symlink entry rejected
    let sym = dst.join("artifacts/q16_release/link_bad.json");
    symlink(&dst.join(q16_gate::PRIOR), &sym).unwrap();
    fs::write(&cand, format!("{prior_sha}  artifacts/q16_release/link_bad.json\n")).unwrap();
    assert!(q16_gate::inventory(&dst, &cand).is_err());

    // Non-canonical path rejected
    for bad_name in [
        "./artifacts/q16_release/PLAN_1_5_4.json",
        "artifacts//q16_release/PLAN_1_5_4.json",
        "artifacts\\q16_release\\PLAN_1_5_4.json",
    ] {
        fs::write(&cand, format!("{prior_sha}  {bad_name}\n")).unwrap();
        assert!(q16_gate::inventory(&dst, &cand).is_err(), "bad_name={bad_name}");
    }

    // Subset missing required entries rejected
    fs::write(&cand, format!("{prior_sha}  {}\n", q16_gate::PRIOR)).unwrap();
    assert!(q16_gate::inventory(&dst, &cand).is_err());
    let _ = fs::remove_dir_all(&dst);
}

#[test]
fn q16_approval_tamper_mutations_fail_closed() {
    let dst = tmp_stage("appr");
    fs::create_dir_all(dst.join("artifacts/q16_release")).unwrap();
    let good = "a".repeat(64);
    let mut active = BTreeMap::new();
    active.insert("C10".into(), (1, good.clone()));
    active.insert("V01".into(), (1, good.clone()));
    active.insert("V02".into(), (1, good.clone()));
    active.insert("V03".into(), (1, good.clone()));

    let write_ap = |rb: &str, v02_att: u64, inst: &str| {
        fs::write(
            dst.join(q16_gate::APPROVAL_FILE),
            serde_json::to_vec_pretty(&json!({
                "version": "1.5.5",
                "status": "APPROVED",
                "candidate": good,
                "rollback_version": rb,
                "installed_sha256": inst,
                "active_attempts": {
                    "C10": {"attempt": 1, "report_sha256": good},
                    "V01": {"attempt": 1, "report_sha256": good},
                    "V02": {"attempt": v02_att, "report_sha256": good}
                }
            }))
            .unwrap(),
        )
        .unwrap();
    };
    write_ap("1.5.4", 1, &good);
    q16_gate::check_approval_reports(&dst, &active).unwrap();

    // Wrong rollback version rejected
    write_ap("1.5.3", 1, &good);
    assert!(q16_gate::check_approval_reports(&dst, &active).is_err());

    // Wrong active attempt rejected
    write_ap("1.5.4", 2, &good);
    assert!(q16_gate::check_approval_reports(&dst, &active).is_err());

    // Invalid installed_sha256 rejected
    write_ap("1.5.4", 1, "bad");
    assert!(q16_gate::check_approval_reports(&dst, &active).is_err());

    // Missing V03 active PASS rejected
    write_ap("1.5.4", 1, &good);
    active.remove("V03");
    assert!(q16_gate::check_approval_reports(&dst, &active).is_err());
    let _ = fs::remove_dir_all(&dst);
}

#[test]
fn q16_dag_audit_and_host_path_tamper_fail_closed() {
    let root = repo_root();
    if !root.join(q16_gate::CANDIDATE_FILE).is_file() {
        return;
    }
    let make_stage = |tag: &str| -> PathBuf {
        let dst = tmp_stage(tag);
        for sub in [
            "docs/qim/q16_release_20261227",
            "artifacts/q16_release",
            "results/q16_release",
        ] {
            if root.join(sub).is_dir() {
                copy_dir_all(&root.join(sub), &dst.join(sub));
            }
        }
        fs::create_dir_all(dst.join("docs/qim")).unwrap();
        fs::copy(root.join("docs/qim/PLAN.json"), dst.join("docs/qim/PLAN.json")).unwrap();
        let txt = fs::read_to_string(root.join(q16_gate::CANDIDATE_FILE)).unwrap();
        for line in txt.lines() {
            if let Some((_, name)) = line.split_once("  ") {
                let target = dst.join(name);
                if fs::symlink_metadata(&target).is_err() && root.join(name).is_file() {
                    if let Some(par) = target.parent() {
                        fs::create_dir_all(par).unwrap();
                    }
                    fs::copy(root.join(name), &target).unwrap();
                }
            }
        }
        link_missing_tree(&root, &dst);
        dst
    };

    // Positive control
    let s_ok = make_stage("ok");
    let p_ok = read_strict_json(&s_ok.join("docs/qim/PLAN.json")).unwrap();
    q16_gate::validate(&s_ok, &p_ok, false).unwrap();
    let _ = fs::remove_dir_all(&s_ok);

    // Duplicate JSON key in active C09/1/NODE.json
    let s_dup = make_stage("dupkey");
    let np = s_dup.join("results/q16_release/C09/1/NODE.json");
    let ntxt = fs::read_to_string(&np).unwrap();
    let mutated = ntxt.replacen("\"verdict\": \"PASS\"", "\"verdict\": \"PASS\", \"verdict\": \"PASS\"", 1);
    assert_ne!(ntxt, mutated);
    fs::write(&np, mutated).unwrap();
    let p_d = read_strict_json(&s_dup.join("docs/qim/PLAN.json")).unwrap();
    assert!(q16_gate::validate(&s_dup, &p_d, false).is_err());
    let _ = fs::remove_dir_all(&s_dup);

    // Host path leak (/media/)
    let s_hp = make_stage("hp");
    let hp_file = s_hp.join("results/q16_release/C09/1/note.txt");
    fs::write(&hp_file, format!("leak {}disk/x\n", concat!("/", "media/"))).unwrap();
    let p_hp = read_strict_json(&s_hp.join("docs/qim/PLAN.json")).unwrap();
    assert!(q16_gate::validate(&s_hp, &p_hp, false).is_err());
    let _ = fs::remove_dir_all(&s_hp);
}
