use metroflow_control::q10_theory::ExPostGraph;
use std::fs;
#[test]
fn invalid_raw_delays_and_turns_must_not_be_silently_dropped() {
    let dir = std::env::temp_dir().join(format!("q13-input-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let m = dir.join("manifest");
    let t = dir.join("traj");
    let manifest = r#"{"static":{"link_ids":["x"],"allowed_turns":[],"groups":[[1,1]],"classes":[[1]],"windows":[]}}"#;
    fs::write(&m, manifest).unwrap();
    for invalid in [
        "[[0,0,-1]]",
        "[[0,0,null]]",
        "[[0.5,0,4]]",
        "[[1440,0,1]]",
        "[[0,1,2]]",
        "[[0,0,1],[0,0,2]]",
        "null",
    ] {
        fs::write(&t, format!("{{\"entries\":{invalid}}}")).unwrap();
        assert!(ExPostGraph::load(&m, &t).is_err(), "accepted {invalid}");
    }
    fs::write(&t, r#"{"entries":[[0,0,0],[1439,0,1]]}"#).unwrap();
    assert_eq!(ExPostGraph::load(&m, &t).unwrap().delay_at(0, 86400.), 1.);
    fs::write(&m, manifest.replacen("[]", r#"[["x","y"]]"#, 1)).unwrap();
    assert!(ExPostGraph::load(&m, &t).is_err());
    for group in ["[1e308,1e-300]", "[1e-300,1e300]"] {
        let invalid = manifest.replace("[1,1]", group).replace("[[1]]", "[[1e300]]");
        fs::write(&m, invalid).unwrap();
        assert!(ExPostGraph::load(&m, &t).is_err(), "accepted {group}");
    }
    fs::remove_dir_all(dir).unwrap();
}
