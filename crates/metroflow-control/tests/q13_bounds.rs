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
