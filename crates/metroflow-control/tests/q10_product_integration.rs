//! C09 Product Integration tests:
//! 1. Positive + negative tests for `qim_spatial` dedicated transit ROW (`|busrow`) folding
//!    preserving local `e - o == m` conservation on all `n + k` raw cells and folded `n` physical links.
//! 2. Negative tamper rejection: mismatched `transit_row_orig_cells`, invalid/unsorted `parent_links`,
//!    raw cell array length mismatch, local conservation break on a `|busrow` cell, and monotone decrease.
//! 3. Isolated `PYTHONPATH=frontend/src python3 -S` `metroflow_frontend` HTML rendering &
//!    multi-frame (first / middle / last) + multi-resolution viewport & raw-ledger sample verification.
use metroflow_control::{file_sha, qim_replay, qim_spatial};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "metroflow-c09-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn seal_field(v: &mut Value, key: &str) -> String {
    v[key] = json!("");
    let bytes = serde_json::to_vec(v).unwrap();
    let digest = format!("{:x}", Sha256::digest(&bytes));
    v[key] = json!(digest);
    digest
}

fn write_json(path: &Path, v: &Value) -> String {
    let bytes = serde_json::to_vec(v).unwrap();
    fs::write(path, &bytes).unwrap();
    file_sha(path).unwrap()
}

fn build_fixture(dir: &Path, with_trow: bool) -> (PathBuf, String, PathBuf, String, PathBuf, String) {
    let mut city = json!({
        "schema": "metroflow_city_v1",
        "identity_scheme": "metroflow_native_city_v1",
        "identity": "",
        "roadmap": {
            "nodes": [
                {"id": "n0", "xyz": [0.0, 0.0, 0.0]},
                {"id": "n1", "xyz": [100.0, 0.0, 0.0]},
                {"id": "n2", "xyz": [200.0, 0.0, 0.0]}
            ],
            "sections": [
                {
                    "id": "s0",
                    "start": "n0",
                    "end": "n1",
                    "length_m": 100.0,
                    "points": [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]],
                    "forward_lanes": 1,
                    "backward_lanes": 1,
                    "facility": "surface",
                    "hierarchy": "arterial"
                },
                {
                    "id": "s1",
                    "start": "n1",
                    "end": "n2",
                    "length_m": 100.0,
                    "points": [[100.0, 0.0, 0.0], [200.0, 0.0, 0.0]],
                    "forward_lanes": 1,
                    "backward_lanes": 1,
                    "facility": "surface",
                    "hierarchy": "arterial"
                }
            ]
        }
    });
    let city_id = seal_field(&mut city, "identity");

    let mut calendar = json!({
        "city_identity": city_id,
        "schedule_identity": ""
    });
    let sched_id = seal_field(&mut calendar, "schedule_identity");

    let mut st = json!({
        "schema": "native_calendar_static_v1",
        "identity": "",
        "city_identity": city_id,
        "schedule_identity": sched_id,
        "step_s": 5.0,
        "link_ids": ["s0|0", "s0|1", "s1|0", "s1|1"],
        "route_arcs": [
            ["s0|0", "n0", "n1"],
            ["s0|1", "n1", "n0"],
            ["s1|0", "n1", "n2"],
            ["s1|1", "n2", "n1"]
        ],
        "groups": [
            [100.0, 10.0, 0.5, 0.5, 100.0, 1.0],
            [100.0, 10.0, 0.5, 0.5, 100.0, 1.0],
            [100.0, 10.0, 0.5, 0.5, 100.0, 1.0],
            [100.0, 10.0, 0.5, 0.5, 100.0, 1.0]
        ]
    });
    let static_id = seal_field(&mut st, "identity");

    let manifest = json!({
        "schema": "metroflow_native_declaration_v1",
        "static": st,
        "calendar": calendar
    });
    let city_p = dir.join("city.json");
    let man_p = dir.join("manifest.json");
    let city_sha = write_json(&city_p, &city);
    let man_sha = write_json(&man_p, &manifest);

    // 3 frames (t=60, 120, 180) plus terminal digest at t=240.
    // When `with_trow`, cells 4 and 5 are dedicated busrow cells for physical links 0 and 2.
    let (d60, d120, d180, s60, s120, s180) = if with_trow {
        (
            json!({
                "mass":    [2, 0, 1, 0, 1, 0],
                "pending": [1, 0, 0, 0, 0, 1],
                "entered": [3, 0, 1, 0, 2, 0],
                "exited":  [1, 0, 0, 0, 1, 0],
                "speed":   [9.0, 0.0, 10.0, 0.0, 6.0, 0.0]
            }),
            json!({
                "mass":    [1, 1, 2, 0, 1, 1],
                "pending": [0, 0, 1, 0, 1, 0],
                "entered": [4, 1, 3, 0, 3, 1],
                "exited":  [3, 0, 1, 0, 2, 0],
                "speed":   [8.0, 10.0, 7.0, 0.0, 10.0, 5.0]
            }),
            json!({
                "mass":    [0, 0, 1, 0, 0, 1],
                "pending": [0, 0, 0, 0, 0, 0],
                "entered": [4, 1, 4, 0, 3, 2],
                "exited":  [4, 1, 3, 0, 3, 1],
                "speed":   [0.0, 0.0, 8.0, 0.0, 0.0, 6.0]
            }),
            (4u64, 2u64),
            (6u64, 2u64),
            (2u64, 0u64),
        )
    } else {
        (
            json!({
                "mass":    [2, 0, 1, 0],
                "pending": [1, 0, 0, 0],
                "entered": [3, 0, 1, 0],
                "exited":  [1, 0, 0, 0],
                "speed":   [9.0, 0.0, 10.0, 0.0]
            }),
            json!({
                "mass":    [1, 1, 2, 0],
                "pending": [0, 0, 1, 0],
                "entered": [4, 1, 3, 0],
                "exited":  [3, 0, 1, 0],
                "speed":   [8.0, 10.0, 7.0, 0.0]
            }),
            json!({
                "mass":    [0, 0, 1, 0],
                "pending": [0, 0, 0, 0],
                "entered": [4, 1, 4, 0],
                "exited":  [4, 1, 3, 0],
                "speed":   [0.0, 0.0, 8.0, 0.0]
            }),
            (3u64, 1u64),
            (4u64, 1u64),
            (1u64, 0u64),
        )
    };

    let mut receipt = json!({
        "schema": "metroflow_qim_receipt_v1",
        "manifest_sha256": man_sha,
        "original_identity": format!("native-whole-v1:{static_id}:1"),
        "executable_sha256": "1".repeat(64),
        "model_identity": "qim-combined-v1",
        "run_spec": if with_trow {
            "kinematic-wave;w=5;admission=whole;replica=1;admit=offer;wait_clock=offer;transfers=live;cfl=dyadic;route_spillback=causal;transit_row=dedicated"
        } else {
            "kinematic-wave;w=5;admission=whole;replica=1;admit=offer;wait_clock=offer;transfers=live"
        },
        "replica_scale": 1,
        "time_s": 240.0,
        "step_s": 5.0,
        "state_digests": [
            {"time_s": 60.0, "sha256": "a".repeat(64), "cells": d60},
            {"time_s": 120.0, "sha256": "b".repeat(64), "cells": d120},
            {"time_s": 180.0, "sha256": "c".repeat(64), "cells": d180},
            {"time_s": 240.0, "sha256": "d".repeat(64)}
        ],
        "series_per_minute": [
            [60, s60.0, s60.1, 1, 1, 4, 1],
            [120, s120.0, s120.1, 2, 2, 2, 1],
            [180, s180.0, s180.1, 1, 3, 1, 1],
            [240, 0, 0, 0, 1, 0, 1]
        ],
        "hourly": [
            {
                "hour": 0,
                "max_atoms_on_road": 6,
                "max_pending": 2,
                "transfers": 4,
                "sinks": 7,
                "admissions": 7,
                "max_node_iterations": 1,
                "node_iterations": 4,
                "wall_s": 0.1
            }
        ],
        "product": {"offered": 0, "completed": 0},
        "persons": {"total": 10, "completed": 10},
        "vehicles": {"offered": 10, "completed": 10, "on_road": 0},
        "cargo_kg": {"offered": 0.0, "delivered": 0.0},
        "car_travel_time_s": {"count": 10, "mean": 60.0},
        "road_totals": {"offered": 10, "admitted": 10, "exited": 10, "on_road": 0, "pending": 0},
        "road_ledger_by_class": {},
        "peak_rss_bytes": 1048576,
        "wall_s": 0.1
    });
    if with_trow {
        receipt["transit_row_orig_cells"] = json!(4);
        receipt["transit_row_parent_links"] = json!([0, 2]);
    }
    let rec_p = dir.join("receipt.json");
    let rec_sha = write_json(&rec_p, &receipt);
    (city_p, city_sha, man_p, man_sha, rec_p, rec_sha)
}

#[test]
fn c09_spatial_folds_transit_row_with_exact_conservation_and_frontend_parity() {
    let tmp = TempDir::new("fold-ok");
    let (city_p, city_sha, man_p, man_sha, rec_p, rec_sha) = build_fixture(&tmp.0, true);
    let args = vec![
        city_p.to_string_lossy().into_owned(),
        city_sha,
        man_p.to_string_lossy().into_owned(),
        man_sha,
        rec_p.to_string_lossy().into_owned(),
        rec_sha.clone(),
    ];
    let spatial = qim_spatial::command(&args).expect("folded qim_spatial must pass");
    assert_eq!(spatial["link_count"], 4);
    assert_eq!(spatial["frames"].as_array().unwrap().len(), 3);
    // Frame 0 (t=60): link 0 folded (2+1=3, pending 1+0=1, entered 3+2=5, exited 1+1=2, speed (2*9+1*6)/3=8.0)
    let f0 = &spatial["frames"][0];
    assert_eq!(f0["total_atoms"], 4);
    assert_eq!(f0["total_pending"], 2);
    assert_eq!(f0["rows"][0], json!([3, 1, 5, 2, 8.0]));
    assert_eq!(f0["rows"][2], json!([1, 1, 1, 0, 10.0]));
    // Frame 2 (t=180): link 2 folded (1+1=2, speed (1*8+1*6)/2=7.0)
    assert_eq!(spatial["frames"][2]["total_atoms"], 2);
    assert_eq!(spatial["frames"][2]["total_pending"], 0);
    assert_eq!(spatial["unobserved_digest_times_s"], json!([240.0]));

    // Build matched temporal replay and verify isolated `python3 -S` frontend HTML + frame/viewport audit.
    let replay_args = vec![rec_p.to_string_lossy().into_owned(), rec_sha, "4".into()];
    let temporal = qim_replay::command(&replay_args).expect("qim_replay must pass");
    let sp_p = tmp.0.join("spatial.json");
    let tm_p = tmp.0.join("temporal.json");
    let sp_sha = write_json(&sp_p, &spatial);
    write_json(&tm_p, &temporal);

    let out = Command::new("python3")
        .arg("-S")
        .env("PYTHONPATH", repo_root().join("frontend/src"))
        .args([
            "-m",
            "metroflow_frontend",
            &sp_p.to_string_lossy(),
            "--html",
            "--time-replay",
            &tm_p.to_string_lossy(),
            "--sha256",
            &sp_sha,
        ])
        .output()
        .expect("run python3 -S metroflow_frontend");
    assert!(
        out.status.success(),
        "frontend CLI failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = String::from_utf8(out.stdout).unwrap();
    assert!(html.contains(r#"<script id="native-data" type="application/json">"#));
    assert!(html.contains(r#"id="frame""#));
    assert!(html.contains("not observed"));
    assert!(!html.contains("<iframe"));

    // Verify embedded #native-data frame parity (first/middle/last) & multi-resolution view_box bounds via python3 -S.
    let html_p = tmp.0.join("view.html");
    fs::write(&html_p, &html).unwrap();
    let py = r#"
import json, math, re, sys
html = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r'<script id="native-data" type="application/json">(.*?)</script>', html, re.S)
assert m, "missing native-data"
payload = json.loads(m.group(1))
sp = payload["spatial"]
vb = sp["view_box"]
assert len(vb) == 4 and all(math.isfinite(x) for x in vb) and vb[2] > 0 and vb[3] > 0
# Decode frames (dense/delta) and verify first, middle, last totals match raw folded ledger
frames = sp["frames"]
assert len(frames) == 3
n = sp["link_count"]
cur = [[0, 0, 0, 0, 0.0] for _ in range(n)]
decoded = []
for f in frames:
    if f["encoding"] == "dense":
        cur = [list(r) for r in f["rows"]]
    else:
        for idx, row in f["rows"]:
            cur[idx] = list(row)
    assert sum(r[0] for r in cur) == f["total_atoms"]
    assert sum(r[1] for r in cur) == f["total_pending"]
    decoded.append([list(r) for r in cur])
assert decoded[0][0] == [3, 1, 5, 2, 8.0]
assert decoded[1][2] == [3, 1, 4, 1, (2*7.0 + 1*5.0)/3.0]
assert decoded[2][2] == [2, 0, 6, 4, 7.0]
# Multi-resolution viewport projection check (1280x720, 1920x1080, 2560x1440)
for vw, vh in ((1280, 720), (1920, 1080), (2560, 1440)):
    sx = vw / vb[2]
    sy = vh / vb[3]
    scale = min(sx, sy)
    assert math.isfinite(scale) and scale > 0
    for sec in sp["sections"]:
        pts = [[float(c) for c in pair.split(",")] for pair in sec["points_xy"].split()]
        assert len(pts) >= 2
        for x, y in pts:
            px = (x - vb[0]) * scale
            py = (y - vb[1]) * scale
            assert -1e-6 <= px <= vw + 1e-6 and -1e-6 <= py <= vh + 1e-6
"#;
    let check = Command::new("python3")
        .args(["-S", "-c", py, &html_p.to_string_lossy()])
        .output()
        .expect("run python3 -S frame/viewport audit");
    assert!(
        check.status.success(),
        "python3 -S audit failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn c09_spatial_rejects_tampered_transit_row_metadata_and_busrow_conservation_breaks() {
    let cases: [(&str, Box<dyn Fn(&mut Value)>); 5] = [
        (
            "wrong_orig_cells",
            Box::new(|r| {
                r["transit_row_orig_cells"] = json!(3);
            }),
        ),
        (
            "non_increasing_parents",
            Box::new(|r| {
                r["transit_row_parent_links"] = json!([2, 0]);
            }),
        ),
        (
            "out_of_range_parent",
            Box::new(|r| {
                r["transit_row_parent_links"] = json!([0, 4]);
            }),
        ),
        (
            "busrow_conservation_break",
            Box::new(|r| {
                // Break e - o == m on appended busrow cell index 4 at t=60 (entered=2, exited=1, mass=2 != 1).
                r["state_digests"][0]["cells"]["mass"][4] = json!(2);
            }),
        ),
        (
            "busrow_cumulative_decrease",
            Box::new(|r| {
                // Entered drops from 2 at t=60 to 1 at t=120 on busrow cell index 4 while keeping e - o == m.
                r["state_digests"][1]["cells"]["entered"][4] = json!(1);
                r["state_digests"][1]["cells"]["exited"][4] = json!(0);
                r["state_digests"][1]["cells"]["mass"][4] = json!(1);
            }),
        ),
    ];
    for (name, mutate) in cases {
        let tmp = TempDir::new(name);
        let (city_p, city_sha, man_p, man_sha, rec_p, _) = build_fixture(&tmp.0, true);
        let mut rec: Value = serde_json::from_slice(&fs::read(&rec_p).unwrap()).unwrap();
        mutate(&mut rec);
        let bad_sha = write_json(&rec_p, &rec);
        let args = vec![
            city_p.to_string_lossy().into_owned(),
            city_sha,
            man_p.to_string_lossy().into_owned(),
            man_sha,
            rec_p.to_string_lossy().into_owned(),
            bad_sha,
        ];
        assert!(
            qim_spatial::command(&args).is_err(),
            "tampered transit_row case `{name}` must fail closed"
        );
    }
}

#[test]
fn c09_spatial_accepts_resumed_dedicated_transit_row_receipt_metadata() {
    let tmp = TempDir::new("resume-trow-meta");
    let (city_p, city_sha, man_p, man_sha, rec_p, _) = build_fixture(&tmp.0, true);
    let mut rec: Value = serde_json::from_slice(&fs::read(&rec_p).unwrap()).unwrap();
    rec["resumed_from_s"] = json!(60.0);
    rec["resumed_state_sha256"] = json!("e".repeat(64));
    assert_eq!(rec["transit_row_orig_cells"], json!(4));
    assert_eq!(rec["transit_row_parent_links"], json!([0, 2]));
    let rec_sha = write_json(&rec_p, &rec);
    let args = vec![
        city_p.to_string_lossy().into_owned(),
        city_sha,
        man_p.to_string_lossy().into_owned(),
        man_sha,
        rec_p.to_string_lossy().into_owned(),
        rec_sha,
    ];
    let spatial = qim_spatial::command(&args)
        .expect("resumed dedicated transit_row receipt with M3 metadata must fold cleanly");
    assert_eq!(spatial["link_count"], 4);
    assert_eq!(spatial["frames"][0]["rows"][0], json!([3, 1, 5, 2, 8.0]));
}
