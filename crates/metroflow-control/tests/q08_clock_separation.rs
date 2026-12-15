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
    repo_root().join("results/q08_clock_20261213")
}

#[test]
fn q08_clock_20261213_sha256sums_match_all_files_on_disk() {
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
        let name = parts.next().expect("filename");
        assert_eq!(digest.len(), 64, "bad sha256 length for {name}");
        let actual = file_sha(&dir.join(name)).expect("hash file");
        assert_eq!(actual, digest, "SHA256 mismatch for {name}");
        listed.push(name.to_owned());
    }
    listed.sort();
    assert_eq!(
        listed,
        vec![
            "base_parity.json",
            "clock_pairs.json",
            "first_divergence.json",
            "grid3.json",
            "lock_witness.json",
            "q04_inventory_gap.json",
            "replay.sh",
            "transit_balance.json",
        ]
    );
}

#[test]
fn q08_clock_20261213_scientific_and_ledger_invariants_hold() {
    let dir = res_dir();

    // 1. BASE parity & ARCHIVE Q04 inventory gap.
    let base: Value = read_json(&dir.join("base_parity.json")).expect("base_parity.json");
    assert_eq!(base["archived_compare_byte_equal_to_paired"], true);
    assert_eq!(base["plan_validate_repo"]["status"], "REPO_ARTIFACTS_VALIDATED");
    assert_eq!(base["plan_validate_repo"]["acceptance_status"], "FAILED");
    assert_eq!(base["plan_validate_repo"]["release_accepted"], false);
    assert_eq!(base["plan_validate_full_exit_code"], 2);

    let q04: Value =
        read_json(&dir.join("q04_inventory_gap.json")).expect("q04_inventory_gap.json");
    assert_eq!(q04["raw_verified"], false);
    assert_eq!(q04["matches_published_q04_gap"], true);
    assert_eq!(q04["total"]["paths_required"], 3636);
    assert_eq!(q04["total"]["paths_unlisted"], 1671);
    assert_eq!(q04["total"]["unique_required"], 3059);
    assert_eq!(q04["total"]["unique_unlisted"], 1410);

    // 2. CLOCK separation: events alone resolves deadlock on both 1.25s and 0.625s;
    //    events -> anchors diverges at seq 3801 (1 ULP) on both grids.
    let clock: Value = read_json(&dir.join("clock_pairs.json")).expect("clock_pairs.json");
    assert_eq!(clock["clocks"]["causal"]["refinement_1_25_vs_0_625"]["passed"], false);
    assert_eq!(clock["clocks"]["events"]["refinement_1_25_vs_0_625"]["passed"], true);
    assert_eq!(clock["clocks"]["anchors"]["refinement_1_25_vs_0_625"]["passed"], true);
    assert_eq!(clock["clocks"]["events"]["road_stock_1_25_vs_0_625"]["different"], 0);
    assert_eq!(clock["clocks"]["anchors"]["road_stock_1_25_vs_0_625"]["different"], 0);
    for g in ["coarse", "fine"] {
        assert_eq!(clock["clocks"]["events"][g]["vehicles"]["completed_total"], 63884);
        assert_eq!(clock["clocks"]["events"][g]["vehicles"]["on_road_end"], 0);
        assert_eq!(clock["clocks"]["events"][g]["vehicles"]["pending_entry_end"], 0);
        assert_eq!(clock["clocks"]["events"][g]["vehicles"]["conservation_residual"], 0);
        assert_eq!(clock["clocks"]["events"][g]["queue_lock"]["locked_end"], 0);
        assert_eq!(clock["clocks"]["anchors"][g]["vehicles"]["completed_total"], 63884);
        assert_eq!(clock["clocks"]["anchors"][g]["queue_lock"]["locked_end"], 0);
        assert!(
            clock["clocks"]["causal"][g]["queue_lock"]["locked_end"]
                .as_u64()
                .unwrap()
                > 10000
        );
    }

    let div: Value = read_json(&dir.join("first_divergence.json")).expect("first_divergence.json");
    let pairs = div["pairs"].as_array().expect("pairs array");
    for name in ["coarse_events_vs_anchors", "fine_events_vs_anchors"] {
        let p = pairs
            .iter()
            .find(|x| x["pair"] == name)
            .expect("events_vs_anchors pair");
        let probe = &p["bounded_window_replay_probe"];
        assert_eq!(probe["first_differing_move_left"]["seq"], 3801);
        assert_eq!(probe["first_differing_move_right"]["seq"], 3801);
        assert_eq!(probe["first_differing_move_left"]["vehicle"], 24783);
        assert_eq!(probe["first_differing_move_left"]["from"], 2765);
        assert_eq!(probe["first_differing_move_left"]["to"], 2762);
    }

    // 3. TRIP: exact 30,020 = 26,718 + 2,440 + 862 conservation on both grids,
    //    strictly separating 6,210/6,210 road bus legs from 26,718/30,020 persons.
    let trip: Value = read_json(&dir.join("transit_balance.json")).expect("transit_balance.json");
    assert_eq!(trip["cross_grid_1_25_vs_0_625"]["joined_requests"], 30020);
    assert_eq!(trip["cross_grid_1_25_vs_0_625"]["exact_terminal_status_match"], 30020);
    assert_eq!(trip["cross_grid_1_25_vs_0_625"]["terminal_status_mismatches"], 0);
    assert_eq!(trip["cross_grid_1_25_vs_0_625"]["max_completed_time_abs_diff_s"], 0.0);
    assert_eq!(trip["cross_grid_1_25_vs_0_625"]["max_wait_abs_diff_s"], 0.0);
    for g in ["coarse", "fine"] {
        let b = &trip[g]["balance"];
        assert_eq!(b["requested"], 30020);
        assert_eq!(b["completed"], 26718);
        assert_eq!(b["unreachable_outward"], 1220);
        assert_eq!(b["unreachable_paired_return"], 1220);
        assert_eq!(b["unreachable_total"], 2440);
        assert_eq!(b["stranded_total"], 862);
        assert_eq!(b["stranded_no_itinerary_left"], 862);
        assert_eq!(b["stranded_replan_limit"], 0);
        assert_eq!(b["other_unfinished"], 0);
        assert_eq!(b["double_counted_stranded_in_unfinished"], 0);
        assert_eq!(b["exact_sum_residual"], 0);
        assert_eq!(trip[g]["bus_vehicle_legs_completed"], 6210);
        assert_eq!(trip[g]["bus_vehicle_legs_offered"], 6210);
        let sub = &trip[g]["stranded_862_decomposition"]["by_subcause"];
        assert_eq!(
            sub["denied_then_queued_when_last_run_left"].as_u64().unwrap()
                + sub["denied_earlier_then_arrived_after_last_run"]
                    .as_u64()
                    .unwrap(),
            862
        );
    }

    // 4. LOCK: independent O(V+E) cycle + hole-free permanence verified on all 3 arms,
    //    exact first move/rejection divergence pinpointed for +1 m cell 1233 and cell 1281.
    let lock: Value = read_json(&dir.join("lock_witness.json")).expect("lock_witness.json");
    for (arm, expected_locked) in [("control", 11348), ("cell1233", 11348), ("cell1281", 11349)] {
        let a = &lock["arms"][arm];
        assert_eq!(a["locked_end"], expected_locked);
        assert_eq!(a["first_sample_s"], 39900.0);
        assert_eq!(a["sample_trajectory"]["monotone_nondecreasing_locked_vehicles"], true);
        let ca = &a["cycle_audit"];
        assert_eq!(ca["cycle_len"], 23);
        assert_eq!(ca["is_simple_directed_cycle"], true);
        assert_eq!(ca["all_available_integer_recomputed_match"], true);
        assert_eq!(ca["all_edges_strict_storage_deficit"], true);
        assert_eq!(ca["all_target_return_queues_empty"], true);
        assert_eq!(ca["classification"], "permanent_storage_deadlock_under_fixed_route");
    }
    assert_eq!(
        lock["first_divergence_vs_control"]["cell1233"]["move_divergence"]["intervention_move"]["seq"],
        525986
    );
    assert_eq!(
        lock["first_divergence_vs_control"]["cell1233"]["move_divergence"]["intervention_move"]["vehicle"],
        5845
    );
    assert_eq!(
        lock["first_divergence_vs_control"]["cell1281"]["move_divergence"]["intervention_move"]["seq"],
        504204
    );
    assert_eq!(
        lock["first_divergence_vs_control"]["cell1281"]["move_divergence"]["intervention_move"]["vehicle"],
        20143
    );

    // 5. GRID3: 0.3125 s (276,480 outer steps) passes both adjacent refinements with 0.0 s
    //    matched outward car difference across all 28,613 cars.
    let g3: Value = read_json(&dir.join("grid3.json")).expect("grid3.json");
    assert_eq!(g3["derivation_and_invariance"]["selfcheck_0_625_exact_file_sha_match"], true);
    assert_eq!(
        g3["derivation_and_invariance"]["invariance_1_25_vs_0_3125"]["only_step_s_and_identities_changed"],
        true
    );
    assert_eq!(g3["verdict"]["grid3_passed"], true);
    assert_eq!(g3["verdict"]["both_adjacent_refinements_passed"], true);
    assert_eq!(g3["grids"]["0.3125"]["steps_outer"], 276480);
    assert_eq!(g3["grids"]["0.3125"]["vehicles"]["completed_total"], 63884);
    assert_eq!(g3["grids"]["0.3125"]["vehicles"]["on_road_end"], 0);
    assert_eq!(g3["grids"]["0.3125"]["vehicles"]["pending_entry_end"], 0);
    assert_eq!(g3["grids"]["0.3125"]["vehicles"]["conservation_residual"], 0);
    assert_eq!(g3["grids"]["0.3125"]["queue_lock"]["locked_end"], 0);
    for pair in ["1.25_to_0.625", "0.625_to_0.3125", "1.25_to_0.3125"] {
        let p = &g3["adjacent_refinement"][pair];
        assert_eq!(p["refinement"]["passed"], true);
        assert_eq!(p["refinement"]["curve"]["max_absolute_fraction"], 0.0);
        assert_eq!(p["road_stock_288"]["different"], 0);
        assert_eq!(
            p["matched_outward_28613"]["release_to_complete_diff_left_minus_right_s"]["nonzero_count"],
            0
        );
        assert_eq!(
            p["matched_outward_28613"]["release_to_complete_diff_left_minus_right_s"]["max_abs_s"],
            0.0
        );
    }
}

#[test]
fn q08_clock_20261213_artifacts_and_doc_contain_no_home_paths() {
    let dir = res_dir();
    for entry in fs::read_dir(&dir).expect("read results dir") {
        let path = entry.expect("entry").path();
        let text = fs::read_to_string(&path).expect("read artifact");
        assert!(
            !text.contains("/home/"),
            "absolute /home/ path leaked in {}",
            path.display()
        );
    }
    let doc = fs::read_to_string(repo_root().join("docs/research/Q08_CLOCK_SEPARATION_KO.md"))
        .expect("read doc");
    assert!(!doc.contains("/home/"), "absolute /home/ path leaked in doc");
}
