#![cfg(feature = "native-cli")]

use _metroflow_rust::q08_proof_audit::{
    run_all_property_suites, CLUSTER_COUNT, TOTAL_TRIALS, TRIALS_PER_CLUSTER,
};

#[test]
fn q08_eleven_cluster_property_suite_and_shrunk_counterexamples() {
    let (res, ce) = run_all_property_suites();
    assert_eq!(res["cluster_count"], CLUSTER_COUNT);
    assert_eq!(res["trials_per_cluster"], TRIALS_PER_CLUSTER);
    assert_eq!(res["total_trials"], TOTAL_TRIALS);
    assert_eq!(res["total_failures"], 0, "property failures: {res}");
    assert_eq!(res["all_property_clusters_passed"], true);
    assert_eq!(res["mechanized_formal_theorems_verified"], 0);
    assert_eq!(res["mechanized_formal_theorems_required"], 5);
    for c in res["clusters"].as_array().unwrap() {
        assert_eq!(c["passed"], true, "cluster failed: {c}");
        assert_eq!(c["trials"], TRIALS_PER_CLUSTER);
    }
    let list = ce["counterexamples"].as_array().unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0]["properly_rejected_by_kernel"], true);
    assert_eq!(list[1]["properly_guarded_by_kernel"], true);
    assert_eq!(list[2]["separates_real_vs_binary64"], true);
    assert_eq!(list[3]["naive_le_deadline"], false);
    assert_eq!(list[4]["exited_box"], true);
}
