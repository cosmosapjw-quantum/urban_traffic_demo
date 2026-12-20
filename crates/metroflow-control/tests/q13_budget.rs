use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;

fn diamonds(n: usize) -> (CertifiedTdspGraph, TripQuery) {
    let target = n * 3;
    let mut succ = vec![];
    for i in (0..target as u32).step_by(3) {
        succ.extend([vec![i + 1, i + 2], vec![i + 3], vec![i + 3]]);
    }
    succ.push(vec![]);
    let mut bins = vec![HashMap::new(); 1440];
    bins[0].insert(target as u32, 100.);
    let graph = CertifiedTdspGraph::from_expost(&ExPostGraph {
        n_cells: target + 1,
        succ,
        car_free: vec![0.5; target + 1],
        windows: vec![vec![]; target + 1],
        bin_delays: bins,
        v_car: 10.,
        n_turns: n * 4,
        n_windows: 0,
        n_delay_entries: 1,
    })
    .unwrap();
    (
        graph,
        TripQuery {
            trip_id: 5,
            start: 0,
            target,
            t0: 0.,
        },
    )
}

#[test]
fn budgets_and_fresh_restart() {
    let (g, q) = diamonds(4);
    let domain = PathDomain::SimpleCell;
    let solve = |exp, front| {
        g.solve_batch(
            &[q],
            domain,
            SolveBudget {
                max_expansions: exp,
                max_frontier: front,
                max_time_ms: 0,
            },
        )
        .unwrap()
        .remove(0)
    };
    let full = solve(10000, 10000);
    assert!(full.status.is_exact());
    assert_eq!(full.upper_s, 104.5);
    for limit in [
        0,
        1,
        full.expansions - 1,
        full.expansions,
        full.expansions + 1,
    ] {
        let r = solve(limit, 10000);
        assert!(r.lower_s <= 104.5 && r.upper_s >= 104.5);
        assert_eq!(r.status.is_exact(), limit >= full.expansions);
    }
    for limit in [0, 1] {
        let r = solve(10000, limit);
        assert_eq!(r.status, SolveStatus::UnresolvedFrontierLimit);
        assert!(r.lower_s <= 104.5 && r.upper_s >= 104.5);
        if limit == 0 {
            assert_eq!(r.expansions, 0);
        }
    }
}

#[test]
fn operational_time_stop_keeps_optimum() {
    let (g, q) = diamonds(24);
    let r = g
        .solve_batch(
            &[q],
            PathDomain::SimpleCell,
            SolveBudget {
                max_expansions: 1_000_000,
                max_frontier: 1_000_000,
                max_time_ms: 1,
            },
        )
        .unwrap()
        .remove(0);
    assert_eq!(r.status, SolveStatus::UnresolvedTimeLimit);
    assert!(r.lower_s <= 124.5 && r.upper_s >= 124.5);
}

#[test]
fn restart_discards_old_bounds_and_threads_preserve_rows() {
    use metroflow_control::q10_tdsp::TripRestart;
    let (g, q) = diamonds(4);
    let mut queries: Vec<_> = (1..=4)
        .map(|k| TripQuery {
            trip_id: k,
            target: 3 * k,
            ..q
        })
        .collect();
    queries.reverse();
    let low = SolveBudget {
        max_expansions: 1,
        max_frontier: 100,
        max_time_ms: 0,
    };
    let high = SolveBudget {
        max_expansions: 10000,
        ..low
    };
    let run = |threads, b| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| g.solve_batch(&queries, PathDomain::SimpleCell, b).unwrap())
    };
    for budget in [low, high] {
        assert_eq!(
            serde_json::to_vec(&run(1, budget)).unwrap(),
            serde_json::to_vec(&run(8, budget)).unwrap()
        );
    }
    let row = run(1, low).pop().unwrap();
    let saved = TripRestart::capture(&g, "diamonds4".into(), queries[0], low, row).unwrap();
    let mut saved: TripRestart =
        serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
    saved.interrupted.lower_s = 999.;
    assert!(saved.restart(&g, "changed", high).is_err());
    let resumed = saved.restart(&g, "diamonds4", high).unwrap();
    assert_eq!(
        serde_json::to_vec(&resumed).unwrap(),
        serde_json::to_vec(&run(8, high).pop().unwrap()).unwrap()
    );
}
