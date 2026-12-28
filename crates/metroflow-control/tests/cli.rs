use std::{path::PathBuf, process::Command};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_metroflow"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn native_plan_and_comparison_use_real_sources() {
    let root = root();
    let s = root.to_str().unwrap();
    let r = cli(&["plan-akm3", "next", "--root", s]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let x: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(x["nodes"], 16);
    assert_eq!(x["release_accepted"], false);
    let dir = root.join("artifacts/v1_rust_runtime_20261116");
    let r = cli(&["compare-v1-report", dir.to_str().unwrap()]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let x: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(x["status"], "REPORT_MATCH_SCOPED");
    assert_eq!(x["checkpoint"]["status"], "NOT_AVAILABLE");
    assert_eq!(x["counts"]["total_failures"], 0);
}
#[test]
fn missing_child_fails_closed() {
    let p = root().join("docs/akm3");
    let r = cli(&["--bin-dir", p.to_str().unwrap(), "native", "g11", "."]);
    assert_eq!(r.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&r.stderr).contains("no Python fallback"));
}
#[cfg(unix)]
#[test]
fn native_passthrough_and_manifest_do_not_invoke_python() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let p = std::env::temp_dir().join(format!("metroflow-control-cli-test-{}", std::process::id()));
    fs::create_dir(&p).unwrap();
    for name in [
        "metroflow-akm-native",
        "metroflow-native-run",
        "metroflow-qim-run",
    ] {
        let f = p.join(name);
        fs::write(&f, "#!/bin/sh\nprintf '%s\\n' \"$@\"\nexit 37\n").unwrap();
        fs::set_permissions(f, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let bin = p.to_str().unwrap();
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--until",
        "86400",
        "--threads",
        "4",
        "--checkpoint",
        "s.bin",
        "--out",
        "r.json",
        "--engine",
        "cohort",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(
        String::from_utf8_lossy(&a.stdout),
        "cohort-fresh\nm.json\n-\n-\n86400\n4\ns.bin\nr.json\n"
    );
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--until",
        "10",
        "--engine",
        "exact",
        "--checkpoint",
        "s.bin",
        "--out",
        "r.json",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(
        String::from_utf8_lossy(&a.stdout),
        "m.json\n10\n1\nr.json\ns.bin\n"
    );
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--until",
        "10",
        "--engine",
        "exact",
        "--checkpoint",
        "s.bin",
        "--out",
        "r.json",
        "--resume",
        "old.bin",
    ]);
    assert_eq!(a.status.code(), Some(2));
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--mm",
        "mm.json",
        "--until",
        "10",
        "--out",
        "r.json",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(
        String::from_utf8_lossy(&a.stdout),
        "m.json\n10\nr.json\n\nkinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=mm.json\n"
    );
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--mm",
        "mm.json",
        "--until",
        "10",
        "--out",
        "r.json",
        "--threads",
        "4",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(
        String::from_utf8_lossy(&a.stdout),
        "--threads=4\nm.json\n10\nr.json\n\nkinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=mm.json\n"
    );
    // Explicit `--threads 1` (or `--threads 01`) must forward `--threads=1` so CLI overrides
    // any METROFLOW_THREADS / RAYON_NUM_THREADS environment variable.
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--mm",
        "mm.json",
        "--until",
        "10",
        "--out",
        "r.json",
        "--threads",
        "01",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(
        String::from_utf8_lossy(&a.stdout),
        "--threads=1\nm.json\n10\nr.json\n\nkinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=mm.json\n"
    );
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--mm",
        "mm.json",
        "--until",
        "10",
        "--out",
        "r.json",
        "--threads",
        "0",
    ]);
    assert_eq!(a.status.code(), Some(2));
    let a = cli(&[
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        "m.json",
        "--mm",
        "mm.json",
        "--until",
        "10",
        "--out",
        "r.json",
        "--checkpoint",
        "s.qim",
    ]);
    assert_eq!(a.status.code(), Some(37));
    assert_eq!(String::from_utf8_lossy(&a.stdout),"--save\nm.json\n10\nkinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=mm.json\ns.qim\nr.json\n");
    let manifest = p.join("manifest.json");
    let mm = p.join("mm.json");
    let checkpoint = p.join("checkpoint.qim");
    let prior = p.join("prior.json");
    fs::write(&manifest, b"manifest").unwrap();
    fs::write(&mm, b"{\"identity\":\"verified-mm\"}").unwrap();
    fs::write(&checkpoint, b"state").unwrap();
    fs::write(&prior,serde_json::to_vec(&serde_json::json!({"schema":"metroflow_qim_restart_receipt_v1","mode":"--save",
        "sha256":metroflow_control::file_sha(&checkpoint).unwrap(),"manifest_sha256":metroflow_control::file_sha(&manifest).unwrap(),
        "time_s":5,"run_spec":"kinematic-wave;admit=offer;wait_clock=offer;mm=verified-mm"
    })).unwrap()).unwrap();
    let resume_args = [
        "--bin-dir",
        bin,
        "run",
        "--manifest",
        manifest.to_str().unwrap(),
        "--mm",
        mm.to_str().unwrap(),
        "--until",
        "10",
        "--out",
        "r.json",
        "--resume",
        checkpoint.to_str().unwrap(),
        "--prior-receipt",
        prior.to_str().unwrap(),
    ];
    assert_eq!(cli(&resume_args).status.code(), Some(37));
    fs::write(&checkpoint, b"tampered state").unwrap();
    assert_eq!(cli(&resume_args).status.code(), Some(2));
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn akm4_active_ledger_is_scoped_and_not_release() {
    let root = root();
    let s = root.to_str().unwrap();
    let r = cli(&["plan-akm4", "next", "--root", s]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let x: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(x["plan_id"], "METROFLOW-AKM4");
    assert_eq!(x["status"], "LEDGER_VALIDATED_ONLY");
    assert_eq!(x["total"], 20);
    assert_eq!(x["release_accepted"], false);
    assert_eq!(x["automatic_start"], false);
}

#[test]
fn akm4_cycle02_historical_and_parent_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    let a = cli(&["plan-akm4-second", "validate", "--root", s]);
    assert!(a.status.success());
    let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
    assert_eq!(x["cycle_id"], "02");
    assert_eq!(x["release_accepted"], false);
    let a = cli(&["plan-akm4-first", "validate", "--root", s]);
    assert!(a.status.success());
    let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
    assert_eq!(x["cycle_id"], "01");
    assert_eq!(x["scoped_completed"], 20);
    assert_eq!(x["ready"], serde_json::json!([]));
}

#[test]
fn akm4_cycle03_historical_and_earlier_cycles_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle04_historical_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle05_historical_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-fifth", "05"),
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle06_historical_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-sixth", "06"),
        ("plan-akm4-fifth", "05"),
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle07_historical_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-seventh", "07"),
        ("plan-akm4-sixth", "06"),
        ("plan-akm4-fifth", "05"),
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle08_historical_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4-eighth", "08"),
        ("plan-akm4-seventh", "07"),
        ("plan-akm4-sixth", "06"),
        ("plan-akm4-fifth", "05"),
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn akm4_cycle09_active_and_prior_readable() {
    let root = root();
    let s = root.to_str().unwrap();
    for (cmd, id) in [
        ("plan-akm4", "09"),
        ("plan-akm4-eighth", "08"),
        ("plan-akm4-seventh", "07"),
        ("plan-akm4-sixth", "06"),
        ("plan-akm4-fifth", "05"),
        ("plan-akm4-fourth", "04"),
        ("plan-akm4-third", "03"),
        ("plan-akm4-second", "02"),
        ("plan-akm4-first", "01"),
    ] {
        let a = cli(&[cmd, "validate", "--root", s]);
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let x: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(x["cycle_id"], id);
        assert_eq!(x["release_accepted"], false);
    }
}

#[test]
fn primary_qim_contract_and_historical_exact_are_distinct() {
    let p = root();
    // Committed repository SHA-256 chain validates on every checkout/CI without
    // weakening the full `plan validate` external-archive check.
    let repo_r = cli(&["plan", "validate-repo", "--root", p.to_str().unwrap()]);
    assert!(
        repo_r.status.success(),
        "{}",
        String::from_utf8_lossy(&repo_r.stderr)
    );
    let rv: serde_json::Value = serde_json::from_slice(&repo_r.stdout).unwrap();
    assert_eq!(rv["plan_id"], "METROFLOW-QIM-KW-PRIMARY");
    assert_eq!(rv["original_v03"], "SUPERSEDED_HISTORICAL_BLOCKED");
    assert_eq!(rv["acceptance_status"], "FAILED");
    assert_eq!(rv["scope"], "committed_repo_artifacts_only");
    assert_eq!(rv["external_q04_raw_verified"], false);
    // The v1.5.x release line (v1.5.0, and v1.5.1 since the Q10 V03 promotion) is self-contained.
    let release_line = rv["version"] == "1.5.0" || rv["version"] == "1.5.1" || rv["version"] == "1.5.2" || rv["version"] == "1.5.3" || rv["version"] == "1.5.4" || rv["version"] == "1.5.5" || rv["version"] == "1.5.6";
    if release_line {
        assert!(
            (rv["production_release_status"] == "APPROVED" && rv["release_accepted"] == true)
                || (rv["production_release_status"] == "CANDIDATE_READY"
                    && rv["release_accepted"] == false),
            "unexpected {} release status pair: {rv}",
            rv["version"]
        );
    } else {
        assert_eq!(rv["release_accepted"], false);
    }

    // Full `plan validate`: self-contained exit 0 on the v1.5.x line; fail-closed external check for < 1.5.0.
    let r = cli(&["plan", "validate", "--root", p.to_str().unwrap()]);
    if release_line {
        assert!(
            r.status.success(),
            "{} plan validate failed: {}",
            rv["version"],
            String::from_utf8_lossy(&r.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
        assert_eq!(v["plan_id"], "METROFLOW-QIM-KW-PRIMARY");
        assert_eq!(v["original_v03"], "SUPERSEDED_HISTORICAL_BLOCKED");
        assert_eq!(v["version"], rv["version"]);
        assert_eq!(v["production_release_status"], rv["production_release_status"]);
        assert_eq!(v["release_accepted"], rv["release_accepted"]);
    } else if r.status.success() {
        let v: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
        assert_eq!(v["plan_id"], "METROFLOW-QIM-KW-PRIMARY");
        assert_eq!(v["original_v03"], "SUPERSEDED_HISTORICAL_BLOCKED");
        assert_eq!(v["release_accepted"], false);
    } else {
        let err = String::from_utf8_lossy(&r.stderr);
        assert!(
            err.contains("Q04 external raw archive missing or non-canonical"),
            "unexpected plan validate failure: {err}"
        );
    }
}
