//! Permanent Q16 C01 regression suite (`A06`): public `ExPostGraph` domain validation
//! guarantees zero-panic error propagation and exact parity with `CertifiedTdspGraph`.
use metroflow_control::q10_tdsp::CertifiedTdspGraph;
use metroflow_control::q10_theory::{ExPostGraph, PathDomain, N_BINS};
use std::collections::HashMap;

fn base_graph() -> ExPostGraph {
    ExPostGraph {
        n_cells: 3,
        succ: vec![vec![2, 1], vec![2], vec![]],
        car_free: vec![1.0, 2.0, 3.0],
        v_car: 10.0,
        windows: vec![vec![], vec![], vec![]],
        bin_delays: vec![HashMap::new(); N_BINS],
        n_turns: 3,
        n_windows: 0,
        n_delay_entries: 0,
    }
}

#[test]
fn valid_unsorted_turns_and_walk_match_compiled() {
    let raw = base_graph();
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let r_raw = raw.replay_path(&[0, 1, 2], 0, 2, 0.0, PathDomain::SimpleCell).unwrap();
    let r_cmp = g.replay_path(&[0, 1, 2], 0, 2, 0.0, PathDomain::SimpleCell).unwrap();
    assert_eq!(r_raw.to_bits(), r_cmp.to_bits());
    assert_eq!(r_raw, 6.0);
    assert!(raw.replay_path(&[0, 2], 0, 2, 0.0, PathDomain::Walk).is_ok());
    assert!(raw.replay_path(&[2, 0], 2, 0, 0.0, PathDomain::SimpleCell).is_err());
}

#[test]
fn invalid_graph_shapes_and_values_return_err_without_panic() {
    let mut mutations: Vec<(&str, Box<dyn Fn(&mut ExPostGraph)>)> = vec![
        ("empty_windows", Box::new(|g| g.windows.clear())),
        ("empty_bins", Box::new(|g| g.bin_delays.clear())),
        ("short_bins", Box::new(|g| { g.bin_delays.pop(); })),
        ("zero_cells", Box::new(|g| g.n_cells = 0)),
        ("short_succ", Box::new(|g| { g.succ.pop(); })),
        ("bad_succ_target", Box::new(|g| g.succ[0].push(99))),
        ("nan_car_free", Box::new(|g| g.car_free[0] = f64::NAN)),
        ("zero_car_free", Box::new(|g| g.car_free[1] = 0.0)),
        ("neg_v_car", Box::new(|g| g.v_car = -1.0)),
        ("inverted_window", Box::new(|g| g.windows[0].push((10.0, 5.0, 0.0)))),
        ("nan_window", Box::new(|g| g.windows[0].push((0.0, f64::NAN, 0.0)))),
        ("neg_delay", Box::new(|g| { g.bin_delays[0].insert(0, -0.5); })),
        ("nan_delay", Box::new(|g| { g.bin_delays[0].insert(0, f64::NAN); })),
        ("oob_delay_cell", Box::new(|g| { g.bin_delays[0].insert(77, 1.0); })),
    ];
    for (name, mut_fn) in mutations.drain(..) {
        let mut raw = base_graph();
        mut_fn(&mut raw);
        let cmp = CertifiedTdspGraph::from_expost(&raw);
        let res = std::panic::catch_unwind(|| {
            raw.replay_path(&[0, 1, 2], 0, 2, 0.0, PathDomain::SimpleCell)
        });
        assert!(cmp.is_err(), "{name}: compiled accepted invalid graph");
        assert!(matches!(res, Ok(Err(_))), "{name}: raw replay panicked or accepted: {res:?}");
    }
    let raw = base_graph();
    assert!(raw.replay_path(&[], 0, 2, 0.0, PathDomain::SimpleCell).is_err());
    assert!(raw.replay_path(&[0, 2], 5, 2, 0.0, PathDomain::SimpleCell).is_err());
    assert!(raw.replay_path(&[0, 2], 0, 2, -1.0, PathDomain::SimpleCell).is_err());
    assert!(raw.replay_path(&[0, 2], 0, 2, f64::NAN, PathDomain::SimpleCell).is_err());
}

#[test]
fn graph_validation_vs_compiled_replay_cost() {
    let n = 100usize;
    let mut succ = vec![Vec::new(); n];
    for (i, row) in succ.iter_mut().enumerate().take(n - 1) {
        row.push(i as u32 + 1);
    }
    let raw = ExPostGraph {
        n_cells: n,
        succ,
        car_free: vec![1.0; n],
        v_car: 10.0,
        windows: vec![vec![]; n],
        bin_delays: vec![HashMap::new(); N_BINS],
        n_turns: n - 1,
        n_windows: 0,
        n_delay_entries: 0,
    };
    let cmp = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let path: Vec<usize> = (0..n).collect();
    let iters = 200u32;
    let t0 = std::time::Instant::now();
    for _ in 0..iters {
        assert_eq!(raw.replay_path(&path, 0, n - 1, 0.0, PathDomain::SimpleCell).unwrap(), n as f64);
    }
    let raw_ns = t0.elapsed().as_nanos() / iters as u128;
    let t1 = std::time::Instant::now();
    for _ in 0..iters {
        assert_eq!(cmp.replay_path(&path, 0, n - 1, 0.0, PathDomain::SimpleCell).unwrap(), n as f64);
    }
    let cmp_ns = t1.elapsed().as_nanos() / iters as u128;
    println!("C01_COST n_cells={n} iters={iters} raw_ns_per_call={raw_ns} compiled_ns_per_call={cmp_ns}");
    assert!(raw_ns > 0 || cmp_ns > 0 || cfg!(debug_assertions));
}
