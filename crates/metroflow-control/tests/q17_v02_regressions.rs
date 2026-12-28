//! Focused regressions for MetroFlow Q17 `V02/1` findings (`M06`, `M09`, `M23`, `M31`, `M35`, `M36`,
//! plus `MINOR 1-2` sequential global passes and `kind ∈ {POS, NEG}`).
use metroflow_control::{
    file_sha,
    q17_gate::{
        self, check_service_tsv_q17, inventory_entries, verify_installed_manifest,
        verify_mutations_semantic, GateOptions, MutationRow,
    },
    qim_plan,
};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn fresh_tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("q17-v02-reg-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for ent in fs::read_dir(src).unwrap() {
        let ent = ent.unwrap();
        let ft = ent.file_type().unwrap();
        let to = dst.join(ent.file_name());
        if ft.is_symlink() {
            let tgt = fs::read_link(ent.path()).unwrap();
            let _ = fs::remove_file(&to);
            std::os::unix::fs::symlink(tgt, &to).unwrap();
        } else if ft.is_dir() {
            copy_dir_all(&ent.path(), &to);
        } else if ft.is_file() {
            fs::copy(ent.path(), &to).unwrap();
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
        if ft.is_symlink() {
            if fs::symlink_metadata(&to).is_err() {
                let tgt = fs::read_link(&from).unwrap();
                std::os::unix::fs::symlink(tgt, &to).unwrap();
            }
        } else if ft.is_dir() {
            link_missing_tree(&from, &to);
        } else if ft.is_file()
            && fs::symlink_metadata(&to).is_err()
            && fs::hard_link(&from, &to).is_err()
        {
            fs::copy(&from, &to).unwrap();
        }
    }
}

fn stage_repo_copy(dst: &Path) {
    let root = repo_root();
    let _ = fs::remove_dir_all(dst);
    fs::create_dir_all(dst).unwrap();
    for sub in ["docs/qim", "artifacts/q17_release", "results/q17_release"] {
        if root.join(sub).is_dir() {
            copy_dir_all(&root.join(sub), &dst.join(sub));
        }
    }
    link_missing_tree(&root, dst);
}

fn reseal_file_in_candidate(stage: &Path, rel: &str) -> String {
    let cand = stage.join("artifacts/q17_release/candidate.sha256");
    let plan_p = stage.join("docs/qim/PLAN.json");
    let prior_p = stage.join("artifacts/q17_release/PLAN_1_5_5.json");
    let new_h = file_sha(&stage.join(rel)).unwrap();
    let suffix = format!("  {rel}");
    let updated: String = fs::read_to_string(&cand)
        .unwrap()
        .lines()
        .map(|l| {
            if l.ends_with(&suffix) {
                format!("{new_h}{suffix}")
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    fs::write(&cand, updated).unwrap();
    let new_cand = file_sha(&cand).unwrap();
    let _ = fs::remove_file(stage.join("artifacts/q17_release/approval.json"));
    let mut plan: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&prior_p).unwrap()).unwrap();
    plan["version"] = json!("1.5.6");
    plan["q17_prior_plan"] = json!("artifacts/q17_release/PLAN_1_5_5.json");
    plan["q17_prior_plan_sha256"] =
        json!("20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7");
    plan["release_accepted"] = json!(false);
    plan["production_release_status"] = json!("CANDIDATE_READY");
    plan["q17_evidence"] = json!("artifacts/q17_release/candidate.sha256");
    plan["q17_evidence_sha256"] = json!(new_cand);
    fs::write(&plan_p, serde_json::to_string_pretty(&plan).unwrap() + "\n").unwrap();
    new_cand
}

#[test]
fn m06_forbidden_candidate_entry_uses_artifacts_path_field() {
    let tmp = fresh_tmp("m06");
    let cpath = tmp.join("candidate.sha256");
    fs::write(
        &cpath,
        format!("{}  artifacts/q17_release/candidate.sha256\n", "a".repeat(64)),
    )
    .unwrap();
    let err = inventory_entries(&tmp, &cpath).unwrap_err();
    assert_eq!(
        (err.code.as_str(), err.stage.as_str(), err.field.as_str(), err.rc),
        ("EVIDENCE_PATH", "gate_closure", "artifacts.path", 2)
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn m09_disconnected_issue_route_returns_dag_invalid() {
    let tmp = fresh_tmp("m09");
    stage_repo_copy(&tmp);
    let ev_p = tmp.join("results/q17_release/events.tsv");
    let c10_att = fs::read_to_string(&ev_p)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("C10\t"))
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 4 && c[2] == "PASS").then(|| c[1].to_owned())
        })
        .last()
        .expect("no C10 PASS in events.tsv");
    let mut ev_kept = Vec::new();
    for line in fs::read_to_string(&ev_p).unwrap().lines() {
        ev_kept.push(line.to_owned());
        if line.starts_with(&format!("C10\t{c10_att}\tPASS\t")) {
            break;
        }
    }
    fs::write(&ev_p, ev_kept.join("\n") + "\n").unwrap();
    let dag_rel = "docs/qim/q17_release_20261228/DAG.tsv";
    let dag_p = tmp.join(dag_rel);
    let orig = fs::read_to_string(&dag_p).unwrap();
    let edited = orig.replace("C02,C05,C06,C08", "C02,C05,C06");
    assert_ne!(orig, edited);
    fs::write(&dag_p, edited).unwrap();
    let _ = reseal_file_in_candidate(&tmp, dag_rel);
    let plan = qim_plan::validate_repo(&tmp).unwrap();
    let err = q17_gate::validate(&tmp, &plan, GateOptions::default()).unwrap_err();
    assert_eq!(
        (err.code.as_str(), err.stage.as_str(), err.field.as_str(), err.rc),
        ("DAG_INVALID", "gate_closure", "DAG.tsv", 2)
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn m23_service_tsv_mixed_closure_tamper_returns_service_gate_failed() {
    let tmp = fresh_tmp("m23");
    let root = repo_root();
    let svc_src = root.join("results/q17_release/C09/3/service.tsv");
    let svc_dst = tmp.join("service.tsv");
    let orig = fs::read_to_string(&svc_src).unwrap();
    let edited = orig.replacen(
        "mixed_closure\tcoarse\t1.25\toff\t25200..36000\tcausal\td39ace7f6ea80fd25773f147ef78aa8afe5cec091e1d63f3858fff692efabefd\t71910\t71916\t6\t0\t0\t",
        "mixed_closure\tcoarse\t1.25\toff\t25200..36000\tcausal\td39ace7f6ea80fd25773f147ef78aa8afe5cec091e1d63f3858fff692efabefd\t71910\t71916\t6\t0\t1\t",
        1,
    );
    assert_ne!(orig, edited);
    fs::write(&svc_dst, edited).unwrap();
    let err = check_service_tsv_q17(&root, &svc_dst).unwrap_err();
    assert_eq!(
        (err.code.as_str(), err.stage.as_str(), err.field.as_str(), err.rc),
        ("SERVICE_GATE_FAILED", "gate_semantic", "service.tsv", 2)
    );
    // Positive control passes
    assert!(check_service_tsv_q17(&root, &svc_src).is_ok());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn m31_direct_render_html_emits_structured_html_pending_required() {
    let tmp = fresh_tmp("m31");
    let man = tmp.join("manifest.json");
    let mm = tmp.join("mm.json");
    let city = tmp.join("city.json");
    let bin_dir = tmp.join("bins");
    fs::create_dir_all(&bin_dir).unwrap();
    fs::write(&man, "{}").unwrap();
    fs::write(&mm, "{}").unwrap();
    fs::write(&city, "{}").unwrap();
    let bin = env!("CARGO_BIN_EXE_metroflow");
    std::os::unix::fs::symlink(bin, bin_dir.join("metroflow")).unwrap();
    fs::write(bin_dir.join("metroflow-qim-run"), b"stub").unwrap();
    let out = Command::new(bin)
        .args([
            "--bin-dir",
            &bin_dir.to_string_lossy(),
            "qim-exec-replay",
            "--manifest",
            &man.to_string_lossy(),
            "--mm",
            &mm.to_string_lossy(),
            "--city",
            &city.to_string_lossy(),
            "--threads",
            "1",
            "--until",
            "120",
            "--digest-times",
            "30,90,120",
            "--cache-dir",
            &tmp.join("cache").to_string_lossy(),
            "--render-html",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let se = String::from_utf8_lossy(&out.stderr);
    let first_json = se
        .lines()
        .find(|l| l.trim_start().starts_with('{'))
        .unwrap_or_else(|| panic!("missing structured JSON line on stderr: {se}"));
    let doc: serde_json::Value = serde_json::from_str(first_json).unwrap();
    assert_eq!(doc["code"], "HTML_PENDING_REQUIRED");
    assert_eq!(doc["stage"], "html_publish");
    assert_eq!(doc["field"], "view.html");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn m35_m36_perf_profile_python_used_and_missing_6p_clean_finish_rejected() {
    let tmp = fresh_tmp("m35_m36");
    let root = repo_root();
    let prof_src = root.join("results/q17_release/C10/3/profile.json");
    // M35: python_used=true must trigger PURE_RUST_VIOLATION
    let prof_txt = fs::read_to_string(&prof_src).unwrap();
    let m35_txt = prof_txt.replace("\"python_used\": false", "\"python_used\": true");
    assert_ne!(prof_txt, m35_txt);
    let m35_p = tmp.join("m35.json");
    fs::write(&m35_p, m35_txt).unwrap();
    let err35 = metroflow_control::q17_perf::verify_perf_file_q17(&m35_p, None, true).unwrap_err();
    assert_eq!(
        (err35.code.as_str(), err35.stage.as_str(), err35.field.as_str()),
        ("PURE_RUST_VIOLATION", "gate_semantic", "profile.python_used")
    );
    // MINOR 4: verify_installed_manifest detects tampered file inside unpacked install dir
    let inst_dir = tmp.join("inst");
    fs::create_dir_all(inst_dir.join("bin")).unwrap();
    let mf_bin = inst_dir.join("bin/metroflow");
    fs::write(&mf_bin, b"good-bytes").unwrap();
    let h = file_sha(&mf_bin).unwrap();
    let man_p = inst_dir.join("installed.sha256");
    fs::write(&man_p, format!("{h}  bin/metroflow\n")).unwrap();
    let man_sha = file_sha(&man_p).unwrap();
    assert_eq!(verify_installed_manifest(&man_p, &man_sha).unwrap(), 1);
    fs::write(&mf_bin, b"tampered!!").unwrap();
    let err_inst = verify_installed_manifest(&man_p, &man_sha).unwrap_err();
    assert_eq!(
        (err_inst.code.as_str(), err_inst.stage.as_str(), err_inst.field.as_str()),
        ("INSTALL_MANIFEST_MISMATCH", "gate_bind", "installed.sha256")
    );
    // M36/NIT 7: missing explicit locked_end/on_road_end on 6P rejected by q17_gate::validate
    let st = tmp.join("st_m36");
    stage_repo_copy(&st);
    let ev_p = st.join("results/q17_release/events.tsv");
    let c10_att = fs::read_to_string(&ev_p)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("C10\t"))
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 4 && c[2] == "PASS").then(|| c[1].to_owned())
        })
        .last()
        .expect("no C10 PASS in events.tsv");
    let prof_rel = format!("results/q17_release/C10/{c10_att}/profile.json");
    let ev_att_dir = st.join(format!("results/q17_release/C10/{c10_att}"));
    let mut doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(ev_att_dir.join("profile.json")).unwrap()).unwrap();
    let runs = doc["lanes"]["coarse"]["runs"].as_array_mut().unwrap();
    let r6p = runs.iter_mut().find(|r| r["slot"] == "6P").unwrap();
    r6p.as_object_mut().unwrap().remove("locked_end");
    let _ = json!(r6p["slot"]);
    let new_prof = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    let prof_bytes = new_prof.len();
    fs::write(ev_att_dir.join("profile.json"), &new_prof).unwrap();
    let new_prof_sha = file_sha(&ev_att_dir.join("profile.json")).unwrap();
    // Reseal C10 issue JSONs (excluding context.json and profile.json!), audit.tsv, files.tsv, report.md, events.tsv, candidate.sha256, PLAN.json
    let old_files_sha = file_sha(&ev_att_dir.join("files.tsv")).unwrap();
    let old_audit_sha = file_sha(&ev_att_dir.join("audit.tsv")).unwrap();
    let old_rep_sha = file_sha(&ev_att_dir.join("report.md")).unwrap();
    let mut audit_entries = Vec::new();
    for ent in fs::read_dir(&ev_att_dir).unwrap() {
        let p = ent.unwrap().path();
        let nm = p.file_name().unwrap().to_string_lossy().into_owned();
        if nm.ends_with(".json") && nm != "context.json" && nm != "profile.json" {
            let txt = fs::read_to_string(&p).unwrap();
            let mut jdoc: serde_json::Value = serde_json::from_str(&txt).unwrap();
            if let Some(arr) = jdoc["artifacts"].as_array_mut() {
                for a in arr {
                    if a["file"] == "profile.json" {
                        a["bytes"] = json!(prof_bytes);
                        a["sha256"] = json!(new_prof_sha);
                    }
                }
            }
            fs::write(&p, serde_json::to_string_pretty(&jdoc).unwrap() + "\n").unwrap();
            let iss = nm.strip_suffix(".json").unwrap().to_owned();
            audit_entries.push(format!("{iss}\t{nm}\t{}", file_sha(&p).unwrap()));
        }
    }
    audit_entries.sort();
    let mut audit_lines = vec!["issue\tevidence\tsha256".to_owned()];
    audit_lines.extend(audit_entries);
    fs::write(ev_att_dir.join("audit.tsv"), audit_lines.join("\n") + "\n").unwrap();
    let new_audit_sha = file_sha(&ev_att_dir.join("audit.tsv")).unwrap();
    let mut fnames: Vec<String> = fs::read_dir(&ev_att_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "report.md" && n != "files.tsv")
        .collect();
    fnames.sort();
    let mut flines = vec!["file\tsha256".to_owned()];
    for fnm in fnames {
        flines.push(format!("{fnm}\t{}", file_sha(&ev_att_dir.join(&fnm)).unwrap()));
    }
    fs::write(ev_att_dir.join("files.tsv"), flines.join("\n") + "\n").unwrap();
    let new_files_sha = file_sha(&ev_att_dir.join("files.tsv")).unwrap();
    let rep_p = ev_att_dir.join("report.md");
    fs::write(
        &rep_p,
        fs::read_to_string(&rep_p)
            .unwrap()
            .replace(&old_audit_sha, &new_audit_sha)
            .replace(&old_files_sha, &new_files_sha),
    )
    .unwrap();
    let new_rep_sha = file_sha(&rep_p).unwrap();
    // Truncate events.tsv right after this C10 PASS (so post-C10 rows referencing old C10 report hash don't trip Q17-PARENTS!)
    let mut ev_kept = Vec::new();
    for line in fs::read_to_string(&ev_p).unwrap().lines() {
        ev_kept.push(line.replace(&old_rep_sha, &new_rep_sha));
        if line.starts_with(&format!("C10\t{c10_att}\tPASS\t")) {
            break;
        }
    }
    fs::write(&ev_p, ev_kept.join("\n") + "\n").unwrap();
    let _ = reseal_file_in_candidate(&st, &prof_rel);
    let plan = qim_plan::validate_repo(&st).unwrap();
    let err36 = q17_gate::validate(&st, &plan, GateOptions::default()).unwrap_err();
    assert_eq!(
        (err36.code.as_str(), err36.stage.as_str(), err36.field.as_str()),
        ("CLEAN_FINISH_FAILED", "gate_semantic", "profile.6P")
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v02_mutations_semantic_rejects_unknown_kind_and_enforces_global_pass_order() {
    let mut r1 = MutationRow {
        id: "M01".into(),
        kind: "BOGUS".into(),
        expect_code: "".into(),
        expect_stage: "".into(),
        expect_field: "".into(),
        observed_code: "".into(),
        observed_stage: "".into(),
        observed_field: "".into(),
        rc: 2,
        side_effect: 0,
        verdict: "PASS".into(),
    };
    let req: BTreeSet<String> = ["M01".to_owned()].into_iter().collect();
    let e_kind = verify_mutations_semantic(&[r1.clone()], &req).unwrap_err();
    assert_eq!(e_kind.code, "REASON_MISMATCH");

    // Global pass order: row 1 fails verdict (MUTATION_FAILED), row 2 has blank expectation -> EXPECTATION_EMPTY MUST win!
    r1.kind = "NEG".into();
    r1.expect_code = "X".into();
    r1.expect_stage = "s".into();
    r1.expect_field = "f".into();
    r1.observed_code = "X".into();
    r1.observed_stage = "s".into();
    r1.observed_field = "f".into();
    r1.verdict = "FAIL".into();
    let r2 = MutationRow {
        id: "M02".into(),
        kind: "NEG".into(),
        expect_code: "".into(),
        expect_stage: "s".into(),
        expect_field: "f".into(),
        observed_code: "Y".into(),
        observed_stage: "s".into(),
        observed_field: "f".into(),
        rc: 2,
        side_effect: 0,
        verdict: "PASS".into(),
    };
    let req2: BTreeSet<String> = ["M01".to_owned(), "M02".to_owned()].into_iter().collect();
    let e_ord = verify_mutations_semantic(&[r1, r2], &req2).unwrap_err();
    assert_eq!(e_ord.code, "EXPECTATION_EMPTY");
}
