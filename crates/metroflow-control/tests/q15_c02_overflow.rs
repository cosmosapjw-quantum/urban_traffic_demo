//! C02 overflow, non-finite intermediate, and finite-range certification tests.
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery};
use metroflow_control::q10_theory::{closure_open_exact, bin_index_clamped, ExPostGraph, PathDomain};
use std::collections::HashMap;

fn mk_graph(edges: Vec<Vec<u32>>, free: Vec<f64>, delays: Vec<(usize, u32, f64)>) -> ExPostGraph {
    let n = free.len();
    let mut bin_delays = vec![HashMap::new(); 1440];
    let nd = delays.len();
    for (b, c, d) in delays {
        bin_delays[b].insert(c, d);
    }
    ExPostGraph {
        n_cells: n,
        n_turns: edges.iter().map(Vec::len).sum(),
        succ: edges,
        car_free: free,
        v_car: 10.0,
        windows: vec![vec![]; n],
        bin_delays,
        n_windows: 0,
        n_delay_entries: nd,
    }
}

fn budget() -> SolveBudget {
    SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 }
}

#[test]
fn b01_overflow_finds_finite_optimal_1e308_via_0_2_1_4() {
    let raw = mk_graph(
        vec![vec![1, 2, 3], vec![4], vec![1], vec![4], vec![]],
        vec![1.0, 1e308, 59.0, 1.5e308, 1.0],
        vec![(0, 1, 1e308)],
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    assert!(!g.all_fifo(), "cell 1 overflow drop must mark graph non-FIFO");
    let q = TripQuery { trip_id: 0, start: 0, target: 4, t0: 0.0 };
    let r = g.solve_batch(&[q], PathDomain::SimpleCell, budget()).unwrap().remove(0);
    assert_eq!(r.status, SolveStatus::Exact);
    assert_eq!(r.lower_s, 1e308);
    assert_eq!(r.upper_s, 1e308);
    assert_eq!(r.incumbent_path, vec![0, 2, 1, 4]);
}

#[test]
fn b01_overflow_reversed_edge_order_matches() {
    let raw = mk_graph(
        vec![vec![3, 2, 1], vec![4], vec![1], vec![4], vec![]],
        vec![1.0, 1e308, 59.0, 1.5e308, 1.0],
        vec![(0, 1, 1e308)],
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let q = TripQuery { trip_id: 7, start: 0, target: 4, t0: 0.0 };
    let r = g.solve_batch(&[q], PathDomain::SimpleCell, budget()).unwrap().remove(0);
    assert_eq!(r.status, SolveStatus::Exact);
    assert_eq!(r.upper_s, 1e308);
    assert_eq!(r.incumbent_path, vec![0, 2, 1, 4]);
}

#[test]
fn all_paths_overflow_returns_explicit_err_not_unreachable_or_exact() {
    // Constant delay overflowing across all 1440 bins (exercises all_fifo or overflow-cell guard).
    let delays: Vec<(usize, u32, f64)> = (0..1440).map(|b| (b, 1u32, 1e308)).collect();
    let raw = mk_graph(
        vec![vec![1], vec![2], vec![]],
        vec![1.0, 1e308, 1.0],
        delays,
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let q = TripQuery { trip_id: 0, start: 0, target: 2, t0: 0.0 };
    let res = g.solve_batch(&[q], PathDomain::SimpleCell, budget());
    assert!(res.is_err(), "expected explicit overflow Err, got {res:?}");
}

#[test]
fn r01_boundary_f64_max_delay_and_infinity_helpers() {
    // Non-finite inputs to closure_open_exact return NaN (preserving Q14 contract);
    // finite intermediate addition overflow returns +inf without NaN poisoning.
    assert!(closure_open_exact(&[(10.0, 20.0, 0.0)], f64::INFINITY).is_nan());
    assert!(closure_open_exact(&[(10.0, 20.0, 0.0)], -1.0).is_nan());
    assert!(closure_open_exact(&[(10.0, 20.0, 0.0)], f64::NAN).is_nan());
    assert_eq!(bin_index_clamped(f64::INFINITY), 1439);
    assert_eq!(bin_index_clamped(-1.0), 0);
    assert_eq!(bin_index_clamped(f64::NAN), 0);

    // R10 boundary counterexample: bin 0 delay = f64::MAX, bin 1 delay = 1.0 s.
    let raw = mk_graph(
        vec![vec![1, 2], vec![3], vec![1], vec![]],
        vec![1.0, 1.0, 59.0, 1.0],
        vec![(0, 1, f64::MAX), (1, 1, 1.0)],
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    assert!(!g.all_fifo());
    let q = TripQuery { trip_id: 1, start: 0, target: 3, t0: 0.0 };
    let r = g.solve_batch(&[q], PathDomain::SimpleCell, budget()).unwrap().remove(0);
    assert_eq!(r.status, SolveStatus::Exact);
    assert_eq!(r.incumbent_path, vec![0, 2, 1, 3]);
    assert_eq!(r.upper_s, 63.0);
}

#[test]
fn unreachable_zero_delay_and_large_t0() {
    let raw = mk_graph(
        vec![vec![1], vec![], vec![]],
        vec![1.0, 2.0, 3.0],
        vec![],
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let r_unr = g.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 2, t0: 0.0 }],
        PathDomain::SimpleCell,
        budget(),
    ).unwrap().remove(0);
    assert_eq!(r_unr.status, SolveStatus::Unreachable);
    assert!(r_unr.upper_s.is_infinite());

    let r_ok = g.solve_batch(
        &[TripQuery { trip_id: 1, start: 0, target: 1, t0: 1e12 }],
        PathDomain::SimpleCell,
        budget(),
    ).unwrap().remove(0);
    assert_eq!(r_ok.status, SolveStatus::Exact);
    assert_eq!(r_ok.upper_s, 3.0);

    // At t0 = f64::MAX, adding 1.0 absorbs under IEEE-754 RN-even (cost 0.0, finite).
    let r_abs = g.solve_batch(
        &[TripQuery { trip_id: 2, start: 0, target: 1, t0: f64::MAX }],
        PathDomain::SimpleCell,
        budget(),
    ).unwrap().remove(0);
    assert_eq!(r_abs.status, SolveStatus::Exact);
    assert_eq!(r_abs.upper_s, 0.0);

    // Real overflow: free time > 0.5 ULP(f64::MAX) (~1e292) pushes f64::MAX + 1e295 -> +inf.
    let raw_ovf = mk_graph(vec![vec![1], vec![]], vec![1e295, 1.0], vec![]);
    let g_ovf = CertifiedTdspGraph::from_expost(&raw_ovf).unwrap();
    let r_ovf = g_ovf.solve_batch(
        &[TripQuery { trip_id: 3, start: 0, target: 1, t0: f64::MAX }],
        PathDomain::SimpleCell,
        budget(),
    );
    assert!(r_ovf.is_err(), "expected explicit overflow Err, got {r_ovf:?}");
}

#[test]
fn walk_domain_skips_overflow_branch_and_certifies_finite() {
    let raw = mk_graph(
        vec![vec![1, 2], vec![3], vec![1], vec![]],
        vec![1.0, 1e308, 59.0, 1.0],
        vec![(0, 1, 1e308)],
    );
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let r = g.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 }],
        PathDomain::Walk,
        budget(),
    ).unwrap().remove(0);
    assert_eq!(r.status, SolveStatus::Exact);
    assert_eq!(r.incumbent_path, vec![0, 2, 1, 3]);
    assert_eq!(r.upper_s, 1e308);
}
