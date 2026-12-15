use metroflow_control::{file_sha, read_json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

const EXPECTED_PLAN_1_4_SHA: &str =
    "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c";

#[test]
fn q09_production_dag_is_acyclic_covers_all_9_blockers_and_pins_plan_1_4() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dag = read_json(&root.join("results/q09_production_release_20261213/production_dag.json"))
        .expect("read production_dag.json");
    assert_eq!(dag["schema"], "metroflow_q09_production_dag_v1");
    assert_eq!(dag["version"], "1.5.0");
    assert_eq!(dag["metacognitive_flag"], "Q09_METHOD_PILOT=PASS");
    assert_eq!(dag["meta_recursion_blocked"], true);

    let snap_path = dag["prior_plan_snapshot"]["path"].as_str().unwrap();
    let snap_sha = dag["prior_plan_snapshot"]["sha256"].as_str().unwrap();
    assert_eq!(snap_sha, EXPECTED_PLAN_1_4_SHA);
    assert_eq!(file_sha(&root.join(snap_path)).unwrap(), EXPECTED_PLAN_1_4_SHA);

    let targets: BTreeSet<&str> = dag["blockers_targeted"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(targets.len(), 9);

    let nodes = dag["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 10);

    let mut idx = BTreeMap::new();
    for (i, n) in nodes.iter().enumerate() {
        let id = n["id"].as_str().unwrap();
        assert!(idx.insert(id, i).is_none(), "duplicate node {id}");
    }

    let mut edges = vec![vec![]; nodes.len()];
    let mut indeg = vec![0usize; nodes.len()];
    let mut covered = BTreeSet::new();
    for (i, n) in nodes.iter().enumerate() {
        for d in n["depends_on"].as_array().unwrap() {
            let j = *idx.get(d.as_str().unwrap()).expect("known dependency");
            edges[j].push(i);
            indeg[i] += 1;
        }
        for b in n["resolves_blockers"].as_array().unwrap() {
            let bid = b.as_str().unwrap();
            assert!(targets.contains(bid), "unknown blocker {bid}");
            assert!(covered.insert(bid), "duplicate blocker owner {bid}");
        }
    }
    assert_eq!(covered, targets, "every B01..B09 blocker must be owned once");

    let mut q: VecDeque<usize> = (0..nodes.len()).filter(|&i| indeg[i] == 0).collect();
    let mut order = Vec::new();
    while let Some(u) = q.pop_front() {
        order.push(nodes[u]["id"].as_str().unwrap());
        for &v in &edges[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    assert_eq!(order.len(), nodes.len(), "DAG must be acyclic");
    assert_eq!(order[0], "N01_PLAN_DAG");
    assert_eq!(*order.last().unwrap(), "N10_ADVERSARIAL_RELEASE_GATE");
}
