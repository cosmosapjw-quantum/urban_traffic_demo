#![cfg(feature = "native-cli")]

use _metroflow_rust::V1RoutingGraph;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[test]
fn parallel_k1_exact_parity_on_tied_grid_graph() {
    // 10x10 bidirectional grid with uniform costs (maximum tie-breaking pressure)
    let side = 10usize;
    let mut arcs = Vec::new();
    let mut costs = Vec::new();
    let mut eid = 0usize;
    for y in 0..side {
        for x in 0..side {
            let u = format!("n_{y}_{x}");
            for (nx, ny) in [
                (x + 1, y),
                (x, y + 1),
                (x.wrapping_sub(1), y),
                (x, y.wrapping_sub(1)),
            ] {
                if nx < side && ny < side {
                    let v = format!("n_{ny}_{nx}");
                    arcs.push((format!("e{eid:04}"), u.clone(), v));
                    costs.push(1.0);
                    eid += 1;
                }
            }
        }
    }
    let mut g_seq = V1RoutingGraph::from_arcs(arcs.clone(), costs.clone(), None, 8).unwrap();
    let g_par = V1RoutingGraph::from_arcs(arcs, costs, None, 8).unwrap();

    let mut pairs = Vec::new();
    for i in 0..20usize {
        for j in 0..20usize {
            let o = format!("n_{}_{}", (i * 3) % side, (i * 7) % side);
            let d = format!("n_{}_{}", (j * 5) % side, (j * 2 + 1) % side);
            if o != d {
                pairs.push((o, d));
            }
        }
    }
    // Include unreachable / unknown endpoints
    pairs.push(("absent".to_owned(), "n_0_0".to_owned()));
    pairs.push(("n_0_0".to_owned(), "absent".to_owned()));

    for budget in [2000usize, 18usize] {
        let par_map = g_par.solve_pairs_k1_parallel(&pairs, budget);
        for (o, d) in &pairs {
            let seq = g_seq.search_k1_seq(o, d, budget);
            let par = par_map
                .get(&(o.clone(), d.clone()))
                .expect("pair present in parallel map")
                .clone();
            assert_eq!(
                par, seq,
                "mismatch for ({o} -> {d}) at budget={budget}: par={par:?} seq={seq:?}"
            );
        }
    }
}

#[test]
fn parallel_k1_matches_sequential_on_flagship_manifest_if_present() {
    let path = Path::new("/home/cosmosapjw/metroflow_city_morphology_raw_20261207/sim/fabric_compact_river_s11/prep_1.25/manifest.json");
    if !path.exists() {
        return;
    }
    let m: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let st = &m["static"];
    let arcs: Vec<(String, String, String)> = serde_json::from_value(st["route_arcs"].clone()).unwrap();
    let raw_costs: Vec<(String, f64)> = serde_json::from_value(st["route_costs"].clone()).unwrap();
    let turns: Vec<(String, String)> = serde_json::from_value(st["allowed_turns"].clone()).unwrap();
    let cmap: std::collections::HashMap<String, f64> = raw_costs.into_iter().collect();
    let costs: Vec<f64> = arcs.iter().map(|a| cmap[&a.0]).collect();

    let mut nodes: Vec<String> = arcs.iter().map(|a| a.1.clone()).collect();
    nodes.sort();
    nodes.dedup();
    let stride = (nodes.len() / 25).max(1);
    let sample: Vec<String> = nodes.iter().step_by(stride).take(25).cloned().collect();
    let mut pairs = Vec::new();
    for o in &sample {
        for d in &sample {
            if o != d {
                pairs.push((o.clone(), d.clone()));
            }
        }
    }

    let mut g_seq = V1RoutingGraph::from_arcs(arcs.clone(), costs.clone(), Some(turns.clone()), 8).unwrap();
    let g_par = V1RoutingGraph::from_arcs(arcs, costs, Some(turns), 8).unwrap();

    let t0 = Instant::now();
    let mut seq_res = Vec::with_capacity(pairs.len());
    for (o, d) in &pairs {
        seq_res.push(g_seq.search_k1_seq(o, d, 2000));
    }
    let seq_s = t0.elapsed().as_secs_f64();

    let t1 = Instant::now();
    let par_map = g_par.solve_pairs_k1_parallel(&pairs, 2000);
    let par_s = t1.elapsed().as_secs_f64();

    for ((o, d), seq) in pairs.iter().zip(seq_res.iter()) {
        assert_eq!(par_map.get(&(o.clone(), d.clone())).unwrap(), seq, "flagship mismatch for {o} -> {d}");
    }
    eprintln!(
        "C06 flagship manifest ({} pairs across {} dests): seq={seq_s:.3}s par={par_s:.3}s speedup={:.2}x",
        pairs.len(),
        sample.len(),
        seq_s / par_s.max(1e-9)
    );
}
