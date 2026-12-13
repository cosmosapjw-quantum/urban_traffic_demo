//! Hardened deterministic adversarial production release auditor for MetroFlow v1.5.0 (Q09).
//!
//! Verifies:
//!   1. Protected immutable SHA-256 pins (`PLAN_1_4.json`, `atlas_fabric.rs`, `atlas_grow.rs`) and prior Q08 SHA256SUMS.
//!   2. Strict duplicate-key-free JSON parsing & zero `/home/` host paths across all Q09 artifacts, docs, Lean sources, and PLAN.json.
//!   3. All 9 release blockers (`B01`..`B09`) and all 10 DAG nodes (`N01`..`N10`) mapped and verified in `SYNTH/claims_v1_5.json` + on-disk SHA-256 bindings.
//!   4. Assurance-size discipline (`q09_markdown_bytes < q09_code_and_proof_bytes`) and zero banned English prose words in Q09 docs.
//!   5. Sub-checks: off-host `metroflow plan validate --root <root>`, `metroflow-q08-validate-design`, and `tools/research/q06_check_docs.py`.
//!   6. Under `--require-approved`: asserts `PLAN.json` and `Q09_PRODUCTION_RELEASE_GATE.json` are `APPROVED` + `release_accepted == true`,
//!      `AUDIT/release_verdict.json` has `0` Class-A and `0` Class-B defects, and `results/q09_production_release_20261213/SHA256SUMS` covers and matches all files.
use metroflow_control::{file_sha, read_json, require, Result};
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::Deserializer;
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeSet,
    fmt, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

const PROTECTED_PINS: [(&str, &str); 3] = [
    (
        "artifacts/q09_production_release_20261213/PLAN_1_4.json",
        "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c",
    ),
    (
        "crates/metroflow-rust/src/atlas_fabric.rs",
        "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18",
    ),
    (
        "crates/metroflow-rust/src/atlas_grow.rs",
        "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453",
    ),
];

const BANNED_WORDS: [&str; 8] = [
    "delve",
    "crucial",
    "multifaceted",
    "nuanced",
    "landscape",
    "underscore",
    "leveraging",
    "facilitates",
];

struct StrictJson;
impl<'de> DeserializeSeed<'de> for StrictJson {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<Value, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "strict JSON without duplicate object keys")
            }
            fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
                Ok(Value::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_f64<E>(self, v: f64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
                Ok(Value::String(v.to_owned()))
            }
            fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
                Ok(Value::String(v))
            }
            fn visit_unit<E>(self) -> std::result::Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Value, A::Error> {
                let mut out = Vec::new();
                while let Some(v) = a.next_element_seed(StrictJson)? {
                    out.push(v);
                }
                Ok(Value::Array(out))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Value, A::Error> {
                let mut out = Map::new();
                while let Some(k) = a.next_key::<String>()? {
                    if out.contains_key(&k) {
                        return Err(serde::de::Error::custom(format!("duplicate JSON key: {k}")));
                    }
                    let v = a.next_value_seed(StrictJson)?;
                    out.insert(k, v);
                }
                Ok(Value::Object(out))
            }
        }
        d.deserialize_any(V)
    }
}

fn parse_strict_json(path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut de = serde_json::Deserializer::from_str(&raw);
    let v = StrictJson
        .deserialize(&mut de)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    de.end().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(v)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    entries.sort();
    for p in entries {
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            if name == ".lake" || name == "target" || name == "__pycache__" {
                continue;
            }
        }
        if p.is_dir() {
            collect_files(&p, out)?;
        } else if p.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn verify_sha256sums(dir: &Path, require_complete: bool) -> Result<usize> {
    let sums = dir.join("SHA256SUMS");
    let raw = fs::read_to_string(&sums).map_err(|e| format!("{}: {e}", sums.display()))?;
    require(!raw.contains("/home/"), "SHA256SUMS contains /home/")?;
    let canon_dir = dir.canonicalize().map_err(|e| e.to_string())?;
    let mut listed = BTreeSet::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, "  ");
        let digest = parts.next().ok_or("malformed SHA256SUMS line")?;
        let raw_rel = parts.next().ok_or("malformed SHA256SUMS separator")?;
        let rel = raw_rel.strip_prefix("./").unwrap_or(raw_rel);
        require(
            !rel.is_empty()
                && Path::new(rel)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_))),
            &format!("SHA256SUMS non-relative path: {raw_rel}"),
        )?;
        require(
            listed.insert(rel.to_owned()),
            &format!("SHA256SUMS duplicate entry: {rel}"),
        )?;
        let target = dir.join(rel);
        require(target.is_file(), &format!("SHA256SUMS missing file: {rel}"))?;
        let canon_t = target.canonicalize().map_err(|e| e.to_string())?;
        require(
            canon_t.starts_with(&canon_dir),
            &format!("SHA256SUMS path escapes directory: {rel}"),
        )?;
        let got = file_sha(&target)?;
        require(
            got == digest,
            &format!("SHA256SUMS mismatch on {rel}: expected {digest}, got {got}"),
        )?;
    }
    if require_complete {
        let mut on_disk = Vec::new();
        collect_files(dir, &mut on_disk)?;
        for p in on_disk {
            if p.file_name().and_then(|s| s.to_str()) == Some("SHA256SUMS") {
                continue;
            }
            let rel = p
                .strip_prefix(dir)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string();
            require(
                listed.contains(&rel),
                &format!("file missing from SHA256SUMS: {rel}"),
            )?;
        }
    }
    Ok(listed.len())
}

fn contains_banned_word(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    for word in BANNED_WORDS {
        for tok in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
            if tok == word {
                return Some(word);
            }
        }
    }
    None
}

fn run_audit(root: &Path, require_approved: bool) -> Result<Value> {
    let mut class_a: Vec<Value> = Vec::new();
    let mut class_b: Vec<Value> = Vec::new();
    let mut add_a = |id: &str, file: &str, detail: String| {
        class_a.push(json!({"id": id, "severity": "CLASS_A", "file": file, "detail": detail}));
    };
    let mut add_b = |id: &str, file: &str, detail: String| {
        class_b.push(json!({"id": id, "severity": "CLASS_B", "file": file, "detail": detail}));
    };

    // 1. Protected immutable SHA-256 pins.
    for (rel, expected) in PROTECTED_PINS {
        match file_sha(&root.join(rel)) {
            Ok(got) if got == expected => {}
            Ok(got) => add_b(
                "B_PROTECTED_PIN",
                rel,
                format!("SHA mismatch: expected {expected}, got {got}"),
            ),
            Err(e) => add_b("B_PROTECTED_PIN", rel, e),
        }
    }

    // Prior Q08 SHA256SUMS integrity (fail closed if any prior manifest is missing).
    for prior in [
        "results/q08_queue_research_20261212",
        "results/q08_event_cost_20261212",
        "results/q08_clock_20261213",
        "results/q08_perf_20261213",
        "results/q08_dag_closeout_20261213",
    ] {
        let d = root.join(prior);
        if !d.join("SHA256SUMS").is_file() {
            add_b(
                "B_PRIOR_Q08_SHA256SUMS",
                prior,
                "required prior Q08 SHA256SUMS missing".into(),
            );
        } else if let Err(e) = verify_sha256sums(&d, false) {
            add_b("B_PRIOR_Q08_SHA256SUMS", prior, e);
        }
    }

    // 2. Strict JSON & zero-/home/ hygiene scan across Q09 trees + PLAN.json.
    let mut scan_files = Vec::new();
    for dir in [
        "results/q09_production_release_20261213",
        "artifacts/q09_production_release_20261213",
        "formal/metroflow_qim_theorems",
    ] {
        collect_files(&root.join(dir), &mut scan_files)?;
    }
    for rel in [
        "docs/qim/PLAN.json",
        "docs/research/Q09_PRODUCTION_PROMOTION_PLAN_KO.md",
        "docs/research/Q09_PRODUCTION_RELEASE_AUDIT_KO.md",
    ] {
        let p = root.join(rel);
        if p.is_file() {
            scan_files.push(p);
        }
    }
    let mut strict_json_count = 0usize;
    for p in &scan_files {
        let rel = p
            .strip_prefix(root)
            .unwrap_or(p)
            .to_string_lossy()
            .to_string();
        match fs::read_to_string(p) {
            Ok(text) => {
                if text.contains("/home/") {
                    add_a("A_HOST_PATH_LEAK", &rel, "contains forbidden /home/ path".into());
                }
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    match parse_strict_json(p) {
                        Ok(_) => strict_json_count += 1,
                        Err(e) => add_a("A_STRICT_JSON", &rel, e),
                    }
                }
            }
            Err(e) => add_a(
                "A_UNREADABLE_FILE",
                &rel,
                format!("non-UTF-8 or unreadable Q09 artifact: {e}"),
            ),
        }
    }

    // 3. Zero banned English prose words in Q09 markdown docs.
    let q09_docs = [
        "docs/research/Q09_PRODUCTION_PROMOTION_PLAN_KO.md",
        "docs/research/Q09_PRODUCTION_RELEASE_AUDIT_KO.md",
        "results/q09_production_release_20261213/SYNTH/synthesis_ko.md",
    ];
    let mut q09_md_bytes = 0u64;
    for rel in q09_docs {
        let p = root.join(rel);
        if !p.is_file() {
            add_a("A_MISSING_DOC", rel, "required Q09 markdown doc missing".into());
            continue;
        }
        let text = fs::read_to_string(&p).map_err(|e| format!("{rel}: {e}"))?;
        q09_md_bytes += text.len() as u64;
        if let Some(word) = contains_banned_word(&text) {
            add_a(
                "A_BANNED_WORD",
                rel,
                format!("contains banned prose word: {word}"),
            );
        }
    }

    // 4. Assurance-size budget: Q09 markdown bytes < Q09 Rust + Lean + test bytes.
    let q09_code_files = [
        "crates/metroflow-rust/src/atlas_fabric_prod.rs",
        "crates/metroflow-rust/tests/q09_morphology_prod_invariants.rs",
        "crates/metroflow-rust/tests/q09_lean_and_property_v2.rs",
        "crates/metroflow-control/src/q09_gate.rs",
        "crates/metroflow-control/src/bin/metroflow-q09-production-audit.rs",
        "crates/metroflow-control/tests/q09_production_dag.rs",
        "crates/metroflow-control/tests/q09_plan_v1_5_gate.rs",
        "formal/metroflow_qim_theorems/MetroflowQim/Theorems.lean",
    ];
    let mut q09_code_bytes = 0u64;
    for rel in q09_code_files {
        let p = root.join(rel);
        if p.is_file() {
            q09_code_bytes += fs::metadata(&p).map_err(|e| e.to_string())?.len();
        }
    }
    let assurance_ratio = if q09_code_bytes > 0 {
        q09_md_bytes as f64 / q09_code_bytes as f64
    } else {
        f64::INFINITY
    };
    if q09_md_bytes >= q09_code_bytes {
        add_a(
            "A_ASSURANCE_INFLATION",
            "docs/research/Q09_*",
            format!("Q09 markdown {q09_md_bytes} B >= Q09 code+Lean+test {q09_code_bytes} B"),
        );
    }

    // 5. Verify SYNTH/claims_v1_5.json covers all 9 blockers & all 10 DAG nodes with valid SHA-256 bindings.
    let dag = parse_strict_json(&root.join("results/q09_production_release_20261213/production_dag.json"))?;
    let expected_blockers: BTreeSet<String> = dag["blockers_targeted"]
        .as_array()
        .ok_or("dag blockers_targeted")?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let expected_nodes: BTreeSet<String> = dag["nodes"]
        .as_array()
        .ok_or("dag nodes")?
        .iter()
        .filter_map(|v| v["id"].as_str().map(str::to_owned))
        .collect();

    let claims_path = root.join("results/q09_production_release_20261213/SYNTH/claims_v1_5.json");
    let mut blockers_resolved = 0usize;
    let mut nodes_verified = 0usize;
    if !claims_path.is_file() {
        add_a(
            "A_MISSING_CLAIMS",
            "results/q09_production_release_20261213/SYNTH/claims_v1_5.json",
            "claims_v1_5.json missing".into(),
        );
    } else {
        let claims = parse_strict_json(&claims_path)?;
        let mut seen_b = BTreeSet::new();
        if let Some(arr) = claims["blockers"].as_array() {
            for b in arr {
                let bid = b["id"].as_str().unwrap_or("");
                let status = b["status"].as_str().unwrap_or("");
                if status == "RESOLVED" {
                    seen_b.insert(bid.to_owned());
                } else {
                    add_b(
                        "B_UNRESOLVED_BLOCKER",
                        "SYNTH/claims_v1_5.json",
                        format!("blocker {bid} status={status}"),
                    );
                }
                if let Some(evs) = b["evidence"].as_array() {
                    if evs.is_empty() {
                        add_a("A_EMPTY_EVIDENCE", "SYNTH/claims_v1_5.json", format!("blocker {bid} has no evidence"));
                    }
                    for ev in evs {
                        let ep = ev["path"].as_str().unwrap_or("");
                        let esha = ev["sha256"].as_str().unwrap_or("");
                        match file_sha(&root.join(ep)) {
                            Ok(got) if got == esha => {}
                            Ok(got) => add_a("A_CLAIM_SHA_MISMATCH", ep, format!("blocker {bid}: expected {esha}, got {got}")),
                            Err(e) => add_a("A_CLAIM_FILE_MISSING", ep, e),
                        }
                    }
                } else {
                    add_a("A_EMPTY_EVIDENCE", "SYNTH/claims_v1_5.json", format!("blocker {bid} missing evidence array"));
                }
            }
        }
        blockers_resolved = seen_b.len();
        if seen_b != expected_blockers {
            add_b(
                "B_MISSING_BLOCKER_COVERAGE",
                "SYNTH/claims_v1_5.json",
                format!("resolved {:?} != expected {:?}", seen_b, expected_blockers),
            );
        }
        let mut seen_n = BTreeSet::new();
        if let Some(arr) = claims["nodes"].as_array() {
            for n in arr {
                let nid = n["id"].as_str().unwrap_or("");
                let status = n["status"].as_str().unwrap_or("");
                let ok_status = if nid == "N10_ADVERSARIAL_RELEASE_GATE" && !require_approved {
                    status == "IN_AUDIT" || status == "COMPLETED"
                } else {
                    status == "COMPLETED"
                };
                if ok_status {
                    seen_n.insert(nid.to_owned());
                } else {
                    add_a("A_NODE_NOT_COMPLETED", "SYNTH/claims_v1_5.json", format!("node {nid} status={status}"));
                }
            }
        }
        nodes_verified = seen_n.len();
        if seen_n != expected_nodes {
            add_a(
                "A_MISSING_NODE_COVERAGE",
                "SYNTH/claims_v1_5.json",
                format!("nodes {:?} != expected {:?}", seen_n, expected_nodes),
            );
        }
    }

    // 6. Sub-checks: off-host metroflow plan validate, q08-validate-design, q06_check_docs.py.
    let bin_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| root.join("target/release"));

    let metroflow_bin = bin_dir.join("metroflow");
    let pv = Command::new(&metroflow_bin)
        .env("HOME", "/nonexistent_cleanroom_home")
        .args(["plan", "validate", "--root"])
        .arg(root)
        .output()
        .map_err(|e| format!("run metroflow plan validate: {e}"))?;
    if !pv.status.success() {
        add_a(
            "A_PLAN_VALIDATE_FAILED",
            "docs/qim/PLAN.json",
            format!(
                "rc={:?} stderr={}",
                pv.status.code(),
                String::from_utf8_lossy(&pv.stderr).trim()
            ),
        );
    }

    let q08_bin = bin_dir.join("metroflow-q08-validate-design");
    if !q08_bin.is_file() {
        add_a(
            "A_Q08_DESIGN_MISSING",
            "target/release/metroflow-q08-validate-design",
            "required metroflow-q08-validate-design binary missing".into(),
        );
    } else {
        let q08 = Command::new(&q08_bin)
            .arg(root)
            .output()
            .map_err(|e| format!("run metroflow-q08-validate-design: {e}"))?;
        if !q08.status.success() {
            add_a(
                "A_Q08_DESIGN_FAILED",
                "docs/qim/q08_readiness_design_20261209",
                String::from_utf8_lossy(&q08.stderr).trim().to_owned(),
            );
        }
    }

    let q06 = Command::new("python3")
        .arg(root.join("tools/research/q06_check_docs.py"))
        .arg(root)
        .output()
        .map_err(|e| format!("run q06_check_docs.py: {e}"))?;
    if !q06.status.success() {
        add_a(
            "A_Q06_DOCS_FAILED",
            "tools/research/q06_check_docs.py",
            String::from_utf8_lossy(&q06.stderr).trim().to_owned(),
        );
    }

    // 7. Approval & SHA256SUMS checks when --require-approved is set.
    let plan = read_json(&root.join("docs/qim/PLAN.json"))?;
    let gate = read_json(&root.join("artifacts/q09_production_release_20261213/Q09_PRODUCTION_RELEASE_GATE.json"))?;
    let mut sha256sums_entries = 0usize;
    if require_approved {
        if plan["production_release_status"] != "APPROVED" || plan["release_accepted"] != true {
            add_a(
                "A_PLAN_NOT_APPROVED",
                "docs/qim/PLAN.json",
                "PLAN.json is not APPROVED / release_accepted=true".into(),
            );
        }
        if gate["production_release_status"] != "APPROVED" || gate["release_accepted"] != true {
            add_a(
                "A_GATE_NOT_APPROVED",
                "artifacts/q09_production_release_20261213/Q09_PRODUCTION_RELEASE_GATE.json",
                "Q09 gate is not APPROVED / release_accepted=true".into(),
            );
        }
        let verdict_p = root.join("results/q09_production_release_20261213/AUDIT/release_verdict.json");
        match parse_strict_json(&verdict_p) {
            Ok(verdict) => {
                if verdict["verdict"] != "APPROVED"
                    || verdict["release_accepted"] != true
                    || verdict["class_a_engineering_defects_open"].as_u64() != Some(0)
                    || verdict["class_b_protected_blockers_count"].as_u64() != Some(0)
                    || verdict["all_9_blockers_resolved"] != true
                {
                    add_a(
                        "A_VERDICT_NOT_APPROVED",
                        "results/q09_production_release_20261213/AUDIT/release_verdict.json",
                        "release_verdict.json does not confirm APPROVED with 0 Class-A and 0 Class-B defects".into(),
                    );
                }
            }
            Err(e) => add_a(
                "A_VERDICT_MISSING",
                "results/q09_production_release_20261213/AUDIT/release_verdict.json",
                e,
            ),
        }
        match verify_sha256sums(&root.join("results/q09_production_release_20261213"), true) {
            Ok(n) => sha256sums_entries = n,
            Err(e) => add_a("A_Q09_SHA256SUMS", "results/q09_production_release_20261213/SHA256SUMS", e),
        }
    }

    let passed = class_a.is_empty() && class_b.is_empty();
    Ok(json!({
        "schema": "metroflow_q09_production_audit_report_v1",
        "version": plan["version"],
        "production_release_status": plan["production_release_status"],
        "release_accepted": plan["release_accepted"],
        "require_approved": require_approved,
        "strict_json_files_verified": strict_json_count,
        "blockers_resolved": blockers_resolved,
        "blockers_total": expected_blockers.len(),
        "nodes_verified": nodes_verified,
        "nodes_total": expected_nodes.len(),
        "q09_markdown_bytes": q09_md_bytes,
        "q09_code_and_proof_bytes": q09_code_bytes,
        "assurance_size_ratio": assurance_ratio,
        "sha256sums_entries_verified": sha256sums_entries,
        "class_a_engineering_defects_open": class_a.len(),
        "class_b_protected_blockers_count": class_b.len(),
        "class_a_defects": class_a,
        "class_b_defects": class_b,
        "audit_passed": passed,
    }))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut root = PathBuf::from(".");
    let mut require_approved = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("--root requires a directory");
                    std::process::exit(2);
                }
                root = PathBuf::from(&args[i]);
            }
            "--require-approved" => require_approved = true,
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let root = root.canonicalize().unwrap_or(root);
    match run_audit(&root, require_approved) {
        Ok(report) => {
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            if report["audit_passed"] != true {
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("metroflow-q09-production-audit error: {e}");
            std::process::exit(1);
        }
    }
}
