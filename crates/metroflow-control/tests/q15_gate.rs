//! Q15 release gate unit & tamper-resistance tests (runs against a temp copy of repo metadata
//! once candidate.sha256 is frozen in C10; safely exercises validate_plan & tamper invariants
//! both pre-freeze and post-freeze).
use metroflow_control::{file_sha, q10_gate::read_strict_json, q15_gate, qim_plan, sha};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::{Path, PathBuf}};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn tmp_stage(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mf-q15-gate-test-{tag}-{}", std::process::id()));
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

fn stage_minimal_repo(tag: &str) -> PathBuf {
    let src = repo_root();
    let dst = tmp_stage(tag);
    for sub in [
        "docs/qim",
        "artifacts/q15_release",
        "artifacts/q14_release",
        "artifacts/q13_route_certification",
        "results/q15_release",
    ] {
        if src.join(sub).is_dir() {
            copy_dir_all(&src.join(sub), &dst.join(sub));
        }
    }
    dst
}

#[test]
fn q15_plan_preserves_v153_and_blocks_q14_misuse() {
    let root = repo_root();
    let p = qim_plan::validate_repo(&root).unwrap();
    if p["version"] == "1.5.4" {
        q15_gate::validate_plan(&root, &p, false).unwrap();
        if p["release_accepted"] != true {
            assert!(q15_gate::validate_plan(&root, &p, true).is_err());
        }
    } else {
        assert!(matches!(p["version"].as_str(), Some("1.5.5" | "1.5.6")));
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_metroflow-q15-release-gate"))
            .args(["--root"])
            .arg(&root)
            .output()
            .unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("wrong plan version for q15 gate"), "unexpected err: {err}");
        assert!(q15_gate::validate_retained(&root).unwrap() > 0);
    }
    // Reject wrong version inside q14 gate
    assert!(metroflow_control::q14_gate::validate(&root, &p, false).is_err());
}

#[test]
fn q15_inventory_rejects_circular_duplicate_symlink_and_missing_required() {
    let dst = stage_minimal_repo("inv");
    let cand = dst.join("artifacts/q15_release/candidate.sha256");
    let prior_sha = file_sha(&dst.join(q15_gate::PRIOR)).unwrap();

    // Circular self-entry rejected
    fs::write(&cand, format!("{prior_sha}  artifacts/q15_release/candidate.sha256\n")).unwrap();
    assert!(q15_gate::inventory(&dst, &cand).is_err());

    // Duplicate entry rejected
    fs::write(
        &cand,
        format!("{prior_sha}  {}\n{prior_sha}  {}\n", q15_gate::PRIOR, q15_gate::PRIOR),
    )
    .unwrap();
    assert!(q15_gate::inventory(&dst, &cand).is_err());

    // Symlink entry rejected
    let sym = dst.join("artifacts/q15_release/link_bad.json");
    symlink(&dst.join(q15_gate::PRIOR), &sym).unwrap();
    fs::write(&cand, format!("{prior_sha}  artifacts/q15_release/link_bad.json\n")).unwrap();
    assert!(q15_gate::inventory(&dst, &cand).is_err());

    // Non-canonical relative paths (./, //, backslash) rejected
    for bad_name in [
        "./artifacts/q15_release/PLAN_1_5_3.json",
        "artifacts//q15_release/PLAN_1_5_3.json",
        "artifacts\\q15_release\\PLAN_1_5_3.json",
    ] {
        fs::write(&cand, format!("{prior_sha}  {bad_name}\n")).unwrap();
        assert!(
            q15_gate::inventory(&dst, &cand).is_err(),
            "non-canonical path must fail: {bad_name}"
        );
    }

    // Subset missing required entries rejected (even when self-consistent)
    fs::write(&cand, format!("{prior_sha}  {}\n", q15_gate::PRIOR)).unwrap();
    assert!(q15_gate::inventory(&dst, &cand).is_err());

    let _ = fs::remove_dir_all(&dst);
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
        } else if ft.is_file() && fs::symlink_metadata(&to).is_err() {
            if fs::hard_link(&from, &to).is_err() {
                fs::copy(&from, &to).unwrap();
            }
        }
    }
}

#[test]
fn q15_dag_and_audit_tamper_mutations_fail_closed() {
    let root = repo_root();
    // Only run full tamper suite against frozen candidate when candidate.sha256 exists.
    if !root.join(q15_gate::CANDIDATE_FILE).is_file() {
        return;
    }

    // Helper: copy mutable Q15 entries as real files/dirs, then hard-link remaining repo tree.
    let make_stage = |tag: &str| -> PathBuf {
        let dst = tmp_stage(tag);
        for sub in [
            "docs/qim/q15_release_20261221",
            "artifacts/q15_release",
            "results/q15_release",
        ] {
            if root.join(sub).is_dir() {
                copy_dir_all(&root.join(sub), &dst.join(sub));
            }
        }
        fs::create_dir_all(dst.join("docs/qim")).unwrap();
        fs::copy(root.join("docs/qim/PLAN.json"), dst.join("docs/qim/PLAN.json")).unwrap();
        let txt = fs::read_to_string(root.join(q15_gate::CANDIDATE_FILE)).unwrap();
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

    // Helper: find active PASS attempt number for a node in events.tsv.
    let active_att = |ev_path: &Path, target_id: &str| -> u64 {
        let mut att = 0u64;
        for line in fs::read_to_string(ev_path).unwrap().lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() == 4 && cols[0] == target_id && cols[2] == "PASS" {
                att = cols[1].parse().unwrap();
            }
        }
        assert!(att > 0, "no PASS found for {target_id}");
        att
    };
    let max_att = |ev_path: &Path, target_id: &str| -> u64 {
        let mut att = 0u64;
        for line in fs::read_to_string(ev_path).unwrap().lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() == 4 && cols[0] == target_id {
                att = att.max(cols[1].parse().unwrap());
            }
        }
        att
    };

    // 1. Positive control passes evidence & retained verification
    let s_ok = make_stage("ok");
    q15_gate::validate_evidence_files(&s_ok).unwrap();
    let _ = fs::remove_dir_all(&s_ok);

    // 2. Delete one line from candidate.sha256 and reseal PLAN pin -> must fail required set
    let s_del = make_stage("del_line");
    let c_p = s_del.join(q15_gate::CANDIDATE_FILE);
    let kept: Vec<String> = fs::read_to_string(&c_p)
        .unwrap()
        .lines()
        .filter(|l| !l.ends_with("  crates/metroflow-control/src/q10_tdsp.rs"))
        .map(str::to_owned)
        .collect();
    fs::write(&c_p, kept.join("\n") + "\n").unwrap();
    let mut pd = read_strict_json(&s_del.join("docs/qim/PLAN.json")).unwrap();
    pd["q15_evidence_sha256"] = json!(file_sha(&c_p).unwrap());
    fs::write(s_del.join("docs/qim/PLAN.json"), serde_json::to_string_pretty(&pd).unwrap()).unwrap();
    assert!(q15_gate::validate(&s_del, &pd, false).is_err());
    assert!(q15_gate::validate_retained(&s_del).is_err());
    let _ = fs::remove_dir_all(&s_del);

    // 3. DAG duplicate edge -> must fail
    let s_dag = make_stage("dag_dup");
    let dag_p = s_dag.join(q15_gate::DAG_FILE);
    let orig_dag = fs::read_to_string(&dag_p).unwrap();
    let dtxt = orig_dag.replace("C04\tC02,C03\t", "C04\tC02,C02,C03\t");
    let dtxt = if dtxt == orig_dag {
        orig_dag.replacen("C03\tC02\t", "C03\tC02,C02\t", 1)
    } else {
        dtxt
    };
    fs::write(&dag_p, dtxt).unwrap();
    assert!(q15_gate::validate_evidence_files(&s_dag).is_err());
    let _ = fs::remove_dir_all(&s_dag);

    // 4. Audit.tsv missing row + re-hashed Q15-AUDIT -> must fail exact required issue set
    let s_aud = make_stage("aud_miss");
    let ev_p = s_aud.join(q15_gate::EVENTS_FILE);
    let c09_att = active_att(&ev_p, "C09");
    let a_p = s_aud.join(format!("results/q15_release/C09/{c09_att}/audit.tsv"));
    let lines: Vec<String> = fs::read_to_string(&a_p)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with("TRIP-CSV\t"))
        .map(str::to_owned)
        .collect();
    fs::write(&a_p, lines.join("\n") + "\n").unwrap();
    let new_asha = file_sha(&a_p).unwrap();
    let rep_p = s_aud.join(format!("results/q15_release/C09/{c09_att}/report.md"));
    let rtxt = fs::read_to_string(&rep_p).unwrap();
    let new_rtxt: String = rtxt
        .lines()
        .map(|l| if l.starts_with("Q15-AUDIT ") { format!("Q15-AUDIT {new_asha}") } else { l.to_owned() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&rep_p, new_rtxt).unwrap();
    let new_rsha = file_sha(&rep_p).unwrap();
    let prefix = format!("C09\t{c09_att}\tPASS\t");
    let ev_txt: String = fs::read_to_string(&ev_p)
        .unwrap()
        .lines()
        .map(|l| if l.starts_with(&prefix) { format!("{prefix}{new_rsha}") } else { l.to_owned() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&ev_p, ev_txt).unwrap();
    assert!(q15_gate::validate_evidence_files(&s_aud).is_err());
    let _ = fs::remove_dir_all(&s_aud);

    // 5. Skipped attempt in events.tsv -> must fail
    let s_sk = make_stage("skip_att");
    let ev_p = s_sk.join(q15_gate::EVENTS_FILE);
    let skip_n = max_att(&ev_p, "C09") + 2;
    fs::write(&ev_p, format!("{}\nC09\t{skip_n}\tPASS\t{}\n", fs::read_to_string(&ev_p).unwrap().trim(), sha(b"x"))).unwrap();
    assert!(q15_gate::validate_evidence_files(&s_sk).is_err());
    let _ = fs::remove_dir_all(&s_sk);

    // 6. Parent reopen invalidates child -> must fail
    let s_re = make_stage("reopen");
    let ev_p = s_re.join(q15_gate::EVENTS_FILE);
    let next_c08 = max_att(&ev_p, "C08") + 1;
    let rr = s_re.join(format!("results/q15_release/C08/{next_c08}/report.md"));
    fs::create_dir_all(rr.parent().unwrap()).unwrap();
    fs::write(&rr, format!("# C08 {next_c08} REOPEN\n")).unwrap();
    let rsha = file_sha(&rr).unwrap();
    fs::write(&ev_p, format!("{}\nC08\t{next_c08}\tREOPEN\t{rsha}\n", fs::read_to_string(&ev_p).unwrap().trim())).unwrap();
    assert!(q15_gate::validate_evidence_files(&s_re).is_err());
    let _ = fs::remove_dir_all(&s_re);

    // 7. Host-path leak in active report -> must fail
    let s_hp = make_stage("host_path");
    let ev_p = s_hp.join(q15_gate::EVENTS_FILE);
    let c04_att = active_att(&ev_p, "C04");
    let rp = s_hp.join(format!("results/q15_release/C04/{c04_att}/report.md"));
    let rtxt = fs::read_to_string(&rp).unwrap() + &format!("\nleaked {}user/file\n", concat!("/", "home/"));
    fs::write(&rp, rtxt).unwrap();
    let new_rsha = file_sha(&rp).unwrap();
    let hp_prefix = format!("C04\t{c04_att}\tPASS\t");
    let ev_txt: String = fs::read_to_string(&ev_p)
        .unwrap()
        .lines()
        .map(|l| if l.starts_with(&hp_prefix) { format!("{hp_prefix}{new_rsha}") } else { l.to_owned() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&ev_p, ev_txt).unwrap();
    assert!(q15_gate::validate_evidence_files(&s_hp).is_err());
    let _ = fs::remove_dir_all(&s_hp);
}
