//! Permanent Q16 C02 regression suite (`A02`): versioned `metroflow.trip_restart.v3`
//! wire format with tagged `WireBound` (no JSON `null`), cross-process file restart at
//! `1e308 s`, ambiguous legacy `null` rejection, and state-contradiction rejection.
use metroflow_control::q10_tdsp::{
    CertifiedTdspGraph, SolveBudget, SolveStatus, TdspScratch, TripRestart, WireBound,
};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain, N_BINS};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::process::Command;

fn brute_force_simple_paths(
    g: &CertifiedTdspGraph,
    start: usize,
    target: usize,
    t0: f64,
) -> (Vec<(Vec<usize>, f64)>, Vec<(Vec<usize>, String)>) {
    let succ: Vec<Vec<usize>> = (0..5)
        .map(|u| match u {
            0 => vec![1, 2],
            1 => vec![3],
            2 => vec![1],
            3 => vec![4],
            _ => vec![],
        })
        .collect();
    let mut finite = Vec::new();
    let mut errs = Vec::new();
    let mut stack = vec![vec![start]];
    while let Some(path) = stack.pop() {
        let u = *path.last().unwrap();
        if u == target {
            match g.replay_path(&path, start, target, t0, PathDomain::SimpleCell) {
                Ok(cost) => finite.push((path, cost)),
                Err(e) => errs.push((path, e)),
            }
            continue;
        }
        for &v in &succ[u] {
            if !path.contains(&v) {
                let mut next = path.clone();
                next.push(v);
                stack.push(next);
            }
        }
    }
    finite.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    errs.sort_by(|a, b| a.0.cmp(&b.0));
    (finite, errs)
}

fn legacy_v2_seal(
    input_digest: &str,
    graph_digest: &str,
    b: SolveBudget,
    trip_id: usize,
    domain: u8,
    status: u8,
    start: usize,
    target: usize,
    offer_bits: u64,
) -> String {
    let mut h = Sha256::new();
    h.update(b"metroflow.trip_restart.v2\0");
    h.update((input_digest.len() as u64).to_le_bytes());
    h.update(input_digest.as_bytes());
    h.update((graph_digest.len() as u64).to_le_bytes());
    h.update(graph_digest.as_bytes());
    h.update((b.max_expansions as u64).to_le_bytes());
    h.update((b.max_frontier as u64).to_le_bytes());
    h.update(b.max_time_ms.to_le_bytes());
    h.update((trip_id as u64).to_le_bytes());
    h.update([domain]);
    h.update([status]);
    h.update((start as u64).to_le_bytes());
    h.update((target as u64).to_le_bytes());
    h.update(offer_bits.to_le_bytes());
    format!("{:x}", h.finalize())
}

fn unbounded_fixture() -> (CertifiedTdspGraph, metroflow_control::q10_tdsp::TripQuery) {
    let mut bins = vec![HashMap::new(); N_BINS];
    bins[0].insert(3, 1e308);
    let raw = ExPostGraph {
        n_cells: 5,
        succ: vec![vec![1, 2], vec![3], vec![1], vec![4], vec![]],
        car_free: vec![1.0, 1.0, 58.0, 1e308, 1.0],
        v_car: 1.0,
        windows: vec![vec![]; 5],
        bin_delays: bins,
        n_turns: 5,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let g = CertifiedTdspGraph::from_expost(&raw).unwrap();
    let q = metroflow_control::q10_tdsp::TripQuery {
        trip_id: 0,
        start: 0,
        target: 4,
        t0: 0.0,
    };
    (g, q)
}

#[test]
fn unbounded_v3_roundtrip_ram_and_disk_match_exact_1e308() {
    let (g, q) = unbounded_fixture();
    let b_full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };

    // Child-process branch: deserialize the serialized v3 file in a brand-new OS process.
    if let Ok(tok_path) = std::env::var("Q16_C02_CHILD_TOKEN_PATH") {
        let bytes = fs::read(&tok_path).unwrap();
        let loaded: TripRestart = serde_json::from_slice(&bytes).unwrap();
        let child = loaded.restart(&g, "case", b_full).unwrap();
        assert_eq!(child.status, SolveStatus::Exact);
        assert_eq!(child.upper_s.to_bits(), 1e308_f64.to_bits());
        assert_eq!(child.incumbent_path, vec![0, 2, 1, 3, 4]);
        println!(
            "C02_CHILD pid={} status={:?} upper_bits={} path={:?}",
            std::process::id(),
            child.status,
            child.upper_s.to_bits(),
            child.incumbent_path
        );
        return;
    }

    let b0 = SolveBudget { max_expansions: 0, max_frontier: 50_000, max_time_ms: 0 };
    let mut sc = TdspScratch::new(5);
    let row = g.solve_trip(q, PathDomain::SimpleCell, &[], b0, &mut sc).unwrap();
    let tok = TripRestart::capture(&g, "case".into(), q, b0, row).unwrap();

    let js = serde_json::to_string(&tok).unwrap();
    assert!(!js.contains(":null"), "v3 wire emitted null: {js}");
    let v: Value = serde_json::from_str(&js).unwrap();
    assert_eq!(v["schema"], "metroflow.trip_restart.v3");
    assert_eq!(v["interrupted"]["upper"]["kind"], "unbounded_upper");
    assert!(v["interrupted"].get("replay_cost").is_none());

    let (enum_paths, enum_errs) = brute_force_simple_paths(&g, 0, 4, 0.0);
    assert_eq!(enum_paths.len(), 1);
    assert_eq!(enum_paths[0], (vec![0, 2, 1, 3, 4], 1e308));
    assert_eq!(enum_errs.len(), 1);
    assert_eq!(enum_errs[0].0, vec![0, 1, 3, 4]);
    println!("C02_PATHS finite={:?} overflow={:?}", enum_paths, enum_errs);

    let p = std::env::temp_dir().join(format!("q16-c02-restart-{}.json", std::process::id()));
    fs::write(&p, &js).unwrap();
    let ram = tok.restart(&g, "case", b_full).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg("unbounded_v3_roundtrip_ram_and_disk_match_exact_1e308")
        .arg("--nocapture")
        .env("Q16_C02_CHILD_TOKEN_PATH", &p)
        .output()
        .unwrap();
    let _ = fs::remove_file(&p);
    assert!(
        out.status.success(),
        "child restart failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let child_stdout = String::from_utf8_lossy(&out.stdout);
    assert!(child_stdout.contains(&format!("upper_bits={}", ram.upper_s.to_bits())));
    assert_eq!(ram.status, SolveStatus::Exact);
    assert_eq!(ram.upper_s, 1e308);
    assert_eq!(ram.incumbent_path, enum_paths[0].0);
}

#[test]
fn finite_legacy_v2_compatibility_and_rejections() {
    let (g, q) = unbounded_fixture();
    let b0 = SolveBudget { max_expansions: 0, max_frontier: 50_000, max_time_ms: 0 };
    let b_full = SolveBudget { max_expansions: 50_000, max_frontier: 50_000, max_time_ms: 0 };
    let mut sc = TdspScratch::new(5);
    let row = g.solve_trip(q, PathDomain::SimpleCell, &[], b0, &mut sc).unwrap();
    let tok = TripRestart::capture(&g, "case".into(), q, b0, row).unwrap();
    let js = serde_json::to_string(&tok).unwrap();

    // Valid finite legacy v2 token deserializes, restarts, and upgrades to v3 on serialize.
    let mut bins = vec![HashMap::new(); N_BINS];
    bins[0].insert(1, 2.0);
    let raw_fin = ExPostGraph {
        n_cells: 3,
        succ: vec![vec![1], vec![2], vec![]],
        car_free: vec![1.0, 2.0, 3.0],
        v_car: 1.0,
        windows: vec![vec![]; 3],
        bin_delays: bins,
        n_turns: 2,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let g_fin = CertifiedTdspGraph::from_expost(&raw_fin).unwrap();
    let seal_v2 = legacy_v2_seal("fin", g_fin.graph_digest(), b0, 7, 0, 2, 0, 2, 0.0_f64.to_bits());
    let v2_fin = json!({
        "input_digest": "fin",
        "graph_digest": g_fin.graph_digest(),
        "previous_budget": b0,
        "interrupted": {
            "trip_id": 7, "domain": "SimpleCell", "status": "UnresolvedExpansionLimit",
            "lower_s": 1.0, "upper_s": 8.0, "env_lower_s": 1.0, "frontier_min_s": 1.0,
            "incumbent_path": [0, 1, 2], "replay_cost_s": 8.0, "expansions": 0, "used_fifo_fast_path": false
        },
        "start": 0, "target": 2, "offer_bits": 0, "query_seal": seal_v2
    });
    let tok_v2: TripRestart = serde_json::from_value(v2_fin).unwrap();
    let upgraded: Value = serde_json::from_str(&serde_json::to_string(&tok_v2).unwrap()).unwrap();
    assert_eq!(upgraded["schema"], "metroflow.trip_restart.v3");
    assert_eq!(upgraded["interrupted"]["upper"]["kind"], "finite");
    let fin_res = tok_v2.restart(&g_fin, "fin", b_full).unwrap();
    assert_eq!(fin_res.status, SolveStatus::Exact);
    assert_eq!(fin_res.upper_s, 8.0);

    // Truncated JSON rejected.
    assert!(serde_json::from_str::<TripRestart>(&js[..js.len() / 2]).is_err());

    // Ambiguous legacy v2 null rejected.
    let v2_null = json!({
        "input_digest": "case",
        "graph_digest": tok.graph_digest(),
        "previous_budget": b0,
        "interrupted": {
            "trip_id": 0, "domain": "SimpleCell", "status": "UnresolvedExpansionLimit",
            "lower_s": 1.0, "upper_s": null, "env_lower_s": 1.0, "frontier_min_s": 1.0,
            "incumbent_path": [], "replay_cost_s": null, "expansions": 0, "used_fifo_fast_path": false
        },
        "start": 0, "target": 4, "offer_bits": 0, "query_seal": "0".repeat(64)
    });
    assert!(serde_json::from_value::<TripRestart>(v2_null).is_err());

    // Explicit v3 replay_cost: null rejected.
    let mut v3_null: Value = serde_json::from_str(&js).unwrap();
    v3_null["interrupted"]["replay_cost"] = Value::Null;
    assert!(serde_json::from_value::<TripRestart>(v3_null).is_err());

    // Contradictory v3: empty path with finite upper.
    let mut v3_bad: Value = serde_json::from_str(&js).unwrap();
    v3_bad["interrupted"]["upper"] = json!({"kind": "finite", "bits": 1.0_f64.to_bits()});
    assert!(serde_json::from_value::<TripRestart>(v3_bad).is_err());

    // Contradictory v3: non-empty path with unbounded upper.
    let mut v3_bad2: Value = serde_json::from_str(&js).unwrap();
    v3_bad2["interrupted"]["incumbent_path"] = json!([0, 3, 4]);
    assert!(serde_json::from_value::<TripRestart>(v3_bad2).is_err());

    // Non-canonical finite bits (-0.0) and non-value WireBound variants rejected.
    assert!(WireBound::Finite { bits: (-0.0_f64).to_bits() }.to_f64_nonneg("x").is_err());
    assert!(WireBound::Unreachable.to_f64_nonneg("x").is_err());
    assert!(WireBound::ArithFailure.to_f64_nonneg("x").is_err());

    // Input/domain/graph tamper rejected.
    let mut mut_dom = tok.clone();
    mut_dom.interrupted.domain = PathDomain::Walk;
    assert!(mut_dom.restart(&g, "case", SolveBudget::default()).is_err());
    assert!(tok.restart(&g, "other", SolveBudget::default()).is_err());

    // Unknown schema rejected.
    let mut v_bad_sch: Value = serde_json::from_str(&js).unwrap();
    v_bad_sch["schema"] = json!("metroflow.trip_restart.v99");
    assert!(serde_json::from_value::<TripRestart>(v_bad_sch).is_err());
}
