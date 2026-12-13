//! Integration and gate verification tests for Q09 N03_CFL_4GRID, N04_ROUTE_STORAGE,
//! and N05_SERVICE_ROW artifacts.
use metroflow_control::read_json;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn q09_n03_n04_n05_gates_pass_without_host_leaks() {
    let root = repo_root();
    let base = root.join("results/q09_production_release_20261213");
    let files = [
        base.join("N03_VALIDATE/matrix15_cfl_dyadic.json"),
        base.join("N04_ROUTE/route_spillback_grid.json"),
        base.join("N04_ROUTE/wardrop_regret.json"),
        base.join("N05_SERVICE/dedicated_row_closure.json"),
        base.join("N05_SERVICE/hypothesis_ablation.json"),
    ];
    for f in &files {
        let raw = std::fs::read_to_string(f)
            .unwrap_or_else(|e| panic!("missing {}: {e}", f.display()));
        assert!(
            !raw.contains("/home/"),
            "host path leaked in {}",
            f.display()
        );
    }

    // N03: 15/15 matrix pass, zero physical violations.
    let m15 = read_json(&files[0]).unwrap();
    assert_eq!(m15["matrix_pairs_total"], 15);
    assert_eq!(m15["matrix_pairs_passed"], 15);
    assert_eq!(m15["matrix_pairs_failed"], 0);
    assert_eq!(m15["matrix_pass"], true);
    assert_eq!(m15["physical_invariant_totals"]["fifo_violations"], 0);
    assert_eq!(m15["physical_invariant_totals"]["negative_occupancy_cells"], 0);
    assert_eq!(m15["physical_invariant_totals"]["conservation_violations"], 0);

    // N04: 0 locked_end across 3 grids, 3-grid refinement pass, beats fixed, Wardrop regret IDENTIFIED & reduced.
    let rg = read_json(&files[1]).unwrap();
    assert_eq!(rg["all_spillback_arms_locked_end_zero"], true);
    assert_eq!(rg["all_spillback_arms_3grid_refinement_passed"], true);
    assert_eq!(rg["all_spillback_arms_beat_fixed_mean_cost_with_zero_unfinished"], true);
    assert_eq!(rg["wardrop_unilateral_regret_reduced"], true);
    assert_eq!(rg["gate_pass"], true);
    let wr = read_json(&files[2]).unwrap();
    assert_eq!(wr["wardrop_unilateral_regret_status"], "IDENTIFIED");
    assert_eq!(
        wr["mean_regret_comparison_s"]["spillback_reduces_regret_vs_fixed_and_uncontrolled"],
        true
    );

    // N05: feeder_2160 dedicated bus ROW clears gridlock, >=98.5% completion, <=0.5% stranded, repeat & restart bit-identical.
    let sv = read_json(&files[3]).unwrap();
    assert_eq!(sv["gate_pass"], true);
    assert_eq!(sv["repeat_coarse_bit_identical"], true);
    assert_eq!(sv["repeat_fine_bit_identical"], true);
    assert_eq!(sv["restart_43200_coarse_bit_identical"], true);
    assert_eq!(sv["refinement_1.25_to_0.625"]["passed"], true);
    for g in ["coarse_1.25s", "fine_0.625s"] {
        assert_eq!(sv[g]["locked_end"], 0);
        assert_eq!(sv[g]["transit_unreachable"], 0);
        assert_eq!(sv[g]["vehicle_conservation_residual"], 0);
        assert_eq!(sv[g]["passenger_conservation_residual"], 0);
        assert!(sv[g]["transit_completion_pct"].as_f64().unwrap() >= 98.5);
        assert!(sv[g]["transit_stranded_pct"].as_f64().unwrap() <= 0.5);
    }
}
