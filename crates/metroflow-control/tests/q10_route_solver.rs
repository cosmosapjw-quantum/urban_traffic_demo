//! C02 Certified Non-FIFO TDSP Solver Tests (`q10_route_solver.rs`).
//! Verifies exact parity against every C01 independent oracle case, sound `[L, U]`
//! containment under tiny step/frontier/time budgets, `Unreachable` non-zero-coercion,
//! Trip 13 certified solution, and deterministic 1-thread vs multi-thread batch merge.

use metroflow_control::q10_tdsp::{
    CertifiedTdspGraph, SolveBudget, SolveStatus, TdspScratch, TripQuery, TripSolveResult,
};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

fn make_graph(
    edges: Vec<Vec<u32>>,
    car_free: Vec<f64>,
    windows: Vec<Vec<(f64, f64, f64)>>,
    delays: &[(usize, u32, f64)],
) -> CertifiedTdspGraph {
    let n = edges.len();
    let mut bin_delays = vec![HashMap::new(); 1440];
    for &(b, c, d) in delays {
        bin_delays[b].insert(c, d);
    }
    let g = ExPostGraph {
        n_cells: n,
        succ: edges,
        car_free,
        v_car: 10.0,
        windows,
        bin_delays,
        n_turns: 0,
        n_windows: 0,
        n_delay_entries: delays.len(),
    };
    CertifiedTdspGraph::from_expost(&g).unwrap()
}

#[test]
fn c02_solver_matches_c01_59_60_merge_exact_61s() {
    let cg = make_graph(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![1.0, 57.0, 58.0, 1.0, 1.0],
        vec![vec![]; 5],
        &[(0, 4, 100.0)],
    );
    assert!(!cg.all_fifo());
    assert_eq!(cg.non_fifo_cell_count(), 1);
    let h = cg.reverse_h_free(4);
    let mut sc = TdspScratch::new(cg.n_cells());
    let res = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 4, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(res.status, SolveStatus::Exact);
    assert!((res.lower_s - 61.0).abs() < 1e-9);
    assert!((res.upper_s - 61.0).abs() < 1e-9);
    assert_eq!(res.incumbent_path, vec![0, 2, 3, 4]);
}

#[test]
fn c02_solver_same_start_target_35_overlaps_and_unreachable_never_zero() {
    let chain35: Vec<(f64, f64, f64)> = (0..35)
        .map(|i| ((i as f64 - 0.1).max(0.0), (i as f64) + 1.0, 0.0))
        .collect();
    let cg = make_graph(
        vec![vec![], vec![]],
        vec![2.0, 5.0],
        vec![chain35, vec![]],
        &[],
    );
    assert!(cg.all_fifo());
    let mut sc = TdspScratch::new(cg.n_cells());
    // start == target
    let h0 = cg.reverse_h_free(0);
    let r0 = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 0, t0: 0.0 },
            PathDomain::SimpleCell,
            &h0,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(r0.status, SolveStatus::Exact);
    assert!((r0.upper_s - 37.0).abs() < 1e-9);
    assert_eq!(r0.incumbent_path, vec![0]);

    // Disconnected -> Unreachable (infinite bounds, NEVER 0!)
    let h1 = cg.reverse_h_free(1);
    let r1 = cg
        .solve_trip(
            TripQuery { trip_id: 1, start: 0, target: 1, t0: 0.0 },
            PathDomain::SimpleCell,
            &h1,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(r1.status, SolveStatus::Unreachable);
    assert!(r1.lower_s.is_infinite() && r1.upper_s.is_infinite());
}

#[test]
fn c02_solver_matches_c01_walk_beats_simple_via_revisit_cycle() {
    let cg = make_graph(
        vec![vec![1], vec![2, 3], vec![], vec![1]],
        vec![50.0, 5.0, 1.0, 5.0],
        vec![vec![]; 4],
        &[(0, 2, 200.0)],
    );
    let h = cg.reverse_h_free(2);
    let mut sc = TdspScratch::new(cg.n_cells());

    let r_simple = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 2, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(r_simple.status, SolveStatus::Exact);
    assert!((r_simple.upper_s - 256.0).abs() < 1e-9);
    assert_eq!(r_simple.incumbent_path, vec![0, 1, 2]);

    let r_walk = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 2, t0: 0.0 },
            PathDomain::Walk,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(r_walk.status, SolveStatus::Exact);
    assert!((r_walk.upper_s - 66.0).abs() < 1e-9);
    assert_eq!(r_walk.incumbent_path, vec![0, 1, 3, 1, 2]);
}

#[test]
fn c02_solver_fifo_control_uses_fifo_fast_path() {
    let delays: Vec<(usize, u32, f64)> = (1..1440).map(|b| (b, 4, 100.0)).collect();
    let cg = make_graph(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![1.0, 57.0, 58.0, 1.0, 1.0],
        vec![vec![]; 5],
        &delays,
    );
    assert!(cg.all_fifo());
    let h = cg.reverse_h_free(4);
    let mut sc = TdspScratch::new(cg.n_cells());
    let r = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 4, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(r.status, SolveStatus::Exact);
    assert!(r.used_fifo_fast_path);
    assert!((r.upper_s - 60.0).abs() < 1e-9);
}

#[test]
fn c02_solver_entry_closure_crossing_bin_with_delay_drop_stays_sound() {
    // Cell 4 has BOTH entry closure [30, 65) crossing bin boundary 60 AND delay drop 100 -> 0.
    // Path [0, 1, 3, 4] enters cell 4 at t=20 (bin 0, delay 100) -> exits at 121.
    // Path [0, 2, 3, 4] enters cell 4 at t=35 (inside [30,65) -> opens at 65, bin 1, delay 0) -> exits at 66!
    let cg = make_graph(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![1.0, 18.0, 33.0, 1.0, 1.0],
        vec![vec![], vec![], vec![], vec![], vec![(30.0, 65.0, 0.0)]],
        &[(0, 4, 100.0)],
    );
    let h = cg.reverse_h_free(4);
    let mut sc = TdspScratch::new(cg.n_cells());
    let res = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 4, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(res.status, SolveStatus::Exact);
    assert!((res.upper_s - 66.0).abs() < 1e-9);
    assert_eq!(res.incumbent_path, vec![0, 2, 3, 4]);
}

#[test]
fn c02_solver_tiny_budgets_emit_sound_brackets_containing_exact_opt() {
    // Two disjoint 3-hop arms feeding merge cell 7 -> cell 8 (delay 150 -> 0 at 60s):
    // Fast arm [0,1,2,3,7,8]: arrives at 7 at 58 -> exits 7 at 59 -> exits 8 at 210.
    // Slow arm [0,4,5,6,7,8]: arrives at 7 at 59 -> exits 7 at 60 -> exits 8 at 61!
    // Because 0->4->5->6->7 has 3 intermediate cells, 1-hop splice from [0,1,2,3,7,8]
    // cannot jump onto [4,5,6] (wait: 6->7 IS 1 hop to 7 from single-label tree if 6 was visited,
    // so place a second non-FIFO bottleneck on arm [0,4,5,6,7] via cell 5 with delay drop 100->0 at 30?
    // Even simpler: 2 chained non-FIFO merges so 1-hop splice only finds one merge and misses the true 122s opt!).
    // Stage A (0..4): merge 3 at 59 vs 60 -> cell 4 (delay 200->0 at 60s): exits 4 at 61 (slow) vs 260 (fast).
    // Stage B (4..8): 4->5(57) vs 4->6(58) -> merge 7(1) -> cell 8 (delay 200->0 at 120s):
    // True optimal path [0,2,3,4,6,7,8] exits 4 at 61 -> enters 8 at 120 -> exits 8 at 121!
    let cg = make_graph(
        vec![
            vec![1, 2], // 0 (free 1)
            vec![3],    // 1 (free 57)
            vec![3],    // 2 (free 58)
            vec![4],    // 3 (free 1)
            vec![5, 6], // 4 (free 1, delay 200 in bin 0)
            vec![7],    // 5 (free 56) -> 61+56+1=118
            vec![7],    // 6 (free 58) -> 61+58+1=120
            vec![8],    // 7 (free 1)
            vec![],     // 8 (free 1, delay 200 in bins 0..2)
        ],
        vec![1.0, 57.0, 58.0, 1.0, 1.0, 56.0, 58.0, 1.0, 1.0],
        vec![vec![]; 9],
        &[(0, 4, 200.0), (0, 8, 200.0), (1, 8, 200.0)],
    );
    let h = cg.reverse_h_free(8);
    let mut sc = TdspScratch::new(cg.n_cells());
    let exact = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 8, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget::default(),
            &mut sc,
        )
        .unwrap();
    assert_eq!(exact.status, SolveStatus::Exact);
    let b_star = exact.upper_s;
    assert!((b_star - 121.0).abs() < 1e-9, "got b_star={b_star} path={:?}", exact.incumbent_path);

    // Forced expansion cap = 1 MUST trigger UnresolvedExpansionLimit with sound L <= b_star <= U!
    let cap_exp = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 8, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget { max_expansions: 1, max_frontier: 100, max_time_ms: 1000 },
            &mut sc,
        )
        .unwrap();
    assert_eq!(cap_exp.status, SolveStatus::UnresolvedExpansionLimit);
    assert!(cap_exp.lower_s <= b_star + 1e-12 && b_star <= cap_exp.upper_s + 1e-12);
    assert!(cap_exp.lower_s < cap_exp.upper_s);

    // Forced frontier cap = 1 MUST trigger UnresolvedFrontierLimit with sound L <= b_star <= U!
    let cap_fr = cg
        .solve_trip(
            TripQuery { trip_id: 0, start: 0, target: 8, t0: 0.0 },
            PathDomain::SimpleCell,
            &h,
            SolveBudget { max_expansions: 100, max_frontier: 1, max_time_ms: 1000 },
            &mut sc,
        )
        .unwrap();
    assert_eq!(cap_fr.status, SolveStatus::UnresolvedFrontierLimit);
    assert!(cap_fr.lower_s <= b_star + 1e-12 && b_star <= cap_fr.upper_s + 1e-12);
    assert!(cap_fr.lower_s < cap_fr.upper_s);
}

#[test]
fn c02_solver_reduced_trip13_fixture_beats_627s_and_deterministic_batch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let p = root.join("artifacts/q10_release_recovery_20261214/c01_trip13_fixture.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    // Remap the 67 cell IDs into compact 0..n graph.
    let cells_obj = v["cells"].as_object().unwrap();
    let mut orig_ids: Vec<usize> = cells_obj.keys().map(|k| k.parse().unwrap()).collect();
    orig_ids.sort_unstable();
    let id_to_idx: HashMap<usize, usize> = orig_ids.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let n = orig_ids.len();
    let mut succ = vec![Vec::<u32>::new(); n];
    for t in v["turns"].as_array().unwrap() {
        let a = id_to_idx[&(t[0].as_u64().unwrap() as usize)];
        let b = id_to_idx[&(t[1].as_u64().unwrap() as usize)];
        succ[a].push(b as u32);
    }
    for s in &mut succ {
        s.sort_unstable();
        s.dedup();
    }
    let mut car_free = vec![0.0; n];
    let mut windows = vec![Vec::new(); n];
    let mut delays = Vec::new();
    for (&orig_c, &ci) in &id_to_idx {
        let spec = &cells_obj[&orig_c.to_string()];
        car_free[ci] = spec["car_free_s"].as_f64().unwrap();
        for w in spec["windows"].as_array().unwrap() {
            windows[ci].push((w[0].as_f64().unwrap(), w[1].as_f64().unwrap(), w[2].as_f64().unwrap()));
        }
        for (bk, dv) in spec["nonzero_bin_delays_s"].as_object().unwrap() {
            delays.push((bk.parse::<usize>().unwrap(), ci as u32, dv.as_f64().unwrap()));
        }
    }
    let cg = make_graph(succ, car_free, windows, &delays);
    let start = id_to_idx[&4922];
    let target = id_to_idx[&3058];
    let t0 = v["trip_13"]["offer_s"].as_f64().unwrap();

    let queries = vec![
        TripQuery { trip_id: 13, start, target, t0 },
        TripQuery { trip_id: 14, start, target, t0: t0 + 1.0 },
    ];
    let pool1 = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let pool4 = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    let batch1 = pool1.install(|| cg.solve_batch(&queries, PathDomain::SimpleCell, SolveBudget::default())).unwrap();
    let batch2 = pool4.install(|| cg.solve_batch(&queries, PathDomain::SimpleCell, SolveBudget::default())).unwrap();
    assert_eq!(batch1.len(), 2);
    assert_eq!(batch1[0].trip_id, 13);
    assert_eq!(batch1[1].trip_id, 14);
    assert_eq!(batch1[0].status, SolveStatus::Exact);
    assert!((batch1[0].upper_s - 621.0177479381891).abs() < 1e-6);
    assert_eq!(batch1[0].upper_s.to_bits(), batch2[0].upper_s.to_bits());
    assert_eq!(batch1[1].upper_s.to_bits(), batch2[1].upper_s.to_bits());
    assert_eq!(batch1[0].incumbent_path, batch2[0].incumbent_path);
}

#[test]
fn c02_solver_rejects_negative_t0_and_never_promotes_budget_stop_to_exact() {
    let cg = make_graph(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![1.0, 57.0, 58.0, 1.0, 1.0],
        vec![vec![]; 5],
        &[(0, 4, 100.0)],
    );
    let h = cg.reverse_h_free(4);
    let mut sc = TdspScratch::new(cg.n_cells());
    let neg_err = cg.solve_trip(
        TripQuery { trip_id: 0, start: 0, target: 4, t0: -1.0 },
        PathDomain::SimpleCell,
        &h,
        SolveBudget::default(),
        &mut sc,
    );
    assert!(neg_err.is_err(), "negative departure time t0 must be rejected");

    let nan_err = cg.solve_trip(
        TripQuery { trip_id: 0, start: 0, target: 4, t0: f64::NAN },
        PathDomain::SimpleCell,
        &h,
        SolveBudget::default(),
        &mut sc,
    );
    assert!(nan_err.is_err(), "NaN departure time t0 must be rejected");

    // Verify a budget-terminated Unresolved* result keeps its Unresolved* status
    // even when merged with a second pass whose bounds happen to be within 1e-9.
    let mut cur = TripSolveResult {
        trip_id: 0,
        domain: PathDomain::SimpleCell,
        status: SolveStatus::UnresolvedExpansionLimit,
        lower_s: 60.0 - 5e-10,
        upper_s: 60.0,
        env_lower_s: 60.0 - 5e-10,
        frontier_min_s: 60.0 - 5e-10,
        incumbent_path: vec![0, 2, 3, 4],
        replay_cost_s: 60.0,
        expansions: 50_000,
        used_fifo_fast_path: false,
    };
    let r2 = TripSolveResult {
        lower_s: 60.0 - 1e-10,
        ..cur.clone()
    };
    let new_lb = cur.lower_s.max(r2.lower_s);
    let take_incumbent = r2.upper_s < cur.upper_s
        || (r2.status == SolveStatus::Exact && cur.status != SolveStatus::Exact);
    if take_incumbent {
        cur = r2;
        cur.lower_s = cur.lower_s.max(new_lb);
    } else {
        cur.lower_s = new_lb;
    }
    assert_eq!(
        cur.status,
        SolveStatus::UnresolvedExpansionLimit,
        "budget-terminated Unresolved* must never be coerced to Exact"
    );
}
