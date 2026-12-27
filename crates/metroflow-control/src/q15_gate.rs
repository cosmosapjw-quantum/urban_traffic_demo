//! Q15 (v1.5.4) raw-reaggregating release gate.
//!
//! Preserves v1.5.3 (`artifacts/q15_release/PLAN_1_5_3.json`) and Q14/Q13 retained
//! chains verbatim while keeping candidate verification strictly separate from
//! `--require-approved` production approval (`V03`). Re-aggregates raw evidence across
//! `B00`–`C10`, verifies `ISSUES.tsv` / `audit.tsv` / `Q15-AUDIT` ledger bindings,
//! runs live checks for all 6 v1.5.3 product defects and audit-item helpers, scans
//! active attempts for leaked host paths (skipping superseded `R09/1` and `R09/2`),
//! and enforces non-circular `artifacts/q15_release/candidate.sha256`.
use crate::{
    file_sha,
    q10_gate::read_strict_json,
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery, TripRestart},
    q10_theory::{
        ExPostGraph,
        PathDomain::{SimpleCell, Walk},
    },
    q14_gate,
    qim_exec_replay::required_artifact_set,
    qim_frame_audit::audit_frames_strict,
    require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fs,
    path::Path,
};

pub const A: &str = "artifacts/q15_release";
pub const Q: &str = "results/q15_release";
pub const PRIOR: &str = "artifacts/q15_release/PLAN_1_5_3.json";
pub const PREVIOUS_SHA: &str =
    "d29205d21650dbe771c45129b5a47d249270a30142c68a8a1f3f0445e79776d4";
pub const CANDIDATE_FILE: &str = "artifacts/q15_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q15_release/approval.json";
pub const DAG_FILE: &str = "docs/qim/q15_release_20261221/DAG.tsv";
pub const ISSUES_FILE: &str = "docs/qim/q15_release_20261221/ISSUES.tsv";
pub const EVENTS_FILE: &str = "results/q15_release/events.tsv";
pub const RELEASE_NOTES_FILE: &str = "docs/qim/RELEASE_NOTES_v1.5.4_KO.md";

const FORBIDDEN_IN_CANDIDATE_EXACT: &[&str] = &[
    "artifacts/q15_release/candidate.sha256",
    "artifacts/q15_release/approval.json",
    "docs/qim/PLAN.json",
    "docs/qim/RESEARCH_SSOT_KO.md",
    "docs/qim/RELEASE_NOTES_v1.5.4_KO.md",
    "results/q15_release/events.tsv",
];
const FORBIDDEN_IN_CANDIDATE_PREFIXES: &[&str] = &[
    "results/q15_release/V01/",
    "results/q15_release/V02/",
    "results/q15_release/V03/",
    "results/q15_release/P01/",
    "results/q15_release/P02/",
    "results/q15_release/P03/",
];

const PRE_FREEZE_NODES: &[&str] = &[
    "B00", "B01", "B02", "B03", "R01", "R02", "R03", "R04", "R05", "R06", "R07", "R08", "R09",
    "R10", "C01", "C02", "C03", "C04", "C05", "C06", "C07", "C08", "C09", "C10",
];
const APPROVAL_NODES: &[&str] = &["C10", "V01", "V02"];
const REQUIRED_STATIC_IN_CANDIDATE: &[&str] = &[
    "artifacts/q15_release/PLAN_1_5_3.json",
    "formal/metroflow_qim_theorems/MetroflowQim/Q15.lean",
    "tools/metroflow_exec.py",
    "tools/build_external_audit_bundle.py",
    "tools/build_map_evidence_bundle.py",
    "crates/metroflow-control/src/q10_tdsp.rs",
    "crates/metroflow-control/src/q10_theory.rs",
    "crates/metroflow-control/src/qim_exec_replay.rs",
    "crates/metroflow-control/src/qim_frame_audit.rs",
    "crates/metroflow-control/src/q15_gate.rs",
    "crates/metroflow-control/tests/q15_c02_overflow.rs",
    "crates/metroflow-control/tests/q15_c03_restart_ledger.rs",
    "crates/metroflow-control/tests/q15_c07_frames_and_outputs.rs",
    "crates/metroflow-control/tests/q15_c09_reuse_falsify.rs",
];

fn att_file(active_pass: &BTreeMap<String, (u64, String)>, id: &str, file: &str) -> Result<String> {
    let (att, _) = active_pass
        .get(id)
        .ok_or_else(|| format!("missing active PASS for {id}"))?;
    Ok(format!("{Q}/{id}/{att}/{file}"))
}

fn required_attempt_files(active_pass: &BTreeMap<String, (u64, String)>) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for &id in PRE_FREEZE_NODES {
        if id != "C10" {
            out.push(att_file(active_pass, id, "report.md")?);
        }
    }
    for (id, files) in [
        ("B00", &["baseline.json"][..]),
        ("B01", &["red-api.json"][..]),
        ("B03", &["red-frame.json"][..]),
        ("C02", &["overflow.json"][..]),
        ("C03", &["restart.json"][..]),
        ("C04", &["oracle.tsv"][..]),
        ("C05", &["transition.json"][..]),
        ("C06", &["service.tsv", "drain.json"][..]),
        ("C07", &["frames.json", "trip_csv.json", "html.json"][..]),
        ("C08", &["policy.json", "switches.tsv"][..]),
        (
            "C09",
            &[
                "policy.json",
                "matrix.json",
                "loto.json",
                "combined.json",
                "live_audit.json",
                "audit.tsv",
            ][..],
        ),
        ("C10", &["profile.json", "zip_link.json", "audit.tsv"][..]),
    ] {
        for f in files {
            out.push(att_file(active_pass, id, f)?);
        }
    }
    Ok(out)
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn is_safe_evidence_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name != "report.md"
        && name != "audit.tsv"
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn is_forbidden_candidate_entry(name: &str) -> bool {
    FORBIDDEN_IN_CANDIDATE_EXACT.contains(&name)
        || FORBIDDEN_IN_CANDIDATE_PREFIXES
            .iter()
            .any(|p| name.starts_with(p))
        || (name.starts_with("results/q15_release/C10/") && name.ends_with("/report.md"))
}

fn is_canonical_rel_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

fn inventory_entries(root: &Path, path: &Path) -> Result<BTreeSet<String>> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q15 inventory line")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular/post-freeze entry forbidden in candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha) && is_canonical_rel_path(name) && found.insert(name.to_owned()),
            &format!("duplicate or invalid Q15 inventory entry: {name}"),
        )?;
        let full = root.join(name);
        let meta = fs::symlink_metadata(&full)
            .map_err(|e| format!("missing Q15 inventory file {name}: {e}"))?;
        require(
            !meta.file_type().is_symlink() && meta.is_file(),
            &format!("Q15 inventory entry must be a regular non-symlink file: {name}"),
        )?;
        require(
            file_sha(&full)? == sha,
            &format!("changed Q15 evidence SHA-256: {name}"),
        )?;
    }
    require(!found.is_empty(), "empty Q15 inventory")?;
    for &req in REQUIRED_STATIC_IN_CANDIDATE {
        require(
            found.contains(req),
            &format!("candidate.sha256 missing required entry: {req}"),
        )?;
    }
    Ok(found)
}

pub fn inventory(root: &Path, path: &Path) -> Result<usize> {
    Ok(inventory_entries(root, path)?.len())
}

fn contains_leaked_host_path(text: &str) -> bool {
    for prefix in [concat!("/", "home/"), concat!("/", "mnt/"), concat!("/", "Users/")] {
        let mut rest = text;
        while let Some(pos) = rest.find(prefix) {
            let after = &rest[pos + prefix.len()..];
            if after
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                return true;
            }
            rest = after;
        }
    }
    false
}

fn scan_host_paths_dir(dir: &Path, hits: &mut Vec<String>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let p = entry.path();
        let ft = entry.file_type().map_err(|e| format!("{}: {e}", p.display()))?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            scan_host_paths_dir(&p, hits)?;
        } else if ft.is_file() {
            let text = fs::read_to_string(&p)
                .map_err(|e| format!("non-UTF-8 or unreadable Q15 artifact {}: {e}", p.display()))?;
            if contains_leaked_host_path(&text) {
                hits.push(p.display().to_string());
            }
        }
    }
    Ok(())
}

fn scan_host_paths_file(p: &Path, hits: &mut Vec<String>) -> Result<()> {
    if p.is_file() {
        let text = fs::read_to_string(p)
            .map_err(|e| format!("non-UTF-8 or unreadable Q15 artifact {}: {e}", p.display()))?;
        if contains_leaked_host_path(&text) {
            hits.push(p.display().to_string());
        }
    }
    Ok(())
}

fn check_no_host_paths(root: &Path, active_pass: &BTreeMap<String, (u64, String)>) -> Result<()> {
    let mut hits = Vec::new();
    scan_host_paths_dir(&root.join(A), &mut hits)?;
    scan_host_paths_dir(&root.join("docs/qim/q15_release_20261221"), &mut hits)?;
    scan_host_paths_file(&root.join("docs/qim/PLAN.json"), &mut hits)?;
    scan_host_paths_file(&root.join(EVENTS_FILE), &mut hits)?;
    scan_host_paths_file(&root.join(RELEASE_NOTES_FILE), &mut hits)?;
    // Scan every active attempt directory (skipping superseded historical R09/1 and R09/2).
    for (id, (att, _)) in active_pass {
        if id == "R09" && (*att == 1 || *att == 2) {
            continue;
        }
        scan_host_paths_dir(&root.join(format!("{Q}/{id}/{att}")), &mut hits)?;
    }
    require(
        hits.is_empty(),
        &format!("host path leaked in Q15 artifact(s): {}", hits.join(", ")),
    )
}

#[allow(clippy::type_complexity)]
fn load_dag(
    root: &Path,
) -> Result<(
    Vec<String>,
    BTreeMap<String, Vec<String>>,
    BTreeMap<String, Vec<String>>,
)> {
    let text = fs::read_to_string(root.join(DAG_FILE)).map_err(|e| format!("read DAG.tsv: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty Q15 DAG.tsv")?;
    require(header == "id\tdeps\ttitle", "unexpected Q15 DAG.tsv header")?;
    let mut nodes = Vec::new();
    let mut node_set = BTreeSet::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3, &format!("bad Q15 DAG row: {line}"))?;
        let id = cols[0].to_owned();
        require(node_set.insert(id.clone()), &format!("duplicate Q15 DAG node: {id}"))?;
        nodes.push(id.clone());
        dependents.entry(id.clone()).or_default();
        let mut deps = Vec::new();
        let mut dep_seen = BTreeSet::new();
        if cols[1] != "-" {
            for d in cols[1].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                require(dep_seen.insert(d.to_owned()), &format!("duplicate DAG edge {d}->{id}"))?;
                deps.push(d.to_owned());
            }
        }
        deps_map.insert(id, deps);
    }
    // Check all deps exist and verify acyclicity via Kahn topological sort.
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    for id in &nodes {
        let ds = &deps_map[id];
        for d in ds {
            require(
                node_set.contains(d),
                &format!("unknown DAG dependency {d} referenced by {id}"),
            )?;
            dependents.entry(d.clone()).or_default().push(id.clone());
        }
        indeg.insert(id.clone(), ds.len());
    }
    let mut q: VecDeque<String> = indeg
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        if let Some(children) = dependents.get(&u) {
            for v in children {
                let d = indeg.get_mut(v).unwrap();
                *d -= 1;
                if *d == 0 {
                    q.push_back(v.clone());
                }
            }
        }
    }
    require(visited == nodes.len(), "cycle detected in Q15 DAG.tsv")?;
    Ok((nodes, deps_map, dependents))
}

fn load_required_issues(
    root: &Path,
    node_set: &BTreeSet<&str>,
) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let text =
        fs::read_to_string(root.join(ISSUES_FILE)).map_err(|e| format!("read ISSUES.tsv: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty ISSUES.tsv")?;
    require(
        header == "issue\tbaseline\ttheory\trepair\tintegration\tchallenge\tsignoff\treinstall",
        "unexpected ISSUES.tsv header",
    )?;
    let mut req: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut seen_issues = BTreeSet::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 8, &format!("bad ISSUES.tsv row: {line}"))?;
        let issue = cols[0].to_owned();
        require(
            !issue.is_empty() && seen_issues.insert(issue.clone()),
            &format!("duplicate or empty issue in ISSUES.tsv: {issue}"),
        )?;
        for &node in &cols[1..] {
            if node != "-" && !node.is_empty() {
                require(
                    node_set.contains(node),
                    &format!("unknown DAG node {node} referenced by ISSUES.tsv issue {issue}"),
                )?;
                req.entry(node.to_owned()).or_default().insert(issue.clone());
            }
        }
    }
    Ok(req)
}

fn verify_audit_tsv(
    root: &Path,
    id: &str,
    att: u64,
    report_txt: &str,
    expected: &BTreeSet<String>,
) -> Result<()> {
    let dir = root.join(format!("{Q}/{id}/{att}"));
    let audit_p = dir.join("audit.tsv");
    let meta = fs::symlink_metadata(&audit_p)
        .map_err(|e| format!("missing audit.tsv for {id}/{att}: {e}"))?;
    require(
        !meta.file_type().is_symlink() && meta.is_file(),
        &format!("audit.tsv for {id}/{att} must be a regular file"),
    )?;
    let text = fs::read_to_string(&audit_p)
        .map_err(|e| format!("read audit.tsv for {id}/{att}: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or_else(|| format!("empty audit.tsv for {id}/{att}"))?;
    require(
        header == "issue\tevidence\tsha256",
        &format!("bad audit.tsv header for {id}/{att}"),
    )?;
    let mut seen = BTreeSet::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3, &format!("bad audit.tsv row for {id}/{att}: {line}"))?;
        let (issue, evidence, sha) = (cols[0], cols[1], cols[2]);
        require(
            seen.insert(issue.to_owned()),
            &format!("duplicate issue {issue} in {id}/{att}/audit.tsv"),
        )?;
        require(
            is_safe_evidence_name(evidence),
            &format!("unsafe evidence filename {evidence:?} in {id}/{att}/audit.tsv"),
        )?;
        require(
            is_hex64(sha),
            &format!("invalid evidence sha256 in {id}/{att}/audit.tsv"),
        )?;
        let ev_p = dir.join(evidence);
        let ev_meta = fs::symlink_metadata(&ev_p)
            .map_err(|e| format!("missing evidence {evidence} for {id}/{att}: {e}"))?;
        require(
            !ev_meta.file_type().is_symlink() && ev_meta.is_file(),
            &format!("evidence {evidence} for {id}/{att} must be a regular file"),
        )?;
        require(
            file_sha(&ev_p)? == sha,
            &format!("evidence SHA-256 mismatch for {id}/{att}/{evidence}"),
        )?;
    }
    require(
        seen == *expected,
        &format!("audit.tsv issues mismatch for {id}/{att}: got {seen:?}, want {expected:?}"),
    )?;
    let audit_sha = file_sha(&audit_p)?;
    let marker = format!("Q15-AUDIT {audit_sha}");
    let audit_lines: Vec<&str> = report_txt
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("Q15-AUDIT "))
        .collect();
    require(
        audit_lines.len() == 1 && audit_lines[0] == marker,
        &format!("report.md must contain exactly one matching '{marker}' for {id}/{att}"),
    )?;
    Ok(())
}

fn replay_events(root: &Path) -> Result<BTreeMap<String, (u64, String)>> {
    let (nodes, deps_map, dependents) = load_dag(root)?;
    let node_set: BTreeSet<&str> = nodes.iter().map(String::as_str).collect();
    let req_issues = load_required_issues(root, &node_set)?;
    let ev_text =
        fs::read_to_string(root.join(EVENTS_FILE)).map_err(|e| format!("read events.tsv: {e}"))?;
    let mut next_attempt: BTreeMap<String, u64> = BTreeMap::new();
    let mut active_pass: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for raw in ev_text.lines().filter(|l| !l.trim().is_empty()) {
        let cols: Vec<&str> = raw.split('\t').collect();
        require(cols.len() == 4, &format!("malformed events.tsv row: {raw}"))?;
        let (id, att_s, state, sha) = (cols[0], cols[1], cols[2], cols[3]);
        require(node_set.contains(id), &format!("unknown DAG node in events.tsv: {id}"))?;
        let att: u64 = att_s
            .parse()
            .map_err(|_| format!("bad attempt number in events.tsv: {raw}"))?;
        let expected_att = next_attempt.get(id).copied().unwrap_or(1);
        require(
            att == expected_att,
            &format!("non-sequential attempt for {id}: got {att}, want {expected_att}"),
        )?;
        next_attempt.insert(id.to_owned(), att + 1);
        require(
            matches!(state, "PASS" | "FAIL" | "BLOCKED" | "REOPEN"),
            &format!("invalid state in events.tsv: {state}"),
        )?;
        require(is_hex64(sha), &format!("invalid report sha in events.tsv: {sha}"))?;
        let report_path = root.join(format!("{Q}/{id}/{att}/report.md"));
        let rmeta = fs::symlink_metadata(&report_path)
            .map_err(|e| format!("missing report {}: {e}", report_path.display()))?;
        require(
            !rmeta.file_type().is_symlink() && rmeta.is_file(),
            &format!("report must be regular non-symlink file: {id}/{att}"),
        )?;
        let report_txt = fs::read_to_string(&report_path)
            .map_err(|e| format!("read report {}: {e}", report_path.display()))?;
        let first_line = report_txt.lines().next().unwrap_or("");
        require(
            first_line == format!("# {id} {att} {state}"),
            &format!("report header mismatch for {id} {att}: got {first_line:?}"),
        )?;
        require(
            file_sha(&report_path)? == sha,
            &format!("report SHA mismatch for {id} {att}"),
        )?;
        if state == "PASS" {
            for dep in &deps_map[id] {
                require(
                    active_pass.contains_key(dep),
                    &format!("PASS for {id} {att} missing active parent PASS for {dep}"),
                )?;
            }
            if let Some(expected_iss) = req_issues.get(id) {
                verify_audit_tsv(root, id, att, &report_txt, expected_iss)?;
            }
            if active_pass.contains_key(id) {
                // Re-passing a parent invalidates any previously active descendants.
                let mut q = VecDeque::new();
                let mut seen = BTreeSet::new();
                if let Some(children) = dependents.get(id) {
                    for ch in children {
                        if seen.insert(ch.clone()) {
                            q.push_back(ch.clone());
                        }
                    }
                }
                while let Some(cur) = q.pop_front() {
                    active_pass.remove(&cur);
                    if let Some(children) = dependents.get(&cur) {
                        for ch in children {
                            if seen.insert(ch.clone()) {
                                q.push_back(ch.clone());
                            }
                        }
                    }
                }
            }
            active_pass.insert(id.to_owned(), (att, sha.to_owned()));
        } else {
            let mut q = VecDeque::new();
            let mut seen = BTreeSet::new();
            q.push_back(id.to_owned());
            seen.insert(id.to_owned());
            while let Some(cur) = q.pop_front() {
                active_pass.remove(&cur);
                if let Some(children) = dependents.get(&cur) {
                    for ch in children {
                        if seen.insert(ch.clone()) {
                            q.push_back(ch.clone());
                        }
                    }
                }
            }
        }
    }
    Ok(active_pass)
}

fn check_live_defects_and_audit_helpers() -> Result<()> {
    // D1: overflow_must_not_hide_a_finite_better_path
    let make_ex = |succ: Vec<Vec<u32>>, free: Vec<f64>, delay: Option<(u32, f64)>| -> ExPostGraph {
        let n = free.len();
        let mut bin_delays = vec![HashMap::new(); 1440];
        if let Some((c, d)) = delay {
            bin_delays[0].insert(c, d);
        }
        ExPostGraph {
            n_cells: n,
            n_turns: succ.iter().map(Vec::len).sum(),
            succ,
            car_free: free,
            v_car: 10.0,
            windows: vec![vec![]; n],
            bin_delays,
            n_windows: 0,
            n_delay_entries: usize::from(delay.is_some()),
        }
    };
    let d1g = make_ex(
        vec![vec![2, 3], vec![4], vec![1], vec![4], vec![]],
        vec![1.0, 1e308, 59.0, 1.5e308, 1.0],
        Some((1, 1e308)),
    );
    let d1cg = CertifiedTdspGraph::from_expost(&d1g)?;
    let d1r = d1cg
        .solve_batch(
            &[TripQuery { trip_id: 0, start: 0, target: 4, t0: 0.0 }],
            SimpleCell,
            SolveBudget::default(),
        )?
        .remove(0);
    require(
        d1r.status == SolveStatus::Exact
            && d1r.lower_s == 1e308
            && d1r.upper_s == 1e308
            && d1r.incumbent_path == [0, 2, 1, 4],
        "live D1 overflow check failed",
    )?;

    // D2: restart_must_bind_original_domain
    let d2g = make_ex(
        vec![vec![1], vec![2, 3], vec![1], vec![]],
        vec![1.0, 1.0, 57.0, 1.0],
        Some((3, 100.0)),
    );
    let d2cg = CertifiedTdspGraph::from_expost(&d2g)?;
    let q2 = TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 };
    let low = SolveBudget { max_expansions: 1, max_frontier: 50_000, max_time_ms: 0 };
    let full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };
    let row2 = d2cg.solve_batch(&[q2], SimpleCell, low)?.remove(0);
    let tok = TripRestart::capture(&d2cg, "q15-live".into(), q2, low, row2)?;
    let mut tok_val = serde_json::to_value(&tok).map_err(|e| e.to_string())?;
    tok_val["interrupted"]["domain"] = json!("Walk");
    let bad_tok: Result<TripRestart> =
        serde_json::from_value(tok_val).map_err(|e| e.to_string());
    if let Ok(bt) = bad_tok {
        require(
            bt.restart(&d2cg, "q15-live", full).is_err(),
            "live D2 domain mutation must fail restart",
        )?;
    }
    let ok_d2 = tok.restart(&d2cg, "q15-live", full)?;
    require(
        ok_d2.status == SolveStatus::Exact && ok_d2.lower_s == 103.0 && ok_d2.upper_s == 103.0,
        "live D2 valid restart failed",
    )?;

    // D3 & D4: unsorted turns & bad start without panic
    let d3g = make_ex(vec![vec![2, 1], vec![], vec![]], vec![1.0; 3], None);
    let d3cg = CertifiedTdspGraph::from_expost(&d3g)?;
    require(
        d3g.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell)? == 2.0
            && d3cg.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell)? == 2.0
            && d3g.replay_path(&[1, 2], 1, 2, 0.0, SimpleCell).is_err()
            && d3g.replay_path(&[99, 2], 99, 2, 0.0, SimpleCell).is_err()
            && d3cg.replay_path(&[99, 2], 99, 2, 0.0, Walk).is_err(),
        "live D3/D4 replay check failed",
    )?;

    // D5 & D6: frame_sha_must_exist & frame_display_totals_must_agree (96-frame contract)
    let mut sp = json!({
        "link_count": 2,
        "unobserved_digest_times_s": [],
        "frames": []
    });
    let mut day = json!({
        "series_per_minute": [],
        "state_digests": []
    });
    for i in 1..=96u64 {
        let t = 900.0 * i as f64;
        let sha_i = format!("{i:064x}");
        sp["frames"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "state_sha256": sha_i,
            "total_atoms": 2.0,
            "total_pending": 0.0,
            "nonempty_links": 1,
            "max_atoms": 2,
            "encoding": "dense",
            "rows": [[2.0, 0.0, 2.0, 0.0, 6.0], [0.0, 0.0, 0.0, 0.0, 5.0]]
        }));
        day["series_per_minute"].as_array_mut().unwrap().push(json!([t, 2.0, 0.0]));
        day["state_digests"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "sha256": sha_i,
            "cells": {"mass":[2.0,0.0],"pending":[0.0,0.0],"entered":[2.0,0.0],"exited":[0.0,0.0],"speed":[6.0,5.0]}
        }));
    }
    require(
        audit_frames_strict(&sp, &day, false, false).is_ok(),
        "live D5/D6 positive control failed",
    )?;
    day["state_digests"][95].as_object_mut().unwrap().remove("sha256");
    require(
        audit_frames_strict(&sp, &day, false, false).is_err(),
        "live D5 missing raw sha256 must fail",
    )?;
    day["state_digests"][95]["sha256"] = json!(format!("{:064x}", 96));
    sp["frames"][95]["max_atoms"] = json!(888);
    require(
        audit_frames_strict(&sp, &day, false, false).is_err(),
        "live D6 forged max_atoms must fail",
    )?;

    // CACHE-SET required artifact set helper check
    let req = required_artifact_set(false, false, false)?;
    require(
        req.contains("day.json"),
        "live CACHE-SET required set missing day.json",
    )?;
    Ok(())
}

fn check_raw_artifacts(
    root: &Path,
    active_pass: &BTreeMap<String, (u64, String)>,
) -> Result<()> {
    // B01
    let b01 = read_strict_json(&root.join(att_file(active_pass, "B01", "red-api.json")?))?;
    require(
        b01["profiles"]["debug"]["passed"].as_u64() == Some(1)
            && b01["profiles"]["debug"]["failed"].as_u64() == Some(6)
            && b01["profiles"]["release"]["passed"].as_u64() == Some(1)
            && b01["profiles"]["release"]["failed"].as_u64() == Some(6),
        "B01 red-api mismatch",
    )?;

    // C02
    let c02 = read_strict_json(&root.join(att_file(active_pass, "C02", "overflow.json")?))?;
    require(
        c02["b01_witness"]["status"] == "Exact"
            && c02["b01_witness"]["lower_s"].as_f64() == Some(1e308)
            && c02["b01_witness"]["upper_s"].as_f64() == Some(1e308),
        "C02 overflow witness mismatch",
    )?;

    // C03
    let c03 = read_strict_json(&root.join(att_file(active_pass, "C03", "restart.json")?))?;
    let act3 = &c03["active_demand_26400s"];
    require(
        act3["offered"].as_u64().unwrap_or(0) > 0
            && act3["completed"].as_u64().unwrap_or(0) > 0
            && act3["residual"].as_u64() == Some(0)
            && act3["cache_sum_999_rejected_rc"].as_i64().unwrap_or(0) != 0
            && act3["cache_set_missing_day_rejected_rc"].as_i64().unwrap_or(0) != 0
            && act3["restart_time_25500_26100_26400_all_sha_equal"] == true
            && act3["standalone_rust_ledger_ok_rc"].as_i64() == Some(0)
            && act3["standalone_rust_ledger_bad_residual_rc"].as_i64().unwrap_or(0) != 0
            && act3["standalone_rust_ledger_over_completed_rc"].as_i64().unwrap_or(0) != 0,
        "C03 active restart/ledger audit failed",
    )?;

    // C05
    let c05 = read_strict_json(&root.join(att_file(active_pass, "C05", "transition.json")?))?;
    require(
        c05["causal_verdict_r04"]["q14_single_event_26923_claim_retracted"] == true
            && c05["counterfactual_cycle_guard_causal_coarse"]["causal_40500_locked_cells"].as_u64() == Some(0),
        "C05 transition/retraction check failed",
    )?;

    // C06
    let svc_path = att_file(active_pass, "C06", "service.tsv")?;
    let svc_txt = fs::read_to_string(root.join(&svc_path))
        .map_err(|e| format!("read {svc_path}: {e}"))?;
    let mut slines = svc_txt.lines().filter(|l| !l.trim().is_empty());
    let hdr: Vec<&str> = slines.next().ok_or("empty C06 service.tsv")?.split('\t').collect();
    let col = |n: &str| -> Result<usize> {
        hdr.iter().position(|&h| h == n).ok_or_else(|| format!("missing C06 col {n}"))
    };
    let (ia, ig, il, io, itc, itr, its, icon, ifif, idr) = (
        col("arm")?,
        col("grid")?,
        col("locked_end")?,
        col("on_road_end")?,
        col("transit_completed")?,
        col("transit_requested")?,
        col("transit_stranded")?,
        col("cons_viol")?,
        col("fifo_viol")?,
        col("drain_on_road_end")?,
    );
    let mut seen_mixed = BTreeSet::new();
    let mut legacy_locked = 0usize;
    for l in slines {
        let c: Vec<&str> = l.split('\t').collect();
        require(c.len() == hdr.len(), &format!("malformed C06 service.tsv row: {l}"))?;
        if c[ia] == "mixed_closure" {
            seen_mixed.insert(c[ig].to_owned());
            require(
                c[il] == "0"
                    && c[io].parse::<u64>().unwrap_or(99) <= 6
                    && c[itc] == "30020"
                    && c[itr] == "30020"
                    && c[its] == "0"
                    && c[icon] == "0"
                    && c[ifif] == "0"
                    && c[idr] == "0",
                &format!("C06 mixed_closure gate failed for {}", c[ig]),
            )?;
        } else if c[ia] == "mixed_closure_legacy_off" && c[il].parse::<u64>().unwrap_or(0) > 0 {
            legacy_locked += 1;
        }
    }
    require(seen_mixed.len() == 2 && legacy_locked == 2, "C06 mixed_closure/legacy_off incomplete")?;

    // C07
    let c07f = read_strict_json(&root.join(att_file(active_pass, "C07", "frames.json")?))?;
    require(
        c07f["q14_review_debug"]["passed"].as_u64() == Some(7)
            && c07f["q14_review_debug"]["failed"].as_u64() == Some(0)
            && c07f["q14_review_release"]["passed"].as_u64() == Some(7)
            && c07f["q14_review_release"]["failed"].as_u64() == Some(0),
        "C07 q14_review 7/7 check failed",
    )?;

    // C08
    let c08 = read_strict_json(&root.join(att_file(active_pass, "C08", "policy.json")?))?;
    require(
        c08["thread_parity_1t_vs_8t"]["pass"] == true
            && c08["promotion_gate"]["candidate_promoted_to_default"] == false
            && c08["c06_default_feeder_2160_regression_check"]["exact_match"] == true,
        "C08 policy/regression check failed",
    )?;

    // C09
    let comb = read_strict_json(&root.join(att_file(active_pass, "C09", "combined.json")?))?;
    for view in ["combined_dyadic_causal_dedicated", "default_product"] {
        let pa = &comb["spatial_replay_and_python_frontend_audit"][view]["python_stdlib_audit"];
        require(
            pa["frames_observed"].as_u64() == Some(96)
                && pa["unobserved_digest_times_s"].as_array().is_some_and(Vec::is_empty)
                && pa["audit_language"] == "rust"
                && pa["checked_frames"]["first_900s"]["raw_ledger_mismatches"].as_u64() == Some(0)
                && pa["checked_frames"]["last_86400s"]["raw_ledger_mismatches"].as_u64() == Some(0),
            &format!("C09 combined 96-frame audit failed for {view}"),
        )?;
    }
    let cd = &comb["product_mode_matrix_feeder_2160_100k_86400s"]["combined_dyadic_causal_dedicated"];
    require(
        cd["threads_1_vs_8_parity"]["bit_identical"] == true
            && cd["restart_43200s_parity"]["bit_identical"] == true
            && cd["run_1t"]["conservation"]["bus_completed"].as_u64() == Some(30_020)
            && cd["run_1t"]["conservation"]["bus_stranded"].as_u64() == Some(0)
            && comb["accessibility_development_next_demand_luti_coupling"]["luti_summary"]["status"] == "APPLIED",
        "C09 combined determinism/service/LUTI check failed",
    )?;

    let mat = read_strict_json(&root.join(att_file(active_pass, "C09", "matrix.json")?))?;
    for city in ["river_weekday_s17", "coastal_weekend_s41", "valley_weekday_s7"] {
        let c = &mat["three_city_original_contract"][city];
        require(
            c["repeats_3_fresh_independent"] == true
                && c["repeats_3_bit_identical"] == true
                && c["restart_28800_to_86400_bit_identical"] == true
                && c["max_repeat_wall_s"].as_f64().is_some_and(|w| w <= 7200.0)
                && c["max_repeat_peak_rss_bytes"].as_u64().is_some_and(|r| r <= 8 * 1024 * 1024 * 1024),
            &format!("C09 3-city check failed for {city}"),
        )?;
    }
    require(
        mat["cfl_4city_4grid_15pairs"]["passed_pairs"].as_u64() == Some(15)
            && mat["routing_3grid_125_0625_03125"]["all_locked_end_zero"] == true
            && mat["service_2x2_factorial_125_0625"]["legacy_off_negative_control_locked"] == true
            && mat["service_2x2_factorial_125_0625"]["dedicated_closure_restart_43200_bit_identical"] == true
            && mat["service_2x2_factorial_125_0625"]["mixed_closure_restart_43200_bit_identical"] == true,
        "C09 matrix check failed",
    )?;

    let pol = read_strict_json(&root.join(att_file(active_pass, "C09", "policy.json")?))?;
    let uon = &pol["fresh_q10_c04_engine_evaluation"]["arms"]["uncontrolled_q08_enroute_on"];
    require(
        uon["locked_end"].as_u64() == Some(0)
            && uon["outward_28613"]["mean_regret_ub_s"].as_f64().is_some_and(f64::is_finite),
        "C09 policy check failed",
    )?;

    let loto = read_strict_json(&root.join(att_file(active_pass, "C09", "loto.json")?))?;
    require(
        loto["sweep_50_prod"]["gate_pass"] == true
            && loto["loto_109x2_town_clustered"]["gate_pass"] == true
            && loto["leakage_injection_audit"]["strict_sensitivity_detected"] == true
            && loto["flagship_24h_prod_city"]["gate_pass"] == true,
        "C09 loto check failed",
    )?;

    let live = read_strict_json(&root.join(att_file(active_pass, "C09", "live_audit.json")?))?;
    let la = &live["items"]["active_26400s"];
    require(
        la["vehicles"]["vehicles_offered"].as_u64().unwrap_or(0) > 0
            && la["vehicles"]["vehicles_completed"].as_u64().unwrap_or(0) > 0
            && la["vehicles"]["vehicle_conservation_residual"].as_u64() == Some(0)
            && la["cache_sum_ok"] == true
            && la["cache_set_ok"] == true
            && la["restart_time_ok"] == true
            && la["trip_csv_hit_parity_ok"] == true
            && la["rust_ledger_cli_parity"] == true
            && live["html"]["hit_reused"] == true
            && live["html"]["missing_city_rejected_rc"].as_i64().unwrap_or(0) != 0,
        "C09 live_audit check failed",
    )?;

    // C10: ABBAAB+6P profile & ZIP-LINK
    let prof = read_strict_json(&root.join(att_file(active_pass, "C10", "profile.json")?))?;
    let lanes = prof["lanes"].as_object().ok_or("C10 profile.json missing lanes")?;
    let want_slots = ["0A", "1B", "2B", "3A", "4A", "5B", "6P"];
    let rss_lim = 4u64 * 1024 * 1024 * 1024;
    for lane_name in ["coarse", "fine"] {
        let lane = lanes.get(lane_name).ok_or_else(|| format!("C10 profile missing {lane_name}"))?;
        let runs = lane["runs"].as_array().ok_or("C10 profile missing runs")?;
        require(runs.len() == 7, &format!("C10 profile {lane_name} expected 7 runs"))?;
        let mut ref_a_states: Option<&Value> = None;
        let mut ref_b_states: Option<&Value> = None;
        for (r, want_slot) in runs.iter().zip(want_slots.iter()) {
            require(r["slot"].as_str() == Some(*want_slot), "C10 profile slot mismatch")?;
            let idle = r["idle_fraction"].as_f64().unwrap_or(0.0);
            require(idle >= 0.75, &format!("C10 profile {lane_name} {want_slot} idle {idle} < 0.75"))?;
            let states = &r["states"];
            require(states.as_array().is_some_and(|a| a.len() == 4), "C10 profile states len != 4")?;
            if want_slot.ends_with('A') {
                if let Some(ra) = ref_a_states {
                    require(states == ra, &format!("C10 profile {lane_name} {want_slot} A-group state diverged"))?;
                } else {
                    ref_a_states = Some(states);
                }
            } else if want_slot.ends_with('B') {
                if let Some(rb) = ref_b_states {
                    require(states == rb, &format!("C10 profile {lane_name} {want_slot} B-group state diverged"))?;
                } else {
                    ref_b_states = Some(states);
                }
                if let Some(ra) = ref_a_states {
                    require(states == ra, &format!("C10 profile {lane_name} {want_slot} B != A state digest"))?;
                }
            } else if *want_slot == "6P" {
                require(
                    r["locked_end"].as_u64() == Some(0) && r["on_road_end"].as_u64() == Some(0),
                    &format!("C10 profile {lane_name} 6P did not finish clean"),
                )?;
            }
            if !want_slot.ends_with('A') {
                let wall = r["wall_s"].as_f64().unwrap_or(f64::INFINITY);
                let rss = r["peak_rss_bytes"].as_u64().unwrap_or(u64::MAX);
                require(
                    wall < 600.0 && rss < rss_lim,
                    &format!("C10 profile {lane_name} {want_slot} budget exceeded: wall={wall} rss={rss}"),
                )?;
            }
        }
        require(
            ref_a_states.is_some() && ref_a_states == ref_b_states,
            &format!("C10 profile {lane_name} A != B state digest"),
        )?;
    }
    require(
        prof.get("fresh_vs_cache_hit_verification_s").is_some(),
        "C10 profile missing fresh_vs_cache_hit_verification_s",
    )?;

    let zl = read_strict_json(&root.join(att_file(active_pass, "C10", "zip_link.json")?))?;
    for k in ["baseline_v1_5_3", "candidate_tree"] {
        let z = &zl[k];
        require(
            z["symlink_count"].as_u64().unwrap_or(0) >= 6
                && z["unzip_restore_verified"] == true
                && z["extra_paths"].as_u64() == Some(0)
                && z["missing_paths"].as_u64() == Some(0)
                && z["mismatches"].as_u64() == Some(0)
                && z["world_writable_regular_files"].as_u64() == Some(0),
            &format!("C10 zip_link check failed for {k}"),
        )?;
    }
    Ok(())
}

fn check_approval_reports(
    root: &Path,
    active_pass: &BTreeMap<String, (u64, String)>,
) -> Result<()> {
    let ap = read_strict_json(&root.join(APPROVAL_FILE))?;
    let active_map = ap["active_attempts"]
        .as_object()
        .ok_or("approval.json missing active_attempts")?;
    for &id in APPROVAL_NODES {
        let (att, sha) = active_pass
            .get(id)
            .ok_or_else(|| format!("approval requires active PASS for {id}"))?;
        let entry = active_map
            .get(id)
            .ok_or_else(|| format!("approval.json missing active_attempts.{id}"))?;
        require(
            entry["attempt"].as_u64() == Some(*att)
                && entry["report_sha256"].as_str() == Some(sha.as_str()),
            &format!("approval.json stale or mismatched active attempt for {id}"),
        )?;
    }
    require(
        active_pass.contains_key("V03"),
        "approved release requires active V03 PASS",
    )?;
    require(
        ap["rollback_version"] == "1.5.3",
        "approval.json must specify rollback_version 1.5.3",
    )?;
    Ok(())
}

pub fn validate_plan(root: &Path, p: &Value, require_approved: bool) -> Result<()> {
    require(
        read_strict_json(&root.join(crate::qim_plan::AUTHORITY))? == *p,
        "PLAN differs from strict JSON",
    )?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS_SHA,
        "missing or altered PLAN_1_5_3 baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.4");
    expected["q15_prior_plan"] = json!(PRIOR);
    expected["q15_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q15_evidence") {
        expected["q15_evidence"] = ev.clone();
        expected["q15_evidence_sha256"] = p
            .get("q15_evidence_sha256")
            .cloned()
            .ok_or("missing q15_evidence_sha256")?;
    }
    if accepted {
        let ap_path = root.join(APPROVAL_FILE);
        let approval_sha = file_sha(&ap_path)?;
        expected["q15_approval_sha256"] = json!(approval_sha);
        let approval = read_strict_json(&ap_path)?;
        let pin = p["q15_evidence_sha256"]
            .as_str()
            .ok_or("approved v1.5.4 requires q15_evidence_sha256")?;
        require(
            approval["version"] == "1.5.4"
                && approval["candidate"] == pin
                && approval["status"] == "APPROVED",
            "invalid Q15 approval record",
        )?;
    }
    require(expected == *p, "v1.5.4 PLAN diverged from retained PLAN_1_5_3")?;
    if require_approved && !accepted {
        return Err("Q15 release requires V03 approval (approval missing)".into());
    }
    q14_gate::validate_retained(root)?;
    Ok(())
}

pub fn validate(root: &Path, p: &Value, require_approved: bool) -> Result<usize> {
    validate_plan(root, p, require_approved)?;
    let cand_path = root.join(CANDIDATE_FILE);
    let pin = p["q15_evidence_sha256"]
        .as_str()
        .ok_or("missing docs/qim/PLAN.json q15_evidence_sha256")?;
    require(
        p["q15_evidence"] == CANDIDATE_FILE && file_sha(&cand_path)? == pin,
        "wrong Q15 candidate pin",
    )?;
    let found = inventory_entries(root, &cand_path)?;
    let active_pass = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS for pre-freeze node {id}"),
        )?;
    }
    for req in required_attempt_files(&active_pass)? {
        require(
            found.contains(&req),
            &format!("candidate.sha256 missing required active-attempt entry: {req}"),
        )?;
    }
    for name in &found {
        if let Some(rest) = name.strip_prefix(&format!("{Q}/")) {
            let mut parts = rest.split('/');
            if let (Some(id), Some(att_s)) = (parts.next(), parts.next()) {
                if PRE_FREEZE_NODES.contains(&id) {
                    let want_att = active_pass.get(id).map(|x| x.0);
                    require(
                        att_s.parse::<u64>().ok() == want_att,
                        &format!("candidate.sha256 contains stale non-active attempt entry: {name}"),
                    )?;
                }
            }
        }
    }
    check_no_host_paths(root, &active_pass)?;
    check_live_defects_and_audit_helpers()?;
    check_raw_artifacts(root, &active_pass)?;
    if require_approved {
        check_approval_reports(root, &active_pass)?;
    }
    Ok(found.len())
}

pub fn validate_evidence_files(root: &Path) -> Result<()> {
    let active_pass = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS in retained Q15 events.tsv for {id}"),
        )?;
    }
    check_no_host_paths(root, &active_pass)?;
    check_live_defects_and_audit_helpers()?;
    check_raw_artifacts(root, &active_pass)?;
    Ok(())
}

/// Exact v1.5.4 source files intentionally superseded by v1.5.5 (Q16).
pub const SUPERSEDED_Q15_SOURCES: &[&str] = &[
    "crates/metroflow-control/src/bin/metroflow-archive-port.rs",
    "crates/metroflow-control/src/bin/metroflow-q08-validate-design.rs",
    "crates/metroflow-control/src/bin/metroflow-q10-product-integration.rs",
    "crates/metroflow-control/src/bin/metroflow-release-audit.rs",
    "crates/metroflow-control/src/bin/metroflow-validate-proof-shape.rs",
    "crates/metroflow-control/src/lib.rs",
    "crates/metroflow-control/src/main.rs",
    "crates/metroflow-control/src/q10_tdsp.rs",
    "crates/metroflow-control/src/q10_theory.rs",
    "crates/metroflow-control/src/q15_gate.rs",
    "crates/metroflow-control/src/qim_exec_replay.rs",
    "crates/metroflow-control/src/qim_frame_audit.rs",
    "crates/metroflow-control/src/qim_grid_run.rs",
    "crates/metroflow-control/src/qim_plan.rs",
    "crates/metroflow-control/tests/cli.rs",
    "crates/metroflow-control/tests/q08_archive_port.rs",
    "crates/metroflow-control/tests/q08_convergence_dag.rs",
    "crates/metroflow-control/tests/q15_c03_restart_ledger.rs",
    "crates/metroflow-control/tests/q15_c07_frames_and_outputs.rs",
    "crates/metroflow-control/tests/q15_c09_reuse_falsify.rs",
    "crates/metroflow-control/tests/q15_gate.rs",
    "crates/metroflow-rust/src/bin/metroflow-qim-run.rs",
    "crates/metroflow-rust/src/lib.rs",
    "crates/metroflow-rust/src/v1_engine.rs",
    "crates/metroflow-rust/src/v1_qim_engine.rs",
    "crates/metroflow-rust/src/v1_qim_road.rs",
];

pub const RETAINED_Q15_CANDIDATE_SHA: &str =
    "8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5";

/// Validates the frozen historical Q15 (v1.5.4) chain retained under v1.5.5.
pub fn validate_retained(root: &Path) -> Result<usize> {
    let plan_154 = root.join(crate::q16_gate::PRIOR);
    require(
        file_sha(&plan_154)? == crate::q16_gate::PREVIOUS_SHA,
        "missing or altered retained PLAN_1_5_4",
    )?;
    let cand_path = root.join(CANDIDATE_FILE);
    require(
        file_sha(&cand_path)? == RETAINED_Q15_CANDIDATE_SHA,
        "missing or altered retained Q15 candidate.sha256",
    )?;
    let ap_path = root.join(APPROVAL_FILE);
    let approval = read_strict_json(&ap_path)?;
    require(
        approval["version"] == "1.5.4"
            && approval["candidate"] == RETAINED_Q15_CANDIDATE_SHA
            && approval["status"] == "APPROVED",
        "invalid retained Q15 approval.json",
    )?;
    let s = fs::read_to_string(&cand_path).map_err(|e| format!("{}: {e}", cand_path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q15 inventory")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular entry in retained Q15 candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha)
                && !name.is_empty()
                && !name.starts_with('/')
                && !name.contains("..")
                && found.insert(name),
            &format!("malformed retained Q15 evidence {name}"),
        )?;
        if SUPERSEDED_Q15_SOURCES.contains(&name) {
            require(
                root.join(name).is_file(),
                &format!("missing superseded Q15 source {name}"),
            )?;
            continue;
        }
        require(
            file_sha(&root.join(name))? == sha,
            &format!("changed retained Q15 evidence {name}"),
        )?;
    }
    validate_evidence_files(root)?;
    q14_gate::validate_retained(root)?;
    Ok(found.len())
}
