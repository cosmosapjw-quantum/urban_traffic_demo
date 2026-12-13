use metroflow_control::{file_sha, read_json};
use serde_json::Value;
use std::{fs, path::PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn res_dir() -> PathBuf {
    repo_root().join("results/q08_perf_20261213")
}

#[test]
fn q08_perf_20261213_sha256sums_match_all_files_on_disk() {
    let dir = res_dir();
    let sums = fs::read_to_string(dir.join("SHA256SUMS")).expect("read SHA256SUMS");
    let mut listed = Vec::new();
    for line in sums.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let digest = parts.next().expect("digest");
        let name = parts.next().expect("name");
        assert_eq!(digest.len(), 64, "bad sha256 for {name}");
        assert_eq!(file_sha(&dir.join(name)).expect("hash"), digest, "mismatch for {name}");
        listed.push(name.to_owned());
    }
    listed.sort();
    assert_eq!(listed, vec!["replay.sh", "resume.json", "timing.csv"]);
}

#[test]
fn q08_perf_20261213_crossover_work_and_restart_invariants_hold() {
    let dir = res_dir();
    let cmp: Value = read_json(&repo_root().join("results/q08_queue_research_20261212/comparison.json"))
        .expect("comparison.json");
    let rep: Value = read_json(&dir.join("resume.json")).expect("resume.json");
    assert_eq!(rep["schema"], "metroflow_q08_perf_crossover_v1");
    assert_eq!(rep["run_budget"]["full_day_runs"], 12);
    assert_eq!(rep["run_budget"]["half_day_runs"], 4);

    let csv_sha = file_sha(&dir.join("timing.csv")).expect("timing.csv sha");
    assert_eq!(rep["timing_csv_sha256"], csv_sha);
    let csv = fs::read_to_string(dir.join("timing.csv")).expect("read timing.csv");
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows.len(), 17, "header + 12 full-day + 4 half-day rows");
    assert!(rows[0].starts_with("phase,grid,step_s,pair_index,pair_order,slot_index,arm,fast_active,"));

    let order = ["false", "true", "true", "false", "false", "true"];
    let mut full_seen = [0usize; 2];
    let mut restart_seen = 0usize;
    for line in &rows[1..] {
        let c: Vec<&str> = line.split(',').collect();
        assert_eq!(c.len(), 30, "expected 30 columns in timing.csv");
        let v: u64 = c[18].parse().unwrap();
        let r: u64 = c[19].parse().unwrap();
        let d: u64 = c[20].parse().unwrap();
        let z: u64 = c[21].parse().unwrap();
        let n: u64 = c[22].parse().unwrap();
        let snaps: u64 = c[23].parse().unwrap();
        let wall: f64 = c[10].parse().unwrap();
        let rss: u64 = c[15].parse().unwrap();
        let copied: u64 = c[17].parse().unwrap();
        assert_eq!(n, 3 * v + r - z, "N = 3V + R - Z violated");
        assert_eq!(snaps, v - d, "C = V - D violated");
        assert!(wall > 0.0 && wall <= 7200.0);
        assert!(rss > 0 && rss <= (8u64 << 30));
        assert!(copied > 0);
        assert_eq!(c[24] == "true", wall <= 600.0);
        assert_eq!(c[25] == "true", rss <= (4u64 << 30));

        if c[0] == "full_day_crossover" {
            let gidx = if c[1] == "coarse" { 0 } else { 1 };
            let slot: usize = c[5].parse().unwrap();
            assert_eq!(c[7], order[slot], "AB-BA-AB order mismatch");
            let expected_end = cmp["anchors"][c[1]]["receipt"]["state_sha256"][3]
                .as_str()
                .unwrap();
            assert_eq!(c[29], expected_end);
            full_seen[gidx] += 1;
        } else {
            assert_eq!(c[7], "true", "restart rows must run with event_fast active");
            let expected_hash = match c[0] {
                "restart_save_43200" => {
                    assert_eq!(c[8], "0.0");
                    assert_eq!(c[9], "43200.0");
                    cmp["anchors"][c[1]]["receipt"]["state_sha256"][1]
                        .as_str()
                        .unwrap()
                }
                "restart_resume_86400" => {
                    assert_eq!(c[8], "43200.0");
                    assert_eq!(c[9], "86400.0");
                    cmp["anchors"][c[1]]["receipt"]["state_sha256"][3]
                        .as_str()
                        .unwrap()
                }
                other => panic!("unexpected timing.csv phase: {other}"),
            };
            assert_eq!(c[29], expected_hash, "restart state_end_sha256 mismatch");
            restart_seen += 1;
        }
    }
    assert_eq!(full_seen, [6, 6]);
    assert_eq!(restart_seen, 4);

    let exe = rep["executable_sha256"].as_str().unwrap();
    assert_eq!(exe.len(), 64);

    for grid in ["coarse", "fine"] {
        let g = &rep["crossover_ab_ba_ab"][grid];
        assert_eq!(g["executable_sha256"], exe);
        let s = &g["summary"];
        assert_eq!(s["meets_hard_limits_7200s_8gib"], true);
        assert_eq!(s["meets_4gib_design_target_all"], true);
        let med = s["median_wall_diff_plain_minus_fast_s"].as_f64().unwrap();
        assert_eq!(s["speedup_supported_on_grid"].as_bool().unwrap(), med > 0.0);
        assert!(
            s["copied_bytes_fast"].as_u64().unwrap() < s["copied_bytes_plain"].as_u64().unwrap()
        );

        let rt = &rep["restart_43200"][grid];
        assert_eq!(rt["matches_uninterrupted_43200_and_86400_digests"], true);
        assert_eq!(rt["matches_uninterrupted_retained_science_fields"], true);
        assert_eq!(
            rt["checkpoint_43200_sha256"],
            cmp["anchors"][grid]["receipt"]["state_sha256"][1]
        );
        assert_eq!(
            rt["end_86400_sha256"],
            cmp["anchors"][grid]["receipt"]["state_sha256"][3]
        );
        for key in ["V", "R", "D", "Z", "N", "C", "copied_bytes"] {
            let row = &rt["interval_work_and_copied_bytes_additivity"][key];
            assert_eq!(row["exact_match"], true);
            assert_eq!(
                row["interval_0_43200"].as_u64().unwrap()
                    + row["interval_43200_86400"].as_u64().unwrap(),
                row["uninterrupted_0_86400"].as_u64().unwrap()
            );
        }
    }
}

#[test]
fn q08_perf_20261213_artifacts_and_doc_contain_no_home_paths() {
    let dir = res_dir();
    for entry in fs::read_dir(&dir).expect("read results dir") {
        let path = entry.expect("entry").path();
        let text = fs::read_to_string(&path).expect("read artifact");
        assert!(!text.contains("/home/"), "leaked /home/ in {}", path.display());
    }
    let doc = fs::read_to_string(repo_root().join("docs/research/Q08_PERF_CROSSOVER_KO.md"))
        .expect("read doc");
    assert!(!doc.contains("/home/"), "leaked /home/ in Q08_PERF_CROSSOVER_KO.md");
}
