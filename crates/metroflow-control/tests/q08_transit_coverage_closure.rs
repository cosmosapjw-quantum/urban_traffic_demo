use metroflow_control::qim_converge;
use serde_json::json;
use std::fs;

#[test]
fn diagnose_rounds_walk_time_after_accumulating_the_entire_path() {
    let dir = std::env::temp_dir().join(format!("q08-walk-rounding-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let city = dir.join("city.json");
    let mm = dir.join("mm.json");
    fs::write(&city, r#"{"roadmap":{"sections":[]}}"#).unwrap();
    // In f32, adding each 0.00002 s independently to 900 s loses both
    // edges. MmNet rounds once, after summing them, to the next f32.
    let doc = json!({"nodes":["stop","a","b","door"],
        "walk":[[3,2,1,0.00002],[2,1,1,0.00002],[1,0,1200,900.0]],
        "service":{"lines":[{"stops":[0]}]},"doors":[["block",3]],
        "rules":{"access_walk_max_s":900.0,"bridge_urban":true}});
    fs::write(&mm, serde_json::to_vec(&doc).unwrap()).unwrap();
    let r = qim_converge::command(&[
        "diagnose-mm".to_owned(),
        city.display().to_string(),
        mm.display().to_string(),
    ])
    .unwrap();
    assert_eq!(r["doors_unreachable_active"], 1);
    assert_eq!(r["unreachable_door_walk_s"]["disconnected_count"], 0);
    fs::remove_dir_all(dir).unwrap();
}
