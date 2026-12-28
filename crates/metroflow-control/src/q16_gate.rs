//! Q16 (v1.5.5) raw-reaggregating release gate.
//!
//! Preserves v1.5.4 (`artifacts/q16_release/PLAN_1_5_4.json`) and Q15/Q14/Q13 retained
//! chains verbatim while keeping candidate verification strictly separate from
//! `--require-approved` production approval (`V03`). Re-aggregates raw evidence across
//! `B00`–`C10`, verifies `DAG.tsv` / `ISSUES.tsv` / `audit.tsv` / `Q16-PARENTS` /
//! `Q16-AUDIT` bindings and strict duplicate-key-free evidence JSON schemas, runs live
//! checks for Q14/Q15 defects plus `A01`–`A08`, independently re-verifies dual-grid `J01`
//! causal bundles (`C07`/`C08`), enforces host-path hygiene, and enforces non-circular
//! `artifacts/q16_release/candidate.sha256`.
use crate::{
    file_sha, parse_json_strict_bytes, parse_json_strict_str,
    q10_gate::read_strict_json,
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery, TripRestart, WireBound},
    q10_theory::{
        ExPostGraph,
        PathDomain::{SimpleCell, Walk},
    },
    q15_gate, q16_causal, q16_perf,
    qim_exec_replay::{
        required_artifact_set, required_spec_sidecars, validate_day_receipt,
        validate_trip_table_csv,
    },
    qim_frame_audit::audit_frames_strict,
    require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fs,
    path::Path,
};

pub const A: &str = "artifacts/q16_release";
pub const Q: &str = "results/q16_release";
pub const PRIOR: &str = "artifacts/q16_release/PLAN_1_5_4.json";
pub const PREVIOUS_SHA: &str =
    "a2e37db2cba753c408517027639b0e2511ea6691a5ee5b67d8681928f3cf685c";
pub const CANDIDATE_FILE: &str = "artifacts/q16_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q16_release/approval.json";
pub const DAG_FILE: &str = "docs/qim/q16_release_20261227/DAG.tsv";
pub const ISSUES_FILE: &str = "docs/qim/q16_release_20261227/ISSUES.tsv";
pub const EVENTS_FILE: &str = "results/q16_release/events.tsv";
pub const RELEASE_NOTES_FILE: &str = "docs/qim/RELEASE_NOTES_v1.5.5_KO.md";

const FORBIDDEN_IN_CANDIDATE_EXACT: &[&str] = &[
    "artifacts/q16_release/candidate.sha256",
    "artifacts/q16_release/approval.json",
    "docs/qim/PLAN.json",
    "docs/qim/RESEARCH_SSOT_KO.md",
    "docs/qim/RELEASE_NOTES_v1.5.5_KO.md",
    "results/q16_release/events.tsv",
];
const FORBIDDEN_IN_CANDIDATE_PREFIXES: &[&str] = &[
    "results/q16_release/V01/",
    "results/q16_release/V02/",
    "results/q16_release/V03/",
    "results/q16_release/P01/",
    "results/q16_release/P02/",
    "results/q16_release/P03/",
];

const PRE_FREEZE_NODES: &[&str] = &[
    "B00", "B01", "B02", "B03", "R01", "R02", "R03", "R04", "R05", "R06", "R07", "R08", "R09",
    "R10", "C01", "C02", "C03", "C04", "C05", "C06", "C07", "C08", "C09", "C10",
];
const APPROVAL_NODES: &[&str] = &["C10", "V01", "V02"];
const REQUIRED_JSON_FIELDS: &[&str] = &[
    "schema", "node", "attempt", "issue", "scope", "source", "parents", "inputs", "method",
    "expected", "observed", "verdict", "artifacts",
];

const REQUIRED_STATIC_IN_CANDIDATE: &[&str] = &[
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
];

fn att_file(active_pass: &BTreeMap<String, (u64, String)>, id: &str, file: &str) -> Result<String> {
    let (att, _) = active_pass
        .get(id)
        .ok_or_else(|| format!("missing active PASS for {id}"))?;
    Ok(format!("{Q}/{id}/{att}/{file}"))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn is_canonical_rel_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

fn is_forbidden_candidate_entry(name: &str) -> bool {
    if FORBIDDEN_IN_CANDIDATE_EXACT.contains(&name)
        || FORBIDDEN_IN_CANDIDATE_PREFIXES
            .iter()
            .any(|p| name.starts_with(p))
    {
        return true;
    }
    if let Some(rest) = name.strip_prefix("results/q16_release/C10/") {
        if let Some((_, file)) = rest.split_once('/') {
            if file == "report.md"
                || file == "audit.tsv"
                || file == "NODE.json"
                || file == "J01.json"
                || (file.len() == 8
                    && file.starts_with('A')
                    && file.ends_with(".json")
                    && file.as_bytes()[1].is_ascii_digit()
                    && file.as_bytes()[2].is_ascii_digit())
            {
                return true;
            }
        }
    }
    false
}

fn required_attempt_files(
    active_pass: &BTreeMap<String, (u64, String)>,
    req_issues: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for &id in PRE_FREEZE_NODES {
        if id != "C10" {
            out.push(att_file(active_pass, id, "report.md")?);
            out.push(att_file(active_pass, id, "audit.tsv")?);
            for key in req_issues.get(id).ok_or_else(|| format!("missing issue set for {id}"))? {
                out.push(att_file(active_pass, id, &format!("{key}.json"))?);
            }
        }
    }
    for (id, files) in [
        ("B00", &["baseline.json", "restore.tsv"][..]),
        ("B01", &["graph_baseline.tsv", "restart_baseline.json"][..]),
        ("B02", &["historical_seals.tsv", "io_baseline.tsv", "timing_inventory.json"][..]),
        ("B03", &["missing_edges.tsv", "traffic_baseline.json"][..]),
        ("C01", &["graph_cost.json", "graph_tests.tsv"][..]),
        ("C02", &["restart_matrix.tsv", "tiny_paths.json"][..]),
        ("C03", &["census.json", "ledger_matrix.tsv"][..]),
        ("C04", &["reuse_matrix.tsv", "prior_8.tsv", "csv_check.json"][..]),
        ("C05", &["frames.tsv", "html_states.json", "browser.tsv"][..]),
        ("C06", &["profile_inputs.tsv", "profile_parity.json", "python_boundary.tsv"][..]),
        (
            "C07",
            &[
                "coarse_domain.json",
                "coarse_edges.tsv",
                "coarse_prefix.json",
                "fine_domain.json",
                "fine_edges.tsv",
                "fine_prefix.json",
            ][..],
        ),
        (
            "C08",
            &[
                "coarse_branches.tsv",
                "coarse_minimum.json",
                "coarse_verification.tsv",
                "fine_branches.tsv",
                "fine_minimum.json",
                "fine_verification.tsv",
            ][..],
        ),
        (
            "C09",
            &[
                "rc_inputs.json",
                "city_matrix.json",
                "service.tsv",
                "policy.tsv",
                "integrated.json",
            ][..],
        ),
        ("C10", &["profile.json", "package_tree.tsv"][..]),
    ] {
        for f in files {
            out.push(att_file(active_pass, id, f)?);
        }
    }
    Ok(out)
}

fn inventory_entries(root: &Path, path: &Path) -> Result<BTreeSet<String>> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q16 inventory line")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular/post-freeze entry forbidden in candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha) && is_canonical_rel_path(name) && found.insert(name.to_owned()),
            &format!("duplicate or invalid Q16 inventory entry: {name}"),
        )?;
        let full = root.join(name);
        let meta = fs::symlink_metadata(&full)
            .map_err(|e| format!("missing Q16 inventory file {name}: {e}"))?;
        require(
            !meta.file_type().is_symlink() && meta.is_file(),
            &format!("Q16 inventory entry must be a regular non-symlink file: {name}"),
        )?;
        require(
            file_sha(&full)? == sha,
            &format!("changed Q16 evidence SHA-256: {name}"),
        )?;
    }
    require(!found.is_empty(), "empty Q16 inventory")?;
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
    for prefix in [
        concat!("/", "home/"),
        concat!("/", "mnt/"),
        concat!("/", "media/"),
        concat!("/", "Users/"),
    ] {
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
                .map_err(|e| format!("non-UTF-8 or unreadable Q16 artifact {}: {e}", p.display()))?;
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
            .map_err(|e| format!("non-UTF-8 or unreadable Q16 artifact {}: {e}", p.display()))?;
        if contains_leaked_host_path(&text) {
            hits.push(p.display().to_string());
        }
    }
    Ok(())
}

fn check_no_host_paths(root: &Path, active_pass: &BTreeMap<String, (u64, String)>) -> Result<()> {
    let mut hits = Vec::new();
    scan_host_paths_dir(&root.join(A), &mut hits)?;
    scan_host_paths_dir(&root.join("docs/qim/q16_release_20261227"), &mut hits)?;
    scan_host_paths_file(&root.join("docs/qim/PLAN.json"), &mut hits)?;
    scan_host_paths_file(&root.join(EVENTS_FILE), &mut hits)?;
    scan_host_paths_file(&root.join(RELEASE_NOTES_FILE), &mut hits)?;
    for (id, (att, _)) in active_pass {
        scan_host_paths_dir(&root.join(format!("{Q}/{id}/{att}")), &mut hits)?;
    }
    require(
        hits.is_empty(),
        &format!("host path leaked in Q16 artifact(s): {}", hits.join(", ")),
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
    let header = lines.next().ok_or("empty Q16 DAG.tsv")?;
    require(header == "id\tdeps\ttitle", "unexpected Q16 DAG.tsv header")?;
    let mut nodes = Vec::new();
    let mut node_set = BTreeSet::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3 && !cols[2].is_empty(), &format!("bad Q16 DAG row: {line}"))?;
        let id = cols[0].to_owned();
        require(node_set.insert(id.clone()), &format!("duplicate Q16 DAG node: {id}"))?;
        nodes.push(id.clone());
        dependents.entry(id.clone()).or_default();
        let mut deps = Vec::new();
        let mut dep_seen = BTreeSet::new();
        if cols[1] != "-" {
            for d in cols[1].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                require(dep_seen.insert(d.to_owned()), &format!("duplicate Q16 DAG edge {d}->{id}"))?;
                deps.push(d.to_owned());
            }
        }
        deps_map.insert(id, deps);
    }
    require(nodes.len() == 30, &format!("expected 30 Q16 DAG nodes, got {}", nodes.len()))?;
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    for id in &nodes {
        let ds = &deps_map[id];
        for d in ds {
            require(
                node_set.contains(d),
                &format!("unknown Q16 DAG dependency {d} referenced by {id}"),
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
    require(visited == nodes.len(), "cycle detected in Q16 DAG.tsv")?;
    Ok((nodes, deps_map, dependents))
}

fn load_required_issues(
    root: &Path,
    nodes: &[String],
    node_set: &BTreeSet<&str>,
) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let text = fs::read_to_string(root.join(ISSUES_FILE)).map_err(|e| format!("read ISSUES.tsv: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty Q16 ISSUES.tsv")?;
    require(header == "issue\tname\troute", "unexpected Q16 ISSUES.tsv header")?;
    let mut req: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for n in nodes {
        req.entry(n.clone()).or_default().insert("NODE".to_owned());
    }
    let mut seen_issues = BTreeSet::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3 && !cols[0].is_empty() && !cols[1].is_empty(), &format!("bad Q16 ISSUES.tsv row: {line}"))?;
        let issue = cols[0].to_owned();
        require(seen_issues.insert(issue.clone()), &format!("duplicate Q16 issue: {issue}"))?;
        let mut route_seen = BTreeSet::new();
        for node in cols[2].split_whitespace() {
            require(
                node_set.contains(node) && route_seen.insert(node),
                &format!("bad or duplicate node {node} in Q16 ISSUES.tsv route for {issue}"),
            )?;
            req.entry(node.to_owned()).or_default().insert(issue.clone());
        }
        require(!route_seen.is_empty(), &format!("empty route for Q16 issue {issue}"))?;
    }
    require(seen_issues.len() == 9, &format!("expected 9 Q16 issues, got {}", seen_issues.len()))?;
    Ok(req)
}

fn single_marker<'a>(report_txt: &'a str, prefix: &str, ctx: &str) -> Result<&'a str> {
    let hits: Vec<&str> = report_txt
        .lines()
        .filter_map(|l| l.strip_prefix(prefix))
        .collect();
    require(
        hits.len() == 1,
        &format!("report.md must contain exactly one '{prefix}' line for {ctx}"),
    )?;
    Ok(hits[0])
}

fn verify_audit_tsv_and_jsons(
    root: &Path,
    id: &str,
    att: u64,
    report_txt: &str,
    parents_str: &str,
    expected: &BTreeSet<String>,
) -> Result<()> {
    let ctx = format!("{id}/{att}");
    let got_parents = single_marker(report_txt, "Q16-PARENTS ", &ctx)?;
    require(
        got_parents == parents_str,
        &format!("Q16-PARENTS mismatch for {ctx}: got {got_parents:?}, want {parents_str:?}"),
    )?;
    let dir = root.join(format!("{Q}/{id}/{att}"));
    let audit_p = dir.join("audit.tsv");
    let meta = fs::symlink_metadata(&audit_p)
        .map_err(|e| format!("missing audit.tsv for {ctx}: {e}"))?;
    require(
        !meta.file_type().is_symlink() && meta.is_file(),
        &format!("audit.tsv for {ctx} must be a regular non-symlink file"),
    )?;
    let audit_sha = file_sha(&audit_p)?;
    let got_audit = single_marker(report_txt, "Q16-AUDIT ", &ctx)?;
    require(
        got_audit == audit_sha,
        &format!("Q16-AUDIT mismatch for {ctx}: got {got_audit:?}, want {audit_sha:?}"),
    )?;
    let text = fs::read_to_string(&audit_p).map_err(|e| format!("read audit.tsv for {ctx}: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or_else(|| format!("empty audit.tsv for {ctx}"))?;
    require(header == "issue\tevidence\tsha256", &format!("bad audit.tsv header for {ctx}"))?;
    let mut seen = BTreeSet::new();
    let mut seen_hashes = BTreeSet::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3, &format!("bad audit.tsv row for {ctx}: {line}"))?;
        let (issue, evidence, sha) = (cols[0], cols[1], cols[2]);
        require(seen.insert(issue.to_owned()), &format!("duplicate issue {issue} in {ctx}/audit.tsv"))?;
        require(
            evidence == format!("{issue}.json"),
            &format!("unexpected evidence filename {evidence:?} for issue {issue} in {ctx}/audit.tsv"),
        )?;
        require(is_hex64(sha), &format!("invalid evidence sha256 in {ctx}/audit.tsv"))?;
        require(
            seen_hashes.insert(sha.to_owned()),
            &format!("duplicate evidence SHA-256 across issues in {ctx}/audit.tsv"),
        )?;
        let ev_p = dir.join(evidence);
        let ev_meta = fs::symlink_metadata(&ev_p)
            .map_err(|e| format!("missing evidence {evidence} for {ctx}: {e}"))?;
        require(
            !ev_meta.file_type().is_symlink() && ev_meta.is_file(),
            &format!("evidence {evidence} for {ctx} must be a regular non-symlink file"),
        )?;
        require(file_sha(&ev_p)? == sha, &format!("evidence SHA-256 mismatch for {ctx}/{evidence}"))?;
        let doc = read_strict_json(&ev_p)
            .map_err(|e| format!("strict JSON error in {ctx}/{evidence}: {e}"))?;
        let obj = doc.as_object().ok_or_else(|| format!("{ctx}/{evidence} must be a JSON object"))?;
        for &fld in REQUIRED_JSON_FIELDS {
            require(obj.contains_key(fld), &format!("{ctx}/{evidence} missing required field {fld}"))?;
        }
        let verdict_ok = doc["verdict"].as_str() == Some("PASS")
            || (matches!(id, "B01" | "B02" | "B03")
                && issue != "NODE"
                && doc["verdict"].as_str() == Some("REPRODUCED"));
        require(
            doc["node"].as_str() == Some(id)
                && doc["attempt"].as_u64() == Some(att)
                && doc["issue"].as_str() == Some(issue)
                && verdict_ok,
            &format!("{ctx}/{evidence} metadata mismatch"),
        )?;
        require(
            doc["parents"].as_str() == Some(parents_str),
            &format!("{ctx}/{evidence} parents field mismatch"),
        )?;
    }
    require(
        seen == *expected,
        &format!("audit.tsv issues mismatch for {ctx}: got {seen:?}, want {expected:?}"),
    )?;
    Ok(())
}

#[allow(clippy::type_complexity)]
fn replay_events(
    root: &Path,
) -> Result<(BTreeMap<String, (u64, String)>, BTreeMap<String, BTreeSet<String>>)> {
    let (nodes, deps_map, dependents) = load_dag(root)?;
    let node_set: BTreeSet<&str> = nodes.iter().map(String::as_str).collect();
    let req_issues = load_required_issues(root, &nodes, &node_set)?;
    let ev_text = fs::read_to_string(root.join(EVENTS_FILE)).map_err(|e| format!("read events.tsv: {e}"))?;
    require(ev_text.is_empty() || ev_text.ends_with('\n'), "truncated Q16 events.tsv")?;
    let mut next_attempt: BTreeMap<String, u64> = BTreeMap::new();
    let mut active_pass: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for raw in ev_text.lines().filter(|l| !l.trim().is_empty()) {
        let cols: Vec<&str> = raw.split('\t').collect();
        require(cols.len() == 4, &format!("malformed Q16 events.tsv row: {raw}"))?;
        let (id, att_s, state, sha) = (cols[0], cols[1], cols[2], cols[3]);
        require(node_set.contains(id), &format!("unknown Q16 DAG node in events.tsv: {id}"))?;
        let att: u64 = att_s.parse().map_err(|_| format!("bad attempt number in events.tsv: {raw}"))?;
        let expected_att = next_attempt.get(id).copied().unwrap_or(1);
        require(
            att == expected_att,
            &format!("non-sequential attempt for {id}: got {att}, want {expected_att}"),
        )?;
        next_attempt.insert(id.to_owned(), att + 1);
        require(
            matches!(state, "PASS" | "FAIL" | "BLOCKED" | "REOPEN"),
            &format!("invalid state in Q16 events.tsv: {state}"),
        )?;
        require(is_hex64(sha), &format!("invalid report sha in Q16 events.tsv: {sha}"))?;
        if state == "REOPEN" {
            require(active_pass.contains_key(id), &format!("REOPEN on inactive node {id}"))?;
        }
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
            report_txt
                .lines()
                .skip(1)
                .any(|l| !l.trim().is_empty() && !l.starts_with("Q16-")),
            &format!("empty report body for {id} {att}"),
        )?;
        require(file_sha(&report_path)? == sha, &format!("report SHA mismatch for {id} {att}"))?;

        let parents_str = if state == "PASS" {
            let mut ps = Vec::new();
            for dep in &deps_map[id] {
                let (d_att, d_sha) = active_pass
                    .get(dep)
                    .ok_or_else(|| format!("PASS for {id} {att} missing active parent PASS for {dep}"))?;
                ps.push(format!("{dep}@{d_att}@{d_sha}"));
            }
            if ps.is_empty() {
                "-".to_owned()
            } else {
                ps.join(",")
            }
        } else {
            String::new()
        };

        if state == "PASS" {
            verify_audit_tsv_and_jsons(root, id, att, &report_txt, &parents_str, &req_issues[id])?;
        }
        // Invalidate node and all descendants before inserting fresh PASS.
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
        if state == "PASS" {
            active_pass.insert(id.to_owned(), (att, sha.to_owned()));
        }
    }
    Ok((active_pass, req_issues))
}

fn check_live_q16_defects() -> Result<()> {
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

    // D1: finite overflow guard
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

    // A02 + D2: WireBound disjoint tags, no null, TripRestart v3 domain binding
    require(
        WireBound::from_f64_bound(f64::INFINITY, false)? == WireBound::UnboundedUpper
            && WireBound::from_f64_bound(0.0, true)? == WireBound::Unreachable
            && WireBound::from_f64_bound(f64::NAN, false)? == WireBound::ArithFailure
            && matches!(WireBound::from_f64_bound(12.5, false)?, WireBound::Finite { .. }),
        "live A02 WireBound check failed",
    )?;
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
    let tok = TripRestart::capture(&d2cg, "q16-live".into(), q2, low, row2)?;
    let mut tok_val = serde_json::to_value(&tok).map_err(|e| e.to_string())?;
    tok_val["interrupted"]["domain"] = json!("Walk");
    let bad_tok: Result<TripRestart> = serde_json::from_value(tok_val).map_err(|e| e.to_string());
    if let Ok(bt) = bad_tok {
        require(bt.restart(&d2cg, "q16-live", full).is_err(), "live A02/D2 domain mutation must fail")?;
    }
    let ok_d2 = tok.restart(&d2cg, "q16-live", full)?;
    require(
        ok_d2.status == SolveStatus::Exact && ok_d2.lower_s == 103.0 && ok_d2.upper_s == 103.0,
        "live A02/D2 valid restart failed",
    )?;

    // A06 + D3 + D4: malformed ExPostGraph::validate returns Err without panic
    let mut bad_g = make_ex(vec![vec![2, 1], vec![], vec![]], vec![1.0; 3], None);
    let good_cg = CertifiedTdspGraph::from_expost(&bad_g)?;
    require(
        bad_g.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell)? == 2.0
            && good_cg.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell)? == 2.0
            && bad_g.replay_path(&[99, 2], 99, 2, 0.0, SimpleCell).is_err()
            && good_cg.replay_path(&[99, 2], 99, 2, 0.0, Walk).is_err(),
        "live D3/D4 replay check failed",
    )?;
    bad_g.succ.pop();
    require(
        bad_g.validate().is_err() && bad_g.replay_path(&[0, 2], 0, 2, 0.0, SimpleCell).is_err(),
        "live A06 malformed graph must fail without panic",
    )?;

    // A01 + A05: duplicate-key JSON rejection & mm sidecar extraction
    require(
        parse_json_strict_str(r#"{"a":1,"a":2}"#).is_err()
            && parse_json_strict_bytes(br#"{"a":1,"b":2}"#).is_ok(),
        "live A05 duplicate-key strict JSON check failed",
    )?;
    let sides = required_spec_sidecars("kinematic-wave;mm=logical_mm.json")?;
    require(
        sides.len() == 1 && sides[0].0 == "mm",
        "live A01 mm sidecar extraction failed",
    )?;
    require(
        required_spec_sidecars("kinematic-wave;mm=").is_err()
            && required_spec_sidecars("kinematic-wave;mm=a;mm=b").is_err(),
        "live A01 empty/conflicting mm must fail",
    )?;

    // A04 + D5 + D6: 96-frame 1-to-1 bijection & duplicate/missing raw sha rejection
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
    require(audit_frames_strict(&sp, &day, false, false).is_ok(), "live A04/D5/D6 positive failed")?;
    let dup = sp["frames"][0].clone();
    sp["frames"][1] = dup;
    require(audit_frames_strict(&sp, &day, false, false).is_err(), "live A04 duplicate raw frame must fail")?;
    sp["frames"][1]["time_s"] = json!(1800.0);
    sp["frames"][1]["state_sha256"] = json!(format!("{:064x}", 2));
    sp["frames"][95]["max_atoms"] = json!(888);
    require(audit_frames_strict(&sp, &day, false, false).is_err(), "live D6 forged max_atoms must fail")?;

    // A07: missing/unknown receipt fields fail closed
    let req = required_artifact_set(false, false, false)?;
    require(req.contains("day.json"), "live CACHE-SET required set missing day.json")?;
    let tmp = std::env::temp_dir().join(format!("mf-q16-live-a07-{}.json", std::process::id()));
    let _ = fs::write(&tmp, br#"{"replica_scale":1}"#);
    let a07_err = validate_day_receipt(&tmp, 120.0, &[120.0]).is_err();
    let _ = fs::remove_file(&tmp);
    require(a07_err, "live A07 incomplete day.json must fail")?;
    // Ensure validate_trip_table_csv symbol stays wired and rejects nonexistent files
    require(
        validate_trip_table_csv(
            Path::new("/nonexistent/trips.csv"),
            Path::new("/nonexistent/m.json"),
            Path::new("/nonexistent/mm.json"),
            Path::new("/nonexistent/d.json"),
            &[],
            120.0,
        )
        .is_err(),
        "live A05 validate_trip_table_csv must reject missing files",
    )?;

    // A08: guest double-count deduplication check
    let s0 = q16_perf::parse_proc_stat_cpu("cpu 100 10 20 800 50 5 10 5 40 10\n")?;
    let s1 = q16_perf::parse_proc_stat_cpu("cpu 120 10 25 950 55 5 10 5 55 15\n")?;
    let dedup = q16_perf::compute_idle_fraction(s0, s1, 1_000_000)?;
    let naive = q16_perf::compute_legacy_naive_idle_fraction(s0, s1)?;
    require(
        dedup > naive
            && (dedup - 155.0 / 180.0).abs() < 1e-12
            && (naive - 0.775).abs() < 1e-12,
        "live A08 guest-dedup check failed",
    )?;
    Ok(())
}

fn check_service_tsv(root: &Path, path_rel: &str, label: &str) -> Result<()> {
    let txt = fs::read_to_string(root.join(path_rel)).map_err(|e| format!("read {path_rel}: {e}"))?;
    let mut lines = txt.lines().filter(|l| !l.trim().is_empty());
    let hdr: Vec<&str> = lines.next().ok_or_else(|| format!("empty {label}"))?.split('\t').collect();
    let col = |n: &str| -> Result<usize> {
        hdr.iter().position(|&h| h == n).ok_or_else(|| format!("missing {label} col {n}"))
    };
    let (ia, ig, il, io, itc, itr, its, icon, ifif, idr, ip95, imax) = (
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
        col("d2d_p95_s")?,
        col("max_wait_s")?,
    );
    // Load Q15 baseline mixed_closure p95 & max_wait thresholds
    let q15_txt = fs::read_to_string(root.join("results/q15_release/C06/2/service.tsv"))
        .map_err(|e| format!("read Q15 service.tsv: {e}"))?;
    let mut q15_lines = q15_txt.lines().filter(|l| !l.trim().is_empty());
    let q15_hdr: Vec<&str> = q15_lines.next().ok_or("empty Q15 service.tsv")?.split('\t').collect();
    let qcol = |n: &str| -> Result<usize> {
        q15_hdr.iter().position(|&h| h == n).ok_or_else(|| format!("missing Q15 col {n}"))
    };
    let (qa, qg, qp95, qmax) = (qcol("arm")?, qcol("grid")?, qcol("d2d_p95_s")?, qcol("max_wait_s")?);
    let mut q15_ref: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for l in q15_lines {
        let c: Vec<&str> = l.split('\t').collect();
        if c[qa] == "mixed_closure" {
            let p95: f64 = c[qp95].parse().map_err(|_| "bad Q15 p95")?;
            let mx: f64 = c[qmax].parse().map_err(|_| "bad Q15 max_wait")?;
            q15_ref.insert(c[qg].to_owned(), (p95, mx));
        }
    }
    let mut seen_mixed = BTreeSet::new();
    let mut legacy_locked = 0usize;
    for l in lines {
        let c: Vec<&str> = l.split('\t').collect();
        require(c.len() == hdr.len(), &format!("malformed {label} row: {l}"))?;
        if c[ia] == "mixed_closure" {
            seen_mixed.insert(c[ig].to_owned());
            let (ref_p95, ref_max) = q15_ref
                .get(c[ig])
                .copied()
                .ok_or_else(|| format!("missing Q15 baseline for grid {}", c[ig]))?;
            let p95: f64 = c[ip95].parse().map_err(|_| format!("bad p95 in {label}"))?;
            let mx: f64 = c[imax].parse().map_err(|_| format!("bad max_wait in {label}"))?;
            require(
                c[il] == "0"
                    && c[io].parse::<u64>().unwrap_or(99) <= 6
                    && c[itc] == "30020"
                    && c[itr] == "30020"
                    && c[its] == "0"
                    && c[icon] == "0"
                    && c[ifif] == "0"
                    && c[idr] == "0"
                    && p95 <= ref_p95 + 1e-6
                    && mx <= ref_max + 1e-6,
                &format!("{label} mixed_closure gate failed for {}", c[ig]),
            )?;
        } else if c[ia] == "mixed_closure_legacy_off" && c[il].parse::<u64>().unwrap_or(0) > 0 {
            legacy_locked += 1;
        }
    }
    require(seen_mixed.len() == 2 && legacy_locked == 2, &format!("{label} incomplete mixed/legacy controls"))?;
    Ok(())
}

fn check_raw_artifacts(
    root: &Path,
    active_pass: &BTreeMap<String, (u64, String)>,
) -> Result<()> {
    // Re-verify dual-grid J01 causal bundles from C07 & C08 directly.
    for grid in ["coarse", "fine"] {
        let dom = root.join(att_file(active_pass, "C07", &format!("{grid}_domain.json"))?);
        let pref = root.join(att_file(active_pass, "C07", &format!("{grid}_prefix.json"))?);
        let br = root.join(att_file(active_pass, "C08", &format!("{grid}_branches.tsv"))?);
        let minp = root.join(att_file(active_pass, "C08", &format!("{grid}_minimum.json"))?);
        q16_causal::verify_causal_bundle(&dom, &pref, &br, &minp)
            .map_err(|e| format!("J01 causal re-verification failed for {grid}: {e}"))?;
        let mdoc = read_strict_json(&minp)?;
        let min_suff_ok = mdoc["min_sufficient_masks"] == json!([32])
            || mdoc["min_sufficient_masks"]
                .as_array()
                .is_some_and(|a| a.len() == 1 && a[0]["mask"].as_u64() == Some(32));
        require(
            mdoc["unexplored_count"].as_u64() == Some(0)
                && mdoc["min_breaking_masks"] == json!([34, 160])
                && mdoc["min_preventing_masks"] == json!([34, 160])
                && min_suff_ok,
            &format!("J01 minimality proof unexpected values for {grid}"),
        )?;
    }

    // C09: RC inputs, 3-city + refinement + CFL + routing + morphology + live replay, service, policy, integrated
    let rc = read_strict_json(&root.join(att_file(active_pass, "C09", "rc_inputs.json")?))?;
    let rc_inst = rc["installed_entries"]
        .as_object()
        .ok_or("C09 rc_inputs.json missing installed_entries")?;
    require(rc_inst.len() == 27, &format!("C09 expected 27 installed_entries, got {}", rc_inst.len()))?;
    require(
        rc["default_observer_and_holds_disabled"] == true
            && rc["c07_c08_rc_parity"]["coarse_mask_0_match"] == true
            && rc["c07_c08_rc_parity"]["coarse_mask_34_match"] == true
            && rc["c07_c08_rc_parity"]["coarse_mask_160_match"] == true
            && rc["c07_c08_rc_parity"]["fine_mask_0_match"] == true
            && rc["c07_c08_rc_parity"]["fine_mask_34_match"] == true
            && rc["c07_c08_rc_parity"]["fine_mask_160_match"] == true,
        "C09 rc_inputs parity/default-off check failed",
    )?;

    let cmat = read_strict_json(&root.join(att_file(active_pass, "C09", "city_matrix.json")?))?;
    let mat = &cmat["matrix"];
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
            && cmat["loto"]["sweep_50_prod"]["gate_pass"] == true
            && cmat["loto"]["loto_109x2_town_clustered"]["gate_pass"] == true
            && cmat["loto"]["flagship_24h_prod_city"]["gate_pass"] == true,
        "C09 CFL/routing/LOTO check failed",
    )?;
    let lr = &cmat["live_replay"];
    require(
        lr["active_26400s"]["vehicles_offered"].as_u64() == Some(3507)
            && lr["active_26400s"]["vehicles_completed"].as_u64() == Some(1671)
            && lr["active_26400s"]["residual"].as_u64() == Some(0)
            && lr["active_26400s"]["restart_direct_equal"] == true
            && lr["active_26400s"]["csv_hit_parity"] == true
            && lr["idle_120s"]["restart_direct_equal"] == true
            && lr["html"]["missing_city_rejected_rc"].as_i64().unwrap_or(0) != 0
            && lr["html"]["hit_reused"] == true,
        "C09 live_replay check failed",
    )?;

    check_service_tsv(root, &att_file(active_pass, "C09", "service.tsv")?, "C09 service.tsv")?;

    let pol_rel = att_file(active_pass, "C09", "policy.tsv")?;
    let pol_txt = fs::read_to_string(root.join(&pol_rel)).map_err(|e| format!("read {pol_rel}: {e}"))?;
    let mut plines = pol_txt.lines().filter(|l| !l.trim().is_empty());
    let phdr: Vec<&str> = plines.next().ok_or("empty C09 policy.tsv")?.split('\t').collect();
    let pcol = |n: &str| -> Result<usize> {
        phdr.iter().position(|&h| h == n).ok_or_else(|| format!("missing C09 policy col {n}"))
    };
    let (pa, pl, pvc, pvo, pes) = (pcol("arm")?, pcol("locked_end")?, pcol("veh_comp")?, pcol("veh_off")?, pcol("enr_sw")?);
    let mut seen_arms = BTreeSet::new();
    let mut active_enr_ok = false;
    for l in plines {
        let c: Vec<&str> = l.split('\t').collect();
        require(c.len() == phdr.len(), &format!("malformed C09 policy.tsv row: {l}"))?;
        require(c[pl] == "0" && c[pvc] == "63884" && c[pvo] == "63884", &format!("C09 policy conservation failed: {}", c[pa]))?;
        if c[pa] == "uncontrolled_q08_enroute_on" && c[pes].parse::<u64>().unwrap_or(0) > 0 {
            active_enr_ok = true;
        }
        seen_arms.insert(c[pa].to_owned());
    }
    require(seen_arms.len() >= 5 && active_enr_ok, "C09 policy.tsv missing required arms or active enroute switch")?;

    let integ = read_strict_json(&root.join(att_file(active_pass, "C09", "integrated.json")?))?;
    require(
        integ["prior_8_recomputed_with_mm_count"].as_u64() == Some(8)
            && integ["opt_in_features_kept_non_default"] == true,
        "C09 integrated prior_8/opt_in check failed",
    )?;
    let comb = &integ["combined"];
    for view in ["combined_dyadic_causal_dedicated", "default_product"] {
        let pa = &comb["spatial_replay_and_python_frontend_audit"][view]["python_stdlib_audit"];
        require(
            pa["frames_observed"].as_u64() == Some(96)
                && pa["unobserved_digest_times_s"].as_array().is_some_and(Vec::is_empty)
                && pa["audit_language"] == "rust"
                && pa["checked_frames"]["first_900s"]["raw_ledger_mismatches"].as_u64() == Some(0)
                && pa["checked_frames"]["last_86400s"]["raw_ledger_mismatches"].as_u64() == Some(0),
            &format!("C09 integrated 96-frame audit failed for {view}"),
        )?;
    }
    let cd = &comb["product_mode_matrix_feeder_2160_100k_86400s"]["combined_dyadic_causal_dedicated"];
    require(
        cd["threads_1_vs_8_parity"]["all_96_digests_matched"] == true
            && cd["threads_1_vs_8_parity"]["bit_identical"] == true
            && cd["restart_43200s_parity"]["all_96_digests_matched"] == true
            && cd["restart_43200s_parity"]["bit_identical"] == true
            && cd["run_1t"]["conservation"]["bus_completed"].as_u64() == Some(30_020)
            && cd["run_1t"]["conservation"]["bus_stranded"].as_u64() == Some(0)
            && comb["accessibility_development_next_demand_luti_coupling"]["luti_summary"]["status"] == "APPLIED",
        "C09 combined 96-timestamp parity/service/LUTI check failed",
    )?;

    // C10: pure-Rust ABBAAB+6P profile & package_tree.tsv byte-for-byte parity with C09 rc_inputs
    let prof = read_strict_json(&root.join(att_file(active_pass, "C10", "profile.json")?))?;
    require(prof["python_used"] == false, "C10 profile must be pure Rust (python_used=false)")?;
    require(prof.get("fresh_vs_cache_hit_verification_s").is_some(), "C10 missing fresh_vs_cache_hit_verification_s")?;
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
                    require(states == ra, &format!("C10 profile {lane_name} {want_slot} A diverged"))?;
                } else {
                    ref_a_states = Some(states);
                }
            } else if want_slot.ends_with('B') {
                if let Some(rb) = ref_b_states {
                    require(states == rb, &format!("C10 profile {lane_name} {want_slot} B diverged"))?;
                } else {
                    ref_b_states = Some(states);
                }
                if let Some(ra) = ref_a_states {
                    require(states == ra, &format!("C10 profile {lane_name} {want_slot} B != A"))?;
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
        require(ref_a_states.is_some() && ref_a_states == ref_b_states, "C10 A != B state digest")?;
    }

    let pkg_rel = att_file(active_pass, "C10", "package_tree.tsv")?;
    let pkg_txt = fs::read_to_string(root.join(&pkg_rel)).map_err(|e| format!("read {pkg_rel}: {e}"))?;
    let mut pkg_lines = pkg_txt.lines().filter(|l| !l.trim().is_empty());
    require(pkg_lines.next() == Some("path\tmode\tbytes\tsha256"), "bad C10 package_tree.tsv header")?;
    let mut pkg_map: BTreeMap<String, String> = BTreeMap::new();
    for l in pkg_lines {
        let c: Vec<&str> = l.split('\t').collect();
        require(c.len() == 4 && is_hex64(c[3]), &format!("bad C10 package_tree.tsv row: {l}"))?;
        require(pkg_map.insert(c[0].to_owned(), c[3].to_owned()).is_none(), "dup C10 package_tree path")?;
    }
    require(pkg_map.len() == 27, "C10 package_tree.tsv expected 27 entries")?;
    for (k, v) in rc_inst {
        require(
            pkg_map.get(k).map(String::as_str) == v.as_str(),
            &format!("C10 package_tree mismatch vs C09 rc_inputs for {k}"),
        )?;
    }
    Ok(())
}

pub fn check_approval_reports(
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
    require(active_pass.contains_key("V03"), "approved release requires active V03 PASS")?;
    require(ap["rollback_version"] == "1.5.4", "approval.json must specify rollback_version 1.5.4")?;
    require(
        ap["installed_sha256"].as_str().is_some_and(is_hex64),
        "approval.json missing valid installed_sha256",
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
        "missing or altered PLAN_1_5_4 baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.5");
    expected["q16_prior_plan"] = json!(PRIOR);
    expected["q16_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q16_evidence") {
        expected["q16_evidence"] = ev.clone();
        expected["q16_evidence_sha256"] = p
            .get("q16_evidence_sha256")
            .cloned()
            .ok_or("missing q16_evidence_sha256")?;
    }
    if accepted {
        let ap_path = root.join(APPROVAL_FILE);
        let approval_sha = file_sha(&ap_path)?;
        expected["q16_approval_sha256"] = json!(approval_sha);
        let approval = read_strict_json(&ap_path)?;
        let pin = p["q16_evidence_sha256"]
            .as_str()
            .ok_or("approved v1.5.5 requires q16_evidence_sha256")?;
        require(
            approval["version"] == "1.5.5"
                && approval["candidate"] == pin
                && approval["status"] == "APPROVED"
                && approval["rollback_version"] == "1.5.4",
            "invalid Q16 approval record",
        )?;
    }
    require(expected == *p, "v1.5.5 PLAN diverged from retained PLAN_1_5_4")?;
    if require_approved && !accepted {
        return Err("Q16 release requires V03 approval (approval missing)".into());
    }
    q15_gate::validate_retained(root)?;
    Ok(())
}

pub fn validate(root: &Path, p: &Value, require_approved: bool) -> Result<usize> {
    validate_plan(root, p, require_approved)?;
    let cand_path = root.join(CANDIDATE_FILE);
    let pin = p["q16_evidence_sha256"]
        .as_str()
        .ok_or("missing docs/qim/PLAN.json q16_evidence_sha256")?;
    require(
        p["q16_evidence"] == CANDIDATE_FILE && file_sha(&cand_path)? == pin,
        "wrong Q16 candidate pin",
    )?;
    let found = inventory_entries(root, &cand_path)?;
    let (active_pass, req_issues) = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS for pre-freeze node {id}"),
        )?;
    }
    for req in required_attempt_files(&active_pass, &req_issues)? {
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
    check_live_q16_defects()?;
    check_raw_artifacts(root, &active_pass)?;
    if require_approved {
        check_approval_reports(root, &active_pass)?;
    }
    Ok(found.len())
}

/// Exact v1.5.5 source files intentionally superseded by v1.5.6 (Q17).
pub const SUPERSEDED_Q16_SOURCES: &[&str] = &[
    "crates/metroflow-control/src/q16_gate.rs",
    "crates/metroflow-control/src/qim_exec_replay.rs",
    "crates/metroflow-control/tests/q16_c09_release_gate.rs",
    "crates/metroflow-rust/src/v1_q16_causal.rs",
];

pub const RETAINED_Q16_CANDIDATE_SHA: &str =
    "8f76ec3d0d8e34bee13eb0e865c32e09c2a6a81ba3e10da2a47023244a3f9999";

pub fn validate_evidence_files(root: &Path) -> Result<()> {
    let (active_pass, _req_issues) = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS in retained Q16 events.tsv for {id}"),
        )?;
    }
    check_no_host_paths(root, &active_pass)?;
    check_live_q16_defects()?;
    check_raw_artifacts(root, &active_pass)?;
    Ok(())
}

/// Validates the frozen historical Q16 (v1.5.5) chain retained under v1.5.6.
pub fn validate_retained(root: &Path) -> Result<usize> {
    let plan_154 = root.join(PRIOR);
    require(
        file_sha(&plan_154)? == PREVIOUS_SHA,
        "missing or altered retained PLAN_1_5_4",
    )?;
    let cand_path = root.join(CANDIDATE_FILE);
    require(
        file_sha(&cand_path)? == RETAINED_Q16_CANDIDATE_SHA,
        "missing or altered retained Q16 candidate.sha256",
    )?;
    let ap_path = root.join(APPROVAL_FILE);
    let approval = read_strict_json(&ap_path)?;
    require(
        approval["version"] == "1.5.5"
            && approval["candidate"] == RETAINED_Q16_CANDIDATE_SHA
            && approval["status"] == "APPROVED"
            && approval["rollback_version"] == "1.5.4",
        "invalid retained Q16 approval.json",
    )?;
    let s = fs::read_to_string(&cand_path).map_err(|e| format!("{}: {e}", cand_path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q16 inventory")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular entry in retained Q16 candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha) && is_canonical_rel_path(name) && found.insert(name.to_owned()),
            &format!("malformed retained Q16 evidence {name}"),
        )?;
        let full = root.join(name);
        let meta = fs::symlink_metadata(&full)
            .map_err(|e| format!("missing retained Q16 file {name}: {e}"))?;
        require(
            !meta.file_type().is_symlink() && meta.is_file(),
            &format!("retained Q16 entry must be regular non-symlink file: {name}"),
        )?;
        if SUPERSEDED_Q16_SOURCES.contains(&name) {
            continue;
        }
        require(
            file_sha(&full)? == sha,
            &format!("changed retained Q16 evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty retained Q16 inventory")?;
    for &req in REQUIRED_STATIC_IN_CANDIDATE {
        require(
            found.contains(req),
            &format!("retained Q16 candidate.sha256 missing required entry: {req}"),
        )?;
    }
    validate_evidence_files(root)?;
    q15_gate::validate_retained(root)?;
    Ok(found.len())
}
