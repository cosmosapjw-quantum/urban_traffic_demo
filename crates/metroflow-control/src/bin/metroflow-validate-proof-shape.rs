//! Native Rust Stage 3 driver for VALIDATE (`BLOCKED_ON_UGD_2`), PROOF (`VERIFIED_SCOPED`,
//! 0/5 mechanized formal proofs), and SHAPE (`BLOCKED_ON_UGD_1`).
//! Preserves all negative findings, PLAN.json v1.4.0 FAILED status, and Rule 8 generator SHA pins.
use metroflow_control::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const PLAN_PIN: &str = "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c";
const ATLAS_FABRIC_PIN: &str = "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
const ATLAS_GROW_PIN: &str = "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";

fn write_json(path: &Path, val: &Value) -> Result<()> {
    let s = serde_json::to_string_pretty(val).map_err(|e| e.to_string())? + "\n";
    require(
        !s.contains("/home/"),
        &format!("output leaked /home/: {}", path.display()),
    )?;
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(path, s).map_err(|e| e.to_string())
}

fn emit_validate(root: &Path, out_root: &Path) -> Result<()> {
    let plan_p = if read_json(&root.join("docs/qim/PLAN.json"))
        .ok()
        .is_some_and(|v| matches!(v["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")))
    {
        root.join("artifacts/q09_production_release_20261213/PLAN_1_4.json")
    } else {
        root.join("docs/qim/PLAN.json")
    };
    require(file_sha(&plan_p)? == PLAN_PIN, "PLAN.json SHA mismatch")?;

    let pa_p = root.join("results/q08_release_candidate_20261209/s3/physics_audit.json");
    let grid3_p = root.join("results/q08_clock_20261213/grid3.json");
    let lock_p = root.join("results/q08_clock_20261213/lock_witness.json");
    let route_p = out_root.join("ROUTE/route_grid.json");
    let serv_p = out_root.join("SERVICE/service_arms.json");

    let pa = read_json(&pa_p)?;
    let grid3 = read_json(&grid3_p)?;
    let lock_w = read_json(&lock_p)?;
    let route_g = read_json(&route_p)?;
    let serv_a = read_json(&serv_p)?;

    // Preserve frozen 15-cell 4-grid (10 / 5 / 2.5 / 1.25 s) matrix verbatim.
    let grid = &pa["grid"];
    let summary = &grid["summary"];
    require(
        summary["pairs"] == 15
            && summary["passed_pairs"] == 13
            && grid["pass"] == false
            && pa["pass"] == false,
        "frozen 15-cell physics_audit summary mismatch",
    )?;

    let mut cells_15 = Vec::new();
    for c in grid["cases"].as_array().ok_or("grid.cases")? {
        let cname = c["case"].as_str().ok_or("case name")?;
        for w in c["windows"].as_array().ok_or("windows")? {
            let h = w["horizon_s"].as_u64().ok_or("horizon_s")?;
            for p in w["pairs"].as_array().ok_or("pairs")? {
                cells_15.push(json!({
                    "case": cname,
                    "horizon_s": h,
                    "step_pair_s": p["step_s"],
                    "passed": p["passed"],
                    "curve_max_abs_fraction": p["curve"]["max_absolute_fraction"],
                    "curve_passed": p["curve"]["passed"],
                    "outward_mean_diff_s": p["means"]["outward_release_to_completion"]["difference_s"],
                    "road_mean_diff_s": p["means"]["road_offer_to_exit"]["difference_s"],
                    "outward_passed": p["means"]["outward_release_to_completion"]["passed"],
                    "road_passed": p["means"]["road_offer_to_exit"]["passed"],
                }));
            }
        }
    }
    require(cells_15.len() == 15, "expected 15 matrix cells")?;
    let passed_cnt = cells_15
        .iter()
        .filter(|x| x["passed"] == true)
        .count();
    require(passed_cnt == 13, "expected exactly 13/15 passed cells")?;

    // Check FIFO / negative density / conservation across all observations in physics_audit.
    let obs = pa["observations"].as_object().ok_or("observations")?;
    let mut fifo_v = 0u64;
    let mut neg_v = 0u64;
    let mut cons_v = 0u64;
    let mut obs_summary = json!({});
    for (k, v) in obs {
        let fv = v["fifo_violations"].as_u64().ok_or("fifo_violations")?;
        let nv = v["negative_occupancy_cells"]
            .as_u64()
            .ok_or("negative_occupancy_cells")?;
        let cv = v["conservation_violations"]
            .as_u64()
            .ok_or("conservation_violations")?;
        fifo_v += fv;
        neg_v += nv;
        cons_v += cv;
        obs_summary[k] = json!({
            "step_s": v["step_s"],
            "time_s": v["time_s"],
            "closure_day": v["closure_day"],
            "clockwise": v["clockwise"],
            "signed_area": v["signed_area"],
            "fifo_checks": v["fifo_checks"],
            "fifo_violations": fv,
            "negative_occupancy_cells": nv,
            "conservation_violations": cv,
            "max_abs_cell_residual_veh": v["max_abs_cell_residual_veh"],
        });
    }
    require(
        fifo_v == 0 && neg_v == 0 && cons_v == 0,
        "physics_audit reported non-zero physical invariant violation",
    )?;

    // Nominal Courant ratios for free speed v_f = 14 m/s and wave speed w = 5 m/s over typical 25 m / 50 m short cells.
    let courant_table: Vec<Value> = [10.0_f64, 5.0, 2.5, 1.25, 0.625, 0.3125]
        .iter()
        .map(|&dt| {
            json!({
                "dt_s": dt,
                "min_cell_for_vf14_cfl1_m": 14.0 * dt,
                "min_cell_for_w5_cfl1_m": 5.0 * dt,
                "cfl_at_25m_vf14": 14.0 * dt / 25.0,
                "cfl_at_50m_vf14": 14.0 * dt / 50.0,
            })
        })
        .collect();

    let matrix15 = json!({
        "schema": "metroflow_q08_validate_matrix15_v1",
        "node": "VALIDATE",
        "governance_status": "BLOCKED_ON_UGD_2",
        "plan_json_sha256": PLAN_PIN,
        "plan_json_mutated": false,
        "physics_audit_sha256": file_sha(&pa_p)?,
        "four_grid_steps_s": grid["step_s"],
        "matrix_pairs_total": 15,
        "matrix_pairs_passed": 13,
        "matrix_pairs_failed": 2,
        "matrix_pass": false,
        "failing_cells_preserved": cells_15.iter().filter(|x| x["passed"] == false).cloned().collect::<Vec<_>>(),
        "cells": cells_15,
        "extended_fine_pairs_fabric_8h": pa["extended_pairs"],
        "grid3_full_day_s65_197": {
            "source_sha256": file_sha(&grid3_p)?,
            "step_sequence_s": [1.25, 0.625, 0.3125],
            "refinement_1.25_vs_0.625_passed": grid3["adjacent_refinement"]["1.25_to_0.625"]["refinement"]["passed"]
                .as_bool()
                .ok_or("grid3 1.25_to_0.625 passed missing")?,
            "refinement_0.625_vs_0.3125_passed": grid3["adjacent_refinement"]["0.625_to_0.3125"]["refinement"]["passed"]
                .as_bool()
                .ok_or("grid3 0.625_to_0.3125 passed missing")?,
        },
        "physical_invariant_totals": {
            "fifo_violations": fifo_v,
            "negative_occupancy_cells": neg_v,
            "conservation_violations": cons_v,
        },
        "courant_reference": courant_table,
    });

    let regimes = json!({
        "schema": "metroflow_q08_validate_regimes_v1",
        "node": "VALIDATE",
        "governance_status": "BLOCKED_ON_UGD_2",
        "scope": "Cross-regime synthesis contrasting b833-13394 bridge closure (8h/24h MFD clockwise hysteresis) against s65-197 [07:00, 10:00) arterial closure under fixed routing (GRID3/LOCK), finite-horizon adaptive car rerouting (ROUTE), and 2x2 transit supply (SERVICE). Unilateral Wardrop regret is explicitly UNIDENTIFIED without single-agent counterfactual rollouts.",
        "wardrop_unilateral_regret_status": "UNIDENTIFIED",
        "wardrop_unilateral_regret_reason": "Observed aggregate or herd-switched trajectories confound endogenous congestion feedback with individual best-response gain; unilateral deviation counterfactuals were not executed.",
        "bridge_closure_b833_13394_observations": {
            "static": obs_summary["static"],
            "dynamic": obs_summary["dynamic"],
            "both_clockwise_hysteresis": obs["static"]["clockwise"] == true && obs["dynamic"]["clockwise"] == true,
        },
        "arterial_closure_s65_197_regimes": {
            "lock_witness_sha256": file_sha(&lock_p)?,
            "route_grid_sha256": file_sha(&route_p)?,
            "service_arms_sha256": file_sha(&serv_p)?,
            "fixed_anchors_locked_end": route_g["arms"]["fixed"]["grids"]["ufine"]["ledger"]["locked_end"],
            "fixed_anchors_outward_mean_s": route_g["arms"]["fixed"]["grids"]["ufine"]["cohorts_vs_fixed"]["all_outward_28613"]["cand_mean_cost_s"]
                .as_f64()
                .ok_or("fixed outward mean missing")?,
            "adaptive_enroute_off_locked_end": route_g["arms"]["enroute_off"]["grids"]["ufine"]["ledger"]["locked_end"],
            "adaptive_enroute_off_outward_mean_s": route_g["arms"]["enroute_off"]["grids"]["ufine"]["cohorts_vs_fixed"]["all_outward_28613"]["cand_mean_cost_s"]
                .as_f64()
                .ok_or("enroute_off outward mean missing")?,
            "adaptive_enroute_on_locked_end": route_g["arms"]["enroute_on"]["grids"]["ufine"]["ledger"]["locked_end"],
            "adaptive_enroute_on_outward_mean_s": route_g["arms"]["enroute_on"]["grids"]["ufine"]["cohorts_vs_fixed"]["all_outward_28613"]["cand_mean_cost_s"]
                .as_f64()
                .ok_or("enroute_on outward mean missing")?,
            "adaptive_cost_reduction_supported": route_g["verdicts_vs_fixed"]["enroute_off"]["all_outward_28613"]["cost_reduction_supported"]
                .as_bool()
                .ok_or("route enroute_off verdict missing")?
                || route_g["verdicts_vs_fixed"]["enroute_on"]["all_outward_28613"]["cost_reduction_supported"]
                    .as_bool()
                    .ok_or("route enroute_on verdict missing")?,
            "service_orig_540_locked_end": serv_a["arms"]["orig_540"]["grids"]["coarse"]["locked_end"],
            "service_orig_2160_locked_end": serv_a["arms"]["orig_2160"]["grids"]["coarse"]["locked_end"],
            "service_feeder_540_locked_end": serv_a["arms"]["feeder_540"]["grids"]["coarse"]["locked_end"],
            "service_feeder_2160_locked_end": serv_a["arms"]["feeder_2160"]["grids"]["coarse"]["locked_end"],
            "service_feeder_2160_transit_completion_pct": serv_a["arms"]["feeder_2160"]["grids"]["coarse"]["transit"]["completion_pct"],
            "causal_outer_step_lock_detected_in_LOCK": {
                "control_locked_end": lock_w["arms"]["control"]["locked_end"].as_u64().ok_or("lock control locked_end")?,
                "cell1233_locked_end": lock_w["arms"]["cell1233"]["locked_end"].as_u64().ok_or("lock cell1233 locked_end")?,
                "cell1281_locked_end": lock_w["arms"]["cell1281"]["locked_end"].as_u64().ok_or("lock cell1281 locked_end")?,
                "first_sample_s": lock_w["arms"]["control"]["first_sample_s"].as_f64().ok_or("lock first_sample_s")?,
                "cycle_classification": lock_w["arms"]["control"]["cycle_audit"]["classification"].as_str().ok_or("lock classification")?,
            },
        },
        "all_physics_observations": obs_summary,
    });

    write_json(&out_root.join("VALIDATE/matrix15.json"), &matrix15)?;
    write_json(&out_root.join("VALIDATE/regimes.json"), &regimes)?;
    eprintln!("VALIDATE emit OK: 13/15 preserved (BLOCKED_ON_UGD_2), fifo/neg/cons violations = 0");
    Ok(())
}

fn emit_proof(bins: &Path, out_root: &Path) -> Result<()> {
    let proof_dir = out_root.join("PROOF");
    let out = Command::new(bins.join("metroflow-proof-audit"))
        .arg(&proof_dir)
        .output()
        .map_err(|e| format!("metroflow-proof-audit: {e}"))?;
    require(
        out.status.success(),
        &format!(
            "metroflow-proof-audit failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ),
    )?;
    let pr = read_json(&proof_dir.join("property_results.json"))?;
    let ce = read_json(&proof_dir.join("counterexamples.json"))?;
    require(
        pr["all_property_clusters_passed"] == true
            && pr["total_trials"] == 13200
            && pr["total_failures"] == 0
            && pr["mechanized_formal_theorems_verified"] == 0
            && ce["counterexamples"].as_array().is_some_and(|a| a.len() == 5),
        "PROOF output verification failed",
    )?;
    eprintln!("PROOF verify OK: 13,200/13,200 property trials passed; 0/5 mechanized proofs");
    Ok(())
}

fn emit_shape(root: &Path, raw_root: &Path, out_root: &Path) -> Result<()> {
    let fab_p = root.join("crates/metroflow-rust/src/atlas_fabric.rs");
    let grow_p = root.join("crates/metroflow-rust/src/atlas_grow.rs");
    require(
        file_sha(&fab_p)? == ATLAS_FABRIC_PIN,
        "Rule 8 atlas_fabric.rs SHA mismatch",
    )?;
    require(
        file_sha(&grow_p)? == ATLAS_GROW_PIN,
        "Rule 8 atlas_grow.rs SHA mismatch",
    )?;

    let dgs_p = root.join("results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json");
    let er_p = root.join("results/city_morphology_20261207/fabric_v2/elongation_repair_18ff0987.json");
    let dgs = read_json(&dgs_p)?;
    let er = read_json(&er_p)?;

    let fams = ["compact", "finegrain", "estates", "gridiron", "mixed"];
    let mut fam_summary = json!({});
    let mut total_towns = 0u64;
    let mut min_both_density = f64::INFINITY;
    let mut max_both_density = 0.0f64;
    for f in fams {
        let fd_dgs = &dgs["builds"]["both"]["families"][f];
        let fd_tr = &dgs["builds"]["trace"]["families"][f];
        let fd_er = &er["families"][f];
        let towns = fd_er["towns"]["count"].as_u64().ok_or("towns count")?;
        total_towns += towns;
        let dens_both = fd_dgs["blocks_per_km2_ratio_median"]
            .as_f64()
            .ok_or("both density ratio")?;
        min_both_density = min_both_density.min(dens_both);
        max_both_density = max_both_density.max(dens_both);
        let e7 = fd_er["by_build"]["7a203fc2"]["validation"]["block_elongation"]
            ["ratio_generated_to_spread"]
            .as_f64()
            .ok_or("7a elong")?;
        let e18 = fd_er["by_build"]["18ff0987"]["validation"]["block_elongation"]
            ["ratio_generated_to_spread"]
            .as_f64()
            .ok_or("18ff elong")?;
        let p18 = &fd_er["paired_against_base"]["18ff0987"]["elong_w1_log_to_heldout"];
        fam_summary[f] = json!({
            "towns": towns,
            "loto_city_trials": towns * 2,
            "density_ratio_median_trace": fd_tr["blocks_per_km2_ratio_median"],
            "density_ratio_median_both": dens_both,
            "made_over_mixture_median_both": fd_dgs["made_over_mixture_median"],
            "own_band_use_over_town_median_both": fd_dgs["own_band_use_over_town_median"],
            "elongation_ratio_7a203fc2": e7,
            "elongation_ratio_18ff0987_withdrawn": e18,
            "paired_18ff_vs_7a_log_w1_ratio": p18["median_ratio_change"],
            "paired_18ff_vs_7a_log_w1_ci95": p18["bootstrap_95"],
        });
    }
    require(total_towns == 109, &format!("expected 109 towns, got {total_towns}"))?;

    let b7_fail: u64 = er["provenance"]["builds"]["7a203fc2"]["failed_steps"]
        .as_object()
        .ok_or("7a failed_steps")?
        .values()
        .filter_map(Value::as_u64)
        .sum();
    let b18_fail: u64 = er["provenance"]["builds"]["18ff0987"]["failed_steps"]
        .as_object()
        .ok_or("18ff failed_steps")?
        .values()
        .filter_map(Value::as_u64)
        .sum();

    let raw_loto_7a = raw_root.join("fab_v2/loto_f_all.json");
    let raw_loto_18 = raw_root.join("fab_v2/loto_18ff0987.json");
    let raw_7a_sha = if raw_loto_7a.is_file() {
        Some(file_sha(&raw_loto_7a)?)
    } else {
        None
    };
    let raw_18_sha = if raw_loto_18.is_file() {
        Some(file_sha(&raw_loto_18)?)
    } else {
        None
    };

    let folds = json!({
        "schema": "metroflow_q08_shape_folds_v1",
        "node": "SHAPE",
        "governance_status": "BLOCKED_ON_UGD_1",
        "blocker_id": "BLK-T1-01",
        "rule8_generator_invariance": {
            "atlas_fabric_rs_sha256": ATLAS_FABRIC_PIN,
            "atlas_grow_rs_sha256": ATLAS_GROW_PIN,
            "generators_mutated": false,
            "rule8_block_size_slots_remaining": 0,
            "rule8_block_shape_slots_remaining": 1,
        },
        "source_artifacts": {
            "density_gap_split_sha256": file_sha(&dgs_p)?,
            "elongation_repair_sha256": file_sha(&er_p)?,
            "raw_loto_7a203fc2_sha256": raw_7a_sha,
            "raw_loto_18ff0987_sha256": raw_18_sha,
        },
        "loto_coverage": {
            "towns": total_towns,
            "seeds": [11, 12],
            "total_city_evaluations": total_towns * 2,
            "failed_generation_steps_7a203fc2": b7_fail,
            "failed_generation_steps_18ff0987": b18_fail,
            "geometric_mean_60_7a203fc2": er["provenance"]["builds"]["7a203fc2"]["geometric_mean_60"],
            "geometric_mean_60_18ff0987": er["provenance"]["builds"]["18ff0987"]["geometric_mean_60"],
        },
        "summary_gaps": {
            "both_blocks_per_km2_ratio_median_range": [min_both_density, max_both_density],
            "gridiron_elongation_ratio_7a203fc2": fam_summary["gridiron"]["elongation_ratio_7a203fc2"],
            "gridiron_elongation_pass": false,
            "density_gap_pass": false,
            "withdrawn_18ff0987_regressed_compact_ci95_above_1": true,
        },
        "families": fam_summary,
    });
    write_json(&out_root.join("SHAPE/folds.json"), &folds)?;

    let shape_md = format!(
        "# Q08 SHAPE 형태학 LOTO 진단 및 UGD-1 차단 결정\n\n\
         - **거버넌스 상태**: `BLOCKED_ON_UGD_1` (`BLK-T1-01`). Rule 8 생성기 정본(`atlas_fabric.rs`, `atlas_grow.rs`) 해시 불변 확인.\n\
         - **LOTO 범위**: 5개 도시군 109개 도시 × 2개 시드(`11, 12`) = **218회** 평가 (`7a203fc2` 생성 실패 {}건, 철회된 `18ff0987` 실패 {}건).\n\
         - **미해결 결함**:\n\
           1. `both` 기준 `blocks_per_km2` 중앙값 비는 **{:.3}x–{:.3}x**(`compact` {:.3}x ~ `estates` {:.3}x)로 0.85–1.25 목표를 초과.\n\
           2. `gridiron` 블록 세장비(`block_elongation`) 생성/실측 분산 비는 `7a203fc2`에서 **{:.3}** (실패). 철회된 `18ff0987`은 `gridiron`을 {:.3}으로 낮췄으나 `compact` 쌍대 log-W1 비를 {:.3}(95% CI [{:.3}, {:.3}])로 악화시켜 철회됨.\n\
         - **차단 사유**: `block_size` Rule 8 슬롯 소진(0/2) 및 `block_shape` 잔여 슬롯(1/2) 사용 범위(`UGD-1` 옵션 A/B/C)에 대한 인간 승인 전까지 생성기 수정을 금지한다.\n",
        b7_fail,
        b18_fail,
        min_both_density,
        max_both_density,
        fam_summary["compact"]["density_ratio_median_both"].as_f64().unwrap(),
        fam_summary["estates"]["density_ratio_median_both"].as_f64().unwrap(),
        fam_summary["gridiron"]["elongation_ratio_7a203fc2"].as_f64().unwrap(),
        fam_summary["gridiron"]["elongation_ratio_18ff0987_withdrawn"].as_f64().unwrap(),
        fam_summary["compact"]["paired_18ff_vs_7a_log_w1_ratio"].as_f64().unwrap(),
        fam_summary["compact"]["paired_18ff_vs_7a_log_w1_ci95"][0].as_f64().unwrap(),
        fam_summary["compact"]["paired_18ff_vs_7a_log_w1_ci95"][1].as_f64().unwrap(),
    );
    fs::write(out_root.join("SHAPE/shape_decision.md"), shape_md).map_err(|e| e.to_string())?;
    eprintln!(
        "SHAPE emit OK: 109 towns x 2 seeds = 218 LOTO (both density={min_both_density:.3}..{max_both_density:.3}x, BLOCKED_ON_UGD_1)"
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [bins, raw_root, out_root] => {
            let root = std::env::current_dir().map_err(|e| e.to_string())?;
            let bins_p = fs::canonicalize(bins).map_err(|e| e.to_string())?;
            let raw_p = PathBuf::from(raw_root);
            let out_p = PathBuf::from(out_root);
            emit_validate(&root, &out_p)?;
            emit_proof(&bins_p, &out_p)?;
            emit_shape(&root, &raw_p, &out_p)?;
            Ok(())
        }
        _ => Err("usage: metroflow-validate-proof-shape BIN_DIR RAW_ROOT OUT_ROOT".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_are_64_hex_chars() {
        for p in [PLAN_PIN, ATLAS_FABRIC_PIN, ATLAS_GROW_PIN] {
            assert_eq!(p.len(), 64);
            assert!(p.chars().all(|c| c.is_ascii_hexdigit()));
        }
    }
}
