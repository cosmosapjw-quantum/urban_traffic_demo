//! Small-graph oracle. Neither the cell map nor the DFS uses solver code.
use metroflow_control::q10_tdsp::CertifiedTdspGraph;
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;

fn fixture(succ: Vec<Vec<u32>>, free: Vec<f64>) -> ExPostGraph {
    let n = free.len();
    ExPostGraph {
        n_cells: n,
        n_turns: succ.iter().map(Vec::len).sum(),
        succ,
        car_free: free,
        v_car: 10.,
        windows: vec![vec![]; n],
        bin_delays: vec![HashMap::new(); 1440],
        n_windows: 0,
        n_delay_entries: 0,
    }
}

fn exit(g: &ExPostGraph, c: usize, t: f64) -> f64 {
    let open = |mut x: f64| {
        while let Some(&(_, end, _)) = g.windows[c]
            .iter()
            .find(|&&(a, b, k)| k <= 0. && a <= x && x < b)
        {
            x = end;
        }
        x
    };
    let entry = open(t);
    let bin = ((entry / 60.).floor() as usize).min(1439);
    open(entry + g.car_free[c] + g.bin_delays[bin].get(&(c as u32)).copied().unwrap_or(0.))
}

fn enumerate(g: &ExPostGraph, t0: f64, domain: PathDomain, cap: f64) -> Vec<(Vec<usize>, f64)> {
    let mut stack = vec![(vec![], 0usize, t0)];
    let mut paths = vec![];
    while let Some((mut history, u, t)) = stack.pop() {
        let out = exit(g, u, t);
        if out - t0 > cap
            || history.iter().any(|&(v, bits)| {
                v == u && (domain == PathDomain::SimpleCell || bits == out.to_bits())
            })
        {
            continue;
        }
        history.push((u, out.to_bits()));
        if u + 1 == g.n_cells {
            paths.push((history.iter().map(|p| p.0).collect(), out - t0));
        } else {
            for &v in g.succ[u].iter().rev() {
                stack.push((history.clone(), v as usize, out));
            }
        }
    }
    paths
}

#[test]
fn inversion_merge_and_cycle() {
    let mut g = fixture(
        vec![vec![1, 2], vec![3], vec![0, 3], vec![]],
        vec![1., 1., 2., 1.],
    );
    g.bin_delays[0].insert(3, 100.);
    let paths = enumerate(&g, 57., PathDomain::SimpleCell, 200.);
    assert_eq!(paths, vec![(vec![0, 1, 3], 103.), (vec![0, 2, 3], 4.)]);
    let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
    for (path, cost) in paths {
        assert_eq!(
            graph
                .replay_path(&path, 0, 3, 57., PathDomain::SimpleCell)
                .unwrap()
                .to_bits(),
            cost.to_bits()
        );
    }
    g.succ[0].clear();
    assert!(enumerate(&g, 0., PathDomain::SimpleCell, 200.).is_empty());
}

#[test]
fn continuous_closure_chain_and_stalled_walk() {
    let mut g = fixture(vec![vec![]], vec![1.]);
    g.windows[0] = (0..33)
        .rev()
        .map(|i| (i as f64, i as f64 + 1.5, 0.))
        .collect();
    assert_eq!(
        enumerate(&g, 0., PathDomain::SimpleCell, 40.),
        vec![(vec![0], 34.5)]
    );
    let g = fixture(vec![vec![0, 1], vec![]], vec![1e-20, 1.]);
    assert_eq!(
        enumerate(&g, 100000., PathDomain::Walk, 1.),
        vec![(vec![0, 1], 1.)]
    );
    let bad = fixture(vec![vec![]], vec![f64::NAN]);
    assert!(CertifiedTdspGraph::from_expost(&bad).is_err());
}

#[test]
fn dyadic_diagnostic_does_not_select_the_replay_bin() {
    // Both operands are exact multiples of 2^-56. Extract the significands
    // using exact power-of-two scaling before adding as integers.
    let start = 59.8_f64;
    let scale = 1u128 << 56;
    let ticks = |x: f64| (x * scale as f64) as u128;
    assert!(ticks(start) + 2 * ticks(0.1) < 60 * scale);
    assert_eq!(start + 0.1 + 0.1, 60.);
}

#[test]
fn all_four_boundary_paths() {
    let mut edges = vec![vec![1, 2], vec![3], vec![3], vec![4, 5], vec![6], vec![6]];
    edges.extend((7..=107).map(|v| vec![v]));
    edges.push(vec![]);
    let mut free = vec![1., 1., 2., 1., 1., 2.];
    free.extend([0.1; 100]);
    free.extend([59.5, 1.]);
    let mut g = fixture(edges, free);
    g.bin_delays[658].insert(106, 2. + 6. * (39600f64.next_up() - 39600.));
    g.bin_delays[660].insert(107, 54.);
    let t = f64::from_bits(4675665019499708430);
    let paths = enumerate(&g, t, PathDomain::SimpleCell, f64::INFINITY);
    assert_eq!(paths.len(), 4);
    let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
    for (p, c) in &paths {
        assert_eq!(
            graph
                .replay_path(p, 0, 107, t, PathDomain::SimpleCell)
                .unwrap()
                .to_bits(),
            c.to_bits()
        );
    }
    assert_eq!(
        paths
            .iter()
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min)
            .to_bits(),
        4635083625866450944
    );
}

#[test]
fn reject_nonfinite_cost_and_invalid_batch_identity() {
    use metroflow_control::q10_tdsp::{SolveBudget, TripQuery};
    let mut g = fixture(vec![vec![1], vec![]], vec![f64::MAX; 2]);
    let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
    assert!(graph
        .replay_path(&[0, 1], 0, 1, 0., PathDomain::SimpleCell)
        .is_err());
    g.car_free.fill(1.);
    let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
    let q = TripQuery {
        trip_id: 1,
        start: 0,
        target: 1,
        t0: 0.,
    };
    assert!(graph
        .solve_batch(&[q, q], PathDomain::SimpleCell, SolveBudget::default())
        .is_err());
    g.bin_delays[0].insert(0, -1.);
    assert!(CertifiedTdspGraph::from_expost(&g).is_err());
}

#[test]
fn stale_reverse_table_cannot_prove_unreachability() {
    use metroflow_control::q10_tdsp::{SolveBudget, TdspScratch, TripQuery};
    let g = fixture(vec![vec![1], vec![]], vec![1., 2.]);
    let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
    let q = TripQuery {
        trip_id: 0,
        start: 0,
        target: 1,
        t0: 0.,
    };
    let r = graph
        .solve_trip(
            q,
            PathDomain::SimpleCell,
            &[f64::INFINITY, 0.],
            SolveBudget::default(),
            &mut TdspScratch::new(2),
        )
        .unwrap();
    assert_eq!(r.upper_s, 3.);
}
