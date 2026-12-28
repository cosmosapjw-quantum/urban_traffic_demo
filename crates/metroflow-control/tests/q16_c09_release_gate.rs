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
    } else if p["version"] == "1.5.6" {
        assert!(q16_gate::validate_retained(&root).unwrap() > 0);
        assert!(q16_gate::validate_plan(&root, &p, false).is_err());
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
        let root_plan = read_strict_json(&root.join("docs/qim/PLAN.json")).unwrap();
        let is_q17 = root_plan["version"] == "1.5.6"
            || root.join("artifacts/q17_release/PLAN_1_5_5.json").is_file();
        let src_plan = if root_plan["version"] == "1.5.6" {
            root.join("artifacts/q17_release/PLAN_1_5_5.json")
        } else {
            root.join("docs/qim/PLAN.json")
        };
        let mut plan = read_strict_json(&src_plan).unwrap();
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
        if is_q17 {
            // Refresh only superseded Q16 source hashes in the isolated staging copy (never in repo).
            let cp = dst.join(q16_gate::CANDIDATE_FILE);
            let refreshed: String = txt
                .lines()
                .map(|l| {
                    let (old_sha, rel) = l.split_once("  ").unwrap();
                    if q16_gate::SUPERSEDED_Q16_SOURCES.contains(&rel) {
                        format!("{}  {rel}", file_sha(&dst.join(rel)).unwrap())
                    } else {
                        format!("{old_sha}  {rel}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            fs::write(&cp, refreshed).unwrap();
            plan["release_accepted"] = json!(false);
            plan["production_release_status"] = json!("CANDIDATE_READY");
            plan["q16_evidence_sha256"] = json!(file_sha(&cp).unwrap());
            if let Some(obj) = plan.as_object_mut() {
                obj.remove("q16_approval_sha256");
            }
        }
        let dst_plan = dst.join("docs/qim/PLAN.json");
        let _ = fs::remove_file(&dst_plan);
        fs::write(&dst_plan, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
        dst
    };

    // Positive control
    let s_ok = make_stage("ok");
    let p_ok = read_strict_json(&s_ok.join("docs/qim/PLAN.json")).unwrap();
    q16_gate::validate(&s_ok, &p_ok, false).unwrap();
    let _ = fs::remove_dir_all(&s_ok);

    // Resolve active C09 PASS attempt from events.tsv (avoid hardcoded stale C09/1).
    let active_c09_att = {
        let ev = fs::read_to_string(root.join(q16_gate::EVENTS_FILE)).unwrap();
        let mut cur = None;
        for line in ev.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() == 4 && cols[0] == "C09" {
                if cols[2] == "PASS" {
                    cur = Some(cols[1].to_owned());
                } else {
                    cur = None;
                }
            }
        }
        cur.expect("active C09 PASS required in events.tsv")
    };

    // Duplicate JSON key in active C09 NODE.json
    let s_dup = make_stage("dupkey");
    let np = s_dup.join(format!("results/q16_release/C09/{active_c09_att}/NODE.json"));
    let ntxt = fs::read_to_string(&np).unwrap();
    let mutated = ntxt.replacen("\"verdict\": \"PASS\"", "\"verdict\": \"PASS\", \"verdict\": \"PASS\"", 1);
    assert_ne!(ntxt, mutated);
    fs::write(&np, mutated).unwrap();
    let p_d = read_strict_json(&s_dup.join("docs/qim/PLAN.json")).unwrap();
    assert!(q16_gate::validate(&s_dup, &p_d, false).is_err());
    let _ = fs::remove_dir_all(&s_dup);

    // Host path leak (/media/) in active C09 attempt directory
    let s_hp = make_stage("hp");
    let hp_file = s_hp.join(format!("results/q16_release/C09/{active_c09_att}/note.txt"));
    fs::write(&hp_file, format!("leak {}disk/x\n", concat!("/", "media/"))).unwrap();
    let p_hp = read_strict_json(&s_hp.join("docs/qim/PLAN.json")).unwrap();
    assert!(q16_gate::validate(&s_hp, &p_hp, false).is_err());
    let _ = fs::remove_dir_all(&s_hp);
}

#[test]
fn q16_reproduced_baseline_verdicts_a08_and_min_sufficient_objects() {
    let root = repo_root();
    let build_stage = |tag: &str| -> (PathBuf, serde_json::Value) {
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
        let root_ver_is_156 = read_strict_json(&root.join("docs/qim/PLAN.json"))
            .is_ok_and(|rp| rp["version"] == "1.5.6");
        let is_q17 = root_ver_is_156
            || root.join("artifacts/q17_release/PLAN_1_5_5.json").is_file();
        let src_plan = if root_ver_is_156 {
            root.join("artifacts/q17_release/PLAN_1_5_5.json")
        } else if root.join(q16_gate::CANDIDATE_FILE).is_file() {
            root.join("docs/qim/PLAN.json")
        } else {
            root.join(q16_gate::PRIOR)
        };
        let mut plan = read_strict_json(&src_plan).unwrap();

        // Ensure staging tree has active PASS through C10 even when repo is at C09/2 REOPEN.
        let ev_p = dst.join("results/q16_release/events.tsv");
        let mut ev = fs::read_to_string(&ev_p).unwrap();
        let needs_synth = !root.join(q16_gate::CANDIDATE_FILE).is_file();
        if needs_synth {
            // Append synthetic C09/3 PASS copying C09/1 evidence files with attempt=3
            let c09_1 = dst.join("results/q16_release/C09/1");
            let c09_3 = dst.join("results/q16_release/C09/3");
            copy_dir_all(&c09_1, &c09_3);
            let c09_parents = fs::read_to_string(c09_1.join("report.md"))
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("Q16-PARENTS "))
                .unwrap()
                .to_owned();
            let mut c09_audit = String::from("issue\tevidence\tsha256\n");
            for iss in ["A01", "A02", "A03", "A04", "A05", "A06", "A07", "A08", "J01", "NODE"] {
                let fp = c09_3.join(format!("{iss}.json"));
                let mut d = read_strict_json(&fp).unwrap();
                d["attempt"] = json!(3);
                fs::write(&fp, serde_json::to_vec_pretty(&d).unwrap()).unwrap();
                c09_audit.push_str(&format!("{iss}\t{iss}.json\t{}\n", file_sha(&fp).unwrap()));
            }
            fs::write(c09_3.join("audit.tsv"), &c09_audit).unwrap();
            let c09_asha = file_sha(&c09_3.join("audit.tsv")).unwrap();
            let c09_rep = format!("# C09 3 PASS\n\nsynth\n\nQ16-PARENTS {c09_parents}\nQ16-AUDIT {c09_asha}\n");
            fs::write(c09_3.join("report.md"), &c09_rep).unwrap();
            let c09_rsha = file_sha(&c09_3.join("report.md")).unwrap();
            ev.push_str(&format!("C09\t3\tPASS\t{c09_rsha}\n"));

            // Append synthetic C10/2 PASS reusing C10/1 profile.json & package_tree.tsv
            let c10_2 = dst.join("results/q16_release/C10/2");
            fs::create_dir_all(&c10_2).unwrap();
            fs::copy(dst.join("results/q16_release/C10/1/profile.json"), c10_2.join("profile.json")).unwrap();
            fs::copy(dst.join("results/q16_release/C10/1/package_tree.tsv"), c10_2.join("package_tree.tsv")).unwrap();
            let c10_parents = format!("C09@3@{c09_rsha}");
            let mut c10_audit = String::from("issue\tevidence\tsha256\n");
            for iss in ["A01", "A02", "A03", "A04", "A05", "A06", "A07", "A08", "J01", "NODE"] {
                let doc = json!({
                    "schema": "metroflow.q16.test.v1",
                    "node": "C10", "attempt": 2, "issue": iss,
                    "scope": "s", "source": "s", "parents": c10_parents,
                    "inputs": {}, "method": "m", "expected": "e", "observed": "o",
                    "verdict": "PASS", "artifacts": []
                });
                let fp = c10_2.join(format!("{iss}.json"));
                fs::write(&fp, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
                c10_audit.push_str(&format!("{iss}\t{iss}.json\t{}\n", file_sha(&fp).unwrap()));
            }
            fs::write(c10_2.join("audit.tsv"), &c10_audit).unwrap();
            let c10_asha = file_sha(&c10_2.join("audit.tsv")).unwrap();
            let c10_rep = format!("# C10 2 PASS\n\nsynth\n\nQ16-PARENTS {c10_parents}\nQ16-AUDIT {c10_asha}\n");
            fs::write(c10_2.join("report.md"), &c10_rep).unwrap();
            ev.push_str(&format!("C10\t2\tPASS\t{}\n", file_sha(&c10_2.join("report.md")).unwrap()));
            fs::write(&ev_p, &ev).unwrap();

            // Build candidate.sha256 for staging copy
            link_missing_tree(&root, &dst);
            let mut items = std::collections::BTreeSet::new();
            for p in [
                "artifacts/q16_release/PLAN_1_5_4.json",
                "formal/metroflow_qim_theorems/MetroflowQim/Q16.lean",
                "formal/metroflow_qim_theorems/MetroflowQim/Q16CheckAxioms.lean",
                "crates/metroflow-rust/src/v1_q16_causal.rs",
                "crates/metroflow-control/src/q16_perf.rs",
                "crates/metroflow-control/src/q16_causal.rs",
                "crates/metroflow-control/src/q16_gate.rs",
                "crates/metroflow-control/src/q10_tdsp.rs",
                "crates/metroflow-control/src/q10_theory.rs",
                "crates/metroflow-control/src/qim_exec_replay.rs",
                "crates/metroflow-control/src/qim_frame_audit.rs",
                "crates/metroflow-control/tests/q16_c01_graph_domain.rs",
                "crates/metroflow-control/tests/q16_c02_restart_wire.rs",
                "crates/metroflow-control/tests/q16_c03_vehicle_ledger.rs",
                "crates/metroflow-control/tests/q16_c04_reuse_and_csv.rs",
                "crates/metroflow-control/tests/q16_c05_frames_and_html.rs",
                "crates/metroflow-control/tests/q16_c06_rust_profiler.rs",
                "crates/metroflow-control/tests/q16_c08_causal_verifier.rs",
                "crates/metroflow-control/tests/q16_c09_release_gate.rs",
                "results/q16_release/C10/2/profile.json",
                "results/q16_release/C10/2/package_tree.tsv",
            ] {
                items.insert(p.to_owned());
            }
            for n in [
                "B00", "B01", "B02", "B03", "R01", "R02", "R03", "R04", "R05", "R06", "R07", "R08",
                "R09", "R10", "C01", "C02", "C03", "C04", "C05", "C06", "C07", "C08",
            ] {
                for ent in fs::read_dir(dst.join(format!("results/q16_release/{n}/1"))).unwrap() {
                    let name = ent.unwrap().file_name().to_string_lossy().into_owned();
                    items.insert(format!("results/q16_release/{n}/1/{name}"));
                }
            }
            for ent in fs::read_dir(&c09_3).unwrap() {
                let name = ent.unwrap().file_name().to_string_lossy().into_owned();
                items.insert(format!("results/q16_release/C09/3/{name}"));
            }
            let cand_txt: String = items
                .iter()
                .map(|rel| format!("{}  {rel}\n", file_sha(&dst.join(rel)).unwrap()))
                .collect();
            fs::write(dst.join(q16_gate::CANDIDATE_FILE), cand_txt).unwrap();
            let csha = file_sha(&dst.join(q16_gate::CANDIDATE_FILE)).unwrap();
            plan["version"] = json!("1.5.5");
            plan["q16_prior_plan"] = json!(q16_gate::PRIOR);
            plan["q16_prior_plan_sha256"] = json!(q16_gate::PREVIOUS_SHA);
            plan["release_accepted"] = json!(false);
            plan["production_release_status"] = json!("CANDIDATE_READY");
            plan["q16_evidence"] = json!(q16_gate::CANDIDATE_FILE);
            plan["q16_evidence_sha256"] = json!(csha);
            let dst_plan = dst.join("docs/qim/PLAN.json");
            let _ = fs::remove_file(&dst_plan);
            fs::write(&dst_plan, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
        } else {
            plan["release_accepted"] = json!(false);
            plan["production_release_status"] = json!("CANDIDATE_READY");
            if let Some(obj) = plan.as_object_mut() {
                obj.remove("q16_approval_sha256");
            }
            link_missing_tree(&root, &dst);
            if is_q17 {
                // Refresh only superseded Q16 source hashes in the isolated staging copy (never in repo).
                let cp = dst.join(q16_gate::CANDIDATE_FILE);
                let orig = fs::read_to_string(&cp).unwrap();
                let refreshed: String = orig
                    .lines()
                    .map(|l| {
                        let (old_sha, rel) = l.split_once("  ").unwrap();
                        if q16_gate::SUPERSEDED_Q16_SOURCES.contains(&rel) {
                            format!("{}  {rel}", file_sha(&dst.join(rel)).unwrap())
                        } else {
                            format!("{old_sha}  {rel}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                    + "\n";
                fs::write(&cp, refreshed).unwrap();
                plan["q16_evidence_sha256"] = json!(file_sha(&cp).unwrap());
            }
            let dst_plan = dst.join("docs/qim/PLAN.json");
            let _ = fs::remove_file(&dst_plan);
            fs::write(&dst_plan, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
        }
        (dst, plan)
    };

    // Helper: mutate one evidence JSON verdict, reseal that node's audit.tsv & report.md in events.tsv
    let mutate_verdict_and_reseal = |dst: &Path, node: &str, att: &str, issue: &str, new_verdict: &str| {
        let dir = dst.join(format!("results/q16_release/{node}/{att}"));
        let fp = dir.join(format!("{issue}.json"));
        let mut d = read_strict_json(&fp).unwrap();
        d["verdict"] = json!(new_verdict);
        fs::write(&fp, serde_json::to_vec_pretty(&d).unwrap()).unwrap();
        let new_fsha = file_sha(&fp).unwrap();
        let ap = dir.join("audit.tsv");
        let atxt: String = fs::read_to_string(&ap)
            .unwrap()
            .lines()
            .map(|l| {
                if l.starts_with(&format!("{issue}\t")) {
                    format!("{issue}\t{issue}.json\t{new_fsha}")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&ap, atxt).unwrap();
        let new_asha = file_sha(&ap).unwrap();
        let rp = dir.join("report.md");
        let rtxt: String = fs::read_to_string(&rp)
            .unwrap()
            .lines()
            .map(|l| {
                if l.starts_with("Q16-AUDIT ") {
                    format!("Q16-AUDIT {new_asha}")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&rp, rtxt).unwrap();
        let new_rsha = file_sha(&rp).unwrap();
        let evp = dst.join("results/q16_release/events.tsv");
        let evtxt: String = fs::read_to_string(&evp)
            .unwrap()
            .lines()
            .map(|l| {
                if l.starts_with(&format!("{node}\t{att}\tPASS\t")) {
                    format!("{node}\t{att}\tPASS\t{new_rsha}")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&evp, evtxt).unwrap();
        // Refresh candidate.sha256 entries for this node & reseal PLAN.json so failure is strictly the verdict check
        let cp = dst.join(q16_gate::CANDIDATE_FILE);
        let ctxt: String = fs::read_to_string(&cp)
            .unwrap()
            .lines()
            .map(|l| {
                let (_, rel) = l.split_once("  ").unwrap();
                format!("{}  {rel}", file_sha(&dst.join(rel)).unwrap())
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&cp, ctxt).unwrap();
        let mut plan = read_strict_json(&dst.join("docs/qim/PLAN.json")).unwrap();
        plan["q16_evidence_sha256"] = json!(file_sha(&cp).unwrap());
        let dst_plan = dst.join("docs/qim/PLAN.json");
        let _ = fs::remove_file(&dst_plan);
        fs::write(&dst_plan, serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
        plan
    };

    // 1. Positive control: B01-B03 non-NODE REPRODUCED, live A08 155/180 vs 0.775, C08 object-array min_sufficient_masks
    let (s_ok, p_ok) = build_stage("repro_ok");
    q16_gate::validate(&s_ok, &p_ok, false).unwrap();
    let _ = fs::remove_dir_all(&s_ok);

    // 2. Negative: REPRODUCED forbidden on B01/1/NODE.json
    let (s_bnode, _) = build_stage("repro_bnode");
    let p_bnode = mutate_verdict_and_reseal(&s_bnode, "B01", "1", "NODE", "REPRODUCED");
    let err_bnode = q16_gate::validate(&s_bnode, &p_bnode, false).unwrap_err();
    assert!(err_bnode.contains("metadata mismatch"), "unexpected err: {err_bnode}");
    let _ = fs::remove_dir_all(&s_bnode);

    // 3. Negative: REPRODUCED forbidden on C01/1/A06.json
    let (s_c01, _) = build_stage("repro_c01");
    let p_c01 = mutate_verdict_and_reseal(&s_c01, "C01", "1", "A06", "REPRODUCED");
    let err_c01 = q16_gate::validate(&s_c01, &p_c01, false).unwrap_err();
    assert!(err_c01.contains("metadata mismatch"), "unexpected err: {err_c01}");
    let _ = fs::remove_dir_all(&s_c01);

    // 4. Negative: mutated C08 min_sufficient_masks rejected
    let (s_ms, _) = build_stage("repro_minsuff");
    let mp = s_ms.join("results/q16_release/C08/1/coarse_minimum.json");
    let mut md = read_strict_json(&mp).unwrap();
    md["min_sufficient_masks"] = json!([{"mask": 33, "items": [0, 5]}]);
    fs::write(&mp, serde_json::to_vec_pretty(&md).unwrap()).unwrap();
    let cp = s_ms.join(q16_gate::CANDIDATE_FILE);
    let ctxt: String = fs::read_to_string(&cp)
        .unwrap()
        .lines()
        .map(|l| {
            let (_, rel) = l.split_once("  ").unwrap();
            format!("{}  {rel}", file_sha(&s_ms.join(rel)).unwrap())
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&cp, ctxt).unwrap();
    let mut p_ms = read_strict_json(&s_ms.join("docs/qim/PLAN.json")).unwrap();
    p_ms["q16_evidence_sha256"] = json!(file_sha(&cp).unwrap());
    let _ = fs::remove_file(s_ms.join("docs/qim/PLAN.json"));
    fs::write(s_ms.join("docs/qim/PLAN.json"), serde_json::to_vec_pretty(&p_ms).unwrap()).unwrap();
    assert!(q16_gate::validate(&s_ms, &p_ms, false).is_err());
    let _ = fs::remove_dir_all(&s_ms);
}
