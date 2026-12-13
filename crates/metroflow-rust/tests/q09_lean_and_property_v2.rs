//! Integration gate for N06_LEAN4_PROOFS (B07): verifies 5/5 S4 Lean 4.36.0 theorems
//! (0 sorry/admit/custom axioms, leanchecker verified) + 14,400/14,400 property trials.

use _metroflow_rust::q09_proof_audit::{run_all_q09_property_suites, Q09_TOTAL_TRIALS};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn sha256_file(p: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(p).expect("read")))
}

fn strip_lean_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let b = src.as_bytes();
    let (mut i, mut depth) = (0usize, 0usize);
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'-' {
            depth += 1;
            i += 2;
            continue;
        }
        if depth > 0 && i + 1 < b.len() && b[i] == b'-' && b[i + 1] == b'/' {
            depth -= 1;
            i += 2;
            continue;
        }
        if depth == 0 && i + 1 < b.len() && b[i] == b'-' && b[i + 1] == b'-' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if depth == 0 {
            out.push(b[i] as char);
        }
        i += 1;
    }
    out
}

#[test]
fn q09_n06_lean4_and_14400_property_trials_pass_without_host_leaks() {
    let root = repo_root();
    let lean_dir = root.join("formal/metroflow_qim_theorems");
    let theorems_src = fs::read_to_string(lean_dir.join("MetroflowQim/Theorems.lean")).unwrap();
    let stripped = strip_lean_comments(&theorems_src);
    for raw in stripped.lines() {
        let code = raw.trim_start();
        let has_word = |w: &str| {
            code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                .any(|tok| tok == w)
        };
        assert!(!has_word("sorry"), "forbidden sorry in Lean proof");
        assert!(
            code.starts_with("| admit") || !has_word("admit"),
            "forbidden admit tactic in Lean proof: {code}"
        );
        assert!(
            !code.starts_with("axiom "),
            "forbidden custom axiom in Lean proof"
        );
    }

    // Live 14,400-trial property audit.
    let live = run_all_q09_property_suites();
    assert_eq!(live["cluster_count"].as_u64(), Some(12));
    assert_eq!(live["total_trials"].as_u64(), Some(Q09_TOTAL_TRIALS as u64));
    assert_eq!(live["total_failures"].as_u64(), Some(0));
    assert_eq!(live["all_property_clusters_passed"], Value::Bool(true));
    assert_eq!(live["mechanized_formal_theorems_verified"].as_u64(), Some(5));

    // Committed N06_PROOF JSON receipts match live hashes & contain 0 `/home/` leaks.
    let n06 = root.join("results/q09_production_release_20261213/N06_PROOF");
    let lean_txt = fs::read_to_string(n06.join("lean4_verification.json")).unwrap();
    let prop_txt = fs::read_to_string(n06.join("property_results_v2.json")).unwrap();
    assert!(!lean_txt.contains("/home/"), "host path leak in lean4_verification.json");
    assert!(!prop_txt.contains("/home/"), "host path leak in property_results_v2.json");

    let lean_rec: Value = serde_json::from_str(&lean_txt).unwrap();
    let prop_rec: Value = serde_json::from_str(&prop_txt).unwrap();
    assert_eq!(lean_rec["gate_pass"], Value::Bool(true));
    assert_eq!(lean_rec["lake_build_passed"], Value::Bool(true));
    assert_eq!(lean_rec["leanchecker_passed"], Value::Bool(true));
    assert_eq!(lean_rec["axioms_standard_only"], Value::Bool(true));
    assert_eq!(lean_rec["s4_obligations_verified"].as_u64(), Some(5));
    assert!(lean_rec["theorems_verified_count"].as_u64().unwrap_or(0) >= 19);
    assert_eq!(
        lean_rec["source_sha256"]["MetroflowQim/Theorems.lean"].as_str(),
        Some(sha256_file(&lean_dir.join("MetroflowQim/Theorems.lean")).as_str())
    );
    assert_eq!(
        lean_rec["source_sha256"]["MetroflowQim/CheckAxioms.lean"].as_str(),
        Some(sha256_file(&lean_dir.join("MetroflowQim/CheckAxioms.lean")).as_str())
    );
    assert_eq!(prop_rec, live, "committed property_results_v2.json must match live deterministic run");
}
