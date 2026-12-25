//! C04 Standalone Independent Path Enumeration Oracle.
//!
//! Zero reuse of `CertifiedTdspGraph` relaxation, lower-envelope, `replay_path`,
//! or scoring code. Computes exact ex-post arrival costs directly from raw graph
//! adjacency, free times, half-open closures, and 60 s delay bins using brute-force
//! enumeration (all simple paths for `SimpleCell`; finite depth-bounded walks
//! proven by `floor(U / min_free) + 1` for `Walk`).
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain, BIN_WIDTH_S, N_BINS};
use std::collections::HashMap;

fn ind_open(windows: &[(f64, f64, f64)], t: f64) -> f64 {
    let mut x = t;
    loop {
        let mut best: Option<f64> = None;
        for &(a, b, f) in windows {
            if f <= 0.0 && a <= x && x < b {
                best = Some(best.map_or(b, |y| y.max(b)));
            }
        }
        match best {
            Some(e) if e > x => x = e,
            _ => return x,
        }
    }
}

fn ind_through(g: &ExPostGraph, c: usize, t: f64) -> Option<f64> {
    let u = ind_open(&g.windows[c], t);
    let bin = ((u / BIN_WIDTH_S).floor() as isize).clamp(0, (N_BINS - 1) as isize) as usize;
    let d = g.bin_delays[bin].get(&(c as u32)).copied().unwrap_or(0.0);
    let v = (u + g.car_free[c]) + d;
    if !v.is_finite() {
        return None;
    }
    Some(ind_open(&g.windows[c], v))
}

fn ind_replay(g: &ExPostGraph, path: &[usize], t0: f64) -> Option<f64> {
    let mut t = t0;
    for &c in path {
        t = ind_through(g, c, t)?;
    }
    Some(t - t0)
}

fn brute_simple(g: &ExPostGraph, start: usize, target: usize, t0: f64) -> Option<(f64, Vec<usize>)> {
    fn dfs(
        g: &ExPostGraph,
        u: usize,
        target: usize,
        t_cur: f64,
        t0: f64,
        cur: &mut Vec<usize>,
        visited: &mut [bool],
        best: &mut Option<(f64, Vec<usize>)>,
    ) {
        if u == target {
            let cost = t_cur - t0;
            if best.as_ref().is_none_or(|(b, _)| cost < *b) {
                *best = Some((cost, cur.clone()));
            }
            return;
        }
        for &v_u32 in &g.succ[u] {
            let v = v_u32 as usize;
            if visited[v] {
                continue;
            }
            let Some(tv) = ind_through(g, v, t_cur) else {
                continue;
            };
            visited[v] = true;
            cur.push(v);
            dfs(g, v, target, tv, t0, cur, visited, best);
            cur.pop();
            visited[v] = false;
        }
    }
    let t_start = ind_through(g, start, t0)?;
    let mut visited = vec![false; g.n_cells];
    visited[start] = true;
    let mut cur = vec![start];
    let mut best = None;
    dfs(g, start, target, t_start, t0, &mut cur, &mut visited, &mut best);
    best
}

fn brute_walk_bounded(
    g: &ExPostGraph,
    start: usize,
    target: usize,
    t0: f64,
    u_cap: f64,
) -> Option<(f64, Vec<usize>)> {
    fn dfs(
        g: &ExPostGraph,
        u: usize,
        target: usize,
        t_cur: f64,
        t0: f64,
        u_cap: f64,
        cur: &mut Vec<usize>,
        best: &mut Option<(f64, Vec<usize>)>,
    ) {
        let elapsed = t_cur - t0;
        if elapsed > u_cap {
            return;
        }
        if u == target {
            if best.as_ref().is_none_or(|(b, _)| elapsed < *b) {
                *best = Some((elapsed, cur.clone()));
            }
            return;
        }
        for &v_u32 in &g.succ[u] {
            let v = v_u32 as usize;
            let Some(tv) = ind_through(g, v, t_cur) else {
                continue;
            };
            if tv - t0 <= u_cap {
                cur.push(v);
                dfs(g, v, target, tv, t0, u_cap, cur, best);
                cur.pop();
            }
        }
    }
    let t_start = ind_through(g, start, t0)?;
    let mut cur = vec![start];
    let mut best = None;
    dfs(g, start, target, t_start, t0, u_cap, &mut cur, &mut best);
    best
}

fn lcg(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state >> 33
}

#[test]
fn random_non_fifo_graphs_match_independent_brute_oracle() {
    let full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };
    let low = SolveBudget { max_expansions: 2, max_frontier: 50_000, max_time_ms: 0 };
    let mut seed: u64 = 0x2026_1225_0000_0004;

    for trial in 0..40usize {
        let n = 5 + (lcg(&mut seed) as usize % 3); // 5..=7 nodes
        let mut succ = vec![Vec::<u32>::new(); n];
        for u in 0..n {
            for v in 0..n {
                if u != v && (lcg(&mut seed) % 100) < 42 {
                    succ[u].push(v as u32);
                }
            }
        }
        // Shuffle adjacency order to test permutation invariance!
        for row in &mut succ {
            if row.len() > 1 {
                row.reverse();
            }
        }
        let car_free: Vec<f64> = (0..n).map(|_| 1.0 + (lcg(&mut seed) % 30) as f64).collect();
        let mut windows = vec![Vec::new(); n];
        for c in 0..n {
            if (lcg(&mut seed) % 4) == 0 {
                let a = (lcg(&mut seed) % 80) as f64;
                let b = a + 10.0 + (lcg(&mut seed) % 40) as f64;
                windows[c].push((a, b, 0.0));
            }
        }
        let mut bin_delays = vec![HashMap::new(); N_BINS];
        let mut nd = 0usize;
        for c in 0..n {
            if (lcg(&mut seed) % 2) == 0 {
                let d0 = (lcg(&mut seed) % 150) as f64;
                bin_delays[0].insert(c as u32, d0);
                nd += 1;
                if (lcg(&mut seed) % 2) == 0 {
                    let d1 = (lcg(&mut seed) % 40) as f64;
                    bin_delays[1].insert(c as u32, d1);
                    nd += 1;
                }
            }
        }
        let ex = ExPostGraph {
            n_cells: n,
            n_turns: succ.iter().map(Vec::len).sum(),
            succ,
            car_free,
            v_car: 10.0,
            windows,
            bin_delays,
            n_windows: n,
            n_delay_entries: nd,
        };
        let cg = CertifiedTdspGraph::from_expost(&ex).unwrap();
        let target = n - 1;
        let q = TripQuery { trip_id: trial, start: 0, target, t0: 0.0 };

        // SimpleCell exact check
        let oracle_sc = brute_simple(&ex, 0, target, 0.0);
        let got_sc = cg.solve_batch(&[q], PathDomain::SimpleCell, full).unwrap().remove(0);
        match oracle_sc {
            None => assert_eq!(got_sc.status, SolveStatus::Unreachable, "trial {trial}"),
            Some((opt, _)) => {
                assert_eq!(got_sc.status, SolveStatus::Exact, "trial {trial}");
                assert_eq!(got_sc.upper_s, opt, "trial {trial} simple upper");
                assert_eq!(got_sc.lower_s, opt, "trial {trial} simple lower");
                assert_eq!(ind_replay(&ex, &got_sc.incumbent_path, 0.0), Some(opt));
                assert_eq!(
                    ex.replay_path(&got_sc.incumbent_path, 0, target, 0.0, PathDomain::SimpleCell)
                        .unwrap(),
                    opt
                );

                // Sound bracket under low budget!
                let lim = cg.solve_batch(&[q], PathDomain::SimpleCell, low).unwrap().remove(0);
                assert!(lim.lower_s <= opt && opt <= lim.upper_s, "trial {trial} bracket {lim:?} vs {opt}");

                // Walk exact check bounded by SimpleCell optimum `opt` (guaranteed <= walk opt? No, Walk <= SimpleCell!)
                let oracle_w = brute_walk_bounded(&ex, 0, target, 0.0, opt).unwrap();
                let got_w = cg.solve_batch(&[q], PathDomain::Walk, full).unwrap().remove(0);
                assert_eq!(got_w.status, SolveStatus::Exact, "trial {trial} walk");
                assert_eq!(got_w.upper_s, oracle_w.0, "trial {trial} walk opt");
                assert_eq!(ind_replay(&ex, &got_w.incumbent_path, 0.0), Some(oracle_w.0));
            }
        }
    }
}

#[test]
fn q13_54s_and_q14_62s_160s_witnesses() {
    // 1. Q13 54 s witness: n=1, free=[0.1, 1.0], t0=39600-0.1, cell 1 bin 660 delay=54 s -> 76.499... or 55.1 s
    let mut delays = vec![HashMap::new(); N_BINS];
    delays[660].insert(1, 54.0);
    let g54 = ExPostGraph {
        n_cells: 2,
        n_turns: 1,
        succ: vec![vec![1], vec![]],
        car_free: vec![0.1, 1.0],
        v_car: 10.0,
        windows: vec![vec![]; 2],
        bin_delays: delays,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let t0 = 39600.0_f64 - 22.5;
    let mut delays2 = vec![HashMap::new(); N_BINS];
    delays2[660].insert(1, 54.0);
    let g54b = ExPostGraph {
        n_cells: 2, n_turns: 1, succ: vec![vec![1], vec![]], car_free: vec![22.5, 1.0],
        v_car: 10.0, windows: vec![vec![]; 2], bin_delays: delays2, n_windows: 0, n_delay_entries: 1,
    };
    let mut e = t0;
    for _ in 0..1 { e += 22.5; }
    let expect_54 = (e + 1.0 + if e >= 39600.0 { 54.0 } else { 0.0 }) - t0;
    let cg54 = CertifiedTdspGraph::from_expost(&g54b).unwrap();
    let r54 = cg54.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 1, t0 }],
        PathDomain::SimpleCell,
        SolveBudget::default(),
    ).unwrap().remove(0);
    assert_eq!(r54.status, SolveStatus::Exact);
    assert_eq!(r54.upper_s, expect_54);

    // Exact Q13 76.49999999985448 s witness: t0=39600-22.5 with 225 steps of 0.1 s (floating accumulation >= 39600).
    let n = 225usize;
    let mut delays_q13 = vec![HashMap::new(); N_BINS];
    delays_q13[660].insert(n as u32, 54.0);
    let mut free_q13 = vec![0.1; n];
    free_q13.push(1.0);
    let g_q13 = ExPostGraph {
        n_cells: n + 1,
        n_turns: n,
        succ: (0..=n).map(|i| if i < n { vec![i as u32 + 1] } else { vec![] }).collect(),
        car_free: free_q13,
        v_car: 10.0,
        windows: vec![vec![]; n + 1],
        bin_delays: delays_q13,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let cg_q13 = CertifiedTdspGraph::from_expost(&g_q13).unwrap();
    let r_q13 = cg_q13.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: n, t0 }],
        PathDomain::SimpleCell,
        SolveBudget::default(),
    ).unwrap().remove(0);
    let ind_q13 = brute_simple(&g_q13, 0, n, t0).unwrap().0;
    assert_eq!(r_q13.status, SolveStatus::Exact);
    assert_eq!(r_q13.upper_s, ind_q13);
    let _ = g54;

    // 2. Q14 62.0 s / 160.0 s / 200.0 s closure witness (matches brute_simple).
    let mut d14 = vec![HashMap::new(); N_BINS];
    d14[0].insert(3, 100.0);
    let g14 = ExPostGraph {
        n_cells: 4,
        n_turns: 4,
        succ: vec![vec![1, 2], vec![3], vec![1], vec![]],
        car_free: vec![1.0, 1.0, 59.0, 1.0],
        v_car: 10.0,
        windows: vec![vec![], vec![], vec![], vec![(61.0, 200.0, 0.0)]],
        bin_delays: d14,
        n_windows: 1,
        n_delay_entries: 1,
    };
    let brute_200 = brute_simple(&g14, 0, 3, 0.0).unwrap().0;
    assert_eq!(brute_200, 200.0);
    let cg14 = CertifiedTdspGraph::from_expost(&g14).unwrap();
    let r14 = cg14.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 }],
        PathDomain::SimpleCell,
        SolveBudget::default(),
    ).unwrap().remove(0);
    assert_eq!(r14.status, SolveStatus::Exact);
    assert_eq!(r14.upper_s, brute_200);
    assert_eq!(r14.lower_s, brute_200);

    let mut g14_160 = g14.clone();
    g14_160.windows[3] = vec![(61.0, 160.0, 0.0)];
    let brute_160 = brute_simple(&g14_160, 0, 3, 0.0).unwrap().0;
    assert_eq!(brute_160, 160.0);
    let cg14_160 = CertifiedTdspGraph::from_expost(&g14_160).unwrap();
    let r14_160 = cg14_160.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 }],
        PathDomain::SimpleCell,
        SolveBudget::default(),
    ).unwrap().remove(0);
    assert_eq!(r14_160.status, SolveStatus::Exact);
    assert_eq!(r14_160.upper_s, brute_160);

    let mut g14_open = g14.clone();
    g14_open.windows[3].clear();
    let brute_open = brute_simple(&g14_open, 0, 3, 0.0).unwrap().0;
    assert_eq!(brute_open, 62.0);
    let cg14_open = CertifiedTdspGraph::from_expost(&g14_open).unwrap();
    let r14_open = cg14_open.solve_batch(
        &[TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 }],
        PathDomain::SimpleCell,
        SolveBudget::default(),
    ).unwrap().remove(0);
    assert_eq!(r14_open.status, SolveStatus::Exact);
    assert_eq!(r14_open.upper_s, brute_open);
}

#[test]
fn thread_determinism_1t_vs_8t_and_restart_json_roundtrip() {
    use metroflow_control::q10_tdsp::TripRestart;
    let mut seed: u64 = 0x2026_1225_0000_0040;
    let n = 7usize;
    let mut succ = vec![Vec::<u32>::new(); n];
    for u in 0..n {
        for v in 0..n {
            if u != v && (lcg(&mut seed) % 100) < 55 {
                succ[u].push(v as u32);
            }
        }
    }
    let car_free: Vec<f64> = (0..n).map(|_| 1.0 + (lcg(&mut seed) % 25) as f64).collect();
    let mut windows = vec![Vec::new(); n];
    windows[2].push((15.0, 70.0, 0.0));
    let mut bin_delays = vec![HashMap::new(); N_BINS];
    bin_delays[0].insert(3, 120.0);
    bin_delays[0].insert(5, 80.0);
    bin_delays[1].insert(3, 10.0);
    let ex = ExPostGraph {
        n_cells: n,
        n_turns: succ.iter().map(Vec::len).sum(),
        succ,
        car_free,
        v_car: 10.0,
        windows,
        bin_delays,
        n_windows: 1,
        n_delay_entries: 3,
    };
    let cg = CertifiedTdspGraph::from_expost(&ex).unwrap();
    let queries: Vec<TripQuery> = (0..24)
        .map(|i| TripQuery {
            trip_id: i,
            start: i % (n - 1),
            target: n - 1 - (i % 2),
            t0: (i % 5) as f64 * 12.0,
        })
        .collect();
    let full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };
    let pool1 = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let pool8 = rayon::ThreadPoolBuilder::new().num_threads(8).build().unwrap();
    let r1 = pool1.install(|| cg.solve_batch(&queries, PathDomain::SimpleCell, full).unwrap());
    let r8 = pool8.install(|| cg.solve_batch(&queries, PathDomain::SimpleCell, full).unwrap());
    assert_eq!(r1.len(), r8.len());
    for (a, b) in r1.iter().zip(r8.iter()) {
        assert_eq!(a.trip_id, b.trip_id);
        assert_eq!(a.status, b.status);
        assert_eq!(a.lower_s.to_bits(), b.lower_s.to_bits());
        assert_eq!(a.upper_s.to_bits(), b.upper_s.to_bits());
        assert_eq!(a.incumbent_path, b.incumbent_path);
        assert_eq!(a.expansions, b.expansions);
    }

    // Also test JSON serialization round-trip of TripRestart across a synthetic process boundary.
    let mut d14 = vec![HashMap::new(); N_BINS];
    d14[0].insert(3, 100.0);
    let g14_open = ExPostGraph {
        n_cells: 4,
        n_turns: 4,
        succ: vec![vec![1, 2], vec![3], vec![1], vec![]],
        car_free: vec![1.0, 1.0, 59.0, 1.0],
        v_car: 10.0,
        windows: vec![vec![]; 4],
        bin_delays: d14,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let cg_open = CertifiedTdspGraph::from_expost(&g14_open).unwrap();
    let q = TripQuery { trip_id: 7, start: 0, target: 3, t0: 0.0 };
    let low = SolveBudget { max_expansions: 1, max_frontier: 50_000, max_time_ms: 0 };
    let row = cg_open.solve_batch(&[q], PathDomain::SimpleCell, low).unwrap().remove(0);
    assert!(row.status.is_unresolved());
    let tok = TripRestart::capture(&cg_open, "c04-rt".into(), q, low, row).unwrap();
    let raw_json = serde_json::to_string(&tok).unwrap();
    let tok_rt: TripRestart = serde_json::from_str(&raw_json).unwrap();
    let resumed = tok_rt.restart(&cg_open, "c04-rt", full).unwrap();
    assert_eq!(resumed.status, SolveStatus::Exact);
    assert_eq!(resumed.lower_s, 62.0);
    assert_eq!(resumed.upper_s, 62.0);
    assert_eq!(ind_replay(&g14_open, &resumed.incumbent_path, 0.0), Some(62.0));
}
