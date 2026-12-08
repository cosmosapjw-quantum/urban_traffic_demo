//! Admit the exact completed Q04 scientific snapshot into the project plan.
//! The C07 scientific consumer performs the numerical reconstruction. This
//! adapter binds its eventual exact receipt bytes, components and live input
//! inventory; publication/restoration closure remains a separate final seal.
use crate::{file_sha, require, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

type R<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[path = "../../metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"]
mod strict_json;

pub(super) const PRIOR_SHA: &str =
    "861c9f5ee21ecda7ed6db85bf314b31693a661375b34d7457b9e4761d90a01a9";
const PRIOR_PATH: &str = "artifacts/qim_q04_entry_closure_20261204/C09/PLAN_1_2.json";
const SCIENTIFIC_PATH: &str =
    "artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json";
// Deliberately closed until the actual complete native consumer has succeeded.
const SCIENTIFIC_SHA: &str = "f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca";
const CONTRACT_SHA: &str = "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556";
const PRODUCER_SHA: &str = "7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9";
const VALIDATOR_SHA: &str = "a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5";
const COMPLETION_SOURCE_SHA: &str =
    "5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447";
const RAW: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204";
const COMPONENTS: [&str; 8] = [
    "entry_native/ENTRY_GATE.json",
    "allocation_audit.json",
    "all_epoch_audit.json",
    "frontier_audit.json",
    "physical_audits.json",
    "effects_audit.json",
    "slow_restart_audit.json",
    "resource_audit.json",
];
const GATES: [&str; 13] = [
    "original_nodewait_native_prerequisite",
    "native_calibrated_allocation_fixtures",
    "all_three_actual_26_update_trajectories",
    "all_six_actual_sensitivity_paths",
    "all_four_actual_12_update_witness_paths",
    "actual_selected_frontier_epoch15_to16",
    "all_seven_final_physical_input_obligations",
    "same_saved_inputs_effects_on_both_grids",
    "full_slow_state_restart_native13_to14",
    "all_owned_attempt_resources",
    "original_v1_failure_preserved",
    "consumed_inputs_unchanged",
    "all_consumed_modern_engine_processes_censused",
];
fn read(path: &Path) -> Result<Value> {
    strict_json::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn pinned(path: &Path, expected: &str) -> Result<()> {
    require(hash(expected), "Q04 evidence digest must be frozen")?;
    require(
        file_sha(path)? == expected,
        &format!("Q04 evidence hash mismatch: {}", path.display()),
    )
}
fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    require(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "Q04 publication evidence must be repo-relative",
    )?;
    let p = root.join(name);
    let canonical = p.canonicalize().map_err(|e| e.to_string())?;
    require(
        canonical.starts_with(root.canonicalize().map_err(|e| e.to_string())?),
        "Q04 publication evidence escapes repository",
    )?;
    Ok(p)
}
fn promotion(old: &Value, p: &Value) -> Result<()> {
    let mut expected = old.clone();
    expected["version"] = json!("1.3.0");
    expected["nodes"][3]["status"] = json!("VERIFIED_SCOPED");
    for key in [
        "q04_prior_plan",
        "q04_prior_plan_sha256",
        "q04_evidence",
        "q04_evidence_sha256",
    ] {
        expected[key] = p[key].clone();
    }
    require(
        expected == *p,
        "Q04 promotion changed historical contract or unrelated node",
    )
}
fn exact_keys(v: &Value, expected: &[&str], label: &str) -> Result<()> {
    let a = v
        .as_object()
        .ok_or_else(|| format!("{label}: object required"))?;
    let actual: BTreeSet<&str> = a.keys().map(String::as_str).collect();
    require(actual == expected.iter().copied().collect(), label)
}
fn scientific_shape(g: &Value) -> Result<()> {
    require(
        g["schema"] == "metroflow-full-q04-scientific-gate-v1"
            && g["contract_sha256"] == CONTRACT_SHA
            && g["original_producer_sha256"] == PRODUCER_SHA
            && g["validator_sha256"] == VALIDATOR_SHA
            && g["compiled_completion_module_sha256"] == COMPLETION_SOURCE_SHA
            && g["scientific_q04_pass"] == true
            && g["native_scientific_consumer"] == true
            && g["full_q04_completion"] == false
            && g["publication_and_backup_pending"] == true
            && g["new_physical_processes"] == 0
            && g["final_subject_count"] == 7
            && g["all_epoch_job_count"] == 13
            && g["actual_frontier_epochs"] == 1
            && g["unique_full_day_repetition_processes"] == 18,
        "Q04 exact scientific scope or producer/consumer identity",
    )?;
    exact_keys(&g["gates"], &GATES, "Q04 complete scientific conjunction")?;
    require(
        GATES.iter().all(|key| g["gates"][key] == true),
        "Q04 scientific component failed",
    )?;
    exact_keys(
        &g["component_reports"],
        &COMPONENTS,
        "Q04 eight native component reports",
    )
}
fn is_attempt(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let s = name.to_string_lossy();
        s.ends_with(".execution.json") || s.ends_with(".rusage")
    })
}
fn attempt_files(dir: &Path, out: &mut BTreeSet<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_symlink() {
            let name = entry.file_name();
            let launcher = name.to_str().is_some_and(|n| {
                [
                    "metroflow-qim-run",
                    "metroflow-qim-mode-next",
                    "metroflow-qim-work-balance",
                    "metroflow-qim-luti",
                    "metroflow",
                ]
                .contains(&n)
            });
            let target = fs::metadata(&p).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                target.permissions().mode() & 0o111 != 0
            };
            #[cfg(not(unix))]
            let executable = false;
            require(
                launcher && target.is_file() && executable,
                "Q04 snapshot contains a link hiding execution evidence",
            )?;
        } else if kind.is_dir() {
            attempt_files(&p, out)?;
        } else if kind.is_file() && is_attempt(&p) {
            out.insert(p.canonicalize().map_err(|e| e.to_string())?);
        }
    }
    Ok(())
}
fn unchanged_attempt_set(raw: &Path, consumed: &serde_json::Map<String, Value>) -> Result<()> {
    let expected: BTreeSet<PathBuf> = consumed
        .keys()
        .map(PathBuf::from)
        .filter(|p| p.starts_with(raw) && is_attempt(p))
        .collect();
    require(
        !expected.is_empty(),
        "Q04 recorded attempt inventory missing",
    )?;
    let mut observed = BTreeSet::new();
    attempt_files(raw, &mut observed)?;
    require(
        observed == expected,
        "Q04 recorded attempt set changed after scientific closure",
    )
}
fn consumed_unchanged(g: &Value) -> Result<()> {
    let files = g["consumed_files"]
        .as_object()
        .ok_or("Q04 consumed-file map")?;
    require(!files.is_empty(), "Q04 consumed-file inventory empty")?;
    for (name, expected) in files {
        let p = Path::new(name);
        let canonical = p.canonicalize().map_err(|e| {
            format!(
                "Q04 external raw archive missing or non-canonical ({}): {e}",
                p.display()
            )
        })?;
        require(
            p.is_absolute() && canonical == p,
            "Q04 consumed path is not the original canonical file",
        )?;
        pinned(
            p,
            expected
                .as_str()
                .ok_or("Q04 consumed digest is not a string")?,
        )?;
    }
    unchanged_attempt_set(Path::new(RAW), files)
}

fn components_unchanged(root: &Path, g: &Value) -> Result<()> {
    let parent = Path::new(SCIENTIFIC_PATH)
        .parent()
        .ok_or("Q04 scientific receipt parent")?;
    for key in COMPONENTS {
        let name = parent.join(key);
        let component = relative(root, name.to_str().ok_or("Q04 component path encoding")?)?;
        pinned(
            &component,
            g["component_reports"][key]
                .as_str()
                .ok_or("Q04 component hash")?,
        )?;
    }
    Ok(())
}

pub(super) fn validate(root: &Path, p: &Value) -> Result<()> {
    // Reparse the plan through the same duplicate-rejecting parser as the
    // scientific backend, even though older plan versions use read_json.
    require(
        read(&root.join(super::AUTHORITY))? == *p,
        "Q04 parsed plan disagreement",
    )?;
    validate_retained(root, p)
}

/// Revalidate the exact retained 1.3 plan after a later presentation revision.
/// Its original scientific snapshot and every numerical predicate remain unchanged.
pub(super) fn validate_retained(root: &Path, p: &Value) -> Result<()> {
    validate_retained_inner(root, p, true)
}

/// Validate all committed repository-internal Q04 SHA-256 bindings and component
/// reports without requiring the external host-local Q04 raw archive directory.
pub(super) fn validate_retained_repo_only(root: &Path, p: &Value) -> Result<()> {
    validate_retained_inner(root, p, false)
}

fn validate_retained_inner(root: &Path, p: &Value, check_external_raw: bool) -> Result<()> {
    require(
        p["q04_prior_plan"] == PRIOR_PATH
            && p["q04_prior_plan_sha256"] == PRIOR_SHA
            && p["q04_evidence"] == SCIENTIFIC_PATH
            && p["q04_evidence_sha256"] == SCIENTIFIC_SHA,
        "Q04 exact prior plan and completed receipt bindings",
    )?;
    let prior_path = relative(root, PRIOR_PATH)?;
    pinned(&prior_path, PRIOR_SHA)?;
    let old = read(&prior_path)?;
    require(
        old["version"] == "1.2.0" && old["nodes"][3]["status"] == "PLANNED",
        "Q04 prior scientific stage",
    )?;
    crate::q03_gate::validate_retained(root, &old)?;
    promotion(&old, p)?;
    let scientific = relative(root, SCIENTIFIC_PATH)?;
    pinned(&scientific, SCIENTIFIC_SHA)?;
    let g = read(&scientific)?;
    scientific_shape(&g)?;
    components_unchanged(root, &g)?;
    if check_external_raw {
        consumed_unchanged(&g)?;
    }
    pinned(&scientific, SCIENTIFIC_SHA)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
    fn temp(label: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "q04-plan-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        p
    }
    #[test]
    fn exact_promotion_rejects_unrelated_status_and_contract_changes() {
        let old = read(&root().join(PRIOR_PATH)).unwrap();
        let mut good = old.clone();
        good["version"] = json!("1.3.0");
        good["nodes"][3]["status"] = json!("VERIFIED_SCOPED");
        for key in [
            "q04_prior_plan",
            "q04_prior_plan_sha256",
            "q04_evidence",
            "q04_evidence_sha256",
        ] {
            good[key] = Value::Null;
        }
        promotion(&old, &good).unwrap();
        for (pointer, value) in [
            ("/nodes/4/status", json!("VERIFIED_SCOPED")),
            ("/acceptance_status", json!("VERIFIED_SCOPED")),
            ("/wall_s", json!(7201)),
            (
                "/refinement/case_horizon_overrides/coastal_weekend_s41/horizon_s",
                json!(28800),
            ),
            ("/release_accepted", json!(true)),
            ("/nodes/3/title", json!("redefined")),
        ] {
            let mut bad = good.clone();
            *bad.pointer_mut(pointer).unwrap() = value;
            assert!(promotion(&old, &bad).is_err(), "{pointer}");
        }
    }
    #[test]
    fn exact_historical_q03_evidence_and_source_snapshot_still_validate() {
        let p = root();
        let old = read(&p.join(PRIOR_PATH)).unwrap();
        pinned(&p.join(PRIOR_PATH), PRIOR_SHA).unwrap();
        crate::q03_gate::validate_retained(&p, &old).unwrap();
    }
    #[test]
    fn content_admission_rejects_changed_missing_and_unfrozen_bytes() {
        let p = temp("pins");
        let f = p.join("evidence.json");
        fs::write(&f, b"{\"passed\":true}").unwrap();
        let sha = file_sha(&f).unwrap();
        pinned(&f, &sha).unwrap();
        assert!(pinned(&f, "").is_err());
        fs::write(&f, b"{\"passed\":false}").unwrap();
        assert!(pinned(&f, &sha).is_err());
        fs::remove_file(&f).unwrap();
        assert!(pinned(&f, &sha).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn recorded_attempt_set_rejects_added_or_removed_evidence() {
        let p = temp("attempts");
        let f = p.join("run.execution.json");
        fs::write(&f, b"{}").unwrap();
        let f = f.canonicalize().unwrap();
        let mut pins = serde_json::Map::new();
        pins.insert(f.to_str().unwrap().into(), json!(file_sha(&f).unwrap()));
        unchanged_attempt_set(&p, &pins).unwrap();
        let extra = p.join("later.rusage");
        fs::write(&extra, b"1 1 1\n").unwrap();
        assert!(unchanged_attempt_set(&p, &pins).is_err());
        fs::remove_file(extra).unwrap();
        fs::remove_file(f).unwrap();
        assert!(unchanged_attempt_set(&p, &pins).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn published_components_reject_external_same_byte_symlink() {
        let p = temp("components");
        let outside = temp("component-target");
        let gate_path = p.join(SCIENTIFIC_PATH);
        let parent = gate_path.parent().unwrap();
        fs::create_dir_all(parent).unwrap();
        fs::write(&gate_path, b"{}").unwrap();
        let mut hashes = serde_json::Map::new();
        for name in COMPONENTS {
            let file = parent.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, b"{}\n").unwrap();
            hashes.insert(name.into(), json!(file_sha(&file).unwrap()));
        }
        let gate = json!({"component_reports":hashes});
        components_unchanged(&p, &gate).unwrap();
        let external = outside.join("same.json");
        fs::write(&external, b"{}\n").unwrap();
        let target = parent.join("resource_audit.json");
        fs::remove_file(&target).unwrap();
        std::os::unix::fs::symlink(&external, &target).unwrap();
        let error = components_unchanged(&p, &gate).unwrap_err();
        assert!(error.contains("escapes repository"), "{error}");
        fs::remove_dir_all(p).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn recorded_attempt_set_rejects_hidden_symlink_evidence() {
        let p = temp("links");
        let target = p.join("actual");
        fs::create_dir(&target).unwrap();
        std::os::unix::fs::symlink(&target, p.join("hidden")).unwrap();
        assert!(attempt_files(&p, &mut BTreeSet::new()).is_err());
        fs::remove_dir_all(p).unwrap();
    }
}
