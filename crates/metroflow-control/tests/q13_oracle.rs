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

#[test]
fn every_four_cell_topology_with_non_fifo_merge() {
    use metroflow_control::q10_tdsp::{SolveBudget, SolveStatus, TripQuery};
    let domain = PathDomain::SimpleCell;
    let q = TripQuery {
        trip_id: 0,
        start: 0,
        target: 3,
        t0: 57.,
    };
    let mut reachable = 0;
    for mask in 0..4096u32 {
        let mut bit = 1;
        let mut succ = vec![vec![]; 4];
        for (u, row) in succ.iter_mut().enumerate() {
            for v in 0..4 {
                if u != v {
                    if mask & bit != 0 {
                        row.push(v as u32);
                    }
                    bit <<= 1;
                }
            }
        }
        let mut raw = fixture(succ, vec![1., 1., 2., 1.]);
        raw.bin_delays[0].insert(3, 100.);
        let paths = enumerate(&raw, q.t0, domain, f64::INFINITY);
        let best = paths.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
        reachable += usize::from(best.is_finite());
        for limit in [0, 1, 100] {
            let budget = SolveBudget {
                max_expansions: limit,
                max_frontier: limit.max(1),
                max_time_ms: 0,
            };
            let r = g.solve_batch(&[q], domain, budget).unwrap().remove(0);
            assert_eq!(
                r.status == SolveStatus::Unreachable,
                paths.is_empty(),
                "mask={mask}"
            );
            assert!(
                r.lower_s <= best && best <= r.upper_s,
                "mask={mask} limit={limit} {r:?}"
            );
            if r.status.is_exact() || (limit == 100 && !paths.is_empty()) {
                assert!(
                    r.status.is_exact() && r.lower_s == best && r.upper_s == best,
                    "mask={mask} {r:?}"
                );
            }
        }
    }
    println!("topologies=4096 reachable={reachable} checks=12288");
}

#[test]
fn minute_boundary_sweep_with_overlapping_closures() {
    use metroflow_control::q10_tdsp::{SolveBudget, TripQuery};
    let mut count = 0;
    for n in [1usize, 2, 31, 32, 100, 256] {
        for free in [0.1f64.next_down(), 0.1, 0.1f64.next_up()] {
            let mut g = fixture(
                (0..=n)
                    .map(|i| if i == n { vec![] } else { vec![i as u32 + 1] })
                    .collect(),
                vec![free; n + 1],
            );
            g.windows[n] = vec![(59., 60., 0.), (59.5, 60.25, 0.), (86399., 86400., 0.)];
            for b in (0..1440).step_by(2) {
                g.bin_delays[b].insert(n as u32, 100.);
            }
            let graph = CertifiedTdspGraph::from_expost(&g).unwrap();
            let mut queries = vec![];
            for k in 0..=1440 {
                let boundary = k as f64 * 60.;
                for d in [0i64, -1, 1, -2, 2, -4, 4, -8, 8, -16, 16] {
                    let t = f64::from_bits(boundary.to_bits().saturating_add_signed(d));
                    let t0 = (t - n as f64 * free).max(0.);
                    let mut entry = t0;
                    for _ in 0..n {
                        entry += free;
                    }
                    let best = exit(&g, n, entry) - t0;
                    let lower = graph.through_env(n, t);
                    assert!(
                        lower >= t
                            && lower <= exit(&g, n, t)
                            && lower <= graph.through_env(n, t.next_up()),
                        "k={k} d={d} n={n} free={free:?}"
                    );
                    if k % 120 == 0 || [1, 659, 660, 1439].contains(&k) {
                        queries.push((
                            TripQuery {
                                trip_id: queries.len(),
                                start: 0,
                                target: n,
                                t0,
                            },
                            best,
                        ));
                    }
                    count += 1;
                }
            }
            let qs: Vec<_> = queries.iter().map(|p| p.0).collect();
            let rows = graph
                .solve_batch(
                    &qs,
                    PathDomain::SimpleCell,
                    SolveBudget {
                        max_time_ms: 0,
                        ..Default::default()
                    },
                )
                .unwrap();
            for (r, (q, best)) in rows.iter().zip(queries) {
                assert!(
                    r.status.is_exact() && r.lower_s == best && r.upper_s == best,
                    "n={n} free={free:?} {q:?} best={best:?} {r:?}"
                );
            }
        }
    }
    println!("minute envelope checks={count} full route checks=3366");
}
