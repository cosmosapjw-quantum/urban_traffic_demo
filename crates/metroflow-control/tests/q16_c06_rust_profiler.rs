//! Permanent Q16 C06 regression suite (`A08`): pure-Rust `/proc/stat` guest deduplication,
//! idle-threshold boundaries (`0.749999`, `0.750000`, `0.750001`), zero-denominator/rollback
//! errors, `ABBAAB+6P` aggregation/parity/discard handling, and Python-less execution.
use metroflow_control::q16_perf::{
    aggregate_and_verify, compute_idle_fraction, compute_legacy_naive_idle_fraction,
    decide_sample_accept, parse_proc_stat_cpu, ABBAAB_6P_SLOTS, DEFAULT_MAX_RSS_BYTES,
    DEFAULT_MAX_WALL_S, DEFAULT_SAMPLE_MIN_IDLE, SlotAttempt,
};
use std::process::Command;

#[test]
fn proc_stat_guest_dedup_and_error_guards() {
    let b = parse_proc_stat_cpu("cpu  100 10 20 800 50 5 10 5 40 10\n").unwrap();
    let a = parse_proc_stat_cpu("cpu  120 10 25 950 55 5 10 5 55 15\n").unwrap();
    // Dedup delta_total = 20+0+5+150+5+0+0+0 = 180, delta_idle = 155
    assert_eq!(a.total - b.total, 180);
    assert_eq!(a.idle_all - b.idle_all, 155);
    assert_eq!(a.guest_total - b.guest_total, 20);
    let dedup = compute_idle_fraction(b, a, 1000).unwrap();
    let naive = compute_legacy_naive_idle_fraction(b, a).unwrap();
    assert!((dedup - 155.0 / 180.0).abs() < 1e-12);
    assert!((naive - 155.0 / 200.0).abs() < 1e-12);
    assert!(dedup > naive);

    // Zero guest matches legacy 10-col exactly.
    let z0 = parse_proc_stat_cpu("cpu 10 0 10 80 0 0 0 0 0 0\n").unwrap();
    let z1 = parse_proc_stat_cpu("cpu 20 0 20 160 0 0 0 0 0 0\n").unwrap();
    assert_eq!(
        compute_idle_fraction(z0, z1, 1000).unwrap().to_bits(),
        compute_legacy_naive_idle_fraction(z0, z1).unwrap().to_bits()
    );

    // Error guards: zero elapsed, zero denom, counter rollback, short line.
    assert!(compute_idle_fraction(b, a, 0).is_err());
    assert!(compute_idle_fraction(b, b, 1000).is_err());
    assert!(compute_idle_fraction(a, b, 1000).is_err());
    assert!(parse_proc_stat_cpu("cpu 1 2 3\n").is_err());
}

#[test]
fn idle_boundaries_and_abbaab_6p_reaggregation() {
    assert!(!decide_sample_accept(0.749999, 0.75, 0, 10.0, 600.0, 1024, DEFAULT_MAX_RSS_BYTES).accepted);
    assert!(decide_sample_accept(0.750000, 0.75, 0, 10.0, 600.0, 1024, DEFAULT_MAX_RSS_BYTES).accepted);
    assert!(decide_sample_accept(0.750001, 0.75, 0, 10.0, 600.0, 1024, DEFAULT_MAX_RSS_BYTES).accepted);
    assert!(!decide_sample_accept(0.80, 0.75, 1, 10.0, 600.0, 1024, DEFAULT_MAX_RSS_BYTES).accepted);
    assert!(!decide_sample_accept(0.80, 0.75, 0, 600.0, 600.0, 1024, DEFAULT_MAX_RSS_BYTES).accepted);
    assert!(!decide_sample_accept(0.80, 0.75, 0, 10.0, 600.0, DEFAULT_MAX_RSS_BYTES, DEFAULT_MAX_RSS_BYTES).accepted);

    let sha_ab = vec![("86400.000".into(), "a".repeat(64))];
    let sha_p = vec![("86400.000".into(), "b".repeat(64))];
    let mk = |slot: &str, arm: &str, att: u32, wall: f64, idle: f64, d: &[(String, String)], acc: bool| SlotAttempt {
        slot: slot.into(), arm: arm.into(), attempt: att, exit_code: 0, wall_s: wall, solver_wall_s: wall,
        idle_fraction: idle, peak_rss_bytes: 1_000_000, state_digests_sha: d.to_vec(), accepted: acc,
        discard_reason: if acc { None } else { Some("low_idle".into()) },
        binary_sha256: "c".repeat(64), spec: "s".into(), out_rel: slot.into(),
    };
    let mut rows = vec![
        mk("0A", "A", 1, 999.0, 0.749999, &sha_ab, false), // discarded!
        mk("0A", "A", 2, 100.0, 0.80, &sha_ab, true),
        mk("1B", "B", 1, 90.0, 0.81, &sha_ab, true),
        mk("2B", "B", 1, 92.0, 0.75, &sha_ab, true),
        mk("3A", "A", 1, 102.0, 0.82, &sha_ab, true),
        mk("4A", "A", 1, 104.0, 0.79, &sha_ab, true),
        mk("5B", "B", 1, 94.0, 0.78, &sha_ab, true),
        mk("6P", "P", 1, 88.0, 0.80, &sha_p, true),
    ];
    assert_eq!(ABBAAB_6P_SLOTS.len(), 7);
    let agg = aggregate_and_verify(&rows, DEFAULT_SAMPLE_MIN_IDLE, DEFAULT_MAX_WALL_S, DEFAULT_MAX_RSS_BYTES, true).unwrap();
    assert_eq!(agg["discarded_count"], 1);
    assert_eq!(agg["median_wall_s_A"], 102.0);
    assert_eq!(agg["median_wall_s_B"], 92.0);
    assert_eq!(agg["median_wall_s_P"], 88.0);
    assert!((agg["B_over_A"].as_f64().unwrap() - (92.0 / 102.0)).abs() < 1e-12);
    assert!((agg["P_over_A"].as_f64().unwrap() - (88.0 / 102.0)).abs() < 1e-12);
    assert_eq!(agg["a_eq_b_state_parity"], true);

    // Missing slot fails closed.
    let short = &rows[..rows.len() - 1];
    assert!(aggregate_and_verify(short, DEFAULT_SAMPLE_MIN_IDLE, DEFAULT_MAX_WALL_S, DEFAULT_MAX_RSS_BYTES, true).is_err());

    // A != B digest mismatch fails closed.
    rows[2].state_digests_sha = sha_p;
    assert!(aggregate_and_verify(&rows, DEFAULT_SAMPLE_MIN_IDLE, DEFAULT_MAX_WALL_S, DEFAULT_MAX_RSS_BYTES, true).is_err());
}

#[test]
fn selftest_runs_without_python_in_path() {
    let bin = env!("CARGO_BIN_EXE_metroflow-q16-perf");
    let out = Command::new(bin)
        .arg("selftest")
        .env("PATH", "/nonexistent-empty-path-no-python")
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let j: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(j["python_used"], false);
    assert!(j["guest_double_count_bias"].as_f64().unwrap() > 0.0);
}
