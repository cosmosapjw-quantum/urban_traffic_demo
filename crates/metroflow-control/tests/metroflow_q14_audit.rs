//! MetroFlow Q14 (v1.5.3) audit tests for C02 (immutable graph + atomic rebuild +
//! cache/restart binding + external privacy) and C03 (unified closure boundary rounding
//! with an independent direct sorted-interval-walk oracle calling zero shared helpers).
use metroflow_control::q10_tdsp::{
    CertifiedTdspGraph, SolveBudget, SolveStatus, TdspScratch, TripQuery, TripRestart,
};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn example(succ: Vec<Vec<u32>>, free: Vec<f64>, cell: usize, a: f64, b: f64) -> ExPostGraph {
    let n = free.len();
    let mut windows = vec![vec![]; n];
    windows[cell].push((a, b, 0.));
    let mut bin_delays = vec![HashMap::new(); 1440];
    bin_delays[0].insert((n - 1) as u32, 100.);
    ExPostGraph {
        n_cells: n,
        n_turns: succ.iter().map(Vec::len).sum(),
        succ,
        car_free: free,
        v_car: 10.,
        windows,
        bin_delays,
        n_windows: 1,
        n_delay_entries: 1,
    }
}

fn solve(g: &CertifiedTdspGraph, target: usize, t0: f64) -> (bool, f64, f64) {
    let q = TripQuery {
        trip_id: 0,
        start: 0,
        target,
        t0,
    };
    let b = SolveBudget {
        max_expansions: 50_000,
        max_frontier: 100_000,
        max_time_ms: 2_000,
    };
    let r = g
        .solve_batch(&[q], PathDomain::SimpleCell, b)
        .unwrap()
        .remove(0);
    (r.status.is_exact(), r.lower_s, r.upper_s)
}

fn four_cells() -> ExPostGraph {
    example(
        vec![vec![1, 2], vec![3], vec![1], vec![]],
        vec![1., 1., 59., 1.],
        3,
        61.,
        200.,
    )
}

/// Independent direct sorted-interval walk oracle (zero shared calls into q10_theory/q10_tdsp).
fn independent_open(windows: &[(f64, f64, f64)], t: f64) -> f64 {
    if !t.is_finite() || t < 0.0 {
        return f64::NAN;
    }
    let mut ivs: Vec<(f64, f64)> = windows
        .iter()
        .filter(|&&(a, b, f)| f <= 0.0 && a.is_finite() && b.is_finite() && a < b)
        .map(|&(a, b, _)| (a, b))
        .collect();
    ivs.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    let mut cur = t;
    for (a, b) in ivs {
        if a <= cur && cur < b {
            cur = b;
        }
    }
    cur
}

fn independent_replay(g: &ExPostGraph, path: &[usize], t0: f64) -> f64 {
    let mut t = t0;
    for &c in path {
        let u = independent_open(&g.windows[c], t);
        let bin = ((u / 60.0).floor() as isize).clamp(0, 1439) as usize;
        let d = g.bin_delays[bin].get(&(c as u32)).copied().unwrap_or(0.0);
        let v = (u + g.car_free[c]) + d;
        t = independent_open(&g.windows[c], v);
    }
    (t - t0).max(0.0)
}

#[test]
fn c03_consistent_closure_boundary_three_way_bit_parity() {
    let t0 = 1.0 - 2.0f64.powi(-48);
    let b = 59.0_f64.next_down();
    let ex = example(vec![vec![1], vec![]], vec![1., 1.], 0, 0., b);
    let cg = CertifiedTdspGraph::from_expost(&ex).unwrap();
    let p = &[0, 1];
    let old = ex.replay_path(p, 0, 1, t0, PathDomain::SimpleCell).unwrap();
    let new = cg.replay_path(p, 0, 1, t0, PathDomain::SimpleCell).unwrap();
    let ind = independent_replay(&ex, p, t0);
    let expected = ((b + 1.) + 1. + 100.) - t0;
    assert_eq!(old.to_bits(), new.to_bits());
    assert_eq!(new.to_bits(), ind.to_bits());
    assert_eq!(new.to_bits(), expected.to_bits());
    assert_eq!(new, 160.0);
    assert_eq!(solve(&cg, 1, t0), (true, new, new));
}

#[test]
fn c03_boundary_ulp_overlaps_last_bin_and_invalid_inputs() {
    // 35 overlapping + touching closures spanning 0..36 s + exit closure on cell 1 + bin 1439.
    let mut chain35: Vec<(f64, f64, f64)> = (0..35)
        .map(|i| ((i as f64 - 0.1).max(0.0), (i as f64) + 1.0, 0.0))
        .collect();
    chain35.push((35.0, 40.0, 0.0)); // touching
    chain35.push((10.0, 20.0, 1.0)); // open factor > 0, ignored
    chain35.push((59.0_f64.next_down(), 60.0, 0.0));
    let mut bin_delays = vec![HashMap::new(); 1440];
    bin_delays[0].insert(1, 25.0);
    bin_delays[1439].insert(1, 17.5);
    let ex = ExPostGraph {
        n_cells: 2,
        n_turns: 1,
        succ: vec![vec![1], vec![]],
        car_free: vec![1.0, 2.0],
        v_car: 10.0,
        windows: vec![chain35, vec![(60.0, 62.0, 0.0), (86_400.0, 86_410.0, 0.0)]],
        bin_delays,
        n_windows: 39,
        n_delay_entries: 2,
    };
    let cg = CertifiedTdspGraph::from_expost(&ex).unwrap();
    let probes = [
        0.0,
        35.0_f64.next_down(),
        35.0,
        35.0_f64.next_up(),
        59.0_f64.next_down().next_down(),
        59.0_f64.next_down(),
        59.0,
        59.0_f64.next_up(),
        60.0_f64.next_down(),
        60.0,
        60.0_f64.next_up(),
        86_399.0,
        86_400.0,
        90_000.0,
    ];
    for &t0 in &probes {
        let old = ex
            .replay_path(&[0, 1], 0, 1, t0, PathDomain::SimpleCell)
            .unwrap();
        let new = cg
            .replay_path(&[0, 1], 0, 1, t0, PathDomain::SimpleCell)
            .unwrap();
        let ind = independent_replay(&ex, &[0, 1], t0);
        assert_eq!(old.to_bits(), new.to_bits(), "ex vs cg at t0={t0}");
        assert_eq!(new.to_bits(), ind.to_bits(), "cg vs ind at t0={t0}");
    }
    for bad_t in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        assert!(ex.replay_path(&[0, 1], 0, 1, bad_t, PathDomain::SimpleCell).is_err());
        assert!(cg.replay_path(&[0, 1], 0, 1, bad_t, PathDomain::SimpleCell).is_err());
        assert!(ex.open_at(0, bad_t).is_nan());
        assert!(cg.open_exact(0, bad_t).is_nan());
        assert!(ex.through(0, bad_t).is_nan());
        assert!(cg.through(0, bad_t).is_nan());
    }
    // Non-finite closure window rejected by both compile and direct open_at.
    let mut bad_ex = four_cells();
    bad_ex.windows[3].push((1.0, f64::NAN, 0.0));
    assert!(CertifiedTdspGraph::from_expost(&bad_ex).is_err());
    assert!(bad_ex.open_at(3, 2.0).is_nan());
}

#[test]
fn c02_atomic_rebuild_preserves_state_on_error_and_invalidates_stale_caches() {
    let g1 = four_cells();
    let mut cg = CertifiedTdspGraph::from_expost(&g1).unwrap();
    assert!(cg.all_fifo());
    assert_eq!(cg.generation(), 1);
    let d1 = cg.graph_digest().to_owned();
    let h1 = cg.reverse_h_free_with_next(3);
    assert_eq!(h1.graph_digest(), d1);
    assert_eq!(h1.target(), 3);
    // On intact g1, cell 3 is closed [61, 200), so both [0,1,3] (arr 103) and [0,2,1,3] (arr 61)
    // open at 200.0 s.
    assert_eq!(solve(&cg, 3, 0.), (true, 200., 200.));

    // Failing rebuild must preserve original generation, digest, and certificate intact.
    let mut invalid = g1.clone();
    invalid.car_free[1] = f64::NAN;
    assert!(cg.rebuild_from_expost(&invalid).is_err());
    assert_eq!(cg.generation(), 1);
    assert_eq!(cg.graph_digest(), d1);
    assert!(cg.all_fifo());
    assert_eq!(solve(&cg, 3, 0.), (true, 200., 200.));

    // Capture an unresolved restart token on generation 1 (with non-FIFO perturbation or tight budget).
    let mut g2 = four_cells();
    g2.windows[3].clear();
    g2.n_windows = 0;
    cg.rebuild_from_expost(&g2).unwrap();
    assert_eq!(cg.generation(), 2);
    assert_ne!(cg.graph_digest(), d1);
    assert!(!cg.all_fifo());
    assert_eq!(solve(&cg, 3, 0.), (true, 62., 62.));

    // Cross-generation and wrong-target ReverseHFree must be rejected loudly.
    let mut sc = TdspScratch::new(cg.n_cells());
    let q = TripQuery {
        trip_id: 0,
        start: 0,
        target: 3,
        t0: 0.0,
    };
    assert!(cg
        .solve_trip_with_hfree(q, PathDomain::SimpleCell, &h1, SolveBudget::default(), &mut sc)
        .is_err());
    let h2_wrong_target = cg.reverse_h_free_with_next(1);
    assert!(cg
        .solve_trip_with_hfree(
            q,
            PathDomain::SimpleCell,
            &h2_wrong_target,
            SolveBudget::default(),
            &mut sc
        )
        .is_err());
    let h2_ok = cg.reverse_h_free_with_next(3);
    let r_ok = cg
        .solve_trip_with_hfree(q, PathDomain::SimpleCell, &h2_ok, SolveBudget::default(), &mut sc)
        .unwrap();
    assert_eq!((r_ok.status, r_ok.lower_s, r_ok.upper_s), (SolveStatus::Exact, 62., 62.));

    // Cross-generation TripRestart must fail closed.
    let low = SolveBudget {
        max_expansions: 1,
        max_frontier: 100,
        max_time_ms: 0,
    };
    let interrupted = cg.solve_batch(&[q], PathDomain::SimpleCell, low).unwrap().remove(0);
    assert!(interrupted.status.is_unresolved());
    let token = TripRestart::capture(&cg, "g2".into(), q, low, interrupted).unwrap();
    let old_cg = CertifiedTdspGraph::from_expost(&g1).unwrap();
    assert!(token.restart(&old_cg, "g2", SolveBudget::default()).is_err());
    let resumed = token.restart(&cg, "g2", SolveBudget::default()).unwrap();
    assert_eq!((resumed.status, resumed.lower_s, resumed.upper_s), (SolveStatus::Exact, 62., 62.));

    // 1 vs 8 thread parity on rebuilt graph.
    let qs = vec![q];
    let run_t = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| cg.solve_batch(&qs, PathDomain::SimpleCell, SolveBudget::default()).unwrap())
    };
    assert_eq!(
        serde_json::to_vec(&run_t(1)).unwrap(),
        serde_json::to_vec(&run_t(8)).unwrap()
    );
}

#[test]
fn c02_external_mutation_of_compiled_fields_is_rejected_by_privacy_e0616() {
    let dir: PathBuf = std::env::temp_dir().join(format!("q14-c02-privacy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Locate compiled libmetroflow_control rlib and dependency dirs (supports classic target/<prof>/deps
    // and Cargo build/<pkg>/<hash>/out layouts).
    let exe = std::env::current_exe().unwrap();
    let mut dep_dirs: Vec<PathBuf> = Vec::new();
    let mut rlibs: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Some(classic_deps) = exe.parent() {
        dep_dirs.push(classic_deps.to_path_buf());
        if let Ok(rd) = fs::read_dir(classic_deps) {
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("libmetroflow_control-") && name.ends_with(".rlib") {
                    let mtime = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    rlibs.push((mtime, p));
                }
            }
        }
    }
    if rlibs.is_empty() {
        // Walk up to `<profile>/build/`
        if let Some(build_dir) = exe.ancestors().find(|a| a.file_name().and_then(|s| s.to_str()) == Some("build")) {
            if let Ok(pkgs) = fs::read_dir(build_dir) {
                for pkg in pkgs.flatten() {
                    let pkg_path = pkg.path();
                    if let Ok(hashes) = fs::read_dir(&pkg_path) {
                        for h in hashes.flatten() {
                            let out = h.path().join("out");
                            if out.is_dir() {
                                dep_dirs.push(out.clone());
                                if pkg_path.file_name().and_then(|s| s.to_str()) == Some("metroflow-control") {
                                    if let Ok(files) = fs::read_dir(&out) {
                                        for f in files.flatten() {
                                            let p = f.path();
                                            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                                            if name.starts_with("libmetroflow_control-") && name.ends_with(".rlib") {
                                                let mtime = f.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                                                rlibs.push((mtime, p));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    rlibs.sort_by_key(|(t, _)| *t);
    let rlib = rlibs
        .pop()
        .expect("libmetroflow_control rlib in cargo target")
        .1;
    let pos_rs = dir.join("pos.rs");
    let neg_rs = dir.join("neg.rs");
    let common = r#"
use metroflow_control::q10_tdsp::CertifiedTdspGraph;
use metroflow_control::q10_theory::ExPostGraph;
use std::collections::HashMap;
fn build() -> CertifiedTdspGraph {
    let ex = ExPostGraph {
        n_cells: 1, n_turns: 0, succ: vec![vec![]], car_free: vec![1.0],
        v_car: 10.0, windows: vec![vec![]], bin_delays: vec![HashMap::new(); 1440],
        n_windows: 0, n_delay_entries: 0,
    };
    CertifiedTdspGraph::from_expost(&ex).unwrap()
}
"#;
    fs::write(
        &pos_rs,
        format!("{common}\nfn main() {{ let cg = build(); assert!(cg.all_fifo()); assert_eq!(cg.closures_for(0).len(), 0); }}\n"),
    )
    .unwrap();
    fs::write(
        &neg_rs,
        format!("{common}\nfn main() {{ let mut cg = build(); cg.closures[0].clear(); cg.all_fifo = false; }}\n"),
    )
    .unwrap();

    let mut pos_cmd = Command::new("rustc");
    pos_cmd
        .args(["--edition", "2021", "--extern"])
        .arg(format!("metroflow_control={}", rlib.display()));
    for d in &dep_dirs {
        pos_cmd.args(["-L", &format!("dependency={}", d.display())]);
    }
    let pos_out = pos_cmd
        .arg(&pos_rs)
        .args(["-o"])
        .arg(dir.join("pos"))
        .output()
        .unwrap();
    assert!(
        pos_out.status.success(),
        "positive control failed: {}",
        String::from_utf8_lossy(&pos_out.stderr)
    );
    let mut neg_cmd = Command::new("rustc");
    neg_cmd
        .args(["--edition", "2021", "--extern"])
        .arg(format!("metroflow_control={}", rlib.display()));
    for d in &dep_dirs {
        neg_cmd.args(["-L", &format!("dependency={}", d.display())]);
    }
    let neg_out = neg_cmd
        .arg(&neg_rs)
        .args(["-o"])
        .arg(dir.join("neg"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&neg_out.stderr);
    assert!(!neg_out.status.success(), "mutation unexpectedly compiled");
    assert!(
        err.contains("E0616") && err.contains("private"),
        "expected privacy error E0616, got: {err}"
    );
    let _ = fs::remove_dir_all(&dir);
}
