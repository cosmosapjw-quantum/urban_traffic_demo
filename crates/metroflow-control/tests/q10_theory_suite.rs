//! Positive and negative tests for Q10 Theory Research (`R01`..`R10`).
use metroflow_control::q10_theory::{
    bin_index_clamped, closure_wait_exact, closure_wait_legacy_32, ExPostGraph, OutwardCarTrip,
    PathDomain,
};
use std::collections::HashMap;

#[test]
fn r01_closure_35_overlapping_windows_exceeds_legacy_32_cap() {
    // Chain of 35 strictly overlapping half-open closures [max(0, i-0.1), i+1.0), union = [0, 35).
    // Each step advances x by 1.0 (0 -> 1 -> 2 -> ... -> 35), taking 35 iterations.
    let chain: Vec<(f64, f64, f64)> = (0..35)
        .map(|i| ((i as f64 - 0.1).max(0.0), (i as f64) + 1.0, 0.0))
        .collect();
    let legacy = closure_wait_legacy_32(&chain, 0.0);
    let exact = closure_wait_exact(&chain, 0.0);
    assert_eq!(exact, 35.0, "exact fixed-point must exit union [0, 35)");
    assert_eq!(legacy, 32.0, "legacy 32-iteration cap truncates at 32.0");
    assert!(
        legacy < exact,
        "legacy 32-iteration cap must under-report wait on >=33 overlaps: legacy={legacy} exact={exact}"
    );
    // Half-open right endpoint: t = 35.0 is immediately open (0 wait).
    assert_eq!(closure_wait_exact(&chain, 35.0), 0.0);
    // Non-zero factor window is NOT a full closure.
    let partial = vec![(0.0, 100.0, 0.25)];
    assert_eq!(closure_wait_exact(&partial, 50.0), 0.0);
}

#[test]
fn r01_bin_boundaries_and_cost_separation() {
    assert_eq!(bin_index_clamped(-10.0), 0);
    assert_eq!(bin_index_clamped(0.0), 0);
    assert_eq!(bin_index_clamped(59.999_999), 0);
    assert_eq!(bin_index_clamped(60.0), 1);
    assert_eq!(bin_index_clamped(86_399.999), 1439);
    assert_eq!(bin_index_clamped(86_400.0), 1439);
    assert_eq!(bin_index_clamped(120_000.0), 1439);

    let tr = OutwardCarTrip {
        id: 0,
        first: 0,
        last: 1,
        dep_switch: 0,
        enroute_switches: 0,
        release: 25_000.0,
        offer: 25_120.0,
        exit: 25_720.0,
        complete: 25_900.0,
        orig_mask: 1,
        final_mask: 1,
    };
    assert_eq!(tr.pre_offer_wait_s(), 120.0);
    assert_eq!(tr.road_cost_s(), 600.0);
    assert_eq!(tr.post_exit_s(), 180.0);
    assert!(!tr.is_horizon_censored());
}

#[test]
fn r01_simple_cell_vs_walk_domain_and_entry_exit_closure() {
    let mut bin_delays = vec![HashMap::new(); 1440];
    bin_delays[0].insert(0u32, 0.0);
    let g = ExPostGraph {
        n_cells: 2,
        succ: vec![vec![1], vec![0]],
        car_free: vec![10.0, 10.0],
        v_car: 10.0,
        // Cell 0 closed on [0, 5) and [12, 20): entering at 0 -> waits to 5, travels 10 -> 15 (closed!) -> exits at 20.
        windows: vec![vec![(0.0, 5.0, 0.0), (12.0, 20.0, 0.0)], vec![]],
        bin_delays,
        n_turns: 2,
        n_windows: 2,
        n_delay_entries: 0,
    };
    assert_eq!(g.through(0, 0.0), 20.0);
    // Start == target single-cell path is valid in both domains.
    assert_eq!(
        g.replay_path(&[0], 0, 0, 0.0, PathDomain::SimpleCell).unwrap(),
        20.0
    );
    // Cycle [0, 1, 0] is rejected in SimpleCell but admitted in Walk.
    assert!(g.replay_path(&[0, 1, 0], 0, 0, 0.0, PathDomain::SimpleCell).is_err());
    let walk_cost = g.replay_path(&[0, 1, 0], 0, 0, 0.0, PathDomain::Walk).unwrap();
    assert_eq!(walk_cost, 40.0); // 0->20 (cell 0), 20->30 (cell 1), 30->40 (cell 0)
    // Negative: disallowed turn rejected.
    assert!(g.replay_path(&[0, 0], 0, 0, 0.0, PathDomain::Walk).is_err());
}

#[test]
fn r02_minimal_59_60_merge_and_fifo_vs_non_fifo_detection() {
    use metroflow_control::q10_theory::scan_expost_fifo_violations;
    // Non-FIFO merge graph: 59s -> 160s, 60s -> 61s.
    let mut bd = vec![HashMap::new(); 1440];
    bd[0].insert(2u32, 100.0);
    let g_non_fifo = ExPostGraph {
        n_cells: 3,
        succ: vec![vec![2], vec![2], vec![]],
        car_free: vec![59.0, 60.0, 1.0],
        v_car: 10.0,
        windows: vec![vec![]; 3],
        bin_delays: bd,
        n_turns: 2,
        n_windows: 0,
        n_delay_entries: 1,
    };
    assert_eq!(g_non_fifo.through(2, 59.0), 160.0);
    assert_eq!(g_non_fifo.through(2, 60.0), 61.0);
    let rep = scan_expost_fifo_violations(&g_non_fifo);
    assert_eq!(rep["non_fifo_cells"], 1);
    assert_eq!(rep["total_drop_boundaries"], 1);

    // FIFO control: delay is monotonically non-decreasing (0 in bin 0, 100 in bins 1..1440) -> 0 non-FIFO cells.
    let mut bd_fifo = vec![HashMap::new(); 1440];
    for slot in bd_fifo.iter_mut().skip(1) {
        slot.insert(2u32, 100.0);
    }
    let g_fifo = ExPostGraph {
        bin_delays: bd_fifo,
        ..g_non_fifo
    };
    let rep_fifo = scan_expost_fifo_violations(&g_fifo);
    assert_eq!(rep_fifo["non_fifo_cells"], 0);
    assert_eq!(rep_fifo["total_drop_boundaries"], 0);
}

#[test]
fn r03_reverse_h_free_and_fifo_lower_envelope_soundness() {
    use metroflow_control::q10_theory::{reverse_h_free, FifoLowerEnvelope};
    // 0 -> 1 -> 2, free times 5, 10, 20; cell 2 has non-FIFO delay 100 in bin 0 -> 0 in bin 1.
    let mut bd = vec![HashMap::new(); 1440];
    bd[0].insert(2u32, 100.0);
    let g = ExPostGraph {
        n_cells: 3,
        succ: vec![vec![1], vec![2], vec![]],
        car_free: vec![5.0, 10.0, 20.0],
        v_car: 10.0,
        windows: vec![vec![]; 3],
        bin_delays: bd,
        n_turns: 2,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let h = reverse_h_free(&g, 2);
    // Excludes start/target double counting: h[2] = 0, h[1] = free[2] = 20, h[0] = free[1]+free[2] = 30.
    assert_eq!(h[2], 0.0);
    assert_eq!(h[1], 20.0);
    assert_eq!(h[0], 30.0);

    let env = FifoLowerEnvelope::build(&g);
    let e59 = env.eval(&g, 2, 59.0);
    let e60 = env.eval(&g, 2, 60.0);
    assert!(e59 <= g.through(2, 59.0), "envelope must lower-bound through(59)");
    assert!(e60 <= g.through(2, 60.0), "envelope must lower-bound through(60)");
    assert!(e59 <= e60 + 1e-12, "envelope must be monotone: e59={e59} e60={e60}");
    assert!(e59 <= 80.0, "envelope at 59s must see future bin-1 drop to 60+20=80s");
}

#[test]
fn r04_regret_intervals_overlapping_inconclusive_and_no_zero_coercion() {
    use metroflow_control::q10_theory::{
        compare_policy_intervals, outward_mean_regret, trip_regret_interval,
        widest_gap_refinement_order, PolicyDominanceVerdict,
    };
    // [1, 5] vs [2, 3]: lower bounds ordered (1 < 2), but intervals overlap -> Inconclusive.
    assert_eq!(
        compare_policy_intervals((1.0, 5.0), (2.0, 3.0)),
        PolicyDominanceVerdict::Inconclusive
    );
    // Strict separation [1, 1.99] vs [2.0, 3.0] -> ProvenReduction.
    assert_eq!(
        compare_policy_intervals((1.0, 1.99), (2.0, 3.0)),
        PolicyDominanceVerdict::ProvenReduction
    );
    // Unreachable trip must NOT be coerced to 0.
    let unreach = trip_regret_interval(0, 500.0, 500.0, f64::INFINITY, f64::INFINITY, false, false).unwrap();
    assert!(!unreach.reachable);
    assert!(outward_mean_regret(&[unreach], &[0]).is_err());

    // Duplicate/missing ID rejected.
    let r0 = trip_regret_interval(0, 100.0, 100.0, 40.0, 60.0, false, false).unwrap();
    let r1 = trip_regret_interval(1, 100.0, 100.0, 10.0, 80.0, false, false).unwrap();
    assert!(outward_mean_regret(&[r0, r0], &[0, 1]).is_err());
    assert!(outward_mean_regret(&[r0], &[0, 1]).is_err());

    let (mlo, mhi, cens) = outward_mean_regret(&[r0, r1], &[0, 1]).unwrap();
    // Exact mean lower = (40 + 20)/2 = 30, exact mean upper = (60 + 90)/2 = 75 -> outward bracket contains [30, 75].
    assert!(mlo <= 30.0 && mhi >= 75.0 && cens == 0);
    // Widest-gap refinement prioritizes trip 1 (gap 70) before trip 0 (gap 20).
    assert_eq!(widest_gap_refinement_order(&[r0, r1]), vec![1, 0]);
}

#[test]
fn r05_exact_dyadic_systematic_threshold_subnormal_and_overflow() {
    use metroflow_control::q10_theory::ExactDyadicSystematic;
    let half_minus_1ulp = f64::from_bits(0.5_f64.to_bits() - 1);
    let half_plus_1ulp = f64::from_bits(0.5_f64.to_bits() + 1);
    assert_eq!(ExactDyadicSystematic::batch(&[0.0]).unwrap(), vec![0]);
    assert_eq!(ExactDyadicSystematic::batch(&[half_minus_1ulp]).unwrap(), vec![0]);
    assert_eq!(ExactDyadicSystematic::batch(&[0.5]).unwrap(), vec![1]);
    assert_eq!(ExactDyadicSystematic::batch(&[half_plus_1ulp]).unwrap(), vec![1]);
    // Adding 2^-54 to (0.5 - 2^-54) reaches exact 0.5 -> emits 1.
    assert_eq!(
        ExactDyadicSystematic::batch(&[half_minus_1ulp, 2.0_f64.powi(-54)]).unwrap(),
        vec![0, 1]
    );
    // Exact subnormal accumulation: 2^-1074 added to 0.5 - 2^-54 stays strictly < 0.5 -> 0.
    assert_eq!(
        ExactDyadicSystematic::batch(&[half_minus_1ulp, f64::from_bits(1)]).unwrap(),
        vec![0, 0]
    );
    // u32::MAX allowed, 2^32 rejected (no silent saturation).
    assert_eq!(
        ExactDyadicSystematic::batch(&[u32::MAX as f64]).unwrap(),
        vec![u32::MAX]
    );
    assert!(ExactDyadicSystematic::batch(&[4_294_967_296.0]).is_err());
    // Negative, NaN, Inf fail-closed.
    assert!(ExactDyadicSystematic::batch(&[-1e-12]).is_err());
    assert!(ExactDyadicSystematic::batch(&[f64::NAN]).is_err());
    assert!(ExactDyadicSystematic::batch(&[f64::INFINITY]).is_err());
}

#[test]
fn r06_strict_no_sink_regimes_and_closed_endpoint_rejection() {
    use metroflow_control::q10_theory::{r06_cell_no_sink_strict, StrictElisionPremise};
    let ok_prem = StrictElisionPremise {
        is_v03_bulk: false,
        is_whole_footprint: true,
        clock_events: true,
        clock_anchors: true,
        t_now: 10.0,
        dt: 1.25,
    };
    // 1. Positive strict extra elision: ready sink at t=10.5 sits behind non-sink head taking 1.0s + debt 0.5s -> cross >= 11.5 >= 11.25.
    let q_elided = vec![
        (10.0, 1.0, false, 1.0, true), // non-sink head
        (10.5, 1.0, true, 0.0, true),  // sink behind head
    ];
    assert!(r06_cell_no_sink_strict(ok_prem, 1.0, 0.5, &q_elided));

    // 2. Zero capacity (closure/red): no departure possible -> elision safe.
    let q_direct_sink = vec![(10.5, 1.0, true, 0.0, true)];
    assert!(r06_cell_no_sink_strict(ok_prem, 0.0, 0.0, &q_direct_sink));

    // 3. Closure reopen (positive capacity, zero debt, ready sink < end): MUST return false!
    assert!(!r06_cell_no_sink_strict(ok_prem, 1.0, 0.0, &q_direct_sink));

    // 4. Downstream storage blocked (non-sink head blocked by full downstream): sink behind cannot discharge -> true.
    let q_blocked_head = vec![
        (10.0, 1.0, false, 1.0, false),
        (10.5, 1.0, true, 0.0, true),
    ];
    assert!(r06_cell_no_sink_strict(ok_prem, 1.0, 0.0, &q_blocked_head));

    // 5. NEGATIVE: `!clock_events` closed-endpoint [10.0, 11.25] MUST reject even when sink target == 11.25!
    let bad_clock = StrictElisionPremise {
        clock_events: false,
        ..ok_prem
    };
    assert!(!r06_cell_no_sink_strict(bad_clock, 1.0, 0.0, &[(11.25, 1.0, true, 0.0, true)]));
    // 6. NEGATIVE: `dt == 0.0` (settle) MUST reject!
    let zero_dt = StrictElisionPremise { dt: 0.0, ..ok_prem };
    assert!(!r06_cell_no_sink_strict(zero_dt, 1.0, 0.0, &[]));
}

#[test]
fn r07_strict_performance_budget_rejects_equality_nan_and_bounds_scratch() {
    use metroflow_control::q10_theory::{
        r07_meets_strict_fast_budget, r07_route_scratch_bytes_per_thread, PERF_RSS_LIMIT_BYTES,
        PERF_WALL_LIMIT_S,
    };
    assert!(r07_meets_strict_fast_budget(599.999_999, PERF_RSS_LIMIT_BYTES - 1));
    // Strict inequality: exact boundary equality MUST FAIL!
    assert!(!r07_meets_strict_fast_budget(PERF_WALL_LIMIT_S, 160_000_000));
    assert!(!r07_meets_strict_fast_budget(320.0, PERF_RSS_LIMIT_BYTES));
    assert!(!r07_meets_strict_fast_budget(f64::NAN, 160_000_000));
    assert!(!r07_meets_strict_fast_budget(0.0, 160_000_000));
    assert!(!r07_meets_strict_fast_budget(320.0, 0));
    // Scratch bound for 5,432 cells & 100k frontier cap fits far below 4 GiB even across 8 threads.
    let per_thread = r07_route_scratch_bytes_per_thread(5_432, 100_000);
    assert!(per_thread * 8 < 64 * 1024 * 1024);
}

#[test]
fn r08_dyadic_cfl_identical_internal_step_blocks_pde_order_inference() {
    use metroflow_control::q10_theory::{
        r08_allows_pde_order_inference, r08_check_conservation, r08_dyadic_dt_cfl,
    };
    // With min_len = 14.5 m and v_char = 15 m/s, all 4 external grids {10, 5, 2.5, 1.25} s collapse to dt_cfl = 0.625 s.
    let (d10, m10) = r08_dyadic_dt_cfl(10.0, 14.5, 15.0);
    let (d5, m5) = r08_dyadic_dt_cfl(5.0, 14.5, 15.0);
    let (d25, m25) = r08_dyadic_dt_cfl(2.5, 14.5, 15.0);
    let (d125, m125) = r08_dyadic_dt_cfl(1.25, 14.5, 15.0);
    assert_eq!((d10, d5, d25, d125), (0.625, 0.625, 0.625, 0.625));
    assert_eq!((m10, m5, m25, m125), (4, 3, 2, 1));
    assert!(!r08_allows_pde_order_inference(d10, d5));
    assert!(!r08_allows_pde_order_inference(d25, d125));
    // Distinct internal step (0.625 -> 0.3125 s) permits empirical convergence-order inference.
    let (d03125, m03125) = r08_dyadic_dt_cfl(0.3125, 14.5, 15.0);
    assert_eq!((d03125, m03125), (0.3125, 0));
    assert!(r08_allows_pde_order_inference(d125, d03125));

    // Conservation positive & negative checks.
    assert!(r08_check_conservation(&[(2.0, 5.0, 3.0), (-1.0, 3.0, 4.0)], 5.0, 4.0, 1.0, 0.0, 1e-12));
    assert!(!r08_check_conservation(&[(2.5, 5.0, 3.0)], 5.0, 4.0, 1.0, 0.0, 1e-12));
}

#[test]
fn r09_estimand_ci_binding_rejects_q09_mislabel_and_seed_permutation_invariant() {
    use metroflow_control::q10_theory::{r09_town_clustered_log_ratio_ci95, BoundMorphEstimand};
    // NEGATIVE: Q09 mislabeled 1.1723 (block_elongation_ratio_v21) with [0.5440, 0.7683] (w1_log_ratio CI95) -> REJECTED!
    let bad_mislabel = BoundMorphEstimand {
        estimand_id: "block_elongation_ratio_v21".into(),
        unit: "ratio".into(),
        n_towns: 24,
        n_seeds_per_town: 2,
        point_estimate: 1.172299284114999,
        ci95_estimand_id: "paired_v21_vs_v20_elong_w1_log_ratio".into(),
        ci95: Some((0.5440162160014388, 0.7682715739423621)),
    };
    assert!(bad_mislabel.validate().is_err());

    // NEGATIVE: Even if someone fakes the label ID, 1.1723 lies outside [0.5440, 0.7683] -> REJECTED!
    let bad_outside = BoundMorphEstimand {
        ci95_estimand_id: "block_elongation_ratio_v21".into(),
        ..bad_mislabel
    };
    assert!(bad_outside.validate().is_err());

    // POSITIVE: Correct binding of 0.6406 to [0.5440, 0.7683] -> ACCEPTED!
    let good = BoundMorphEstimand {
        estimand_id: "paired_v21_vs_v20_elong_w1_log_ratio".into(),
        unit: "ratio_of_w1_log".into(),
        n_towns: 24,
        n_seeds_per_town: 2,
        point_estimate: 0.6406116132176418,
        ci95_estimand_id: "paired_v21_vs_v20_elong_w1_log_ratio".into(),
        ci95: Some((0.5440162160014388, 0.7682715739423621)),
    };
    good.validate().unwrap();

    // Seed permutation invariance: swapping seed0 and seed1 inside towns yields bit-identical point & CI95.
    let towns = vec![(-0.5, -0.3), (-0.4, -0.6), (-0.2, -0.45), (-0.55, -0.35)];
    let swapped: Vec<(f64, f64)> = towns.iter().map(|&(a, b)| (b, a)).collect();
    let r1 = r09_town_clustered_log_ratio_ci95(&towns, 1000, 20261214).unwrap();
    let r2 = r09_town_clustered_log_ratio_ci95(&swapped, 1000, 20261214).unwrap();
    assert_eq!(r1, r2);
}

#[test]
fn r10_verification_contract_binds_all_theory_receipts_and_witnesses() {
    use metroflow_control::{file_sha, read_json};
    use std::path::Path;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let contract_path = root.join("artifacts/q10_release_recovery_20261214/Q10_VERIFICATION_CONTRACT.json");
    let raw = std::fs::read_to_string(&contract_path).unwrap();
    assert!(!raw.contains("/home/") && !raw.contains("/mnt/"));
    let v = read_json(&contract_path).unwrap();
    assert_eq!(v["target_version"], "1.5.1");
    assert_eq!(v["preserved_legacy_tag"], "v1.5.0");
    assert_eq!(v["tolerances_and_exhaustion_policy"]["no_threshold_relaxation"], true);
    let pins = v["theory_receipt_pins"].as_object().unwrap();
    for id in ["B00", "B01", "R01", "R02", "R03", "R04", "R05", "R06", "R07", "R08", "R09"] {
        let entry = pins.get(id).unwrap_or_else(|| panic!("missing theory pin {id}"));
        let p = root.join(entry["path"].as_str().unwrap());
        let expected = entry["sha256"].as_str().unwrap();
        assert_eq!(file_sha(&p).unwrap(), expected, "receipt SHA mismatch on {id}");
        let rec = read_json(&p).unwrap();
        assert_eq!(rec["status"], "VERIFIED", "upstream node {id} not VERIFIED");
    }
    let bindings = v["witness_to_verification_bindings"].as_array().unwrap();
    assert_eq!(bindings.len(), 5);
}
