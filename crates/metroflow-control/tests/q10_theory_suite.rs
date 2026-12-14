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
