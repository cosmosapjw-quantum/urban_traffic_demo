//! Retest the small committed evidence independently of local run directories.
use metroflow_control::{file_sha, read_json};
use serde_json::{json, Value};
use std::path::PathBuf;

fn result(name: &str) -> Value {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../results/q08_event_cost_20261212");
    read_json(&dir.join(name)).unwrap()
}
#[test]
fn full_days_match_pinned_state_and_do_less_work() {
    let p = result("paired.json");
    let prior = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../results/q08_queue_research_20261212/comparison.json");
    let r = read_json(&prior).unwrap();
    assert_eq!(p["reference_sha256"], file_sha(&prior).unwrap());
    assert_eq!(p["refinement"], r["anchors"]["refinement"]);
    assert_eq!(p["refinement"]["passed"], true);
    for grid in ["coarse", "fine"] {
        let row = &p[grid];
        let fast = &row["fast"];
        let old = &row["baseline"];
        assert_eq!(old["receipt"], r["anchors"][grid]["receipt"]);
        assert_eq!(
            old["receipt"]["state_sha256"],
            fast["receipt"]["state_sha256"]
        );
        assert_eq!(row["physical_report_equal"], true);
        assert_eq!(row["queue_samples_equal"], 288);
        assert_eq!(row["locked_end"], 0);
        assert_eq!(row["completed_by_mode"], json!([57226, 448, 6210]));
        let t = &row["transit"];
        let count = |k: &str| t[k].as_u64().unwrap();
        assert_eq!(count("requested"), 30020);
        assert_eq!(count("requested") - count("supported"), 2440);
        assert_eq!(count("supported") - count("completed"), count("stranded"));
        assert_eq!(count("stranded"), 862);
        let n = |k: &str| fast["work"][k].as_u64().unwrap();
        let visits = n("visits");
        let replays = n("replays");
        assert_eq!(old["work"]["visits"], visits);
        assert_eq!(old["work"]["replays"], replays);
        assert_eq!(old["work"]["road_evaluations"], 3 * visits + replays);
        assert_eq!(
            n("road_evaluations") + n("skipped_settlements"),
            3 * visits + replays
        );
        assert_eq!(n("snapshots") + n("direct_steps"), visits);
        assert_eq!(fast["preview_workspace"]["snapshots"], n("snapshots"));
        assert!(n("skipped_settlements") > 0 && n("direct_steps") > 0 && n("snapshots") >= replays);
        assert!(fast["wall_s"].as_f64().unwrap() <= 7200.);
        assert!(fast["peak_rss_bytes"].as_u64().unwrap() <= 8 << 30);
    }
}
#[test]
fn same_binary_crossover_reaches_the_published_morning_checkpoint() {
    let p = result("paired.json");
    let c = result("crossover.json");
    let samples = c["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 4);
    let mut total = [0.; 2];
    for (a, fast) in samples.iter().zip([false, true, true, false]) {
        assert_eq!(a["fast"], fast);
        assert_eq!(
            a["executable_sha256"],
            p["coarse"]["fast"]["executable_sha256"]
        );
        assert_eq!(
            a["state_sha256"],
            p["coarse"]["baseline"]["receipt"]["state_sha256"][0]
        );
        total[usize::from(fast)] += a["wall_s"].as_f64().unwrap();
    }
    assert_eq!(c["ratio_of_sums"], total[0] / total[1]);
}
