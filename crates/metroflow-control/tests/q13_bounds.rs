use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, TdspScratch, TripQuery};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;

#[test]
fn target_relaxation_covers_every_chain_suffix() {
    for n in [1usize, 2, 31, 32, 100, 256] {
        let mut delays = vec![HashMap::new(); 1440];
        delays[660].insert(n as u32, 54.);
        let mut free = vec![0.1; n];
        free.push(1.);
        let g = CertifiedTdspGraph::from_expost(&ExPostGraph {
            n_cells: n + 1,
            succ: (0..=n)
                .map(|i| if i < n { vec![i as u32 + 1] } else { vec![] })
                .collect(),
            car_free: free,
            bin_delays: delays,
            windows: vec![vec![]; n + 1],
            v_car: 10.,
            n_turns: n,
            n_windows: 0,
            n_delay_entries: 1,
        })
        .unwrap();
        for start in 0..n {
            let t0 = 39600. - (n - start) as f64 * 0.1;
            let mut entry = t0;
            for _ in start..n {
                entry += 0.1;
            }
            let best = entry + 1. + if entry >= 39600. { 54. } else { 0. } - t0;
            let q = TripQuery {
                trip_id: start,
                start,
                target: n,
                t0,
            };
            let domain = PathDomain::SimpleCell;
            let base = g
                .solve_trip(
                    q,
                    domain,
                    &g.reverse_h_free(n),
                    SolveBudget::default(),
                    &mut TdspScratch::new(n + 1),
                )
                .unwrap();
            assert_eq!(base.upper_s, best);
            let limited = g
                .solve_batch(
                    &[q],
                    domain,
                    SolveBudget {
                        max_expansions: 0,
                        max_frontier: 1,
                        max_time_ms: 0,
                    },
                )
                .unwrap()
                .remove(0);
            assert!(
                limited.lower_s <= best && best <= limited.upper_s,
                "n={n} start={start} entry={entry:?} {limited:?}"
            );
            assert!(
                limited.lower_s >= 1.,
                "lost target lower bound: {limited:?}"
            );
            let fast = g
                .solve_batch(&[q], domain, SolveBudget::default())
                .unwrap()
                .remove(0);
            assert!(fast.status.is_exact());
            assert_eq!(fast.upper_s, base.upper_s);
        }
    }
}

#[test]
fn inverse_uses_last_feasible_representable_entry() {
    let mut delays = vec![HashMap::new(); 1440];
    delays[0].insert(0, 100.);
    delays[2].insert(0, 100.);
    let g = CertifiedTdspGraph::from_expost(&ExPostGraph {
        n_cells: 1,
        succ: vec![vec![]],
        car_free: vec![0.1],
        bin_delays: delays,
        windows: vec![vec![(80., 90., 0.)]],
        v_car: 10.,
        n_turns: 0,
        n_windows: 1,
        n_delay_entries: 2,
    })
    .unwrap();
    for cap in [
        0., 59., 60., 60.1, 80., 85., 90., 119., 120., 130., 180., 39600., 86400., 1e20,
    ] {
        let latest = g.backward_latest_entry(0, cap, 0.);
        if latest.is_finite() {
            assert!(
                g.through_from_tin(0, latest) <= cap,
                "cap={cap} latest={latest}"
            );
            assert!(g.through_from_tin(0, latest.next_up()) > cap);
        } else {
            assert!(cap < 60.1);
        }
    }
}
