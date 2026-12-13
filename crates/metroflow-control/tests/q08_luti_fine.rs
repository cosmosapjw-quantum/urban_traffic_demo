use metroflow_control::{file_sha, read_json};
use serde_json::Value;
use std::{fs, path::PathBuf};

fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("results/q08_dag_closeout_20261213/LUTI")
}

#[test]
fn q08_luti_fine_rank_margin_conservation_and_replay_hold() {
    let dir = out_dir();
    let rm: Value = read_json(&dir.join("rank_margin.json")).expect("rank_margin.json");
    let csv = fs::read_to_string(dir.join("epoch_ledger.csv")).expect("epoch_ledger.csv");
    assert!(!rm.to_string().contains("/home/"));
    assert!(!csv.contains("/home/"));
    assert_eq!(
        rm["epoch_ledger_csv_sha256"].as_str().unwrap(),
        file_sha(&dir.join("epoch_ledger.csv")).unwrap()
    );
    let runs = rm["total_transport_runs_executed"].as_u64().unwrap();
    assert!((13..=36).contains(&runs), "unexpected LUTI run count {runs}");
    assert_eq!(rm["epoch1_save_restore_replay"]["state_sha256_bit_identical"], true);
    assert_eq!(
        rm["epoch1_save_restore_replay"]["state2_and_snapshot2_bit_identical"],
        true
    );

    // Every policy x epoch common-X_n comparison must certify 0 outer-band inversions and eps_max == 0.0.
    assert_eq!(rm["arm_epoch_records"].as_object().unwrap().len(), 12);
    for pol in ["fixed_base", "prior_denied"] {
        for ep in ["epoch_0", "epoch_1", "epoch_2"] {
            let c = &rm["comparisons"][pol][ep]["common_xn_125_vs_0625"];
            assert_eq!(c["outer_band_inversions"], 0, "triangle inequality failed {pol}/{ep}");
            assert_eq!(c["eps_max"], 0.0, "expected eps_max==0.0 on {pol}/{ep}");
            assert_eq!(c["triangle_inequality_certified"], true);
        }
    }

    // 1 header + 4 arms x 3 epochs = 13 lines; exact population & transport conservation on every row.
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 13);
    for line in &lines[1..] {
        let p: Vec<&str> = line.split(',').collect();
        assert_eq!(p.len(), 23);
        let epoch: u64 = p[3].parse().unwrap();
        let placed_cum: u64 = p[8].parse().unwrap();
        let pending_cum: u64 = p[9].parse().unwrap();
        let requested_cum: u64 = p[10].parse().unwrap();
        let veh_res: i64 = p[15].parse().unwrap();
        let tr_res: i64 = p[20].parse().unwrap();
        assert_eq!(requested_cum, (epoch + 1) * 2000);
        assert_eq!(placed_cum + pending_cum, requested_cum);
        assert_eq!(veh_res, 0);
        assert_eq!(tr_res, 0);
    }
}
