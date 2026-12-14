use metroflow_control::q10_perf_verify::{
    reaggregate_timing_csv, verify_timing_csv_and_summary, COARSE_MANIFEST_SHA256,
    COARSE_MM_SHA256, DESIGN_MEM_BYTES, FINE_MANIFEST_SHA256, FINE_MM_SHA256,
};
use metroflow_control::sha;
use serde_json::{json, Value};

const Q09_HISTORICAL_CSV: &str =
    include_str!("../../../results/q09_production_release_20261213/N02_PERF/timing.csv");

fn build_valid_summary(csv_text: &str) -> Value {
    let report = reaggregate_timing_csv(csv_text).expect("baseline csv must reaggregate");
    let exe = "a".repeat(64);
    let mut prov = Vec::new();
    for (idx, line) in csv_text.lines().skip(1).filter(|l| !l.trim().is_empty()).enumerate() {
        let p: Vec<&str> = line.split(',').collect();
        let phase = p[0];
        let grid = p[1];
        let slot: u64 = p[5].parse().unwrap();
        let fast = p[7] == "true";
        let (man, mm) = if grid == "coarse" {
            (COARSE_MANIFEST_SHA256, COARSE_MM_SHA256)
        } else {
            (FINE_MANIFEST_SHA256, FINE_MM_SHA256)
        };
        prov.push(json!({
            "row_index": idx,
            "phase": phase,
            "grid": grid,
            "slot_index": slot,
            "fast_active": fast,
            "threads": 1,
            "executable_sha256": exe,
            "manifest_sha256": man,
            "mm_sha256": mm,
            "strict_extra_elisions": if fast { 100 } else { 0 },
            "missed_sink_events": 0
        }));
    }
    json!({
        "timing_csv_sha256": sha(csv_text.as_bytes()),
        "executable_sha256": exe,
        "threads": 1,
        "row_provenance": prov,
        "reaggregated": {
            "coarse_plain_median_wall_s": report.coarse_plain_median_wall_s,
            "coarse_fast_median_wall_s": report.coarse_fast_median_wall_s,
            "fine_plain_median_wall_s": report.fine_plain_median_wall_s,
            "fine_fast_median_wall_s": report.fine_fast_median_wall_s,
            "max_fast_wall_s": report.max_fast_wall_s,
            "max_fast_rss_bytes": report.max_fast_rss_bytes,
            "coarse_state_end_sha256": report.coarse_state_end_sha256,
            "fine_state_end_sha256": report.fine_state_end_sha256,
            "coarse_save_43200_sha256": report.coarse_save_43200_sha256,
            "fine_save_43200_sha256": report.fine_save_43200_sha256
        },
        "route_certification_separate_timing": {
            "outward_trips": 28613,
            "uncensored_trips": 28613,
            "censored_trips": 0,
            "exact_count": 28500,
            "unresolved_count": 113,
            "unreachable_count": 0
        }
    })
}

fn replace_csv_cell(csv_text: &str, data_row_idx: usize, col_idx: usize, new_val: &str) -> String {
    let mut out = Vec::new();
    for (i, line) in csv_text.lines().enumerate() {
        if i == 0 || i - 1 != data_row_idx {
            out.push(line.to_string());
        } else {
            let mut cols: Vec<String> = line.split(',').map(str::to_string).collect();
            cols[col_idx] = new_val.to_string();
            out.push(cols.join(","));
        }
    }
    out.join("\n") + "\n"
}

#[test]
fn c05_clean_baseline_passes_independent_reaggregation() {
    let summary = build_valid_summary(Q09_HISTORICAL_CSV);
    let rep = verify_timing_csv_and_summary(Q09_HISTORICAL_CSV, &summary)
        .expect("valid Q09 raw rows + consistent summary must pass");
    assert_eq!(rep.total_rows, 16);
    assert!((rep.coarse_fast_median_wall_s - 320.534734).abs() < 1e-6);
    assert!((rep.fine_fast_median_wall_s - 324.398827).abs() < 1e-6);
    assert!(rep.all_6_fast_strict_under_600s);
    assert!(rep.all_6_fast_strict_under_4gib);
    assert!(rep.both_medians_strict_under_600s);
    assert!(rep.restart_parity_and_additivity_verified);
}

#[test]
fn c05_neg_01_b01_resealed_920s_fast_row_rejected() {
    // Reproduces B01 witness: line 3 (data row 1, coarse B_fast slot 1) changed from 320.534734 to 920.534734
    // even if meets_600s_target is updated to false and timing_csv_sha256 is resealed!
    let mut tampered = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 10, "920.534734");
    tampered = replace_csv_cell(&tampered, 1, 24, "false");
    let mut summary = build_valid_summary(Q09_HISTORICAL_CSV);
    summary["timing_csv_sha256"] = json!(sha(tampered.as_bytes()));
    let err = verify_timing_csv_and_summary(&tampered, &summary).unwrap_err();
    assert!(
        err.contains("600.0") || err.contains("target violated"),
        "unexpected error: {err}"
    );
}

#[test]
fn c05_neg_02_duplicate_row_rejected() {
    let lines: Vec<&str> = Q09_HISTORICAL_CSV.lines().collect();
    // Replace row 2 with a duplicate of row 1 (same count=16, duplicate key)
    let mut dup_lines = lines.clone();
    dup_lines[3] = dup_lines[2];
    let dup_csv = dup_lines.join("\n") + "\n";
    let err = reaggregate_timing_csv(&dup_csv).unwrap_err();
    assert!(err.contains("duplicate"), "unexpected error: {err}");
}

#[test]
fn c05_neg_03_missing_row_rejected() {
    let lines: Vec<&str> = Q09_HISTORICAL_CSV.lines().collect();
    let missing_csv = lines[..lines.len() - 1].join("\n") + "\n";
    let err = reaggregate_timing_csv(&missing_csv).unwrap_err();
    assert!(err.contains("16 rows"), "unexpected error: {err}");
}

#[test]
fn c05_neg_04_wrong_units_kib_and_ms_rejected() {
    // KiB stored in peak_rss_bytes column (161378 instead of 161378304)
    let kib_csv = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 15, "161378");
    let err1 = reaggregate_timing_csv(&kib_csv).unwrap_err();
    assert!(err1.contains("unit") || err1.contains("RSS"), "unexpected err1: {err1}");

    // Milliseconds stored in sim_wall_s column (317652.556 instead of 317.652556)
    let ms_csv = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 11, "317652.556");
    let err2 = reaggregate_timing_csv(&ms_csv).unwrap_err();
    assert!(err2.contains("sim_wall_s"), "unexpected err2: {err2}");
}

#[test]
fn c05_neg_05_nan_and_inf_rejected() {
    let nan_csv = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 10, "NaN");
    assert!(reaggregate_timing_csv(&nan_csv).is_err());
    let inf_csv = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 10, "inf");
    assert!(reaggregate_timing_csv(&inf_csv).is_err());
}

#[test]
fn c05_neg_06_exact_boundary_600s_and_4gib_rejected() {
    // Exact 600.0 s equality must be rejected (strict < 600.0 required).
    let mut eq600 = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 10, "600.000000");
    eq600 = replace_csv_cell(&eq600, 1, 24, "false");
    let err1 = reaggregate_timing_csv(&eq600).unwrap_err();
    assert!(err1.contains("600.0"), "unexpected err1: {err1}");

    // Exact 4 GiB (4294967296 B) equality must be rejected (strict < 4 GiB required).
    let exact_4gib = DESIGN_MEM_BYTES.to_string();
    let mut eq4g = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 15, &exact_4gib);
    eq4g = replace_csv_cell(&eq4g, 1, 16, &exact_4gib);
    eq4g = replace_csv_cell(&eq4g, 1, 25, "false");
    let err2 = reaggregate_timing_csv(&eq4g).unwrap_err();
    assert!(err2.contains("4 GiB"), "unexpected err2: {err2}");
}

#[test]
fn c05_neg_07_cross_input_sha_mismatch_rejected() {
    let mut summary = build_valid_summary(Q09_HISTORICAL_CSV);
    summary["row_provenance"][1]["manifest_sha256"] = json!("b".repeat(64));
    let err = verify_timing_csv_and_summary(Q09_HISTORICAL_CSV, &summary).unwrap_err();
    assert!(err.contains("manifest/mm SHA"), "unexpected error: {err}");
}

#[test]
fn c05_neg_08_fast_active_false_on_b_fast_rejected() {
    let bad_fast = replace_csv_cell(Q09_HISTORICAL_CSV, 1, 7, "false");
    let err = reaggregate_timing_csv(&bad_fast).unwrap_err();
    assert!(err.contains("fast_active"), "unexpected error: {err}");
}

#[test]
fn c05_neg_09_false_summary_disagreeing_with_raw_rows_rejected() {
    let mut summary = build_valid_summary(Q09_HISTORICAL_CSV);
    summary["reaggregated"]["coarse_fast_median_wall_s"] = json!(199.0);
    let err = verify_timing_csv_and_summary(Q09_HISTORICAL_CSV, &summary).unwrap_err();
    assert!(err.contains("summary mismatch"), "unexpected error: {err}");
}

#[test]
fn c05_neg_10_restart_43200s_hash_mismatch_rejected() {
    // Row 13 is coarse restart_resume_86400; flip its state_end_sha256
    let bad_restart = replace_csv_cell(Q09_HISTORICAL_CSV, 13, 29, &"f".repeat(64));
    let err = reaggregate_timing_csv(&bad_restart).unwrap_err();
    assert!(err.contains("restart 86400s state_end_sha256"), "unexpected error: {err}");
}

#[test]
fn c05_neg_11_uncensored_trips_zero_rejected() {
    let mut summary = build_valid_summary(Q09_HISTORICAL_CSV);
    summary["route_certification_separate_timing"]["uncensored_trips"] = json!(0);
    summary["route_certification_separate_timing"]["censored_trips"] = json!(0);
    let err = verify_timing_csv_and_summary(Q09_HISTORICAL_CSV, &summary).unwrap_err();
    assert!(
        err.contains("route_certification_separate_timing"),
        "unexpected error: {err}"
    );
}
