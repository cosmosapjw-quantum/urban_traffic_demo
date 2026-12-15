use metroflow_control::{file_sha, read_json};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn collect_all(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            collect_all(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn check_no_unexpected_nulls(val: &Value, prefix: &str, allowed: &[&str]) {
    match val {
        Value::Null => {
            let leaf = prefix.rsplit('.').next().unwrap_or(prefix);
            assert!(
                allowed.contains(&leaf),
                "unexpected null JSON field at `{prefix}`"
            );
        }
        Value::Object(m) => {
            for (k, v) in m {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                check_no_unexpected_nulls(v, &next, allowed);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                check_no_unexpected_nulls(v, &format!("{prefix}[{i}]"), allowed);
            }
        }
        _ => {}
    }
}

#[test]
fn q08_package_synth_and_convergent_release_audit_invariants_hold() {
    let r = root();
    let out = r.join("results/q08_dag_closeout_20261213");
    let pkg: Value = read_json(&out.join("PACKAGE/reproduction.json")).expect("reproduction.json");
    let claims: Value = read_json(&out.join("SYNTH/claims.json")).expect("claims.json");
    let verdict: Value = read_json(&out.join("AUDIT/release_verdict.json")).expect("release_verdict.json");
    let loop_j: Value = read_json(&out.join("AUDIT/convergence_loop.json")).expect("convergence_loop.json");
    let sums = fs::read_to_string(out.join("SHA256SUMS")).expect("SHA256SUMS");
    let doc = fs::read_to_string(r.join("docs/research/Q08_DAG_SYNTHESIS_AND_RELEASE_AUDIT_KO.md"))
        .expect("audit md");
    let synth_md = fs::read_to_string(out.join("SYNTH/synthesis_ko.md")).expect("synthesis_ko.md");

    // 1. Zero /home/ leaks and zero unexpected nulls across ALL closeout files.
    let mut all_files = Vec::new();
    collect_all(&out, &mut all_files);
    let mut disk_rels = BTreeSet::new();
    for f in &all_files {
        let rel = f.strip_prefix(&out).unwrap().to_string_lossy().to_string();
        let raw = fs::read_to_string(f).unwrap();
        assert!(!raw.contains("/home/"), "leaked /home/ in {rel}");
        if rel != "SHA256SUMS" {
            disk_rels.insert(rel.clone());
        }
        if f.extension().and_then(|s| s.to_str()) == Some("json") {
            let v = read_json(f).unwrap();
            let allowed: &[&str] = if rel == "VALIDATE/regimes.json" {
                &["first_issue"]
            } else {
                &[]
            };
            check_no_unexpected_nulls(&v, &rel, allowed);
        }
    }
    assert!(!doc.contains("/home/"));

    // 2. SHA256SUMS covers EVERY non-SHA256SUMS artifact and every digest matches disk.
    let mut sum_rels = BTreeSet::new();
    for line in sums.lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.split_whitespace();
        let expected = parts.next().unwrap();
        let rel = parts.next().unwrap();
        assert_eq!(
            file_sha(&out.join(rel)).unwrap(),
            expected,
            "SHA256SUMS mismatch on {rel}"
        );
        sum_rels.insert(rel.to_owned());
    }
    assert_eq!(sum_rels, disk_rels, "SHA256SUMS coverage mismatch");

    // 3. PACKAGE single-scenario & clean-room invariants.
    assert_eq!(pkg["governance_status"], "BLOCKED_ON_UGD_4");
    assert_eq!(pkg["release_accepted"], false);
    assert_eq!(pkg["clean_room_cargo_checks"]["workspace_offline_locked_deny_warnings"], true);
    assert_eq!(pkg["clean_room_cargo_checks"]["python_extension_offline_locked_deny_warnings"], true);
    assert_eq!(pkg["frontend_python_boundary"]["stdlib_only_verified"], true);
    assert_eq!(pkg["frontend_isolated_pytest"]["passed"], true);
    assert_eq!(pkg["display_adapter_288_sample_audit"]["single_scenario_unmixed"], true);
    assert_eq!(pkg["display_adapter_288_sample_audit"]["bins_rendered"], 288);

    // 4. SYNTH & AUDIT convergence invariants.
    assert_eq!(claims["dag_nodes_completed"], 16);
    assert_eq!(claims["dag_nodes_total"], 16);
    assert_eq!(claims["release_accepted"], false);
    assert_eq!(claims["nodes"].as_array().unwrap().len(), 16);

    assert_eq!(verdict["production_release_verdict"], "NO_GO_HOLD");
    assert_eq!(verdict["release_accepted"], false);
    assert_eq!(verdict["scoped_research_dag_verdict"], "VERIFIED_SCOPED_16_OF_16");
    assert_eq!(verdict["class_a_engineering_defects_open"], 0);
    assert_eq!(verdict["class_b_protected_blockers_count"], 9);
    assert_eq!(verdict["assurance_guardrail"]["passed"], true);

    let iters = loop_j["iterations_executed"].as_u64().unwrap();
    assert!((2..=5).contains(&iters), "expected >=2 convergent rounds (Round 1 caught defects, Round 2+ converged)");
    assert_eq!(loop_j["converged_to_zero_class_a"], true);

    // 5. Doc-vs-JSON numeric parity for exact ROUTE transit & SERVICE counts.
    for tok in ["2,391", "25,189", "1,208", "26,372", "27,580", "4,813", "11,102", "NO_GO_HOLD"] {
        assert!(doc.contains(tok), "master audit doc missing `{tok}`");
        if tok != "NO_GO_HOLD" {
            assert!(synth_md.contains(tok), "synthesis_ko.md missing `{tok}`");
        }
    }
}
