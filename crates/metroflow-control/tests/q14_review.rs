//! Independent MetroFlow v1.5.3 tests. Use a disposable copy of aa040e1f.
//! Place in crates/metroflow-control/tests/q14_review.rs.
//! cargo test --locked -p metroflow-control --test q14_review -- --nocapture --test-threads=1
//! Each red test is a separate contract issue, not evidence of a bad city trajectory.
use metroflow_control::q10_tdsp::{
    CertifiedTdspGraph as Graph, SolveBudget, TripQuery, TripRestart,
};
use metroflow_control::q10_theory::{
    ExPostGraph,
    PathDomain::{SimpleCell, Walk},
};
use serde_json::json;
use std::collections::HashMap;
use std::{fs, process::Command};

fn example(edges: Vec<Vec<u32>>, free: Vec<f64>, delay: Option<(u32, f64)>) -> ExPostGraph {
    let n = free.len();
    let mut bins = vec![HashMap::new(); 1440];
    if let Some((id, d)) = delay {
        bins[0].insert(id, d);
    }
    ExPostGraph {
        n_cells: n,
        n_turns: edges.iter().map(Vec::len).sum(),
        succ: edges,
        car_free: free,
        v_car: 10.,
        windows: vec![vec![]; n],
        bin_delays: bins,
        n_windows: 0,
        n_delay_entries: usize::from(delay.is_some()),
    }
}
fn query(target: usize) -> TripQuery {
    TripQuery {
        trip_id: 0,
        start: 0,
        target,
        t0: 0.,
    }
}
fn budget(n: usize) -> SolveBudget {
    SolveBudget {
        max_expansions: n as _,
        max_frontier: 50000,
        max_time_ms: 0,
    }
}

#[test]
fn public_replay_matches_compiled_on_unsorted_turns() {
    let raw = example(vec![vec![2, 1], vec![], vec![]], vec![1.; 3], None);
    let cg = Graph::from_expost(&raw).unwrap();
    let certified = cg.replay_path(&[0, 2], 0, 2, 0., SimpleCell).unwrap();
    let original = raw.replay_path(&[0, 2], 0, 2, 0., SimpleCell);
    println!("compiled={certified}, raw={original:?}");
    assert_eq!(certified, 2.);
    assert_eq!(original.ok(), Some(certified));
}
#[test]
fn public_replay_rejects_bad_start_without_panic() {
    let raw = example(vec![vec![1], vec![]], vec![1.; 2], None);
    let r = std::panic::catch_unwind(|| raw.replay_path(&[2, 1], 2, 1, 0., SimpleCell).is_err());
    assert!(
        matches!(r, Ok(true)),
        "expected Err, got panic or acceptance"
    );
}
#[test]
fn restart_must_bind_original_domain() {
    let raw = example(
        vec![vec![1], vec![2, 3], vec![1], vec![]],
        vec![1., 1., 57., 1.],
        Some((3, 100.)),
    );
    let g = Graph::from_expost(&raw).unwrap();
    let q = query(3);
    let low = budget(1);
    let row = g.solve_batch(&[q], SimpleCell, low).unwrap().remove(0);
    println!("interrupted={:?}", row.status);
    assert!(row.status.is_unresolved());
    let mut token = TripRestart::capture(&g, "case".into(), q, low, row).unwrap();
    let original = token.restart(&g, "case", budget(50000)).unwrap();
    assert_eq!(original.upper_s, 103.);
    token.interrupted.domain = Walk;
    let r = token.restart(&g, "case", budget(50000));
    println!(
        "unchanged={}; after change={:?}",
        original.upper_s,
        r.as_ref().map(|x| (x.status, x.lower_s, x.upper_s))
    );
    assert!(
        r.is_err(),
        "caller changed SimpleCell into Walk without invalidating input"
    );
}
#[test]
fn overflow_must_not_hide_a_finite_better_path() {
    // All scalar inputs finite, but crossing cell 1 in bin 0 overflows.
    let dir = std::env::temp_dir().join(format!("q14-overflow-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let m = json!({"static":{"link_ids":["a","b","c","d","e"],"allowed_turns":[["a","b"],["a","c"],["a","d"],["b","e"],["c","b"],["d","e"]],"classes":[[1.0]],"groups":[[1.,1.],[1e308,1.],[59.,1.],[1.5e308,1.],[1.,1.]],"windows":[]}});
    fs::write(dir.join("m"), m.to_string()).unwrap();
    fs::write(dir.join("d"), json!({"entries":[[0,1,1e308]]}).to_string()).unwrap();
    let loaded = ExPostGraph::load(&dir.join("m"), &dir.join("d"));
    fs::remove_dir_all(dir).unwrap();
    let Ok(raw) = loaded else {
        println!("overflow input rejected by loader");
        return;
    };
    println!("finite graph loaded");
    assert_eq!(raw.car_free, vec![1., 1e308, 59., 1.5e308, 1.]);
    let Ok(g) = Graph::from_expost(&raw) else {
        println!("graph rejected by compiler");
        return;
    };
    let valid = g.replay_path(&[0, 2, 1, 4], 0, 4, 0., SimpleCell).unwrap();
    assert_eq!(valid, 1e308);
    if let Ok(mut rows) = g.solve_batch(&[query(4)], SimpleCell, budget(50000)) {
        let r = rows.remove(0);
        println!(
            "legal={valid:e} status={:?} lower={:e} upper={:e} via {:?}",
            r.status, r.lower_s, r.upper_s, r.incumbent_path
        );
        assert!(r.lower_s <= valid && (!r.status.is_exact() || r.upper_s == valid));
    }
}

fn audit(change: &str) -> bool {
    let mut sp = json!({"link_count":1,"frames":[],"unobserved_digest_times_s":[]});
    let mut day = json!({"series_per_minute":[],"state_digests":[],"transit_row_parent_links":[0],"transit_row_orig_cells":1});
    for i in 1..=96 {
        let t = i as f64 * 900.;
        let sha = format!("{i:064x}");
        sp["frames"].as_array_mut().unwrap().push(json!({"time_s":t,"state_sha256":sha,"total_atoms":2,"total_pending":0,"nonempty_links":1,"max_atoms":2,"encoding":"dense","rows":[[2,0,2,0,6.0]]}));
        day["series_per_minute"]
            .as_array_mut()
            .unwrap()
            .push(json!([t, 2, 0]));
        day["state_digests"].as_array_mut().unwrap().push(json!({"time_s":t,"sha256":sha,"cells":{"mass":[1,1],"pending":[0,0],"entered":[1,1],"exited":[0,0],"speed":[7.0,5.0]}}));
    }
    match change {
        "missing" => {
            day["state_digests"][95]
                .as_object_mut()
                .unwrap()
                .remove("sha256");
            sp["frames"][95]["state_sha256"] = json!("f".repeat(64));
        }
        "summary" => {
            sp["frames"][95]["nonempty_links"] = json!(888);
            sp["frames"][95]["max_atoms"] = json!(888);
        }
        "wrong" => sp["frames"][95]["state_sha256"] = json!("f".repeat(64)),
        "ok" => (),
        _ => unreachable!(),
    }
    let dir = std::env::temp_dir().join(format!("q14-review-{}-{change}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("sp"), sp.to_string()).unwrap();
    fs::write(dir.join("day"), day.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_metroflow-q10-product-integration"))
        .current_dir(&dir)
        .args(["--audit-frames", "sp", "day", "folded"])
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    println!(
        "case={change} {} {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    out.status.success()
}
#[test]
fn frame_positive_and_negative_control() {
    assert!(audit("ok"));
    assert!(!audit("wrong"));
}
#[test]
fn frame_sha_must_exist() {
    assert!(!audit("missing"));
}
#[test]
fn frame_display_totals_must_agree() {
    assert!(!audit("summary"));
}
