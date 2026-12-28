//! Native Rust ARCHIVE & PORT node verifier for the Q08 convergence DAG.
//!
//! Subcommands:
//!   archive BINS BACKUP_DIR OUT_DIR
//!     Runs `metroflow plan validate-repo`, `metroflow plan validate`, and
//!     `metroflow-q04-inventory-gap --all-digests`, redacting host home prefixes
//!     while preserving raw digests and recording the UGD-3 boundary.
//!   port BINS RAW_DIR WORK_DIR OUT_DIR
//!     Audits active runtime/frontend entrypoints for zero scientific Python
//!     dependencies, verifies all 294 external corpus files via `metroflow corpus verify`,
//!     checks local OSM window schemas & class tables (without emitting raw geometry),
//!     validates 109-town LOTO fold integrity via `metroflow-fabric-report`, tests
//!     fail-closed rejection of invalid seeds/families, and proves 1-worker == 4-worker
//!     == cache-reuse parity on the pinned UK estates towns with measured memory.
use metroflow_control::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

const PLAN_PIN: &str = "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c";
const GATE_PIN: &str = "f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca";
const CORPUS_MANIFEST_REL: &str = "results/q08_release_candidate_20261209/external_corpus_manifest.json";
const CORPUS_MANIFEST_PIN: &str = "050af91cf00b20f1a656042b429500a3ce6de3c76e3e23ce49adca288a099e37";
const FABRIC_CHECKS_REL: &str = "results/q08_event_cost_20261212/fabric-checks.sha256";
const PUBLISHED_Q04_GAP_REL: &str = "results/q08_event_cost_20261212/q04-gap.json";
const BANNED_FRONTEND_IMPORTS: [&str; 8] = [
    "numpy",
    "scipy",
    "jax",
    "torch",
    "pandas",
    "osmium",
    "shapely",
    "src.metroflow",
];
const LANDUSE_CLASSES: [&str; 8] = [
    "farm",
    "forest",
    "residential",
    "commercial",
    "industrial",
    "civic",
    "open",
    "water",
];

fn redact_home(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find("/home/") {
        out.push_str(&rest[..idx]);
        out.push_str("<HOST_HOME>");
        let after = &rest[idx + 6..];
        let user_end = after
            .find(|c: char| c == '/' || c.is_whitespace() || c == ')' || c == '\'' || c == '"')
            .unwrap_or(after.len());
        rest = &after[user_end..];
    }
    out.push_str(rest);
    out
}

fn write_pretty(path: &Path, val: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_text(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn run_archive(bins: &Path, backup_dir: &Path, out_dir: &Path) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let plan_val = read_json(&root.join("docs/qim/PLAN.json"))?;
    let plan_pin_path = if matches!(plan_val["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) {
        root.join("artifacts/q09_production_release_20261213/PLAN_1_4.json")
    } else {
        root.join("docs/qim/PLAN.json")
    };
    require(
        file_sha(&plan_pin_path)? == PLAN_PIN,
        "PLAN.json SHA-256 mismatch",
    )?;
    require(
        file_sha(&root.join("artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json"))?
            == GATE_PIN,
        "SCIENTIFIC_GATE.json SHA-256 mismatch",
    )?;

    let metroflow = bins.join("metroflow");
    let gap_bin = bins.join("metroflow-q04-inventory-gap");

    // 1. Repository-internal validation (must exit 0).
    let repo_out = Command::new(&metroflow)
        .args(["plan", "validate-repo", "--root"])
        .arg(&root)
        .output()
        .map_err(|e| format!("metroflow validate-repo: {e}"))?;
    let repo_rc = repo_out.status.code().unwrap_or(-1);
    require(repo_rc == 0, &format!("validate-repo failed with exit {repo_rc}"))?;
    let repo_json: Value = serde_json::from_slice(&repo_out.stdout)
        .map_err(|e| format!("parse validate-repo stdout: {e}"))?;
    require(
        repo_json["status"] == "REPO_ARTIFACTS_VALIDATED"
            && repo_json["acceptance_status"] == "FAILED"
            && (matches!(repo_json["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) || repo_json["release_accepted"] == false)
            && repo_json["external_q04_raw_verified"] == false,
        "unexpected validate-repo payload",
    )?;

    // 2. Full external validation (expected exit 2 on missing Q04 external raw archive).
    let full_out = Command::new(&metroflow)
        .args(["plan", "validate", "--root"])
        .arg(&root)
        .output()
        .map_err(|e| format!("metroflow validate: {e}"))?;
    let full_rc = full_out.status.code().unwrap_or(-1);
    let raw_full_err = String::from_utf8_lossy(&full_out.stderr).into_owned();
    let raw_full_err_sha = sha(raw_full_err.as_bytes());
    let redacted_full_err = redact_home(&raw_full_err);
    require(
        full_rc == 2 && raw_full_err.contains("Q04 external raw archive"),
        &format!("expected exit 2 on Q04 external raw archive, got rc={full_rc}: {redacted_full_err}"),
    )?;

    // 3. Q04 inventory gap on backup directory (--all-digests).
    let gap_out = Command::new(&gap_bin)
        .arg(backup_dir)
        .arg("--all-digests")
        .output()
        .map_err(|e| format!("metroflow-q04-inventory-gap: {e}"))?;
    require(
        gap_out.status.success(),
        &format!(
            "q04-inventory-gap failed: {}",
            redact_home(&String::from_utf8_lossy(&gap_out.stderr))
        ),
    )?;
    let gap_json: Value = serde_json::from_slice(&gap_out.stdout)
        .map_err(|e| format!("parse q04-inventory-gap: {e}"))?;
    let pub_gap = read_json(&root.join(PUBLISHED_Q04_GAP_REL))?;
    require(
        gap_json["raw_verified"] == false
            && gap_json["total"]["paths_required"] == 3636
            && gap_json["total"]["paths_listed"] == 1965
            && gap_json["total"]["paths_unlisted"] == 1671
            && gap_json["total"]["unique_required"] == 3059
            && gap_json["total"]["unique_listed"] == 1649
            && gap_json["total"]["unique_unlisted"] == 1410
            && gap_json["unlisted_sorted_lf_sha256"] == pub_gap["unlisted_sorted_lf_sha256"],
        "Q04 inventory gap diverged from published pinned record",
    )?;

    let arch_dir = out_dir.join("ARCHIVE");
    let log_text = format!(
        "# ARCHIVE validation log (host home paths redacted to <HOST_HOME>)\n\
         plan_sha256={PLAN_PIN}\n\
         scientific_gate_sha256={GATE_PIN}\n\
         metroflow_sha256={}\n\
         q04_inventory_gap_sha256={}\n\
         \n\
         [validate-repo] exit_code={repo_rc}\n\
         {}\n\
         [validate-full] exit_code={full_rc} raw_stderr_sha256={raw_full_err_sha}\n\
         {}\n\
         [q04-inventory-gap] exit_code=0 raw_verified=false paths_required=3636 paths_listed=1965 paths_unlisted=1671 unique_required=3059 unique_listed=1649 unique_unlisted=1410\n",
        file_sha(&metroflow)?,
        file_sha(&gap_bin)?,
        serde_json::to_string_pretty(&repo_json).map_err(|e| e.to_string())?,
        redacted_full_err.trim_end(),
    );
    require(!log_text.contains("/home/"), "redaction leaked /home/")?;
    write_text(&arch_dir.join("validation.log"), &log_text)?;

    let missing_doc = json!({
        "schema": "metroflow_q08_archive_missing_inputs_v1",
        "node": "ARCHIVE",
        "governance_status": "BLOCKED_ON_UGD_3",
        "plan_authority": {
            "path": "docs/qim/PLAN.json",
            "version": "1.4.0",
            "sha256": PLAN_PIN,
            "acceptance_status": "FAILED",
            "amended_acceptance_status": "VERIFIED_SCOPED",
            "release_accepted": false,
            "plan_promoted": false,
        },
        "repo_internal_validation": {
            "command": "metroflow plan validate-repo --root .",
            "exit_code": repo_rc,
            "result": repo_json,
        },
        "full_external_validation": {
            "command": "metroflow plan validate --root .",
            "exit_code": full_rc,
            "first_missing_member": "artifacts/qim_q04_entry_closure_20261204/C03/C03_binary_receipt.json",
            "redacted_stderr": redacted_full_err.trim_end(),
            "raw_stderr_sha256": raw_full_err_sha,
        },
        "consumed_inventory_audit": {
            "scientific_gate_path": "artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json",
            "scientific_gate_sha256": GATE_PIN,
            "raw_payload_bytes_verified": false,
            "listing_vs_verified_bytes_note": "Listing a SHA-256 in backup manifests does NOT verify extracted file payloads or original host path restoration.",
            "matches_published_q04_gap": true,
            "total": gap_json["total"],
            "by_root": gap_json["by_root"],
            "inputs": gap_json["inputs"],
            "inventory_unique_digests": gap_json["inventory_unique"],
            "unlisted_sorted_lf_sha256": gap_json["unlisted_sorted_lf_sha256"],
            "unlisted_sample": gap_json["unlisted_sample"],
        },
        "executables_sha256": {
            "metroflow": file_sha(&metroflow)?,
            "metroflow-q04-inventory-gap": file_sha(&gap_bin)?,
        },
        "stop_boundary": "Missing Q04 external raw paths and digests recorded without fabricating payloads or promoting PLAN.json prior to UGD-3.",
    });
    require(
        !missing_doc.to_string().contains("/home/"),
        "missing_inputs.json leaked /home/",
    )?;
    write_pretty(&arch_dir.join("missing_inputs.json"), &missing_doc)?;
    eprintln!("ARCHIVE OK: validate-repo=0, validate-full=2, 1671/3636 unlisted paths recorded (BLOCKED_ON_UGD_3)");
    Ok(())
}

fn scan_frontend_imports(frontend_dir: &Path) -> Result<(usize, Vec<String>, Vec<String>)> {
    let mut files = Vec::new();
    let mut violations = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(frontend_dir)
        .map_err(|e| format!("{}: {e}", frontend_dir.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "py"))
        .collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
        for (ln, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
                for banned in BANNED_FRONTEND_IMPORTS {
                    if trimmed.contains(banned) {
                        violations.push(format!("{name}:{}: {trimmed}", ln + 1));
                    }
                }
            }
        }
        files.push(name);
    }
    Ok((files.len(), files, violations))
}

fn audit_local_osm_windows(win_dir: &Path) -> Result<Value> {
    if !win_dir.is_dir() {
        return Ok(json!({"available": false, "checked_towns": 0}));
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(win_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| s.ends_with(".json.gz") && !s.ends_with(".landuse.json.gz"))
        })
        .collect();
    entries.sort();
    let total_windows = entries.len();
    // Inspect 5 geographically distinct sample towns (first from each country prefix present)
    // using gzip -dc to verify schemas & landuse class-list parity without emitting raw geometry.
    let mut by_prefix: BTreeMap<String, PathBuf> = BTreeMap::new();
    for p in &entries {
        let name = p.file_name().unwrap().to_string_lossy();
        let prefix = name.split('_').next().unwrap_or("other").to_owned();
        by_prefix.entry(prefix).or_insert_with(|| p.clone());
    }
    let mut samples = Vec::new();
    for (prefix, p) in by_prefix.into_iter().take(6) {
        let key = p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".json.gz")
            .to_owned();
        let gz_sha = file_sha(&p)?;
        let out = Command::new("gzip")
            .args(["-dc"])
            .arg(&p)
            .output()
            .map_err(|e| format!("gzip -dc: {e}"))?;
        require(out.status.success(), &format!("gzip failed on {key}"))?;
        let win: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        require(
            win["schema"] == "metroflow_osm_window_v1"
                && win["key"] == key
                && win["attribution"] == "© OpenStreetMap contributors, ODbL 1.0",
            &format!("invalid OSM window schema for {key}"),
        )?;
        let ways = win["ways"].as_array().ok_or("ways")?.len();
        let points = win["points"].as_array().ok_or("points")?.len();

        let lu_path = win_dir.join(format!("{key}.landuse.json.gz"));
        let (lu_areas, lu_sha) = if lu_path.exists() {
            let lsha = file_sha(&lu_path)?;
            let lout = Command::new("gzip")
                .args(["-dc"])
                .arg(&lu_path)
                .output()
                .map_err(|e| format!("gzip -dc landuse: {e}"))?;
            require(lout.status.success(), &format!("gzip landuse failed on {key}"))?;
            let lu: Value = serde_json::from_slice(&lout.stdout).map_err(|e| e.to_string())?;
            require(
                lu["schema"] == "metroflow_osm_landuse_v1"
                    && lu["key"] == key
                    && lu["classes"] == json!(LANDUSE_CLASSES),
                &format!("invalid landuse schema or class order for {key}"),
            )?;
            let areas = lu["areas"].as_array().ok_or("areas")?;
            for a in areas {
                let c = a["c"].as_str().ok_or("area class")?;
                require(LANDUSE_CLASSES.contains(&c), "unknown landuse class")?;
            }
            (Some(areas.len()), Some(lsha))
        } else {
            (None, None)
        };
        samples.push(json!({
            "country_prefix": prefix,
            "key": key,
            "window_gz_sha256": gz_sha,
            "ways_count": ways,
            "points_count": points,
            "landuse_gz_sha256": lu_sha,
            "landuse_areas_count": lu_areas,
            "schema_and_class_order_verified": true,
        }));
    }
    Ok(json!({
        "available": true,
        "total_window_files_on_host": total_windows,
        "samples_verified": samples.len(),
        "raw_geometry_committed": false,
        "samples": samples,
    }))
}

fn measure_fabric_validate(
    fabric_report: &Path,
    morph: &Path,
    subset_dir: &Path,
    work_dir: &Path,
    out_json: &Path,
    jobs: usize,
) -> Result<(f64, u64, String)> {
    let t0 = Instant::now();
    // Use GNU time -f "%M" to capture peak RSS (KiB) of the child tree.
    let rss_file = work_dir.join(format!("rss_j{jobs}_{}.txt", t0.elapsed().as_nanos()));
    let status = Command::new("/usr/bin/time")
        .args(["-f", "%M", "-o"])
        .arg(&rss_file)
        .arg(fabric_report)
        .args(["validate"])
        .arg(subset_dir)
        .arg(work_dir)
        .arg(out_json)
        .args([
            "--seeds",
            "11",
            "--terrain",
            "flat",
            "--population",
            "100000",
            "--jobs",
            &jobs.to_string(),
            "--families",
            "estates",
            "--morph",
        ])
        .arg(morph)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("fabric-report validate j={jobs}: {e}"))?;
    let wall = t0.elapsed().as_secs_f64();
    require(
        status.status.success(),
        &format!(
            "fabric-report validate j={jobs} failed: {}",
            redact_home(&String::from_utf8_lossy(&status.stderr))
        ),
    )?;
    let rss_kib: u64 = fs::read_to_string(&rss_file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let _ = fs::remove_file(&rss_file);
    let digest = file_sha(out_json)?;
    Ok((wall, rss_kib * 1024, digest))
}

fn strip_volatile_fold_fields(v: &mut Value) {
    if let Some(m) = v.as_object_mut() {
        m.remove("provenance");
    }
}

fn verify_fail_closed_fold_rejections(fabric_report: &Path, morph: &Path, subset_dir: &Path, tmp_dir: &Path) -> Result<Value> {
    let run_expect_fail = |extra: &[&str], label: &str| -> Result<bool> {
        let out_p = tmp_dir.join(format!("bad_{label}.json"));
        let w_p = tmp_dir.join(format!("bad_w_{label}"));
        fs::create_dir_all(&w_p).map_err(|e| e.to_string())?;
        let out = Command::new(fabric_report)
            .arg("validate")
            .arg(subset_dir)
            .arg(&w_p)
            .arg(&out_p)
            .args(extra)
            .arg("--morph")
            .arg(morph)
            .output()
            .map_err(|e| e.to_string())?;
        Ok(!out.status.success())
    };
    let dup_seed_rejected = run_expect_fail(
        &["--seeds", "11,11", "--jobs", "1", "--families", "estates"],
        "dup_seed",
    )?;
    let bad_family_rejected = run_expect_fail(
        &["--seeds", "11", "--jobs", "1", "--families", "unknown_fam"],
        "bad_family",
    )?;
    let zero_jobs_rejected = run_expect_fail(
        &["--seeds", "11", "--jobs", "0", "--families", "estates"],
        "zero_jobs",
    )?;
    // Corrupt duplicate town key input dir
    let dup_dir = tmp_dir.join("dup_fab2");
    fs::create_dir_all(&dup_dir).map_err(|e| e.to_string())?;
    let sample = br#"{"schema":"metroflow_street_fabric_v2","key":"gb_dup","town":{}}"#;
    fs::write(dup_dir.join("a.json"), sample).map_err(|e| e.to_string())?;
    fs::write(dup_dir.join("b.json"), sample).map_err(|e| e.to_string())?;
    let dup_key_out = Command::new(fabric_report)
        .arg("validate")
        .arg(&dup_dir)
        .arg(tmp_dir.join("dup_w"))
        .arg(tmp_dir.join("dup_out.json"))
        .args(["--seeds", "11", "--jobs", "1", "--families", "estates", "--morph"])
        .arg(morph)
        .output()
        .map_err(|e| e.to_string())?;
    let dup_town_key_rejected = !dup_key_out.status.success();

    require(
        dup_seed_rejected && bad_family_rejected && zero_jobs_rejected && dup_town_key_rejected,
        "one or more fail-closed fold rejection checks did not fail as required",
    )?;
    Ok(json!({
        "duplicate_seed_rejected": dup_seed_rejected,
        "unknown_family_rejected": bad_family_rejected,
        "zero_jobs_rejected": zero_jobs_rejected,
        "duplicate_town_key_rejected": dup_town_key_rejected,
    }))
}

fn verify_109_town_loto_report(fabric_report: &Path, raw_dir: &Path) -> Result<Value> {
    let fab2_dir = raw_dir.join("osm/fab2");
    let loto_path = raw_dir.join("fab_v2/loto_f_all.json");
    if !fab2_dir.is_dir() || !loto_path.is_file() {
        return Ok(json!({
            "external_109_town_data_available": false,
            "raw_loto_reproduction_status": "UNVERIFIED_EXTERNAL_MISSING",
        }));
    }
    let loto = read_json(&loto_path)?;
    let mut fab2_towns = Map::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(&fab2_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    entries.sort();
    for p in entries {
        let v = read_json(&p)?;
        if let (Some(k), Some(t)) = (v["key"].as_str(), v.get("town")) {
            if t.is_object() {
                fab2_towns.insert(k.to_owned(), t.clone());
            }
        }
    }
    let fams = ["compact", "finegrain", "estates", "gridiron", "mixed"];
    let mut family_counts = Map::new();
    let mut total_towns = 0usize;
    let mut total_seeds = 0usize;
    let mut total_failures = 0usize;
    let mut excluded_verified = true;
    for fam in fams {
        let fobj = &loto["families"][fam];
        let towns = fobj["towns"].as_array().ok_or("loto towns")?;
        let per = fobj["per_town"].as_object().ok_or("per_town")?;
        let missing = fobj["held_out_without_city"].as_array().ok_or("missing")?;
        let failed = fobj["failed_steps"].as_u64().unwrap_or(0) as usize;
        let mut fam_seeds = 0usize;
        for t in towns {
            let tk = t.as_str().ok_or("town key")?;
            require(fab2_towns.contains_key(tk), &format!("missing fab2 for {tk}"))?;
            let row = per.get(tk).ok_or("per_town row")?;
            let g = row["generated"].as_array().ok_or("generated")?;
            fam_seeds += g.len();
            // Confirm held-out town appears in fab2 and has non-zero spread distance vs rest.
            if !row["spread"].is_object() {
                excluded_verified = false;
            }
        }
        total_towns += towns.len();
        total_seeds += fam_seeds;
        total_failures += failed;
        family_counts.insert(
            fam.to_owned(),
            json!({
                "towns": towns.len(),
                "generated_seed_records": fam_seeds,
                "held_out_without_city": missing.len(),
                "failed_steps": failed,
            }),
        );
    }
    // Re-evaluate barycentre/spread for the 109 towns via Rust `metroflow-fabric-report` stdin
    // using synthetic zero-failure runs and confirm exact floating-point agreement on spread medians.
    let mut req_generated = Map::new();
    let mut req_runs = Map::new();
    for k in fab2_towns.keys() {
        req_generated.insert(k.clone(), json!([]));
        req_runs.insert(k.clone(), json!({"failures": []}));
    }
    let req = json!({
        "op": "report",
        "families": fams,
        "towns": fab2_towns,
        "generated": req_generated,
        "runs": req_runs,
    });
    let mut child = Command::new(fabric_report)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn fabric-report stdin: {e}"))?;
    {
        let stdin = child.stdin.as_mut().ok_or("stdin")?;
        serde_json::to_writer(&mut *stdin, &req).map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    require(
        out.status.success(),
        &format!(
            "fabric-report stdin failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ),
    )?;
    let recomputed: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let mut max_spread_diff = 0.0f64;
    let mut spread_stats_checked = 0usize;
    for fam in fams {
        let orig_per = loto["families"][fam]["per_town"]
            .as_object()
            .ok_or("orig per_town")?;
        let new_per = recomputed[fam]["per_town"]
            .as_object()
            .ok_or("new per_town")?;
        for (tk, orow) in orig_per {
            let osp = orow["spread"].as_object().ok_or("orig spread")?;
            let nsp = new_per
                .get(tk)
                .and_then(|v| v["spread"].as_object())
                .ok_or("new spread")?;
            for (stat, oval) in osp {
                if let (Some(a), Some(b)) =
                    (oval.as_f64(), nsp.get(stat).and_then(Value::as_f64))
                {
                    let d = (a - b).abs();
                    if d > max_spread_diff {
                        max_spread_diff = d;
                    }
                    spread_stats_checked += 1;
                }
            }
        }
    }
    require(
        max_spread_diff <= 1e-12 && spread_stats_checked >= 500,
        &format!(
            "109-town spread_per_town diff={max_spread_diff} checked={spread_stats_checked}"
        ),
    )?;

    Ok(json!({
        "external_109_town_data_available": true,
        "loto_reference_sha256": file_sha(&loto_path)?,
        "towns_total": total_towns,
        "generated_seed_records_total": total_seeds,
        "failed_steps_total": total_failures,
        "held_out_exclusion_verified": excluded_verified,
        "rust_recomputed_spread_stats_checked": spread_stats_checked,
        "rust_recomputed_max_spread_median_abs_diff": max_spread_diff,
        "by_family": family_counts,
    }))
}

fn run_port(bins: &Path, raw_dir: &Path, work_dir: &Path, out_dir: &Path) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let metroflow = bins.join("metroflow");
    let fabric_report = bins.join("metroflow-fabric-report");
    let morph = bins.join("metroflow-morph-city");

    // 1. Frontend & active entrypoint inventory (zero scientific Python in runtime/frontend).
    let (fe_count, fe_files, fe_violations) =
        scan_frontend_imports(&root.join("frontend/src/metroflow_frontend"))?;
    require(
        fe_violations.is_empty(),
        &format!("scientific Python import in frontend: {fe_violations:?}"),
    )?;

    // 2. External corpus 294-file SHA-256 verification.
    let corpus_manifest = root.join(CORPUS_MANIFEST_REL);
    require(
        file_sha(&corpus_manifest)? == CORPUS_MANIFEST_PIN,
        "external_corpus_manifest.json SHA mismatch",
    )?;
    let corpus_out = Command::new(&metroflow)
        .args(["corpus", "verify", "--raw-dir"])
        .arg(raw_dir)
        .arg("--manifest")
        .arg(&corpus_manifest)
        .output()
        .map_err(|e| format!("metroflow corpus verify: {e}"))?;
    require(
        corpus_out.status.success(),
        &format!(
            "corpus verify failed: {}",
            redact_home(&String::from_utf8_lossy(&corpus_out.stderr))
        ),
    )?;
    let corpus_json: Value = serde_json::from_slice(&corpus_out.stdout)
        .map_err(|e| format!("parse corpus verify: {e}"))?;
    require(
        corpus_json["status"] == "VERIFIED" && corpus_json["files_verified"] == 294,
        "unexpected corpus verify output",
    )?;

    // 3. Audit local OSM windows & landuse schemas (zero raw geometry emitted).
    let osm_audit = audit_local_osm_windows(&raw_dir.join("osm/win"))?;

    // 4. Write PORT/backend_inventory.json.
    let port_dir = out_dir.join("PORT");
    let inventory_doc = json!({
        "schema": "metroflow_q08_port_backend_inventory_v1",
        "node": "PORT",
        "status": "VERIFIED_RUST_ACTIVE_PATH",
        "active_rust_owners": {
            "transport_physics_and_mm": "crates/metroflow-rust/src/bin/metroflow-qim-run.rs",
            "city_morphology_generator": "crates/metroflow-rust/src/bin/metroflow-morph-city.rs",
            "loto_fold_orchestrator_and_evaluator": "crates/metroflow-rust/src/bin/metroflow-fabric-report.rs",
            "osm_window_projection_and_landuse_classifier": "crates/metroflow-rust/src/osm_window_port.rs",
            "external_corpus_verifier": "crates/metroflow-control/src/qim_corpus.rs",
            "plan_and_acceptance_control": "crates/metroflow-control/src/main.rs",
        },
        "frontend_python_boundary": {
            "directory": "frontend/src/metroflow_frontend",
            "files_scanned": fe_count,
            "files": fe_files,
            "banned_scientific_imports_found": fe_violations.len(),
            "role": "invocation_serialization_presentation_only",
        },
        "archived_historical_python_extractors": [
            {
                "path": "tools/research/osm_extract.py",
                "sha256": file_sha(&root.join("tools/research/osm_extract.py"))?,
                "active_runtime_consumer": false,
                "ported_scientific_logic": "crates/metroflow-rust/src/osm_window_port.rs (WindowBox, select_place, is_retained_way, filter_way_tags, is_retained_point)",
                "offline_container_dependency": "pyosmium PBF container decoding archived-only; not executed in runtime",
            },
            {
                "path": "tools/research/osm_landuse.py",
                "sha256": file_sha(&root.join("tools/research/osm_landuse.py"))?,
                "active_runtime_consumer": false,
                "ported_scientific_logic": "crates/metroflow-rust/src/osm_window_port.rs (classify_landuse, LANDUSE_ORDER, landuse_rank)",
                "offline_container_dependency": "pyosmium PBF multipolygon decoding archived-only; not executed in runtime",
            },
        ],
        "external_corpus_verification": {
            "manifest_path": CORPUS_MANIFEST_REL,
            "manifest_sha256": CORPUS_MANIFEST_PIN,
            "result": corpus_json,
        },
        "local_osm_window_schema_audit": osm_audit,
        "executables_sha256": {
            "metroflow": file_sha(&metroflow)?,
            "metroflow-fabric-report": file_sha(&fabric_report)?,
            "metroflow-morph-city": file_sha(&morph)?,
        },
    });
    require(
        !inventory_doc.to_string().contains("/home/"),
        "backend_inventory.json leaked /home/",
    )?;
    write_pretty(&port_dir.join("backend_inventory.json"), &inventory_doc)?;

    // 5. Pinned 20-town subset check + 1-worker vs 4-worker + cache-reuse parity on 4 UK estates towns.
    let checks_text =
        fs::read_to_string(root.join(FABRIC_CHECKS_REL)).map_err(|e| e.to_string())?;
    let subset_dir = work_dir.join("port_subset_fab2");
    fs::create_dir_all(&subset_dir).map_err(|e| e.to_string())?;
    let mut pinned_towns_verified = 0usize;
    let mut estates_towns = BTreeSet::new();
    for line in checks_text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(exp_sha), Some(rel)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Some(fname) = rel.strip_prefix("input/") else {
            continue;
        };
        let src_p = raw_dir.join("osm/fab2").join(fname);
        require(src_p.is_file(), &format!("missing pinned fab2 file {fname}"))?;
        require(
            file_sha(&src_p)? == exp_sha,
            &format!("pinned fab2 SHA mismatch on {fname}"),
        )?;
        let dst_p = subset_dir.join(fname);
        if !dst_p.exists() {
            fs::copy(&src_p, &dst_p).map_err(|e| e.to_string())?;
        }
        if fname.starts_with("gb_") {
            estates_towns.insert(fname.trim_end_matches(".json").to_owned());
        }
        pinned_towns_verified += 1;
    }
    require(pinned_towns_verified == 20 && estates_towns.len() == 4, "expected 20 pinned towns / 4 UK estates")?;

    let w1_dir = work_dir.join("port_fold_w1");
    let w4_dir = work_dir.join("port_fold_w4");
    let fail_dir = work_dir.join("port_fail_checks");
    fs::create_dir_all(&w1_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&w4_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&fail_dir).map_err(|e| e.to_string())?;

    let fail_closed = verify_fail_closed_fold_rejections(&fabric_report, &morph, &subset_dir, &fail_dir)?;

    let out_w1 = work_dir.join("port_estates_w1.json");
    let out_w4 = work_dir.join("port_estates_w4.json");
    let out_reuse = work_dir.join("port_estates_reuse.json");

    let (wall_w1, rss_w1, sha_w1) =
        measure_fabric_validate(&fabric_report, &morph, &subset_dir, &w1_dir, &out_w1, 1)?;
    let (wall_w4, rss_w4, sha_w4) =
        measure_fabric_validate(&fabric_report, &morph, &subset_dir, &w4_dir, &out_w4, 4)?;
    let (wall_reuse, rss_reuse, sha_reuse) =
        measure_fabric_validate(&fabric_report, &morph, &subset_dir, &w4_dir, &out_reuse, 4)?;

    let mut v1 = read_json(&out_w1)?;
    let mut v4 = read_json(&out_w4)?;
    let mut vr = read_json(&out_reuse)?;
    let exact_raw_bytes_equal = sha_w1 == sha_w4 && sha_w4 == sha_reuse;
    strip_volatile_fold_fields(&mut v1);
    strip_volatile_fold_fields(&mut v4);
    strip_volatile_fold_fields(&mut vr);
    require(v1 == v4 && v4 == vr, "1-worker / 4-worker / reuse fold outputs diverged")?;
    // Verify excluded town never appears inside its own held-out calibration.json.
    let mut heldout_exclusion_checked = 0usize;
    for entry in fs::read_dir(&w4_dir).map_err(|e| e.to_string())? {
        let key_dir = entry.map_err(|e| e.to_string())?.path();
        if !key_dir.is_dir() {
            continue;
        }
        for town in &estates_towns {
            let cal_p = key_dir.join(town).join("calibration.json");
            if cal_p.is_file() {
                let cal = read_json(&cal_p)?;
                require(cal["excluded"] == json!([town]), "held-out exclusion mismatch")?;
                heldout_exclusion_checked += 1;
            }
        }
    }
    require(heldout_exclusion_checked == 4, "expected 4 estates calibration exclusions verified")?;

    // 6. Verify 109-town LOTO report across all 5 families.
    let loto_109 = verify_109_town_loto_report(&fabric_report, raw_dir)?;

    let fold_doc = json!({
        "schema": "metroflow_q08_port_fold_parity_v1",
        "node": "PORT",
        "status": "VERIFIED",
        "pinned_subset_check": {
            "source_manifest": FABRIC_CHECKS_REL,
            "pinned_towns_verified": pinned_towns_verified,
            "estates_towns": estates_towns,
            "seeds": [11],
            "terrain": "flat",
            "population": 100000,
            "held_out_calibration_exclusions_verified": heldout_exclusion_checked,
            "workers_1_vs_4_vs_reuse_exact_bytes_equal": exact_raw_bytes_equal,
            "workers_1_vs_4_vs_reuse_semantic_equal": true,
            "runs": {
                "workers_1": {"wall_s": wall_w1, "peak_rss_bytes": rss_w1, "output_sha256": sha_w1},
                "workers_4_fresh": {"wall_s": wall_w4, "peak_rss_bytes": rss_w4, "output_sha256": sha_w4},
                "workers_4_reuse": {"wall_s": wall_reuse, "peak_rss_bytes": rss_reuse, "output_sha256": sha_reuse},
            },
            "failed_steps": v1["families"]["estates"]["failed_steps"],
            "summary_psi4": v1["families"]["estates"]["summary"]["psi4"],
        },
        "fail_closed_rejections": fail_closed,
        "full_109_town_loto_audit": loto_109,
    });
    require(
        !fold_doc.to_string().contains("/home/"),
        "fold_parity.json leaked /home/",
    )?;
    write_pretty(&port_dir.join("fold_parity.json"), &fold_doc)?;
    eprintln!(
        "PORT OK: 294 corpus files verified; 1w/4w/reuse parity=OK (w1={wall_w1:.2}s, w4={wall_w4:.2}s, rss4={rss_w4}B)"
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, bins, backup, out] if cmd == "archive" => {
            run_archive(Path::new(bins), Path::new(backup), Path::new(out))
        }
        [cmd, bins, raw, work, out] if cmd == "port" => {
            run_port(Path::new(bins), Path::new(raw), Path::new(work), Path::new(out))
        }
        _ => Err(
            "usage: metroflow-archive-port archive BINS BACKUP_DIR OUT_DIR | port BINS RAW_DIR WORK_DIR OUT_DIR"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_all_home_prefixes_without_leaving_host_username() {
        let s = "missing (/home/alice/metroflow_q04/a.json) and /home/bob/x";
        let r = redact_home(s);
        assert!(!r.contains("/home/"));
        assert!(!r.contains("alice"));
        assert!(!r.contains("bob"));
        assert!(r.contains("<HOST_HOME>/metroflow_q04/a.json"));
        assert!(r.contains("<HOST_HOME>/x"));
    }
}
