use metroflow_control::file_sha;
use metroflow_control::q10_theory::{r09_town_clustered_log_ratio_ci95, BoundMorphEstimand};
use std::path::Path;

const EXPECTED_ATLAS_FABRIC_V20_SHA: &str =
    "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
const EXPECTED_ATLAS_GROW_V20_SHA: &str =
    "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";

#[test]
fn c08_v20_generators_remain_byte_intact() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(
        file_sha(&root.join("crates/metroflow-rust/src/atlas_fabric.rs")).unwrap(),
        EXPECTED_ATLAS_FABRIC_V20_SHA
    );
    assert_eq!(
        file_sha(&root.join("crates/metroflow-rust/src/atlas_grow.rs")).unwrap(),
        EXPECTED_ATLAS_GROW_V20_SHA
    );
}

#[test]
fn c08_rejects_q09_mislabeled_elongation_ratio_with_log_w1_ci95() {
    // Q09 mislabeled 1.1723 (barycentre elongation ratio) with [0.5440, 0.7683] (log-W1 ratio CI95).
    let mislabeled = BoundMorphEstimand {
        estimand_id: "gridiron.block_elongation_ratio_v21".into(),
        unit: "dimensionless_ratio_vs_barycentre".into(),
        n_towns: 23,
        n_seeds_per_town: 2,
        point_estimate: 1.1723,
        ci95_estimand_id: "gridiron.paired_v21_vs_v20_elong_w1_log_ratio".into(),
        ci95: Some((0.5440, 0.7683)),
    };
    assert!(mislabeled.validate().is_err());

    // Even if someone lied about ci95_estimand_id, point outside [lo, hi] is still rejected!
    let lied_id = BoundMorphEstimand {
        ci95_estimand_id: "gridiron.block_elongation_ratio_v21".into(),
        ..mislabeled
    };
    assert!(lied_id.validate().is_err());

    let matched = BoundMorphEstimand {
        estimand_id: "gridiron.paired_v21_vs_v20_elong_w1_log_ratio".into(),
        unit: "dimensionless_ratio_exp_mean_log_w1".into(),
        n_towns: 23,
        n_seeds_per_town: 2,
        point_estimate: 0.6406,
        ci95_estimand_id: "gridiron.paired_v21_vs_v20_elong_w1_log_ratio".into(),
        ci95: Some((0.5440, 0.7683)),
    };
    matched.validate().unwrap();
}

#[test]
fn c08_town_clustered_bootstrap_is_invariant_to_within_town_seed_permutation() {
    // Each town has 2 log-ratio values `(ln(w1_v21/w1_v20)_seed11, ln(w1_v21/w1_v20)_seed12)`.
    let orig: Vec<(f64, f64)> = (0..23)
        .map(|i| {
            let delta = (i as f64 - 11.0) * 0.015;
            (0.62_f64.ln() + delta, 0.66_f64.ln() - 0.5 * delta)
        })
        .collect();
    let permuted: Vec<(f64, f64)> = orig.iter().map(|&(s11, s12)| (s12, s11)).collect();

    let (pt1, ci1) = r09_town_clustered_log_ratio_ci95(&orig, 2000, 20261211).unwrap();
    let (pt2, ci2) = r09_town_clustered_log_ratio_ci95(&permuted, 2000, 20261211).unwrap();
    assert!((pt1 - pt2).abs() <= 1e-12);
    assert!((ci1.0 - ci2.0).abs() <= 1e-12);
    assert!((ci1.1 - ci2.1).abs() <= 1e-12);
    assert!(ci1.1 < 1.0);
}

#[test]
fn c08_held_out_town_swap_and_leakage_injection_are_detected() {
    let clean: Vec<(f64, f64)> = (0..20)
        .map(|i| {
            let d = (i as f64 - 9.5) * 0.01;
            (0.64_f64.ln() + d, 0.64_f64.ln() - d)
        })
        .collect();
    // Simulate held-out town leakage: town 0 collapses to extreme overfit ratio 0.05.
    let mut leaked = clean.clone();
    leaked[0] = (0.05_f64.ln(), 0.05_f64.ln());
    // Simulate held-out town swap / regression: half of towns regress to 1.45x.
    let mut swapped_regress = clean.clone();
    for x in swapped_regress.iter_mut().take(10) {
        *x = (1.45_f64.ln(), 1.45_f64.ln());
    }

    let (pt_clean, ci_clean) = r09_town_clustered_log_ratio_ci95(&clean, 2000, 20261211).unwrap();
    let (pt_leak, _) = r09_town_clustered_log_ratio_ci95(&leaked, 2000, 20261211).unwrap();
    let (pt_swap, ci_swap) =
        r09_town_clustered_log_ratio_ci95(&swapped_regress, 2000, 20261211).unwrap();

    assert!(
        (pt_clean - pt_leak).abs() > 0.05,
        "leakage injection must visibly perturb point estimate: clean={pt_clean} leak={pt_leak}"
    );
    assert!(ci_clean.1 < 1.0);
    assert!(
        pt_swap > 0.90 && ci_swap.1 > 1.0,
        "swapped/regressed held-out towns must break the ci95 < 1.0 gate: pt={pt_swap} ci={ci_swap:?}"
    );
}
