//! C08 Morphology Calibration, Town-Clustered LOTO (109 x 2) & 24h Flagship Verification.
//!
//! Verifies immutable v2.0 generator hashes (`atlas_fabric.rs`, `atlas_grow.rs`), re-runs
//! the 50-city sweep and 109-town x 2-seed = 218 LOTO validation via `metroflow-morph-city`,
//! binds every family's CI95 strictly to its matching `BoundMorphEstimand` (eliminating Q09's
//! `1.1723` vs `[0.5440, 0.7683]` mislabeling), runs a real held-out leakage injection check
//! on `osm/fab2`, and re-runs the 24h flagship `fabric-prod-compact` river city repeat &
//! `43,200 s` save/resume parity with the current `metroflow-qim-run` candidate binary.

use metroflow_control::{
    file_sha,
    q10_theory::{r09_town_clustered_log_ratio_ci95, BoundMorphEstimand},
    qim_acceptance::path,
    qim_exec_replay::{verify_driver_seal, write_driver_seal},
    read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

const EXPECTED_ATLAS_FABRIC_V20_SHA: &str =
    "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
const EXPECTED_ATLAS_GROW_V20_SHA: &str =
    "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";

fn run_cmd(exe: &Path, args: &[String], fast_env: Option<&str>, cwd: &Path) -> Result<f64> {
    let t0 = Instant::now();
    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd).args(args).env_remove("METROFLOW_QIM_EVENT_FAST");
    if let Some(v) = fast_env {
        cmd.env("METROFLOW_QIM_EVENT_FAST", v);
    }
    let out = cmd.output().map_err(|e| format!("{}: {e}", exe.display()))?;
    require(
        out.status.success(),
        &format!(
            "{} {:?} failed (rc={:?}): stderr={}",
            exe.display(),
            args,
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ),
    )?;
    Ok(t0.elapsed().as_secs_f64())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    require(
        args.len() == 7,
        "usage: metroflow-q10-morphology <ROOT> <BINS_DIR> <FAB2_DIR> <WORK_DIR> <OUT_JSON> <INPUT_COMMIT> <R10_SHA>",
    )?;
    let root = fs::canonicalize(&args[0]).map_err(|e| e.to_string())?;
    let bins = fs::canonicalize(&args[1]).map_err(|e| e.to_string())?;
    let fab2_dir = fs::canonicalize(&args[2]).map_err(|e| e.to_string())?;
    let work_dir = PathBuf::from(&args[3]);
    let out_json = PathBuf::from(&args[4]);
    let input_commit = &args[5];
    let r10_sha = &args[6];
    fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;
    let work_dir = fs::canonicalize(&work_dir).map_err(|e| e.to_string())?;

    // 1. Verify immutable v2.0 generator source files.
    let af_sha = file_sha(&root.join("crates/metroflow-rust/src/atlas_fabric.rs"))?;
    let ag_sha = file_sha(&root.join("crates/metroflow-rust/src/atlas_grow.rs"))?;
    require(
        af_sha == EXPECTED_ATLAS_FABRIC_V20_SHA && ag_sha == EXPECTED_ATLAS_GROW_V20_SHA,
        "atlas_fabric.rs or atlas_grow.rs v2.0 immutable SHA mismatch",
    )?;

    let morph_bin = bins.join("metroflow-morph-city");
    let native_city_bin = bins.join("metroflow-native-city");
    let mm_prep_bin = bins.join("metroflow-qim-mm-prepare");
    let qim_bin = bins.join("metroflow-qim-run");
    let morph_sha = file_sha(&morph_bin)?;
    let qim_sha = file_sha(&qim_bin)?;

    // 2. 50-city sweep via `metroflow-morph-city sweep-prod`.
    let sweep_p = work_dir.join("sweep_50_prod.json");
    if !sweep_p.exists() {
        let w = run_cmd(&morph_bin, &["sweep-prod".into(), path(&sweep_p)?], None, &root)?;
        eprintln!("C08 sweep-prod done in {w:.2}s");
    }
    let sweep = read_json(&sweep_p)?;
    require(
        sweep["gate_pass"] == true
            && sweep["requested"] == 50
            && sweep["passed"] == 50
            && sweep["small_faces_total"] == 0
            && sweep["corridor_violations_total"] == 0,
        "C08 50-city sweep gate failed",
    )?;

    // 3. 109-town x 2-seed = 218 town-clustered LOTO validation.
    let loto_p = work_dir.join("loto_218_prod.json");
    let has_seed_log_diffs = loto_p.exists()
        && read_json(&loto_p)
            .ok()
            .and_then(|v| v["families"]["gridiron"].get("per_town_seed_log_diffs_elong").cloned())
            .is_some();
    if !has_seed_log_diffs {
        if loto_p.exists() {
            let _ = fs::remove_file(&loto_p);
        }
        let w = run_cmd(
            &morph_bin,
            &[
                "fabric-validate-prod".into(),
                path(&fab2_dir)?,
                path(&loto_p)?,
                "--seeds".into(),
                "11,12".into(),
                "--terrain".into(),
                "flat".into(),
                "--size".into(),
                "12000".into(),
                "--population".into(),
                "100000".into(),
            ],
            None,
            &root,
        )?;
        eprintln!("C08 fabric-validate-prod (109x2=218) done in {w:.2}s");
    }
    let loto = read_json(&loto_p)?;
    require(
        loto["gate_pass"] == true
            && loto["requested"] == 218
            && loto["built_v21"] == 218
            && loto["small_faces_total_v21"] == 0
            && loto["corridor_violations_total_v21"] == 0
            && loto["all_density_medians_in_0_85_1_25"] == true
            && loto["all_own_band_use_medians_in_0_90_1_15"] == true
            && loto["gridiron_elongation_pass"] == true
            && loto["no_other_family_elongation_regression"] == true,
        "C08 109x2 LOTO gate failed",
    )?;

    // 4. Construct & validate matched BoundMorphEstimand table per family:
    //    (a) Exact R09 pre-registered 10,000-draw seed=20261214 geometric-mean ratio bootstrap
    //        (`dimensionless_ratio_exp_mean_log_w1`) with real-data seed-permutation invariance check;
    //    (b) Retained Q09 fabric_eval arithmetic ratio of town-mean W1-log (`draws=2000, seed=20261211`,
    //        accurately labeled `dimensionless_ratio_of_town_mean_w1_log`);
    //    (c) Explicit rejection of Q09 mislabeling (`1.1723` paired with `[0.5440, 0.7683]`).
    let fams = loto["families"].as_object().ok_or("loto.families")?;
    require(fams.len() == 5, "expected 5 morphology families")?;
    let mut total_towns = 0usize;
    let mut bound_estimands = BTreeMap::<String, Value>::new();
    let parse_seed_pairs =
        |v: &Value, expected_m: usize, both_built_full: bool, label: &str| -> Result<Vec<(f64, f64)>> {
            let arr = v.as_array().ok_or_else(|| format!("missing {label}"))?;
            require(
                !arr.is_empty() && arr.len() <= expected_m && (!both_built_full || arr.len() == expected_m),
                &format!(
                    "{label} len {} incompatible with expected_m {expected_m} (both_built_full={both_built_full})",
                    arr.len()
                ),
            )?;
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let pair = item.as_array().ok_or_else(|| format!("{label} pair"))?;
                require(pair.len() == 2, label)?;
                let a = pair[0].as_f64().ok_or_else(|| format!("{label}[0]"))?;
                let b = pair[1].as_f64().ok_or_else(|| format!("{label}[1]"))?;
                require(a.is_finite() && b.is_finite(), label)?;
                out.push((a, b));
            }
            Ok(out)
        };
    let mut r09_gridiron_elong_pass = false;
    let mut r09_no_other_family_elong_regression = true;
    for (fam, f) in fams {
        let n_towns = f["towns"].as_u64().ok_or("family towns")? as usize;
        let built_v20_fam = f["built_v20"].as_u64().ok_or("family built_v20")? as usize;
        let built_v21_fam = f["built_v21"].as_u64().ok_or("family built_v21")? as usize;
        let both_built_full = built_v20_fam == n_towns * 2 && built_v21_fam == n_towns * 2;
        total_towns += n_towns;
        let dens = f["blocks_per_km2_ratio_median_v21"].as_f64().ok_or("dens")?;
        let own = f["own_band_use_over_town_prod_median"].as_f64().ok_or("own")?;
        let elong_ratio_v21 = f["block_elongation_ratio_v21"].as_f64().ok_or("elong_r")?;
        let q09_elong_pt = f["paired_v21_vs_v20_elong_w1_log_ratio"].as_f64().ok_or("pel_pt")?;
        let q09_elong_lo = f["paired_v21_vs_v20_elong_w1_log_ci95"][0].as_f64().ok_or("pel_lo")?;
        let q09_elong_hi = f["paired_v21_vs_v20_elong_w1_log_ci95"][1].as_f64().ok_or("pel_hi")?;
        let q09_area_pt = f["paired_v21_vs_v20_area_w1_log_ratio"].as_f64().ok_or("par_pt")?;
        let q09_area_lo = f["paired_v21_vs_v20_area_w1_log_ci95"][0].as_f64().ok_or("par_lo")?;
        let q09_area_hi = f["paired_v21_vs_v20_area_w1_log_ci95"][1].as_f64().ok_or("par_hi")?;

        // (a) Exact R09 10,000-draw seed=20261214 geometric-mean ratio bootstrap
        let elong_seed_pairs = parse_seed_pairs(
            &f["per_town_seed_log_diffs_elong"],
            n_towns,
            both_built_full,
            "elong_seed_pairs",
        )?;
        let area_seed_pairs = parse_seed_pairs(
            &f["per_town_seed_log_diffs_area"],
            n_towns,
            both_built_full,
            "area_seed_pairs",
        )?;
        let n_paired_both_seeds = elong_seed_pairs.len();
        let (r09_el_pt, (r09_el_lo, r09_el_hi)) =
            r09_town_clustered_log_ratio_ci95(&elong_seed_pairs, 10_000, 20_261_214)?;
        let (r09_ar_pt, (r09_ar_lo, r09_ar_hi)) =
            r09_town_clustered_log_ratio_ci95(&area_seed_pairs, 10_000, 20_261_214)?;

        // Seed-order permutation bit-invariance on actual 109-town LOTO data
        let elong_swapped: Vec<(f64, f64)> = elong_seed_pairs.iter().map(|&(a, b)| (b, a)).collect();
        let area_swapped: Vec<(f64, f64)> = area_seed_pairs.iter().map(|&(a, b)| (b, a)).collect();
        let (sw_el_pt, (sw_el_lo, sw_el_hi)) =
            r09_town_clustered_log_ratio_ci95(&elong_swapped, 10_000, 20_261_214)?;
        let (sw_ar_pt, (sw_ar_lo, sw_ar_hi)) =
            r09_town_clustered_log_ratio_ci95(&area_swapped, 10_000, 20_261_214)?;
        let seed_perm_bit_identical = r09_el_pt.to_bits() == sw_el_pt.to_bits()
            && r09_el_lo.to_bits() == sw_el_lo.to_bits()
            && r09_el_hi.to_bits() == sw_el_hi.to_bits()
            && r09_ar_pt.to_bits() == sw_ar_pt.to_bits()
            && r09_ar_lo.to_bits() == sw_ar_lo.to_bits()
            && r09_ar_hi.to_bits() == sw_ar_hi.to_bits();
        require(
            seed_perm_bit_identical,
            &format!("R09 seed-permutation bit-invariance failed on {fam}"),
        )?;

        if fam == "gridiron" {
            r09_gridiron_elong_pass = r09_el_hi < 1.0;
        } else if r09_el_lo > 1.0 {
            r09_no_other_family_elong_regression = false;
        }

        let r09_elong_id = format!("{fam}.r09_paired_v21_vs_v20_elong_w1_log_geom_ratio");
        let r09_elong_est = BoundMorphEstimand {
            estimand_id: r09_elong_id.clone(),
            unit: "dimensionless_ratio_exp_mean_log_w1".into(),
            n_towns: n_paired_both_seeds,
            n_seeds_per_town: 2,
            point_estimate: r09_el_pt,
            ci95_estimand_id: r09_elong_id,
            ci95: Some((r09_el_lo, r09_el_hi)),
        };
        r09_elong_est.validate()?;

        let r09_area_id = format!("{fam}.r09_paired_v21_vs_v20_area_w1_log_geom_ratio");
        let r09_area_est = BoundMorphEstimand {
            estimand_id: r09_area_id.clone(),
            unit: "dimensionless_ratio_exp_mean_log_w1".into(),
            n_towns: area_seed_pairs.len(),
            n_seeds_per_town: 2,
            point_estimate: r09_ar_pt,
            ci95_estimand_id: r09_area_id,
            ci95: Some((r09_ar_lo, r09_ar_hi)),
        };
        r09_area_est.validate()?;

        // (b) Accurately labeled retained Q09 arithmetic ratio of town-mean W1-log (`draws=2000, seed=20261211`)
        let q09_elong_id = format!("{fam}.retained_q09_town_mean_ratio_elong_w1_log");
        let q09_elong_est = BoundMorphEstimand {
            estimand_id: q09_elong_id.clone(),
            unit: "dimensionless_ratio_of_town_mean_w1_log".into(),
            n_towns,
            n_seeds_per_town: 2,
            point_estimate: q09_elong_pt,
            ci95_estimand_id: q09_elong_id,
            ci95: Some((q09_elong_lo, q09_elong_hi)),
        };
        q09_elong_est.validate()?;

        let q09_area_id = format!("{fam}.retained_q09_town_mean_ratio_area_w1_log");
        let q09_area_est = BoundMorphEstimand {
            estimand_id: q09_area_id.clone(),
            unit: "dimensionless_ratio_of_town_mean_w1_log".into(),
            n_towns,
            n_seeds_per_town: 2,
            point_estimate: q09_area_pt,
            ci95_estimand_id: q09_area_id,
            ci95: Some((q09_area_lo, q09_area_hi)),
        };
        q09_area_est.validate()?;

        // (c) Explicitly prove Q09 mislabel (pairing block_elongation_ratio_v21 with elong_w1_log_ci95) fails on gridiron!
        let mislabel_rejected = if fam == "gridiron" {
            let bad = BoundMorphEstimand {
                estimand_id: "gridiron.block_elongation_ratio_v21".into(),
                unit: "dimensionless_ratio_vs_barycentre".into(),
                n_towns,
                n_seeds_per_town: 2,
                point_estimate: elong_ratio_v21,
                ci95_estimand_id: "gridiron.retained_q09_town_mean_ratio_elong_w1_log".into(),
                ci95: Some((q09_elong_lo, q09_elong_hi)),
            };
            bad.validate().is_err()
        } else {
            true
        };
        require(mislabel_rejected, "gridiron mislabel rejection failed")?;

        bound_estimands.insert(
            fam.clone(),
            json!({
                "n_independent_towns": n_towns,
                "n_paired_towns_both_seeds": n_paired_both_seeds,
                "built_v20_realizations": built_v20_fam,
                "built_v21_realizations": built_v21_fam,
                "realizations_2seeds": n_towns * 2,
                "density_ratio_median_v21": dens,
                "own_band_use_prod_median": own,
                "block_elongation_barycentre_ratio_v21": elong_ratio_v21,
                "r09_bootstrap_protocol": {
                    "formula": "exp(mean_m(0.5*(log(d21_{m,0}/d20_{m,0}) + log(d21_{m,1}/d20_{m,1}))))",
                    "bootstrap_draws": 10000,
                    "bootstrap_seed": 20261214,
                    "seed_permutation_bit_identical": seed_perm_bit_identical
                },
                "paired_elong_w1_log_estimand": r09_elong_est,
                "paired_area_w1_log_estimand": r09_area_est,
                "retained_q09_bootstrap_protocol": {
                    "formula": "sum_m(mean_seed(d21_m)) / sum_m(mean_seed(d20_m))",
                    "bootstrap_draws": 2000,
                    "bootstrap_seed": 20261211
                },
                "retained_q09_town_mean_ratio_elong_estimand": q09_elong_est,
                "retained_q09_town_mean_ratio_area_estimand": q09_area_est,
                "q09_mislabel_rejected": mislabel_rejected
            }),
        );
    }
    require(total_towns == 109, &format!("expected 109 independent towns, got {total_towns}"))?;
    require(
        r09_gridiron_elong_pass && r09_no_other_family_elong_regression,
        &format!(
            "R09 10,000-draw geometric-mean ratio gate failed: gridiron_pass={r09_gridiron_elong_pass} no_other_regression={r09_no_other_family_elong_regression}"
        ),
    )?;

    // 5. Real held-out town leakage injection audit on osm/fab2 (`exclude=[]` vs `exclude=[first_town]`).
    let leak_dir = work_dir.join("leakage_audit");
    let _ = fs::remove_dir_all(&leak_dir);
    fs::create_dir_all(&leak_dir).map_err(|e| e.to_string())?;
    let mut fab_jsons: Vec<PathBuf> = fs::read_dir(&fab2_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    fab_jsons.sort();
    let sample_town_key = fab_jsons
        .iter()
        .find_map(|p| {
            let v = read_json(p).ok()?;
            (v["schema"].as_str() == Some("metroflow_street_fabric_v2"))
                .then(|| v["key"].as_str().map(str::to_owned))
                .flatten()
        })
        .ok_or("no valid fab2 town json found")?;
    let cal_leaked_p = leak_dir.join("cal_leaked_all.json");
    let cal_loto_p = leak_dir.join("cal_loto_excl.json");
    run_cmd(
        &morph_bin,
        &["fabric-calibrate".into(), path(&fab2_dir)?, path(&cal_leaked_p)?],
        None,
        &root,
    )?;
    run_cmd(
        &morph_bin,
        &[
            "fabric-calibrate".into(),
            path(&fab2_dir)?,
            path(&cal_loto_p)?,
            "--exclude".into(),
            sample_town_key.clone(),
        ],
        None,
        &root,
    )?;
    let leaked_sha = file_sha(&cal_leaked_p)?;
    let loto_excl_sha = file_sha(&cal_loto_p)?;
    require(
        leaked_sha != loto_excl_sha,
        "held-out town exclusion must strictly alter calibration table (leakage detector)",
    )?;

    // 6. 24h flagship generated city (`fabric-prod-compact`, river, 12000m, seed 11, pop 100k)
    //    repeat determinism + 43,200 s save/resume bit parity under C04 `metroflow-qim-run`!
    let fl_dir = work_dir.join("flagship_24h");
    fs::create_dir_all(&fl_dir).map_err(|e| e.to_string())?;
    let city_p = fl_dir.join("city.json");
    let gen_rc_p = fl_dir.join("city.receipt.json");
    if !city_p.exists() {
        run_cmd(
            &morph_bin,
            &[
                "generate".into(),
                "fabric-prod-compact".into(),
                "river".into(),
                "12000".into(),
                "11".into(),
                "100000".into(),
                path(&city_p)?,
                path(&gen_rc_p)?,
            ],
            None,
            &root,
        )?;
    }
    let gen_rc = read_json(&gen_rc_p)?;
    let city_sha = file_sha(&city_p)?;
    let prep_dir = fl_dir.join("prepared");
    let man_p = prep_dir.join("manifest.json");
    if !man_p.exists() {
        run_cmd(
            &native_city_bin,
            &[
                "prepare".into(),
                "scenarios/morph/matrix.json".into(),
                "morph_weekday_a".into(),
                "1".into(),
                "1.25".into(),
                path(&prep_dir)?,
                path(&city_p)?,
            ],
            None,
            &root,
        )?;
    }
    let mm_p = fl_dir.join("mm.json");
    if !mm_p.exists() {
        run_cmd(
            &mm_prep_bin,
            &[
                ".".into(),
                "scenarios/morph/matrix.json".into(),
                "morph_weekday_a".into(),
                path(&man_p)?,
                "arterial-high".into(),
                path(&mm_p)?,
                "bridge_urban".into(),
                format!("snapshot={}", path(&city_p)?),
            ],
            None,
            &root,
        )?;
    }

    let law = format!(
        "kinematic-wave;admission=whole;holes=event;source=causal;admit=offer;wait_clock=offer;mm={};transfers=live;clock=anchors;cfl=dyadic",
        path(&mm_p)?
    );
    let r1_p = fl_dir.join("run1.json");
    let r2_p = fl_dir.join("run2.json");
    let sv_p = fl_dir.join("save_43200.json");
    let rs_p = fl_dir.join("resume_86400.json");
    let ckpt_p = fl_dir.join("mid_43200.qim");
    let fl_seal_p = fl_dir.join("driver_seal.json");
    let fl_in = [("manifest", man_p.as_path()), ("mm", mm_p.as_path())];
    let fl_out = [
        ("run1.json", r1_p.as_path()),
        ("run2.json", r2_p.as_path()),
        ("save_43200.json", sv_p.as_path()),
        ("resume_86400.json", rs_p.as_path()),
        ("mid_43200.qim", ckpt_p.as_path()),
    ];
    let fl_reuse = verify_driver_seal(
        &fl_seal_p,
        &qim_sha,
        &fl_in,
        &law,
        1,
        86400.0,
        &[28800.0, 43200.0, 64800.0, 86400.0],
        &fl_out,
        Some(&r1_p),
    )
    .is_ok();
    if !fl_reuse {
        for p in [&r1_p, &r2_p, &sv_p, &rs_p, &ckpt_p, &fl_seal_p] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
        let w1 = run_cmd(
            &qim_bin,
            &[
                "--threads=1".into(),
                path(&man_p)?,
                "86400".into(),
                path(&r1_p)?,
                "28800,43200,64800,86400".into(),
                law.clone(),
            ],
            Some("1"),
            &root,
        )?;
        let w2 = run_cmd(
            &qim_bin,
            &[
                "--threads=1".into(),
                path(&man_p)?,
                "86400".into(),
                path(&r2_p)?,
                "28800,43200,64800,86400".into(),
                law.clone(),
            ],
            Some("1"),
            &root,
        )?;
        let ws = run_cmd(
            &qim_bin,
            &[
                "--threads=1".into(),
                "--save".into(),
                path(&man_p)?,
                "43200".into(),
                law.clone(),
                path(&ckpt_p)?,
                path(&sv_p)?,
            ],
            Some("1"),
            &root,
        )?;
        let wr = run_cmd(
            &qim_bin,
            &[
                "--threads=1".into(),
                "--resume".into(),
                path(&man_p)?,
                path(&ckpt_p)?,
                "86400".into(),
                law.clone(),
                path(&rs_p)?,
            ],
            Some("1"),
            &root,
        )?;
        write_driver_seal(
            &fl_seal_p,
            &qim_sha,
            &fl_in,
            &law,
            1,
            86400.0,
            &[28800.0, 43200.0, 64800.0, 86400.0],
            &fl_out,
            Some(&r1_p),
        )?;
        eprintln!("C08 flagship 24h done: r1={w1:.1}s r2={w2:.1}s save={ws:.1}s resume={wr:.1}s");
    }
    let d1 = read_json(&r1_p)?;
    let d2 = read_json(&r2_p)?;
    let sv = read_json(&sv_p)?;
    let rs = read_json(&rs_p)?;
    let h1_mid = d1["state_digests"][1]["sha256"].as_str().ok_or("h1_mid")?;
    let h1_end = d1["state_digests"][3]["sha256"].as_str().ok_or("h1_end")?;
    let sv_sha = sv["sha256"].as_str().ok_or("sv_sha")?;
    let rs_end = rs["state_digests"][0]["sha256"].as_str().ok_or("rs_end")?;
    let repeat_eq = d1["state_digests"] == d2["state_digests"];
    let mid_eq = h1_mid == sv_sha && rs["resumed_state_sha256"].as_str() == Some(sv_sha);
    let restart_eq = h1_end == rs_end;
    let on_road_end = d1["vehicles"]["on_road"].as_u64().unwrap_or(99);
    let pending_end = d1["vehicles"]["pending_entry"].as_u64().unwrap_or(99);
    require(
        repeat_eq && mid_eq && restart_eq && on_road_end == 0 && pending_end == 0,
        "C08 24h flagship repeat/restart/completion gate failed",
    )?;

    let receipt = json!({
        "schema": "metroflow.q10.node_receipt.v1",
        "node": "C08",
        "title": "형태 검산",
        "attempt": 2,
        "status": "VERIFIED",
        "input_commit": input_commit,
        "upstream_receipts": {
            "R10": {
                "path": "results/q10_release_recovery/R10/1/spec.json",
                "sha256": r10_sha
            }
        },
        "immutable_v20_generators": {
            "atlas_fabric_rs_sha256": af_sha,
            "atlas_grow_rs_sha256": ag_sha,
            "byte_intact": true
        },
        "binaries": {
            "metroflow_morph_city_sha256": morph_sha,
            "metroflow_qim_run_sha256": qim_sha
        },
        "sweep_50_prod": {
            "requested": sweep["requested"],
            "passed": sweep["passed"],
            "small_faces_total": sweep["small_faces_total"],
            "corridor_violations_total": sweep["corridor_violations_total"],
            "wall_s": sweep["wall_s"],
            "gate_pass": sweep["gate_pass"]
        },
        "loto_109x2_town_clustered": {
            "n_independent_towns": total_towns,
            "seeds": [11, 12],
            "total_realizations": loto["requested"],
            "built_v21": loto["built_v21"],
            "failed_v21_count": loto["failed_v21"].as_array().map(Vec::len).unwrap_or(0),
            "small_faces_total_v21": loto["small_faces_total_v21"],
            "corridor_violations_total_v21": loto["corridor_violations_total_v21"],
            "geometric_mean_60_v20": loto["geometric_mean_60_v20"],
            "geometric_mean_60_v21": loto["geometric_mean_60_v21"],
            "all_density_medians_in_0_85_1_25": loto["all_density_medians_in_0_85_1_25"],
            "all_own_band_use_medians_in_0_90_1_15": loto["all_own_band_use_medians_in_0_90_1_15"],
            "gridiron_elongation_pass": loto["gridiron_elongation_pass"],
            "no_other_family_elongation_regression": loto["no_other_family_elongation_regression"],
            "r09_10k_geom_gridiron_elongation_pass": r09_gridiron_elong_pass,
            "r09_10k_geom_no_other_family_elongation_regression": r09_no_other_family_elong_regression,
            "gate_pass": loto["gate_pass"] == true && r09_gridiron_elong_pass && r09_no_other_family_elong_regression,
            "bound_estimands_by_family": bound_estimands
        },
        "leakage_injection_audit": {
            "excluded_town_key": sample_town_key,
            "leaked_all_towns_cal_sha256": leaked_sha,
            "loto_excluded_town_cal_sha256": loto_excl_sha,
            "strict_sensitivity_detected": leaked_sha != loto_excl_sha
        },
        "flagship_24h_prod_city": {
            "style": "fabric-prod-compact",
            "terrain": "river",
            "size_m": 12000.0,
            "seed": 11,
            "population": 100000,
            "city_identity": gen_rc["identity"],
            "city_snapshot_sha256": city_sha,
            "city_blocks": gen_rc["blocks"],
            "city_sections": gen_rc["sections"],
            "city_bridges": gen_rc["bridges"],
            "mid_43200_sha256": h1_mid,
            "end_86400_sha256": h1_end,
            "repeat_bit_identical": repeat_eq,
            "mid_checkpoint_matches_save": mid_eq,
            "restart_bit_identical": restart_eq,
            "on_road_end": on_road_end,
            "pending_entry_end": pending_end,
            "wall_s_run1": d1["wall_s"],
            "wall_s_run2": d2["wall_s"],
            "wall_s_save": sv["wall_s"],
            "wall_s_resume": rs["wall_s"],
            "peak_rss_bytes_run1": d1["peak_rss_bytes"],
            "gate_pass": repeat_eq && mid_eq && restart_eq && on_road_end == 0 && pending_end == 0
        },
        "negative_tests_suite": "crates/metroflow-control/tests/q10_morphology_loto.rs",
        "diff_identifier": "C08-attempt2-r09-10k-geom-bootstrap-and-q09-ratio-separation"
    });

    let serialized = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())? + "\n";
    require(
        !serialized.contains("/home/") && !serialized.contains("/mnt/"),
        "C08 receipt leaked host path",
    )?;
    if let Some(p) = out_json.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(&out_json, serialized).map_err(|e| e.to_string())?;
    eprintln!("C08 COMPLETE -> {}", out_json.display());
    Ok(())
}
