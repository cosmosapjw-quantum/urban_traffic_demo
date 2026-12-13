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

fn out_dir() -> PathBuf {
    repo_root().join("results/q08_dag_closeout_20261213")
}

#[test]
fn q08_route_and_service_invariants_hold() {
    let dir = out_dir();
    let rg: Value = read_json(&dir.join("ROUTE/route_grid.json")).expect("route_grid.json");
    let rc_text = fs::read_to_string(dir.join("ROUTE/route_costs.csv")).expect("route_costs.csv");
    assert!(!rg.to_string().contains("/home/"));
    assert!(!rc_text.contains("/home/"));
    assert_eq!(rg["event_fast_disabled"], true);
    assert_eq!(rg["pinned_parameters"]["denominator_D0"], 63884);
    assert_eq!(rg["pinned_parameters"]["outward_all_n"], 28613);
    assert_eq!(rg["pinned_parameters"]["peak_exposed_n"], 8433);
    assert_eq!(rg["pinned_parameters"]["complement_n"], 20180);
    assert_eq!(
        rg["route_costs_csv_sha256"].as_str().unwrap(),
        file_sha(&dir.join("ROUTE/route_costs.csv")).unwrap()
    );
    // 1 header + 3 arms * 3 grids * 3 cohorts = 28 lines
    assert_eq!(rc_text.lines().count(), 28);
    for arm in ["fixed", "enroute_off", "enroute_on"] {
        for g in ["coarse", "fine", "ufine"] {
            let led = &rg["arms"][arm]["grids"][g]["ledger"];
            let off = led["offered_total"].as_u64().unwrap();
            assert!(off > 0 && off <= 63884);
            if arm == "fixed" {
                assert_eq!(off, 63884);
            }
            assert_eq!(led["conservation_residual"], 0);
            assert_eq!(led["transit"]["requested"], 30020);
        }
    }

    let sa: Value = read_json(&dir.join("SERVICE/service_arms.json")).expect("service_arms.json");
    let sp_text =
        fs::read_to_string(dir.join("SERVICE/paired_passengers.csv")).expect("paired_passengers.csv");
    assert!(!sa.to_string().contains("/home/"));
    assert!(!sp_text.contains("/home/"));
    assert_eq!(
        sa["paired_passengers_csv_sha256"].as_str().unwrap(),
        file_sha(&dir.join("SERVICE/paired_passengers.csv")).unwrap()
    );
    assert_eq!(sa["pre_post_split_invariance"]["blocks_and_portals_identical"], true);
    assert_eq!(sa["pre_post_split_invariance"]["s65_197_section_identical"], true);
    assert_eq!(sa["diagnose_mm_feeder_2160"]["doors_unreachable_active"], 0);
    assert_eq!(sa["feeder_2160_repeat_parity"]["coarse"]["state_sha256_bit_identical"], true);
    assert_eq!(sa["feeder_2160_repeat_parity"]["fine"]["state_sha256_bit_identical"], true);
    for arm in ["orig_540", "orig_2160", "feeder_540", "feeder_2160"] {
        for g in ["coarse", "fine"] {
            let tr = &sa["arms"][arm]["grids"][g]["transit"];
            assert_eq!(tr["requested"], 30020);
            assert_eq!(tr["conservation_residual"], 0);
            assert_eq!(sa["arms"][arm]["grids"][g]["vehicles"]["conservation_residual"], 0);
        }
    }
    // Check paired_passengers.csv sums to 30,020 per (arm, grid).
    let mut sums: std::collections::BTreeMap<(String, String), u64> = Default::default();
    for line in sp_text.lines().skip(1) {
        let p: Vec<&str> = line.split(',').collect();
        assert_eq!(p.len(), 8);
        let cnt: u64 = p[5].parse().unwrap();
        *sums.entry((p[0].to_owned(), p[1].to_owned())).or_default() += cnt;
    }
    assert_eq!(sums.len(), 8);
    for ((arm, g), total) in sums {
        assert_eq!(total, 30020, "paired_passengers sum mismatch for {arm}/{g}");
    }
}
