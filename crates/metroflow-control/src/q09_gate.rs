//! Q09 portable repo-self-contained v1.5.0 production promotion gate.
//! Preserves PLAN_1_4.json verbatim, chains retained Q03/Q04/Q05 repo-only checks
//! without requiring external host-local Q04 raw archives, binds all N01..N09 evidence
//! SHA-256s, and enforces the fail-closed CANDIDATE_READY vs APPROVED release boundary.
use crate::{file_sha, require, Result};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

type R<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[path = "../../metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"]
mod strict_json;

pub(super) const PRIOR_1_4_PATH: &str = "artifacts/q09_production_release_20261213/PLAN_1_4.json";
pub(super) const PRIOR_1_4_SHA: &str =
    "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c";
const PRIOR_1_3_PATH: &str = "artifacts/q05_integration_20261205/PLAN_1_3.json";
const PRIOR_1_3_SHA: &str = "04a16989966b0f736a42d308666d4e2237a386868fbca7c3042724aecfe6e04f";
const Q05_GATE_PATH: &str = "artifacts/q05_integration_20261205/Q05_GATE.json";
const Q05_GATE_SHA: &str = "acec8e05610b44b623b2a6ff3d1c5de06841e4c0b55e82852615c4f67ef70c94";
const ATLAS_FABRIC_PATH: &str = "crates/metroflow-rust/src/atlas_fabric.rs";
const ATLAS_FABRIC_SHA: &str = "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
const ATLAS_GROW_PATH: &str = "crates/metroflow-rust/src/atlas_grow.rs";
const ATLAS_GROW_SHA: &str = "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";
const Q05_COMPONENTS: [&str; 5] = ["native", "projection", "browser", "media", "package"];
const Q09_EVIDENCE_KEYS: [&str; 15] = [
    "dag",
    "perf_600s",
    "clock_parity",
    "cfl_matrix15",
    "route_spillback",
    "route_wardrop",
    "service_row",
    "service_ablation",
    "lean4_verify",
    "lean4_theorems",
    "property_v2",
    "morph_sweep50",
    "morph_loto218",
    "morph_flagship24h",
    "cleanroom_smoke",
];

fn read_strict(path: &Path) -> Result<Value> {
    strict_json::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn check_no_host_path(path: &Path) -> Result<()> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    require(
        !raw.contains("/home/"),
        &format!("Q09 host path /home/ leaked in {}", path.display()),
    )
}

fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    require(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "Q09 evidence path must be repository-relative normal components",
    )?;
    let p = root.join(name);
    let canon_root = root.canonicalize().map_err(|e| e.to_string())?;
    let canon_p = p
        .canonicalize()
        .map_err(|e| format!("{}: {e}", p.display()))?;
    require(
        canon_p.starts_with(&canon_root),
        "Q09 evidence path escapes repository",
    )?;
    Ok(p)
}

fn check_sha_format(digest: &str) -> Result<()> {
    require(
        digest.len() == 64
            && digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Q09 SHA-256 malformed",
    )
}

fn bound_file(root: &Path, binding: &Value) -> Result<PathBuf> {
    let name = binding["path"]
        .as_str()
        .ok_or("Q09 evidence path missing")?;
    let digest = binding["sha256"]
        .as_str()
        .ok_or("Q09 evidence SHA-256 missing")?;
    check_sha_format(digest)?;
    let p = relative(root, name)?;
    require(
        file_sha(&p)? == digest,
        &format!("Q09 evidence hash mismatch: {name}"),
    )?;
    Ok(p)
}

fn bound_json(root: &Path, binding: &Value, reject_home: bool) -> Result<Value> {
    let p = bound_file(root, binding)?;
    if reject_home {
        check_no_host_path(&p)?;
    }
    let v = read_strict(&p)?;
    let digest = binding["sha256"].as_str().unwrap_or("");
    require(
        file_sha(&p)? == digest,
        &format!("Q09 evidence changed while reading: {}", p.display()),
    )?;
    Ok(v)
}

fn promotion(old: &Value, p: &Value) -> Result<()> {
    let mut expected = old.clone();
    expected["version"] = json!("1.5.0");
    expected["release_accepted"] = p["release_accepted"].clone();
    expected["production_release_status"] = p["production_release_status"].clone();
    expected["q04_archive_policy"] = json!("repo_self_contained_retained_chain_v1_5");
    for key in [
        "q09_prior_plan",
        "q09_prior_plan_sha256",
        "q09_evidence",
        "q09_evidence_sha256",
    ] {
        expected[key] = p[key].clone();
    }
    require(
        expected == *p,
        "Q09 promotion changed historical contract or unrelated node",
    )
}

fn verify_q05_repo_bindings(root: &Path) -> Result<()> {
    let gate = bound_json(
        root,
        &json!({"path": Q05_GATE_PATH, "sha256": Q05_GATE_SHA}),
        false,
    )?;
    require(
        gate["schema"] == "metroflow_q05_integration_v1"
            && gate["status"] == "VERIFIED_SCOPED"
            && gate["scope"] == "Q05_integrated_native_review"
            && gate["release_accepted"] == false,
        "Q05 retained gate scope or status mismatch",
    )?;
    let comps = gate["components"]
        .as_object()
        .ok_or("Q05 retained components missing")?;
    require(
        comps.len() == Q05_COMPONENTS.len()
            && Q05_COMPONENTS.iter().all(|k| comps.contains_key(*k)),
        "Q05 retained component inventory mismatch",
    )?;
    for name in Q05_COMPONENTS {
        let _ = bound_json(root, &comps[name], false)?;
    }
    Ok(())
}

fn collect_tree_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_tree_files(&p, out)?;
        } else if p.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn verify_sha256sums_tree(tree_root: &Path) -> Result<()> {
    let sums_path = tree_root.join("SHA256SUMS");
    let raw = fs::read_to_string(&sums_path)
        .map_err(|e| format!("{}: {e}", sums_path.display()))?;
    require(
        !raw.contains("/home/"),
        "Q09 SHA256SUMS contains forbidden /home/ path",
    )?;
    let mut listed = BTreeSet::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, "  ");
        let digest = parts.next().ok_or("malformed SHA256SUMS line")?;
        let rel = parts.next().ok_or("malformed SHA256SUMS separator")?;
        check_sha_format(digest)?;
        require(
            listed.insert(rel.to_owned()),
            &format!("Q09 SHA256SUMS duplicate entry: {rel}"),
        )?;
        let target = relative(tree_root, rel)?;
        require(
            file_sha(&target)? == digest,
            &format!("Q09 SHA256SUMS mismatch on {rel}"),
        )?;
    }
    let mut on_disk = Vec::new();
    collect_tree_files(tree_root, &mut on_disk)?;
    for p in on_disk {
        if p.file_name().and_then(|s| s.to_str()) == Some("SHA256SUMS") {
            continue;
        }
        let rel = p
            .strip_prefix(tree_root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        require(
            listed.contains(&rel),
            &format!("Q09 SHA256SUMS missing on-disk file: {rel}"),
        )?;
    }
    for req_rel in [
        "AUDIT/release_verdict.json",
        "AUDIT/convergence_loop.json",
        "SYNTH/claims_v1_5.json",
    ] {
        require(
            listed.contains(req_rel),
            &format!("Q09 SHA256SUMS missing required audit artifact: {req_rel}"),
        )?;
    }
    require(listed.len() >= 14, "Q09 SHA256SUMS covers too few artifacts")
}

fn verify_evidence(root: &Path, gate: &Value) -> Result<()> {
    let ev = gate["evidence"]
        .as_object()
        .ok_or("Q09 gate evidence map missing")?;
    require(
        ev.len() == Q09_EVIDENCE_KEYS.len()
            && Q09_EVIDENCE_KEYS.iter().all(|k| ev.contains_key(*k)),
        "Q09 exact evidence inventory mismatch",
    )?;

    for key in Q09_EVIDENCE_KEYS {
        let binding = &ev[key];
        require(
            binding.as_object().is_some_and(|b| {
                b.len() == 2 && b.contains_key("path") && b.contains_key("sha256")
            }),
            &format!("Q09 evidence binding must contain path and sha256: {key}"),
        )?;
        if key == "lean4_theorems" {
            let p = bound_file(root, binding)?;
            check_no_host_path(&p)?;
            continue;
        }
        let v = bound_json(root, binding, true)?;
        match key {
            "dag" => require(
                v["schema"] == "metroflow_q09_production_dag_v1" && v["version"] == "1.5.0",
                "Q09 DAG receipt schema/version mismatch",
            )?,
            "perf_600s" => require(
                v["crossover_ab_ba_ab"]["coarse"]["summary"]["meets_600s_design_target_all"]
                    == true
                    && v["crossover_ab_ba_ab"]["fine"]["summary"]["meets_600s_design_target_all"]
                        == true
                    && v["restart_43200"]["coarse"]
                        ["matches_uninterrupted_43200_and_86400_digests"]
                        == true
                    && v["restart_43200"]["fine"]["matches_uninterrupted_43200_and_86400_digests"]
                        == true,
                "Q09 N02 perf_600s gate failed",
            )?,
            "clock_parity" => require(
                v["schema"] == "metroflow_q09_clock_flagship_parity_v1"
                    && v["restart_43200_coarse_bit_identical"] == true
                    && v["restart_43200_fine_bit_identical"] == true
                    && v["clocks"]["anchors"]["bit_identical_t1_vs_t8"] == true
                    && v["clocks"]["events"]["bit_identical_t1_vs_t8"] == true,
                "Q09 N02 clock parity gate failed",
            )?,
            "cfl_matrix15" => require(
                v["schema"] == "metroflow_q09_matrix15_cfl_dyadic_v1"
                    && v["matrix_pass"] == true
                    && v["matrix_pairs_passed"].as_u64() == Some(15)
                    && v["matrix_pairs_total"].as_u64() == Some(15)
                    && v["matrix_pairs_failed"].as_u64() == Some(0),
                "Q09 N03 15/15 CFL dyadic gate failed",
            )?,
            "route_spillback" => require(
                v["schema"] == "metroflow_q09_route_spillback_grid_v1"
                    && v["gate_pass"] == true
                    && v["all_spillback_arms_locked_end_zero"] == true
                    && v["all_spillback_arms_3grid_refinement_passed"] == true
                    && v["all_spillback_arms_beat_fixed_mean_cost_with_zero_unfinished"] == true
                    && v["wardrop_unilateral_regret_reduced"] == true,
                "Q09 N04 spillback routing gate failed",
            )?,
            "route_wardrop" => require(
                v["schema"] == "metroflow_q09_wardrop_regret_v1"
                    && v["wardrop_unilateral_regret_status"] == "IDENTIFIED"
                    && v["mean_regret_comparison_s"]
                        ["spillback_reduces_regret_vs_fixed_and_uncontrolled"]
                        == true,
                "Q09 N04 wardrop regret identification or reduction check failed",
            )?,
            "service_row" => require(
                v["schema"] == "metroflow_q09_service_dedicated_row_v1"
                    && v["gate_pass"] == true
                    && v["repeat_coarse_bit_identical"] == true
                    && v["repeat_fine_bit_identical"] == true
                    && v["restart_43200_coarse_bit_identical"] == true
                    && v["coarse_1.25s"]["transit_completion_pct"].as_f64() == Some(100.0)
                    && v["fine_0.625s"]["transit_completion_pct"].as_f64() == Some(100.0),
                "Q09 N05 dedicated ROW service gate failed",
            )?,
            "service_ablation" => {
                require(
                    v["schema"] == "metroflow_q09_service_hypothesis_ablation_v1",
                    "Q09 N05 hypothesis ablation schema mismatch",
                )?;
                let arms = &v["arms_coarse_1.25s"];
                for arm in [
                    "dedicated_row_transitway_open",
                    "dedicated_row_also_closed_on_s65_197",
                    "mixed_noclosure_control",
                ] {
                    require(
                        arms[arm]["transit_completion_pct"].as_f64() == Some(100.0)
                            && arms[arm]["locked_end"].as_u64() == Some(0)
                            && arms[arm]["transit_stranded"].as_u64() == Some(0),
                        &format!("Q09 N05 hypothesis ablation arm check failed: {arm}"),
                    )?;
                }
            }
            "lean4_verify" => require(
                v["schema"] == "metroflow_q09_lean4_verification_v1"
                    && v["gate_pass"] == true
                    && v["lake_build_passed"] == true
                    && v["leanchecker_passed"] == true
                    && v["axioms_standard_only"] == true
                    && v["s4_obligations_verified"].as_u64() == Some(5)
                    && v["source_hygiene"]["sorry_count"].as_u64() == Some(0)
                    && v["source_hygiene"]["admit_count"].as_u64() == Some(0)
                    && v["source_hygiene"]["custom_axiom_count"].as_u64() == Some(0)
                    && v["source_sha256"]["MetroflowQim/Theorems.lean"]
                        == ev["lean4_theorems"]["sha256"],
                "Q09 N06 Lean 4 verification or Theorems.lean cross-binding gate failed",
            )?,
            "property_v2" => require(
                v["schema"] == "metroflow_q09_proof_property_results_v2"
                    && v["all_property_clusters_passed"] == true
                    && v["total_trials"].as_u64() == Some(14_400)
                    && v["total_failures"].as_u64() == Some(0)
                    && v["mechanized_formal_theorems_verified"].as_u64() == Some(5),
                "Q09 N06 property trials gate failed",
            )?,
            "morph_sweep50" => require(
                v["schema"] == "metroflow_q09_sweep_50_prod_v2_1"
                    && v["gate_pass"] == true
                    && v["passed"].as_u64() == Some(50)
                    && v["requested"].as_u64() == Some(50)
                    && v["small_faces_total"].as_u64() == Some(0)
                    && v["corridor_violations_total"].as_u64() == Some(0),
                "Q09 N07 50-city sweep gate failed",
            )?,
            "morph_loto218" => require(
                v["schema"] == "metroflow_q09_loto_218_prod_v2_1"
                    && v["gate_pass"] == true
                    && v["built_v21"].as_u64() == Some(218)
                    && v["requested"].as_u64() == Some(218)
                    && v["small_faces_total_v21"].as_u64() == Some(0)
                    && v["corridor_violations_total_v21"].as_u64() == Some(0)
                    && v["all_density_medians_in_0_85_1_25"] == true
                    && v["all_own_band_use_medians_in_0_90_1_15"] == true
                    && v["gridiron_elongation_pass"] == true
                    && v["no_other_family_elongation_regression"] == true,
                "Q09 N07 218-town LOTO gate failed",
            )?,
            "morph_flagship24h" => require(
                v["schema"] == "metroflow_q09_flagship_prod_24h_v1"
                    && v["gate_pass"] == true
                    && v["repeat_bit_identical"] == true
                    && v["restart_bit_identical"] == true
                    && v["mid_checkpoint_matches_save"] == true
                    && v["locked"].as_u64() == Some(0)
                    && v["negative_inventory"].as_u64() == Some(0),
                "Q09 N07 flagship 24h sim gate failed",
            )?,
            "cleanroom_smoke" => require(
                v["schema"] == "metroflow_q09_cleanroom_smoke_v1"
                    && v["gate_pass"] == true
                    && v["workspace_check_d_warnings_passed"] == true
                    && v["pyo3_cdylib_build_d_warnings_passed"] == true
                    && v["isolated_python_s_import_passed"] == true
                    && v["frontend_unittest_passed"] == true,
                "Q09 N09 cleanroom smoke gate failed",
            )?,
            _ => unreachable!(),
        }
    }
    Ok(())
}

pub(super) fn validate(root: &Path, p: &Value) -> Result<()> {
    let auth_path = root.join(super::AUTHORITY);
    check_no_host_path(&auth_path)?;
    require(read_strict(&auth_path)? == *p, "Q09 parsed plan disagreement")?;

    require(
        p["q09_prior_plan"] == PRIOR_1_4_PATH && p["q09_prior_plan_sha256"] == PRIOR_1_4_SHA,
        "Q09 exact prior v1.4.0 plan binding mismatch",
    )?;
    let plan_1_4 = bound_json(
        root,
        &json!({"path": PRIOR_1_4_PATH, "sha256": PRIOR_1_4_SHA}),
        false,
    )?;
    require(
        plan_1_4["version"] == "1.4.0"
            && plan_1_4["acceptance_status"] == "FAILED"
            && plan_1_4["release_accepted"] == false,
        "Q09 retained PLAN_1_4.json contract mismatch",
    )?;
    promotion(&plan_1_4, p)?;

    // Chain retained Q03/Q04/Q05 repo-only checks (zero external host-local archive dependency).
    let plan_1_3 = bound_json(
        root,
        &json!({"path": PRIOR_1_3_PATH, "sha256": PRIOR_1_3_SHA}),
        false,
    )?;
    require(
        plan_1_3["version"] == "1.3.0" && plan_1_3["nodes"][4]["status"] == "PLANNED",
        "Q09 retained PLAN_1_3.json stage mismatch",
    )?;
    super::q04_gate::validate_retained_repo_only(root, &plan_1_3)?;
    verify_q05_repo_bindings(root)?;

    // Protected Rule 8 v2.0 generators must stay byte-intact.
    require(
        file_sha(&relative(root, ATLAS_FABRIC_PATH)?)? == ATLAS_FABRIC_SHA
            && file_sha(&relative(root, ATLAS_GROW_PATH)?)? == ATLAS_GROW_SHA,
        "Q09 Rule 8 v2.0 generator immutability violated",
    )?;

    let gate = bound_json(
        root,
        &json!({"path": p["q09_evidence"], "sha256": p["q09_evidence_sha256"]}),
        true,
    )?;
    require(
        gate["schema"] == "metroflow_q09_production_release_gate_v1"
            && gate["version"] == "1.5.0"
            && gate["prior_plan_sha256"] == PRIOR_1_4_SHA
            && gate["protected_generators"]["atlas_fabric_rs_sha256"] == ATLAS_FABRIC_SHA
            && gate["protected_generators"]["atlas_grow_rs_sha256"] == ATLAS_GROW_SHA,
        "Q09 gate header or protected SHA bindings mismatch",
    )?;

    verify_evidence(root, &gate)?;

    let status = p["production_release_status"]
        .as_str()
        .ok_or("Q09 production_release_status missing")?;
    let accepted = p["release_accepted"]
        .as_bool()
        .ok_or("Q09 release_accepted must be boolean")?;
    match (status, accepted) {
        ("CANDIDATE_READY", false) => {
            require(
                gate["production_release_status"] == "CANDIDATE_READY"
                    && gate["release_accepted"] == false,
                "Q09 CANDIDATE_READY state mismatch with gate file",
            )?;
        }
        ("APPROVED", true) => {
            require(
                gate["production_release_status"] == "APPROVED"
                    && gate["release_accepted"] == true,
                "Q09 APPROVED state mismatch with gate file",
            )?;
            let verdict_path = relative(
                root,
                "results/q09_production_release_20261213/AUDIT/release_verdict.json",
            )?;
            check_no_host_path(&verdict_path)?;
            let verdict = read_strict(&verdict_path)?;
            require(
                verdict["verdict"] == "APPROVED"
                    && verdict["release_accepted"] == true
                    && verdict["class_a_engineering_defects_open"].as_u64() == Some(0)
                    && verdict["class_b_protected_blockers_count"].as_u64() == Some(0)
                    && verdict["all_9_blockers_resolved"] == true,
                "Q09 APPROVED requires zero-defect AUDIT/release_verdict.json",
            )?;
            verify_sha256sums_tree(&relative(
                root,
                "results/q09_production_release_20261213",
            )?)?;
        }
        _ => {
            return Err(format!(
                "Q09 fail-closed release boundary violated: production_release_status={status}, release_accepted={accepted}"
            ));
        }
    }
    Ok(())
}
