#![cfg(feature = "native-cli")]

use _metroflow_rust::V1RoutingGraph;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture_manifest_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/native_declaration.json")
}

fn require_raw_dir() -> PathBuf {
    let raw = std::env::var("METROFLOW_Q06_RAW_DIR").unwrap_or_else(|_| {
        panic!("METROFLOW_Q06_RAW_DIR must be set when running ignored flagship corpus tests")
    });
    let path = PathBuf::from(&raw);
    assert!(
        path.is_dir(),
        "METROFLOW_Q06_RAW_DIR does not exist or is not a directory: {}",
        path.display()
    );
    path
}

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
fn qim_run_c06_ablation_and_thread_provenance_parity_on_fixture() {
    let bin = env!("CARGO_BIN_EXE_metroflow-qim-run");
    let fix = fixture_manifest_path();
    assert!(fix.is_file(), "committed fixture missing: {}", fix.display());

    let tmp = std::env::temp_dir().join(format!("q06_c06_fix_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let r1_p = tmp.join("t1.json");
    let r4_p = tmp.join("t4.json");
    let rab_p = tmp.join("ablate_c06.json");

    let run = |extra: &[&str], out: &PathBuf, envs: &[(&str, &str)]| -> Value {
        let mut cmd = Command::new(bin);
        cmd.env_remove("METROFLOW_THREADS")
            .env_remove("RAYON_NUM_THREADS")
            .env_remove("METROFLOW_QIM_ABLATE_C06")
            .env_remove("METROFLOW_QIM_ABLATE_C07")
            .env_remove("METROFLOW_QIM_ABLATE_C08");
        for &(k, v) in envs {
            cmd.env(k, v);
        }
        cmd.args(extra)
            .arg(&fix)
            .arg("120")
            .arg(out)
            .arg("60,120")
            .arg("kinematic-wave;w=5;admission=whole;holes=event;source=event;merge=fair;admit=offer");
        let output = cmd.output().expect("spawn metroflow-qim-run");
        assert!(
            output.status.success(),
            "metroflow-qim-run failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&fs::read(out).unwrap()).unwrap()
    };

    let r1 = run(&[], &r1_p, &[]);
    let r4 = run(&["--threads=4"], &r4_p, &[]);
    let rab = run(&[], &rab_p, &[("METROFLOW_QIM_ABLATE_C06", "1")]);

    assert_eq!(r1["threads"], 1);
    assert!(r1.get("ablation_flags").is_none());
    assert_eq!(r4["threads"], 4);
    assert!(r4.get("ablation_flags").is_none());
    assert_eq!(rab["threads"], 1);
    assert_eq!(rab["ablation_flags"], serde_json::json!(["C06"]));
    assert_eq!(r1["original_identity"], rab["original_identity"]);
    assert_eq!(r1["original_identity"], r4["original_identity"]);
    assert_eq!(r1["state_digests"], rab["state_digests"]);
    assert_eq!(r1["state_digests"], r4["state_digests"]);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires METROFLOW_Q06_RAW_DIR flagship corpus"]
fn parallel_k1_matches_sequential_on_flagship_manifest() {
    let raw_dir = require_raw_dir();
    let path = raw_dir.join("sim/fabric_compact_river_s11/prep_1.25/manifest.json");
    assert!(path.is_file(), "missing flagship manifest: {}", path.display());

    let m: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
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

    let seq_res: Vec<Option<Vec<String>>> = pairs
        .iter()
        .map(|(o, d)| g_seq.search_k1_seq(o, d, 2000))
        .collect();
    let par_map = g_par.solve_pairs_k1_parallel(&pairs, 2000);

    for ((o, d), seq) in pairs.iter().zip(seq_res.iter()) {
        assert_eq!(
            par_map.get(&(o.clone(), d.clone())).unwrap(),
            seq,
            "flagship mismatch for {o} -> {d}"
        );
    }

    // Also verify the production compact budgeted solver (threads=1, threads=4, tight budget abort).
    let arc_ids = g_par.arc_ids();
    let arc_idx: std::collections::HashMap<&str, u32> = arc_ids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i as u32))
        .collect();
    let arc_to_link: Vec<u32> = (0..arc_ids.len()).map(|i| i as u32).collect();
    let pair_refs: Vec<(&str, &str)> = pairs.iter().map(|(o, d)| (o.as_str(), d.as_str())).collect();
    assert!(
        g_par
            .solve_pairs_k1_compact_budgeted(&pair_refs, &arc_to_link, 2000, 64, 4)
            .is_none(),
        "tight budget must abort cleanly"
    );
    let (compact_t1, b1) = g_par
        .solve_pairs_k1_compact_budgeted(&pair_refs, &arc_to_link, 2000, 64 << 20, 1)
        .expect("compact threads=1");
    let (compact_t4, b4) = g_par
        .solve_pairs_k1_compact_budgeted(&pair_refs, &arc_to_link, 2000, 64 << 20, 4)
        .expect("compact threads=4");
    assert_eq!(compact_t1, compact_t4);
    assert_eq!(b1, b4);
    for ((o, d), seq) in pairs.iter().zip(seq_res.iter()) {
        let key = (g_par.node_rank(o).unwrap(), g_par.node_rank(d).unwrap());
        let expected: Option<Vec<u32>> = seq
            .as_ref()
            .map(|ids| ids.iter().map(|id| arc_idx[id.as_str()]).collect());
        let got: Option<Vec<u32>> = compact_t1.get(&key).unwrap().as_ref().map(|b| b.to_vec());
        assert_eq!(got, expected, "compact budgeted mismatch for {o} -> {d}");
    }
}
