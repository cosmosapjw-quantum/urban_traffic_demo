use metroflow_control::{file_sha, read_json};
use std::path::PathBuf;

#[test]
fn fixed_anchor_work_and_replay_inputs_are_pinned() {
    let d =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../results/q08_queue_research_20261212");
    for (file, sha) in [
        (
            "comparison.json",
            "ba5a411474d79e22cc2cf5de3caa4ae3b82897bfd066bae3be91820bdb703508",
        ),
        (
            "replay-inputs.tar.zst",
            "863f14a903c9f65dc5b325e5eb7101f363d641787147ffabe94cbf32b6eeb423",
        ),
    ] {
        assert_eq!(file_sha(&d.join(file)).unwrap(), sha);
    }
    let r = read_json(&d.join("comparison.json")).unwrap();
    for (grid, v, n) in [("coarse", 370148, 1174326), ("fine", 439268, 1381686)] {
        let a = &r["anchors"][grid];
        let c = &a["clock_event_audit"];
        assert_eq!(c["boundary_visits"], v);
        assert_eq!(c["preview_steps"], v);
        assert_eq!(c["zero_settlements"], 2 * v);
        assert_eq!(c["prefix_replays"], 63882);
        assert_eq!(3 * v + 63882, n);
        assert_eq!(a["receipt"]["state_sha256"].as_array().unwrap().len(), 4);
        assert_eq!(
            a["completed_by_mode"],
            serde_json::json!([57226, 448, 6210])
        );
        assert_eq!(a["locked_vehicles"], 0);
    }
}
