//! Q17 (`v1.5.6`) recursive evidence-closure release gate and semantic mutation auditor.
//!
//! Fixes `D01` and `D08` without modifying legacy `q16_gate.rs`:
//! - Verifies `PLAN_1_5_5.json` (`20daaa92...`) preservation and prior chain (`1.5.5 -> 1.5.6`).
//! - Recursively traverses `events.tsv -> report.md (Q17-PARENTS, Q17-AUDIT, Q17-FILES) ->
//!   audit.tsv / files.tsv -> {ISSUE}.json -> artifacts[]`, rejecting symlinks, path escapes,
//!   cycles, missing files, duplicate keys, and un-resealed byte alterations.
//! - Supports externally pinned `--evidence-root-sha256` (`EVIDENCE_ROOT`, defeats full
//!   internal reseal `D01_N11`) and `--installed-manifest` (`INSTALL_MANIFEST_MISMATCH`, `D01_N09`).
//! - Enforces semantic `mutations.tsv` ordering: `NO_TEST_EXECUTED`, `MUTATION_DUPLICATE`
//!   (strictly BEFORE `MUTATION_MISSING`), `MUTATION_MISSING`, `kind ∈ {POS, NEG}`,
//!   `EXPECTATION_EMPTY`, `ABNORMAL_TERMINATION`, `POSITIVE_CONTROL_FAILED`, `MUTATION_FAILED`,
//!   and `REASON_MISMATCH` across sequential global passes.
use crate::{
    file_sha,
    q10_gate::read_strict_json,
    q16_gate,
    q17_error::{q17_err, q17_require, Q17Error, Q17Result},
    sha,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::Path,
};

pub const A: &str = "artifacts/q17_release";
pub const Q: &str = "results/q17_release";
pub const PRIOR: &str = "artifacts/q17_release/PLAN_1_5_5.json";
pub const PREVIOUS_SHA: &str =
    "20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7";
pub const CANDIDATE_FILE: &str = "artifacts/q17_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q17_release/approval.json";
pub const DAG_FILE: &str = "docs/qim/q17_release_20261228/DAG.tsv";
pub const ISSUES_FILE: &str = "docs/qim/q17_release_20261228/ISSUES.tsv";
pub const EVENTS_FILE: &str = "results/q17_release/events.tsv";
pub const RELEASE_NOTES_FILE: &str = "docs/qim/RELEASE_NOTES_v1.5.6_KO.md";

const FORBIDDEN_IN_CANDIDATE_EXACT: &[&str] = &[
    "artifacts/q17_release/candidate.sha256",
    "artifacts/q17_release/approval.json",
    "docs/qim/PLAN.json",
    "docs/qim/RESEARCH_SSOT_KO.md",
    "docs/qim/RELEASE_NOTES_v1.5.6_KO.md",
    "results/q17_release/events.tsv",
];
const FORBIDDEN_IN_CANDIDATE_PREFIXES: &[&str] = &[
    "results/q17_release/V01/",
    "results/q17_release/V02/",
    "results/q17_release/V03/",
    "results/q17_release/P01/",
    "results/q17_release/P02/",
    "results/q17_release/P03/",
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
    "artifacts/q17_release/PLAN_1_5_5.json",
    "formal/metroflow_qim_theorems/MetroflowQim/Q17.lean",
    "formal/metroflow_qim_theorems/MetroflowQim/Q17CheckAxioms.lean",
    "crates/metroflow-control/src/q17_error.rs",
    "crates/metroflow-control/src/q17_gate.rs",
    "crates/metroflow-control/src/q17_causal.rs",
    "crates/metroflow-control/src/q17_io.rs",
    "crates/metroflow-control/src/q17_perf.rs",
    "crates/metroflow-control/src/bin/metroflow-q17-release-gate.rs",
    "crates/metroflow-control/src/bin/metroflow-q17-causal.rs",
    "crates/metroflow-control/src/bin/metroflow-q17-perf.rs",
    "crates/metroflow-control/src/qim_exec_replay.rs",
    "crates/metroflow-rust/src/v1_q16_causal.rs",
    "crates/metroflow-rust/src/v1_qim_road.rs",
    "crates/metroflow-control/tests/q17_contracts.rs",
    "crates/metroflow-control/tests/q17_c07_lawful_hold.rs",
];

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_canonical_rel_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

fn check_no_symlink_under(root: &Path, rel: &str) -> Q17Result<std::path::PathBuf> {
    q17_require(
        is_canonical_rel_path(rel),
        "EVIDENCE_PATH",
        "gate_closure",
        "artifacts.path",
        format!("non-canonical or escaping relative path: {rel}"),
    )?;
    let mut cur = root.to_path_buf();
    let segs: Vec<&str> = rel.split('/').collect();
    for (idx, seg) in segs.iter().enumerate() {
        cur.push(seg);
        let md = fs::symlink_metadata(&cur).map_err(|e| {
            q17_err(
                "EVIDENCE_MISSING",
                "gate_closure",
                "artifacts.file",
                format!("missing artifact {rel}: {e}"),
            )
        })?;
        q17_require(
            !md.file_type().is_symlink(),
            "EVIDENCE_PATH",
            "gate_closure",
            "artifacts.path",
            format!("symlink forbidden in artifact closure: {rel}"),
        )?;
        if idx + 1 == segs.len() {
            q17_require(
                md.is_file(),
                "EVIDENCE_PATH",
                "gate_closure",
                "artifacts.path",
                format!("artifact must be regular file: {rel}"),
            )?;
        } else {
            q17_require(
                md.is_dir(),
                "EVIDENCE_PATH",
                "gate_closure",
                "artifacts.path",
                format!("parent path component not a directory: {rel}"),
            )?;
        }
    }
    Ok(cur)
}

fn file_sha_q17(p: &Path, code: &'static str, stage: &'static str, field: &'static str) -> Q17Result<String> {
    file_sha(p).map_err(|e| q17_err(code, stage, field, e))
}

fn is_forbidden_candidate_entry(name: &str) -> bool {
    if FORBIDDEN_IN_CANDIDATE_EXACT.contains(&name)
        || FORBIDDEN_IN_CANDIDATE_PREFIXES
            .iter()
            .any(|p| name.starts_with(p))
    {
        return true;
    }
    if let Some(rest) = name.strip_prefix("results/q17_release/C10/") {
        if let Some((_, file)) = rest.split_once('/') {
            if file == "report.md"
                || file == "audit.tsv"
                || file == "files.tsv"
                || file == "NODE.json"
                || file == "J01.json"
                || (file.len() == 8
                    && file.starts_with('D')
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

/// Structured mutation row parsed from a semantic `mutations.tsv` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationRow {
    pub id: String,
    pub kind: String, // "POS" or "NEG"
    pub expect_code: String,
    pub expect_stage: String,
    pub expect_field: String,
    pub observed_code: String,
    pub observed_stage: String,
    pub observed_field: String,
    pub rc: i32,
    pub side_effect: i32,
    pub verdict: String, // "PASS" or "FAIL"
}

/// Independent semantic verification of a `mutations.tsv` table (`D01`, `D08`).
/// Check order strictly enforces sequential global passes:
///   1. `NO_TEST_EXECUTED` (0 rows)
///   2. `MUTATION_DUPLICATE` (strictly BEFORE `MUTATION_MISSING`, `D01_N05`)
///   3. `MUTATION_MISSING` (`D01_N04`)
///   4. `kind ∈ {"POS", "NEG"}` (else `REASON_MISMATCH`, audit `MINOR 1`)
///   5. `EXPECTATION_EMPTY` (`D08_N05`, global pass over all `NEG` rows)
///   6. `ABNORMAL_TERMINATION` (signal/panic rc `< 0` or `>= 100`, `D08_N06`, global pass)
///   7. Per-row verdict & reason check: `POSITIVE_CONTROL_FAILED` (`D08_N08`),
///      `MUTATION_FAILED` (`D01_N02`/`D01_N03`), `REASON_MISMATCH` (`D08_N04`/`D08_N09`).
pub fn verify_mutations_semantic(
    rows: &[MutationRow],
    required_ids: &BTreeSet<String>,
) -> Q17Result<usize> {
    q17_require(
        !rows.is_empty(),
        "NO_TEST_EXECUTED",
        "audit_meta",
        "count",
        "mutations table executed 0 tests",
    )?;
    // Duplicate check strictly BEFORE missing check (D01_N05).
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for r in rows {
        q17_require(
            !r.id.trim().is_empty(),
            "MUTATION_MISSING",
            "gate_semantic",
            "mutations.id",
            "blank mutation ID",
        )?;
        q17_require(
            seen.insert(r.id.as_str()),
            "MUTATION_DUPLICATE",
            "gate_semantic",
            "mutations.id",
            format!("duplicate mutation ID: {}", r.id),
        )?;
    }
    for req in required_ids {
        q17_require(
            seen.contains(req.as_str()),
            "MUTATION_MISSING",
            "gate_semantic",
            "mutations.id",
            format!("missing required mutation ID: {req}"),
        )?;
    }
    // Pass 4: restrict kind strictly to POS | NEG.
    for r in rows {
        q17_require(
            r.kind == "POS" || r.kind == "NEG",
            "REASON_MISMATCH",
            "audit_meta",
            "observed_reason",
            format!("test {} has unrecognized kind={:?}", r.id, r.kind),
        )?;
    }
    // Pass 5: global EXPECTATION_EMPTY check over all NEG rows.
    for r in rows {
        if r.kind == "NEG" {
            q17_require(
                !r.expect_code.trim().is_empty()
                    && !r.expect_stage.trim().is_empty()
                    && !r.expect_field.trim().is_empty(),
                "EXPECTATION_EMPTY",
                "audit_meta",
                "expect",
                format!("negative test {} has blank expectation", r.id),
            )?;
        }
    }
    // Pass 6: global ABNORMAL_TERMINATION check over all rows.
    for r in rows {
        q17_require(
            r.rc >= 0 && r.rc < 100,
            "ABNORMAL_TERMINATION",
            "audit_meta",
            "rc",
            format!("test {} terminated abnormally (rc={})", r.id, r.rc),
        )?;
    }
    // Pass 7: per-row verdict & reason check.
    for r in rows {
        if r.kind == "POS" {
            q17_require(
                r.verdict == "PASS" && r.rc == 0 && r.side_effect == 0,
                "POSITIVE_CONTROL_FAILED",
                "audit_meta",
                "pos_control",
                format!("positive control {} failed (verdict={}, rc={})", r.id, r.verdict, r.rc),
            )?;
        } else {
            q17_require(
                r.verdict == "PASS",
                "MUTATION_FAILED",
                "gate_semantic",
                "mutations.verdict",
                format!("mutation {} recorded verdict={}", r.id, r.verdict),
            )?;
            q17_require(
                r.observed_code == r.expect_code
                    && r.observed_stage == r.expect_stage
                    && r.observed_field == r.expect_field
                    && r.side_effect == 0
                    && r.rc != 0,
                "REASON_MISMATCH",
                "audit_meta",
                "observed_reason",
                format!(
                    "mutation {} cited ({}|{}|{}, rc={}, se={}) but expected ({}|{}|{})",
                    r.id,
                    r.observed_code,
                    r.observed_stage,
                    r.observed_field,
                    r.rc,
                    r.side_effect,
                    r.expect_code,
                    r.expect_stage,
                    r.expect_field
                ),
            )?;
        }
    }
    Ok(rows.len())
}

/// Parses either Q17 11-column semantic `mutations.tsv` OR legacy Q16 7-column `mutations.tsv`
/// (failing immediately with `EXPECTATION_EMPTY` or `MUTATION_FAILED` when legacy rows fail or
/// carry blank `expected_substr`!).
pub fn verify_mutations_tsv_file(
    path: &Path,
    required_ids: Option<&BTreeSet<String>>,
) -> Q17Result<usize> {
    let txt = fs::read_to_string(path).map_err(|e| {
        q17_err(
            "EVIDENCE_MISSING",
            "gate_closure",
            "artifacts.file",
            format!("read {}: {e}", path.display()),
        )
    })?;
    let mut lines = txt.lines().filter(|l| !l.trim().is_empty());
    let hdr = lines.next().ok_or_else(|| {
        q17_err("NO_TEST_EXECUTED", "audit_meta", "count", "empty mutations.tsv")
    })?;
    if hdr == "id\tkind\texpect_code\texpect_stage\texpect_field\tobserved_code\tobserved_stage\tobserved_field\trc\tside_effect\tverdict" {
        let mut rows = Vec::new();
        for l in lines {
            let c: Vec<&str> = l.split('\t').collect();
            q17_require(
                c.len() == 11,
                "REASON_MISMATCH",
                "audit_meta",
                "observed_reason",
                format!("bad Q17 mutations.tsv row: {l}"),
            )?;
            let rc: i32 = c[8].parse().map_err(|_| {
                q17_err("ABNORMAL_TERMINATION", "audit_meta", "rc", format!("bad rc {}", c[8]))
            })?;
            let se: i32 = c[9].parse().map_err(|_| {
                q17_err("REASON_MISMATCH", "audit_meta", "observed_reason", format!("bad side_effect {}", c[9]))
            })?;
            rows.push(MutationRow {
                id: c[0].to_owned(),
                kind: c[1].to_owned(),
                expect_code: c[2].to_owned(),
                expect_stage: c[3].to_owned(),
                expect_field: c[4].to_owned(),
                observed_code: c[5].to_owned(),
                observed_stage: c[6].to_owned(),
                observed_field: c[7].to_owned(),
                rc,
                side_effect: se,
                verdict: c[10].to_owned(),
            });
        }
        let req_default: BTreeSet<String> = rows.iter().map(|r| r.id.clone()).collect();
        let req = required_ids.unwrap_or(&req_default);
        return verify_mutations_semantic(&rows, req);
    }
    if hdr == "id\tcategory\ttarget\texpected_substr\tobserved_rc\tmatched\tverdict" {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut rows_meta: Vec<(String, String, String, i32, String, String)> = Vec::new();
        for l in lines {
            let c: Vec<&str> = l.split('\t').collect();
            q17_require(
                c.len() == 7,
                "REASON_MISMATCH",
                "audit_meta",
                "observed_reason",
                format!("bad legacy mutations.tsv row: {l}"),
            )?;
            q17_require(
                seen.insert(c[0].to_owned()),
                "MUTATION_DUPLICATE",
                "gate_semantic",
                "mutations.id",
                format!("duplicate legacy mutation ID: {}", c[0]),
            )?;
            let rc: i32 = c[4].parse().map_err(|_| {
                q17_err("ABNORMAL_TERMINATION", "audit_meta", "rc", format!("bad rc {}", c[4]))
            })?;
            rows_meta.push((
                c[0].to_owned(),
                c[1].to_owned(),
                c[3].to_owned(),
                rc,
                c[5].to_owned(),
                c[6].to_owned(),
            ));
        }
        q17_require(
            !rows_meta.is_empty(),
            "NO_TEST_EXECUTED",
            "audit_meta",
            "count",
            "legacy mutations.tsv has 0 rows",
        )?;
        if let Some(req) = required_ids {
            for r in req {
                q17_require(
                    seen.contains(r),
                    "MUTATION_MISSING",
                    "gate_semantic",
                    "mutations.id",
                    format!("missing required legacy mutation ID: {r}"),
                )?;
            }
        }
        for (id, cat, exp, rc, matched, verdict) in &rows_meta {
            let is_pos = cat == "positive" || cat == "j01_pos";
            if !is_pos {
                q17_require(
                    !exp.trim().is_empty(),
                    "EXPECTATION_EMPTY",
                    "audit_meta",
                    "expect",
                    format!("legacy negative mutation {id} has blank expected_substr"),
                )?;
            }
            q17_require(
                *rc >= 0 && *rc < 100,
                "ABNORMAL_TERMINATION",
                "audit_meta",
                "rc",
                format!("legacy mutation {id} abnormal rc={rc}"),
            )?;
            if is_pos {
                q17_require(
                    verdict == "PASS" && *rc == 0 && matched == "true",
                    "POSITIVE_CONTROL_FAILED",
                    "audit_meta",
                    "pos_control",
                    format!("legacy positive control {id} failed"),
                )?;
            } else {
                q17_require(
                    verdict == "PASS" && matched == "true",
                    "MUTATION_FAILED",
                    "gate_semantic",
                    "mutations.verdict",
                    format!("legacy mutation {id} verdict={verdict} matched={matched}"),
                )?;
            }
        }
        return Ok(rows_meta.len());
    }
    Err(q17_err(
        "REASON_MISMATCH",
        "audit_meta",
        "observed_reason",
        format!("unrecognized mutations.tsv header: {hdr}"),
    ))
}

/// Meta-auditor check for a single paired `(positive_control, negative_test)` outcome (`D08`).
#[allow(clippy::too_many_arguments)]
pub fn audit_negative_result(
    pos_ok: bool,
    executed_count: usize,
    expect_code: &str,
    expect_stage: &str,
    expect_field: &str,
    observed: &Q17Error,
    side_effect: i32,
) -> Q17Result<()> {
    q17_require(
        executed_count > 0,
        "NO_TEST_EXECUTED",
        "audit_meta",
        "count",
        "zero tests executed",
    )?;
    q17_require(
        !expect_code.trim().is_empty()
            && !expect_stage.trim().is_empty()
            && !expect_field.trim().is_empty(),
        "EXPECTATION_EMPTY",
        "audit_meta",
        "expect",
        "negative test expectation is blank",
    )?;
    q17_require(
        pos_ok,
        "POSITIVE_CONTROL_FAILED",
        "audit_meta",
        "pos_control",
        "paired positive control failed",
    )?;
    q17_require(
        observed.rc > 0 && observed.rc < 100,
        "ABNORMAL_TERMINATION",
        "audit_meta",
        "rc",
        format!("abnormal termination rc={}", observed.rc),
    )?;
    q17_require(
        observed.code == expect_code
            && observed.stage == expect_stage
            && observed.field == expect_field
            && side_effect == 0,
        "REASON_MISMATCH",
        "audit_meta",
        "observed_reason",
        format!(
            "cited ({}|{}|{}, se={}) != expected ({expect_code}|{expect_stage}|{expect_field}, se=0)",
            observed.code, observed.stage, observed.field, side_effect
        ),
    )?;
    Ok(())
}

/// Verify an external `installed.sha256` manifest against a release-pinned expected SHA-256 (`D01_N09`).
pub fn verify_installed_manifest(
    installed_manifest_path: &Path,
    expected_manifest_sha256: &str,
) -> Q17Result<usize> {
    q17_require(
        is_hex64(expected_manifest_sha256),
        "INSTALL_MANIFEST_MISMATCH",
        "gate_bind",
        "installed.sha256",
        "expected installed manifest SHA-256 is not 64 lowercase hex",
    )?;
    let got_sha = file_sha_q17(
        installed_manifest_path,
        "EVIDENCE_MISSING",
        "gate_closure",
        "artifacts.file",
    )?;
    q17_require(
        got_sha == expected_manifest_sha256,
        "INSTALL_MANIFEST_MISMATCH",
        "gate_bind",
        "installed.sha256",
        format!("installed.sha256 digest {got_sha} != pinned {expected_manifest_sha256}"),
    )?;
    let txt = fs::read_to_string(installed_manifest_path).map_err(|e| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string())
    })?;
    let mut entries: Vec<(&str, &str)> = Vec::new();
    let mut seen_rel: BTreeSet<&str> = BTreeSet::new();
    for line in txt.lines().filter(|l| !l.trim().is_empty()) {
        let (h, rel) = line.split_once("  ").ok_or_else(|| {
            q17_err(
                "INSTALL_MANIFEST_MISMATCH",
                "gate_bind",
                "installed.sha256",
                format!("malformed installed.sha256 line: {line}"),
            )
        })?;
        q17_require(
            is_hex64(h) && is_canonical_rel_path(rel) && seen_rel.insert(rel),
            "INSTALL_MANIFEST_MISMATCH",
            "gate_bind",
            "installed.sha256",
            format!("invalid or duplicate installed.sha256 entry: {rel}"),
        )?;
        entries.push((h, rel));
    }
    q17_require(
        !entries.is_empty(),
        "INSTALL_MANIFEST_MISMATCH",
        "gate_bind",
        "installed.sha256",
        "installed.sha256 is empty",
    )?;
    if let Some(base) = installed_manifest_path.parent() {
        if base.join("bin/metroflow").exists() {
            for (want_h, rel) in &entries {
                let fp = check_no_symlink_under(base, rel).map_err(|e| {
                    q17_err(
                        "INSTALL_MANIFEST_MISMATCH",
                        "gate_bind",
                        "installed.sha256",
                        format!("installed entry {rel} invalid/missing: {e}"),
                    )
                })?;
                let got_h = file_sha_q17(
                    &fp,
                    "INSTALL_MANIFEST_MISMATCH",
                    "gate_bind",
                    "installed.sha256",
                )?;
                q17_require(
                    &got_h == want_h,
                    "INSTALL_MANIFEST_MISMATCH",
                    "gate_bind",
                    "installed.sha256",
                    format!("installed file {rel} sha256 {got_h} != manifest {want_h}"),
                )?;
            }
        }
    }
    Ok(entries.len())
}

/// Recursively verifies an evidence JSON leaf & its `artifacts[]` file entries (`D01_N06`, `D01_N07`, `D01_N11`).
/// Also checks external `evidence_root_sha256` when supplied and verifies any referenced `mutations.tsv`.
pub fn verify_evidence_bundle_closure(
    root: &Path,
    attempt_dir_rel: &str,
    audit_tsv_rel: &str,
    expected_root_sha256: Option<&str>,
) -> Q17Result<usize> {
    let audit_path = check_no_symlink_under(root, audit_tsv_rel)?;
    let audit_sha = file_sha_q17(&audit_path, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
    if let Some(pin) = expected_root_sha256 {
        q17_require(
            is_hex64(pin) && audit_sha == pin,
            "EVIDENCE_ROOT",
            "gate_root",
            "evidence_root_sha256",
            format!("audit root SHA {audit_sha} != externally pinned {pin}"),
        )?;
    }
    let audit_txt = fs::read_to_string(&audit_path).map_err(|e| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string())
    })?;
    let mut lines = audit_txt.lines().filter(|l| !l.trim().is_empty());
    let hdr = lines.next().ok_or_else(|| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", "empty audit.tsv")
    })?;
    q17_require(
        hdr == "issue\tevidence\tsha256",
        "REASON_MISMATCH",
        "audit_meta",
        "observed_reason",
        "bad audit.tsv header",
    )?;
    let mut verified_files = 1usize;
    let mut seen_hashes = BTreeSet::new();
    let mut seen_issues = BTreeSet::new();
    let mut seen_rel = BTreeSet::new();
    seen_rel.insert(audit_tsv_rel.to_owned());

    for l in lines {
        let cols: Vec<&str> = l.split('\t').collect();
        q17_require(
            cols.len() == 3,
            "REASON_MISMATCH",
            "audit_meta",
            "observed_reason",
            format!("bad audit.tsv row: {l}"),
        )?;
        let (iss, ev_name, want_sha) = (cols[0], cols[1], cols[2]);
        q17_require(
            seen_issues.insert(iss.to_owned()),
            "MUTATION_DUPLICATE",
            "gate_semantic",
            "mutations.id",
            format!("duplicate issue {iss} in audit.tsv"),
        )?;
        q17_require(
            ev_name == format!("{iss}.json") && is_hex64(want_sha),
            "EVIDENCE_PATH",
            "gate_closure",
            "artifacts.path",
            format!("invalid evidence entry {ev_name}"),
        )?;
        q17_require(
            seen_hashes.insert(want_sha.to_owned()),
            "EVIDENCE_HASH",
            "gate_hash",
            "artifact_sha256",
            format!("duplicate evidence JSON sha256 across issues for {iss}"),
        )?;
        let ev_rel = format!("{attempt_dir_rel}/{ev_name}");
        let ev_path = check_no_symlink_under(root, &ev_rel)?;
        let got_sha = file_sha_q17(&ev_path, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
        q17_require(
            got_sha == want_sha,
            "EVIDENCE_HASH",
            "gate_hash",
            "artifact_sha256",
            format!("{ev_rel} sha256 mismatch: {got_sha} != {want_sha}"),
        )?;
        let doc = read_strict_json(&ev_path).map_err(|e| {
            q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e)
        })?;
        let obj = doc.as_object().ok_or_else(|| {
            q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", format!("{ev_rel} not object"))
        })?;
        for &fld in REQUIRED_JSON_FIELDS {
            q17_require(
                obj.contains_key(fld),
                "EVIDENCE_MISSING",
                "gate_closure",
                "artifacts.file",
                format!("{ev_rel} missing field {fld}"),
            )?;
        }
        let arts = doc["artifacts"].as_array().ok_or_else(|| {
            q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", format!("{ev_rel} artifacts not array"))
        })?;
        for a in arts {
            let af = a["file"].as_str().ok_or_else(|| {
                q17_err("EVIDENCE_PATH", "gate_closure", "artifacts.path", format!("{ev_rel} artifact missing file"))
            })?;
            q17_require(
                is_canonical_rel_path(af) && !af.contains('/'),
                "EVIDENCE_PATH",
                "gate_closure",
                "artifacts.path",
                format!("{ev_rel} artifact invalid filename: {af}"),
            )?;
            let child_rel = format!("{attempt_dir_rel}/{af}");
            let child_path = check_no_symlink_under(root, &child_rel)?;
            let want_bytes = a["bytes"].as_u64().ok_or_else(|| {
                q17_err("EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("{child_rel} missing bytes"))
            })?;
            let child_len = fs::symlink_metadata(&child_path)
                .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?
                .len();
            let child_want_sha = a["sha256"].as_str().ok_or_else(|| {
                q17_err("EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("{child_rel} missing sha256"))
            })?;
            let child_got_sha = file_sha_q17(&child_path, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
            q17_require(
                child_len == want_bytes && is_hex64(child_want_sha) && child_got_sha == child_want_sha,
                "EVIDENCE_HASH",
                "gate_hash",
                "artifact_sha256",
                format!("{child_rel} bytes/sha mismatch"),
            )?;
            if af == "mutations.tsv" && seen_rel.insert(child_rel.clone()) {
                verify_mutations_tsv_file(&child_path, None)?;
            }
            verified_files += 1;
        }
        verified_files += 1;
    }
    Ok(verified_files)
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

fn check_no_host_paths_dir(dir: &Path) -> Q17Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))? {
        let entry = entry.map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
        let p = entry.path();
        let ft = entry.file_type().map_err(|e| q17_err("EVIDENCE_PATH", "gate_closure", "artifacts.path", e.to_string()))?;
        if ft.is_symlink() {
            return Err(q17_err("EVIDENCE_PATH", "gate_closure", "artifacts.path", format!("symlink in {}", p.display())));
        }
        if ft.is_dir() {
            check_no_host_paths_dir(&p)?;
        } else if ft.is_file() {
            if let Ok(txt) = fs::read_to_string(&p) {
                q17_require(
                    !contains_leaked_host_path(&txt),
                    "HOST_PATH_LEAK",
                    "gate_closure",
                    "artifacts.path",
                    format!("host path leaked in {}", p.display()),
                )?;
            }
        }
    }
    Ok(())
}

pub fn inventory_entries(root: &Path, path: &Path) -> Q17Result<BTreeSet<String>> {
    let s = fs::read_to_string(path).map_err(|e| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", format!("{}: {e}", path.display()))
    })?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (h, name) = line.split_once("  ").ok_or_else(|| {
            q17_err("CANDIDATE_HASH", "gate_hash", "candidate.sha256", "malformed inventory line")
        })?;
        q17_require(
            !is_forbidden_candidate_entry(name),
            "EVIDENCE_PATH",
            "gate_closure",
            "artifacts.path",
            format!("circular/post-freeze entry forbidden in candidate.sha256: {name}"),
        )?;
        q17_require(
            is_canonical_rel_path(name),
            "EVIDENCE_PATH",
            "gate_closure",
            "artifacts.path",
            format!("invalid path in candidate.sha256: {name}"),
        )?;
        q17_require(
            found.insert(name.to_owned()),
            "INVENTORY_DUPLICATE",
            "gate_closure",
            "candidate.sha256",
            format!("duplicate entry in candidate.sha256: {name}"),
        )?;
        let full = check_no_symlink_under(root, name)?;
        let got = file_sha_q17(&full, "CANDIDATE_HASH", "gate_hash", "candidate.sha256")?;
        q17_require(
            is_hex64(h) && got == h,
            "CANDIDATE_HASH",
            "gate_hash",
            "candidate.sha256",
            format!("changed candidate file SHA-256: {name}"),
        )?;
    }
    q17_require(
        !found.is_empty(),
        "EVIDENCE_MISSING",
        "gate_closure",
        "artifacts.file",
        "empty candidate.sha256",
    )?;
    for &req in REQUIRED_STATIC_IN_CANDIDATE {
        q17_require(
            found.contains(req),
            "EVIDENCE_MISSING",
            "gate_closure",
            "artifacts.file",
            format!("candidate.sha256 missing required entry: {req}"),
        )?;
    }
    Ok(found)
}

#[allow(clippy::type_complexity)]
fn load_dag(root: &Path) -> Q17Result<(Vec<String>, BTreeMap<String, Vec<String>>, BTreeMap<String, Vec<String>>)> {
    let dag_p = check_no_symlink_under(root, DAG_FILE)?;
    let text = fs::read_to_string(&dag_p)
        .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let hdr = lines.next().ok_or_else(|| q17_err("DAG_INVALID", "gate_closure", "DAG.tsv", "empty DAG"))?;
    q17_require(hdr == "id\tdeps\ttitle", "DAG_INVALID", "gate_closure", "DAG.tsv", "bad DAG header")?;
    let mut nodes = Vec::new();
    let mut node_set = BTreeSet::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for l in lines {
        let c: Vec<&str> = l.split('\t').collect();
        q17_require(c.len() == 3 && !c[2].is_empty(), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("bad DAG row: {l}"))?;
        let id = c[0].to_owned();
        q17_require(node_set.insert(id.clone()), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("dup DAG node: {id}"))?;
        nodes.push(id.clone());
        dependents.entry(id.clone()).or_default();
        let mut deps = Vec::new();
        let mut ds_seen = BTreeSet::new();
        if c[1] != "-" {
            for dep in c[1].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                q17_require(ds_seen.insert(dep.to_owned()), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("dup edge {dep}->{id}"))?;
                deps.push(dep.to_owned());
            }
        }
        deps_map.insert(id, deps);
    }
    q17_require(nodes.len() == 30, "DAG_INVALID", "gate_closure", "DAG.tsv", format!("expected 30 DAG nodes, got {}", nodes.len()))?;
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    for id in &nodes {
        for dep in &deps_map[id] {
            q17_require(node_set.contains(dep), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("unknown dep {dep}"))?;
            dependents.entry(dep.clone()).or_default().push(id.clone());
        }
        indeg.insert(id.clone(), deps_map[id].len());
    }
    let mut q: VecDeque<String> = indeg.iter().filter(|(_, &d)| d == 0).map(|(k, _)| k.clone()).collect();
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        for v in &dependents[&u] {
            let deg = indeg.get_mut(v).unwrap();
            *deg -= 1;
            if *deg == 0 {
                q.push_back(v.clone());
            }
        }
    }
    q17_require(visited == nodes.len(), "DAG_INVALID", "gate_closure", "DAG.tsv", "cycle in DAG.tsv")?;
    Ok((nodes, deps_map, dependents))
}

fn is_reachable(dependents: &BTreeMap<String, Vec<String>>, src: &str, dst: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::new();
    seen.insert(src);
    q.push_back(src);
    while let Some(u) = q.pop_front() {
        if let Some(ch) = dependents.get(u) {
            for v in ch {
                if v == dst {
                    return true;
                }
                if seen.insert(v.as_str()) {
                    q.push_back(v.as_str());
                }
            }
        }
    }
    false
}

fn load_required_issues(
    root: &Path,
    nodes: &[String],
    dependents: &BTreeMap<String, Vec<String>>,
) -> Q17Result<BTreeMap<String, BTreeSet<String>>> {
    let node_set: BTreeSet<&str> = nodes.iter().map(String::as_str).collect();
    let iss_p = check_no_symlink_under(root, ISSUES_FILE)?;
    let text = fs::read_to_string(&iss_p)
        .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    q17_require(lines.next() == Some("issue\tname\troute"), "DAG_INVALID", "gate_closure", "DAG.tsv", "bad ISSUES header")?;
    let mut req: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for n in nodes {
        req.entry(n.clone()).or_default().insert("NODE".to_owned());
    }
    let mut seen_i = BTreeSet::new();
    for l in lines {
        let c: Vec<&str> = l.split('\t').collect();
        q17_require(c.len() == 3, "DAG_INVALID", "gate_closure", "DAG.tsv", format!("bad ISSUES row: {l}"))?;
        q17_require(seen_i.insert(c[0].to_owned()), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("dup issue {}", c[0]))?;
        let path: Vec<&str> = c[2].split_whitespace().collect();
        q17_require(!path.is_empty(), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("empty issue route {}", c[0]))?;
        for &n in &path {
            q17_require(node_set.contains(n), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("unknown issue node {n}"))?;
            req.entry(n.to_owned()).or_default().insert(c[0].to_owned());
        }
        for pair in path.windows(2) {
            q17_require(
                pair[0] != pair[1] && is_reachable(dependents, pair[0], pair[1]),
                "DAG_INVALID",
                "gate_closure",
                "DAG.tsv",
                format!("disconnected issue route {} at {}->{}", c[0], pair[0], pair[1]),
            )?;
        }
    }
    q17_require(seen_i.len() == 9, "DAG_INVALID", "gate_closure", "DAG.tsv", "expected 9 Q17 issues")?;
    Ok(req)
}

fn single_marker<'a>(txt: &'a str, prefix: &str, ctx: &str) -> Q17Result<&'a str> {
    let hits: Vec<&str> = txt.lines().filter_map(|l| l.strip_prefix(prefix)).collect();
    q17_require(
        hits.len() == 1,
        "MARKER_DUPLICATE",
        "gate_closure",
        "report.md",
        format!("{ctx}: expected exactly one '{prefix}' marker, got {}", hits.len()),
    )?;
    Ok(hits[0])
}

#[allow(clippy::type_complexity)]
fn replay_events(root: &Path) -> Q17Result<(BTreeMap<String, (u64, String)>, BTreeMap<String, BTreeSet<String>>)> {
    let (nodes, deps_map, dependents) = load_dag(root)?;
    let node_set: BTreeSet<&str> = nodes.iter().map(String::as_str).collect();
    let req_issues = load_required_issues(root, &nodes, &dependents)?;
    let ev_p = check_no_symlink_under(root, EVENTS_FILE)?;
    let ev_text = fs::read_to_string(&ev_p)
        .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
    q17_require(
        ev_text.is_empty() || ev_text.ends_with('\n'),
        "EVIDENCE_HASH",
        "gate_hash",
        "artifact_sha256",
        "truncated events.tsv",
    )?;
    let mut next_att: BTreeMap<String, u64> = BTreeMap::new();
    let mut active: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for raw in ev_text.lines().filter(|l| !l.trim().is_empty()) {
        let cols: Vec<&str> = raw.split('\t').collect();
        q17_require(cols.len() == 4, "ATTEMPT_SEQUENCE", "gate_closure", "events.tsv", format!("bad row: {raw}"))?;
        let (id, att_s, state, want_sha) = (cols[0], cols[1], cols[2], cols[3]);
        q17_require(node_set.contains(id), "DAG_INVALID", "gate_closure", "DAG.tsv", format!("unknown node {id}"))?;
        let att: u64 = att_s.parse().map_err(|_| q17_err("ATTEMPT_SEQUENCE", "gate_closure", "events.tsv", raw))?;
        let exp_att = next_att.get(id).copied().unwrap_or(1);
        q17_require(att == exp_att, "ATTEMPT_SEQUENCE", "gate_closure", "events.tsv", format!("{id}: got {att}, want {exp_att}"))?;
        next_att.insert(id.to_owned(), att + 1);
        q17_require(matches!(state, "PASS" | "FAIL" | "BLOCKED" | "REOPEN"), "ATTEMPT_SEQUENCE", "gate_closure", "events.tsv", format!("bad state {state}"))?;
        q17_require(is_hex64(want_sha), "EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("bad report sha for {id}/{att}"))?;
        if state == "REOPEN" {
            q17_require(active.contains_key(id), "ATTEMPT_SEQUENCE", "gate_closure", "events.tsv", format!("REOPEN on inactive node {id}"))?;
        }
        let rep_rel = format!("{Q}/{id}/{att}/report.md");
        let rep_path = check_no_symlink_under(root, &rep_rel)?;
        let got_sha = file_sha_q17(&rep_path, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
        q17_require(got_sha == want_sha, "EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("report sha mismatch for {id}/{att}"))?;
        let rep_txt = fs::read_to_string(&rep_path)
            .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
        q17_require(
            rep_txt.lines().next() == Some(format!("# {id} {att} {state}").as_str()),
            "VERDICT_METADATA",
            "gate_schema",
            "evidence.verdict",
            format!("report header mismatch for {id}/{att}"),
        )?;
        if state == "PASS" {
            let mut ps = Vec::new();
            for dep in &deps_map[id] {
                let (d_att, d_sha) = active.get(dep).ok_or_else(|| {
                    q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", format!("{id}/{att} missing active parent {dep}"))
                })?;
                ps.push(format!("{dep}@{d_att}@{d_sha}"));
            }
            let parents_str = if ps.is_empty() { "-".to_owned() } else { ps.join(",") };
            let got_p = single_marker(&rep_txt, "Q17-PARENTS ", &format!("{id}/{att}"))?;
            q17_require(got_p == parents_str, "CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", format!("Q17-PARENTS mismatch for {id}/{att}"))?;
            let att_dir = format!("{Q}/{id}/{att}");
            let audit_rel = format!("{att_dir}/audit.tsv");
            let audit_p = check_no_symlink_under(root, &audit_rel)?;
            let audit_sha = file_sha_q17(&audit_p, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
            let got_a = single_marker(&rep_txt, "Q17-AUDIT ", &format!("{id}/{att}"))?;
            q17_require(got_a == audit_sha, "EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("Q17-AUDIT mismatch for {id}/{att}"))?;
            let files_rel = format!("{att_dir}/files.tsv");
            let files_p = check_no_symlink_under(root, &files_rel)?;
            let files_sha = file_sha_q17(&files_p, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
            let got_f = single_marker(&rep_txt, "Q17-FILES ", &format!("{id}/{att}"))?;
            q17_require(got_f == files_sha, "EVIDENCE_HASH", "gate_hash", "artifact_sha256", format!("Q17-FILES mismatch for {id}/{att}"))?;
            // NIT 2: parse files.tsv and verify every listed file matches disk with zero unlisted extras.
            let files_txt = fs::read_to_string(&files_p)
                .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
            let mut flines = files_txt.lines().filter(|l| !l.trim().is_empty());
            q17_require(
                flines.next() == Some("file\tsha256"),
                "REASON_MISMATCH",
                "audit_meta",
                "observed_reason",
                format!("{id}/{att} bad files.tsv header"),
            )?;
            let mut listed_files = BTreeSet::new();
            for fl in flines {
                let fc: Vec<&str> = fl.split('\t').collect();
                q17_require(
                    fc.len() == 2
                        && is_canonical_rel_path(fc[0])
                        && !fc[0].contains('/')
                        && fc[0] != "report.md"
                        && fc[0] != "files.tsv"
                        && is_hex64(fc[1]),
                    "EVIDENCE_PATH",
                    "gate_closure",
                    "artifacts.path",
                    format!("{id}/{att} invalid files.tsv entry: {fl}"),
                )?;
                q17_require(
                    listed_files.insert(fc[0].to_owned()),
                    "INVENTORY_DUPLICATE",
                    "gate_closure",
                    "artifacts.path",
                    format!("{id}/{att} duplicate files.tsv entry: {}", fc[0]),
                )?;
                let fp = check_no_symlink_under(root, &format!("{att_dir}/{}", fc[0]))?;
                let got_fh = file_sha_q17(&fp, "EVIDENCE_HASH", "gate_hash", "artifact_sha256")?;
                q17_require(
                    got_fh == fc[1],
                    "EVIDENCE_HASH",
                    "gate_hash",
                    "artifact_sha256",
                    format!("{id}/{att}/{} sha256 mismatch vs files.tsv", fc[0]),
                )?;
            }
            for ent in fs::read_dir(root.join(&att_dir))
                .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?
            {
                let ent = ent.map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
                let name = ent.file_name().to_string_lossy().into_owned();
                if name == "report.md" || name == "files.tsv" {
                    continue;
                }
                q17_require(
                    listed_files.contains(&name),
                    "EVIDENCE_MISSING",
                    "gate_closure",
                    "artifacts.file",
                    format!("{id}/{att} unlisted extra file {name} absent from files.tsv"),
                )?;
            }
            verify_evidence_bundle_closure(root, &att_dir, &audit_rel, None)?;
            // Check exact required issue set
            let audit_txt = fs::read_to_string(&audit_p)
                .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
            let got_issues: BTreeSet<String> = audit_txt
                .lines()
                .skip(1)
                .filter(|l| !l.trim().is_empty())
                .filter_map(|l| l.split('\t').next().map(str::to_owned))
                .collect();
            q17_require(
                got_issues == req_issues[id],
                "EVIDENCE_MISSING",
                "gate_closure",
                "artifacts.file",
                format!("{id}/{att} audit.tsv issues mismatch"),
            )?;
            // Verify every evidence JSON verdict rule (no REPRODUCED outside B01-B03 issue JSON)
            for iss in &got_issues {
                let doc = read_strict_json(&root.join(format!("{att_dir}/{iss}.json")))
                    .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
                let ok_v = doc["verdict"].as_str() == Some("PASS")
                    || (matches!(id, "B01" | "B02" | "B03")
                        && iss != "NODE"
                        && doc["verdict"].as_str() == Some("REPRODUCED"));
                q17_require(
                    doc["node"].as_str() == Some(id)
                        && doc["attempt"].as_u64() == Some(att)
                        && doc["issue"].as_str() == Some(iss.as_str())
                        && doc["parents"].as_str() == Some(parents_str.as_str())
                        && ok_v,
                    "VERDICT_METADATA",
                    "gate_schema",
                    "evidence.verdict",
                    format!("{id}/{att}/{iss}.json metadata/verdict invalid"),
                )?;
            }
        }
        // Invalidate node and descendants
        let mut q = VecDeque::new();
        let mut seen = BTreeSet::new();
        q.push_back(id.to_owned());
        seen.insert(id.to_owned());
        while let Some(cur) = q.pop_front() {
            active.remove(&cur);
            if let Some(ch) = dependents.get(&cur) {
                for v in ch {
                    if seen.insert(v.clone()) {
                        q.push_back(v.clone());
                    }
                }
            }
        }
        if state == "PASS" {
            active.insert(id.to_owned(), (att, want_sha.to_owned()));
        }
    }
    Ok((active, req_issues))
}

pub fn validate_plan(root: &Path, p: &Value, require_approved: bool) -> Q17Result<()> {
    let plan_p = check_no_symlink_under(root, crate::qim_plan::AUTHORITY)?;
    let plan_on_disk = read_strict_json(&plan_p)
        .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
    q17_require(
        plan_on_disk == *p,
        "STRICT_JSON_ERROR",
        "gate_schema",
        "json_strict",
        "PLAN differs from strict JSON",
    )?;
    let prior_p = check_no_symlink_under(root, PRIOR)?;
    let prior_sha = file_sha_q17(&prior_p, "CANDIDATE_HASH", "gate_hash", "candidate.sha256")?;
    q17_require(
        prior_sha == PREVIOUS_SHA,
        "CANDIDATE_HASH",
        "gate_hash",
        "candidate.sha256",
        "missing or altered PLAN_1_5_5 baseline",
    )?;
    let mut expected = read_strict_json(&prior_p)
        .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.6");
    expected["q17_prior_plan"] = json!(PRIOR);
    expected["q17_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q17_evidence") {
        expected["q17_evidence"] = ev.clone();
        expected["q17_evidence_sha256"] = p.get("q17_evidence_sha256").cloned().ok_or_else(|| {
            q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", "missing q17_evidence_sha256")
        })?;
    }
    if accepted {
        let ap_path = check_no_symlink_under(root, APPROVAL_FILE)?;
        let ap_sha = file_sha_q17(&ap_path, "EVIDENCE_MISSING", "gate_closure", "artifacts.file")?;
        expected["q17_approval_sha256"] = json!(ap_sha);
        let ap = read_strict_json(&ap_path)
            .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
        let pin = p["q17_evidence_sha256"].as_str().ok_or_else(|| {
            q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", "missing q17_evidence_sha256")
        })?;
        q17_require(
            ap["version"] == "1.5.6"
                && ap["candidate"] == pin
                && ap["status"] == "APPROVED"
                && ap["rollback_version"] == "1.5.5",
            "CANDIDATE_MISMATCH",
            "gate_bind",
            "approval.candidate",
            "invalid Q17 approval record or prior-version receipt reused",
        )?;
    }
    q17_require(
        expected == *p,
        "CANDIDATE_MISMATCH",
        "gate_bind",
        "approval.candidate",
        "v1.5.6 PLAN diverged from retained PLAN_1_5_5",
    )?;
    if require_approved && !accepted {
        return Err(q17_err(
            "EVIDENCE_MISSING",
            "gate_closure",
            "artifacts.file",
            "Q17 release requires V03 approval (approval missing)",
        ));
    }
    // Preserve prior v1.5.5/v1.5.4/v1.5.3 retained chain check.
    q16_gate::validate_retained(root)
        .map_err(|e| q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", e))?;
    Ok(())
}

/// Computes a deterministic SHA-256 over the full sorted `candidate.sha256` bytes.
pub fn compute_candidate_root_sha(root: &Path) -> Q17Result<String> {
    let cand = check_no_symlink_under(root, CANDIDATE_FILE)?;
    let bytes = fs::read(&cand).map_err(|e| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string())
    })?;
    Ok(sha(&bytes))
}

#[derive(Clone, Debug, Default)]
pub struct GateOptions<'a> {
    pub require_approved: bool,
    pub evidence_root_sha256: Option<&'a str>,
    pub installed_manifest: Option<(&'a Path, &'a str)>,
}

/// Semantically audits `service.tsv` against Q15 mixed_closure baselines (`M23`).
pub fn check_service_tsv_q17(root: &Path, svc_path: &Path) -> Q17Result<()> {
    let svc_err = |msg: String| q17_err("SERVICE_GATE_FAILED", "gate_semantic", "service.tsv", msg);
    let txt = fs::read_to_string(svc_path).map_err(|e| svc_err(format!("read service.tsv: {e}")))?;
    let mut lines = txt.lines().filter(|l| !l.trim().is_empty());
    let hdr: Vec<&str> = lines
        .next()
        .ok_or_else(|| svc_err("empty service.tsv".into()))?
        .split('\t')
        .collect();
    let col = |n: &str| -> Q17Result<usize> {
        hdr.iter()
            .position(|&h| h == n)
            .ok_or_else(|| svc_err(format!("missing service.tsv col {n}")))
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
    let q15_p = check_no_symlink_under(root, "results/q15_release/C06/2/service.tsv")
        .map_err(|e| svc_err(format!("missing Q15 service baseline: {e}")))?;
    let q15_txt = fs::read_to_string(&q15_p)
        .map_err(|e| svc_err(format!("read Q15 service.tsv: {e}")))?;
    let mut q15_lines = q15_txt.lines().filter(|l| !l.trim().is_empty());
    let q15_hdr: Vec<&str> = q15_lines
        .next()
        .ok_or_else(|| svc_err("empty Q15 service.tsv".into()))?
        .split('\t')
        .collect();
    let qcol = |n: &str| -> Q17Result<usize> {
        q15_hdr
            .iter()
            .position(|&h| h == n)
            .ok_or_else(|| svc_err(format!("missing Q15 col {n}")))
    };
    let (qa, qg, qp95, qmax) = (
        qcol("arm")?,
        qcol("grid")?,
        qcol("d2d_p95_s")?,
        qcol("max_wait_s")?,
    );
    let mut q15_ref: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for l in q15_lines {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() == q15_hdr.len() && c[qa] == "mixed_closure" {
            let p95: f64 = c[qp95].parse().map_err(|_| svc_err("bad Q15 p95".into()))?;
            let mx: f64 = c[qmax].parse().map_err(|_| svc_err("bad Q15 max_wait".into()))?;
            q15_ref.insert(c[qg].to_owned(), (p95, mx));
        }
    }
    let mut seen_mixed = BTreeSet::new();
    let mut legacy_locked = 0usize;
    for l in lines {
        let c: Vec<&str> = l.split('\t').collect();
        q17_require(
            c.len() == hdr.len(),
            "SERVICE_GATE_FAILED",
            "gate_semantic",
            "service.tsv",
            format!("malformed service.tsv row: {l}"),
        )?;
        if c[ia] == "mixed_closure" {
            seen_mixed.insert(c[ig].to_owned());
            let (ref_p95, ref_max) = q15_ref
                .get(c[ig])
                .copied()
                .ok_or_else(|| svc_err(format!("missing Q15 baseline for grid {}", c[ig])))?;
            let p95: f64 = c[ip95]
                .parse()
                .map_err(|_| svc_err("bad p95 in service.tsv".into()))?;
            let mx: f64 = c[imax]
                .parse()
                .map_err(|_| svc_err("bad max_wait in service.tsv".into()))?;
            q17_require(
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
                "SERVICE_GATE_FAILED",
                "gate_semantic",
                "service.tsv",
                format!("mixed_closure gate failed for {}", c[ig]),
            )?;
        } else if c[ia] == "mixed_closure_legacy_off" && c[il].parse::<u64>().unwrap_or(0) > 0 {
            legacy_locked += 1;
        }
    }
    q17_require(
        seen_mixed.len() == 2 && legacy_locked == 2,
        "SERVICE_GATE_FAILED",
        "gate_semantic",
        "service.tsv",
        "incomplete mixed/legacy controls in service.tsv",
    )?;
    Ok(())
}

/// Re-verifies raw semantic payloads for active `C07`+`C08` (dual-grid `J01`),
/// `C09/service.tsv` (`M23`), and `C10/profile.json` (`M35`, `M36`, explicit `6P` fields).
fn check_raw_artifacts_q17(
    root: &Path,
    active_pass: &BTreeMap<String, (u64, String)>,
) -> Q17Result<()> {
    let att_path = |node: &str, name: &str| -> Q17Result<std::path::PathBuf> {
        let (att, _) = active_pass.get(node).ok_or_else(|| {
            q17_err(
                "CANDIDATE_MISMATCH",
                "gate_bind",
                "approval.candidate",
                format!("missing active PASS for {node}"),
            )
        })?;
        check_no_symlink_under(root, &format!("{Q}/{node}/{att}/{name}"))
    };
    // 1. Dual-grid J01 causal bundles
    for g in ["coarse", "fine"] {
        let dom = att_path("C07", &format!("{g}_domain.json"))?;
        let pref = att_path("C07", &format!("{g}_prefix.json"))?;
        let br = att_path("C08", &format!("{g}_branches.tsv"))?;
        let minp = att_path("C08", &format!("{g}_minimum.json"))?;
        crate::q17_causal::verify_causal_bundle_q17(&dom, &pref, &br, &minp)?;
    }
    // 2. Active C09 service.tsv (M23)
    let svc_p = att_path("C09", "service.tsv")?;
    check_service_tsv_q17(root, &svc_p)?;
    // 3. Active C10 profile.json (M35 PURE_RUST_VIOLATION, M36 CLEAN_FINISH_FAILED, explicit 6P)
    let prof_p = att_path("C10", "profile.json")?;
    crate::q17_perf::verify_perf_file_q17(&prof_p, None, true)?;
    let prof_doc = read_strict_json(&prof_p)
        .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
    let lanes = prof_doc["lanes"].as_object().ok_or_else(|| {
        q17_err("PERF_ARM_MISSING", "perf_coverage", "summary.arms", "profile.json missing lanes")
    })?;
    for req_lane in ["coarse", "fine"] {
        let lane = lanes.get(req_lane).ok_or_else(|| {
            q17_err("PERF_ARM_MISSING", "perf_coverage", "summary.arms", format!("missing lane {req_lane}"))
        })?;
        let runs = lane.get("runs").and_then(Value::as_array).ok_or_else(|| {
            q17_err("CLEAN_FINISH_FAILED", "gate_semantic", "profile.6P", format!("lane {req_lane} missing runs array"))
        })?;
        let r6p = runs.iter().find(|r| r["slot"].as_str() == Some("6P")).ok_or_else(|| {
            q17_err("CLEAN_FINISH_FAILED", "gate_semantic", "profile.6P", format!("lane {req_lane} missing 6P run"))
        })?;
        q17_require(
            r6p.get("locked_end").and_then(Value::as_u64) == Some(0)
                && r6p.get("on_road_end").and_then(Value::as_u64) == Some(0),
            "CLEAN_FINISH_FAILED",
            "gate_semantic",
            "profile.6P",
            format!("lane {req_lane} 6P run missing or nonzero locked_end/on_road_end"),
        )?;
    }
    Ok(())
}

fn load_preregister_keys(
    root: &Path,
    active_pass: &BTreeMap<String, (u64, String)>,
) -> Q17Result<BTreeSet<String>> {
    let (r10_att, _) = active_pass.get("R10").ok_or_else(|| {
        q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", "missing active PASS for R10")
    })?;
    let p = check_no_symlink_under(root, &format!("{Q}/R10/{r10_att}/preregister.tsv"))?;
    let txt = fs::read_to_string(&p)
        .map_err(|e| q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", e.to_string()))?;
    let mut lines = txt.lines().filter(|l| !l.trim().is_empty());
    let hdr = lines.next().ok_or_else(|| {
        q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", "empty preregister.tsv")
    })?;
    q17_require(
        hdr.starts_with("key\t"),
        "REASON_MISMATCH",
        "audit_meta",
        "observed_reason",
        "bad preregister.tsv header",
    )?;
    let mut keys = BTreeSet::new();
    for l in lines {
        let k = l.split('\t').next().unwrap_or("").trim();
        q17_require(!k.is_empty(), "MUTATION_MISSING", "gate_semantic", "mutations.id", "blank preregister key")?;
        keys.insert(k.to_owned());
    }
    Ok(keys)
}

/// Full Q17 (`v1.5.6`) release gate verification.
pub fn validate(root: &Path, p: &Value, opts: GateOptions<'_>) -> Q17Result<usize> {
    validate_plan(root, p, opts.require_approved)?;
    let cand_path = check_no_symlink_under(root, CANDIDATE_FILE)?;
    let cand_sha = file_sha_q17(&cand_path, "CANDIDATE_HASH", "gate_hash", "candidate.sha256")?;
    let pin = p["q17_evidence_sha256"].as_str().ok_or_else(|| {
        q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", "missing q17_evidence_sha256")
    })?;
    q17_require(
        p["q17_evidence"] == CANDIDATE_FILE && cand_sha == pin,
        "CANDIDATE_MISMATCH",
        "gate_bind",
        "approval.candidate",
        "candidate.sha256 pin mismatch",
    )?;
    if let Some(ext_root) = opts.evidence_root_sha256 {
        q17_require(
            is_hex64(ext_root) && cand_sha == ext_root,
            "EVIDENCE_ROOT",
            "gate_root",
            "evidence_root_sha256",
            format!("candidate root SHA {cand_sha} != externally pinned {ext_root}"),
        )?;
    }
    let found = inventory_entries(root, &cand_path)?;
    let (active_pass, _req_issues) = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        q17_require(
            active_pass.contains_key(id),
            "CANDIDATE_MISMATCH",
            "gate_bind",
            "approval.candidate",
            format!("missing active PASS for pre-freeze node {id}"),
        )?;
    }
    check_no_host_paths_dir(&root.join(A))?;
    for (id, (att, _)) in &active_pass {
        check_no_host_paths_dir(&root.join(format!("{Q}/{id}/{att}")))?;
    }
    // Check installed manifest if supplied externally.
    if let Some((im_path, im_pin)) = opts.installed_manifest {
        verify_installed_manifest(im_path, im_pin)?;
    }
    // Semantically re-verify active raw tables (J01 dual-grid, C09 service.tsv, C10 profile.json).
    check_raw_artifacts_q17(root, &active_pass)?;
    // If V02 is active, require mutations.tsv and enforce all 125 preregistered R10 keys!
    if let Some((v02_att, _)) = active_pass.get("V02") {
        let mut_p = check_no_symlink_under(root, &format!("{Q}/V02/{v02_att}/mutations.tsv"))?;
        let prereg_keys = load_preregister_keys(root, &active_pass)?;
        verify_mutations_tsv_file(&mut_p, Some(&prereg_keys))?;
    }
    if opts.require_approved {
        let ap_p = check_no_symlink_under(root, APPROVAL_FILE)?;
        let ap = read_strict_json(&ap_p)
            .map_err(|e| q17_err("STRICT_JSON_ERROR", "gate_schema", "json_strict", e))?;
        let active_map = ap["active_attempts"].as_object().ok_or_else(|| {
            q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", "approval.json missing active_attempts")
        })?;
        for &id in APPROVAL_NODES {
            let (att, s) = active_pass.get(id).ok_or_else(|| {
                q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", format!("approval missing active {id}"))
            })?;
            let ent = active_map.get(id).ok_or_else(|| {
                q17_err("EVIDENCE_MISSING", "gate_closure", "artifacts.file", format!("approval missing active_attempts.{id}"))
            })?;
            q17_require(
                ent["attempt"].as_u64() == Some(*att) && ent["report_sha256"].as_str() == Some(s.as_str()),
                "CANDIDATE_MISMATCH",
                "gate_bind",
                "approval.candidate",
                format!("approval active_attempts.{id} mismatch"),
            )?;
        }
        q17_require(
            active_pass.contains_key("V03"),
            "CANDIDATE_MISMATCH",
            "gate_bind",
            "approval.candidate",
            "approved release requires active V03 PASS",
        )?;
        let inst_sha = ap["installed_sha256"].as_str().ok_or_else(|| {
            q17_err("INSTALL_MANIFEST_MISMATCH", "gate_bind", "installed.sha256", "approval missing installed_sha256")
        })?;
        q17_require(
            is_hex64(inst_sha),
            "INSTALL_MANIFEST_MISMATCH",
            "gate_bind",
            "installed.sha256",
            "approval installed_sha256 not 64-hex",
        )?;
        if let Some((im_path, _)) = opts.installed_manifest {
            verify_installed_manifest(im_path, inst_sha)?;
        }
    }
    Ok(found.len())
}
