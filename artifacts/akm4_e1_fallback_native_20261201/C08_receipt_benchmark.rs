//! C8 fresh-process full-receipt audit benchmark. Rust owns orchestration and timing.
//! Usage: C08_receipt_benchmark ABSOLUTE_REPO_ROOT NEW_OUTPUT_DIRECTORY
//! The output directory must not exist: prior raw results are never overwritten.
//! Full receipt semantics matched; native also rejects malformed cardinality/overflow.
//! Includes parsing, pinning, all source visits, audits and stdout serialization.
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const PY_REL: &str = "artifacts/akm3_k06_timetable_20261129/C09_independent.py";
const FROZEN_REL: &str = "artifacts/akm3_k06_timetable_20261129/C09_independent.json";
const PY_SHA: &str = "a902aec0a1b43cef36d5bcd064525309e9aead35d7546abe3e38f9dca26d3526";
const FROZEN_SHA: &str = "cb733607cb4ac42c8636d67a0e92c65b8351135d9ffbd4f1321b26cdc6d0853d";
const MODES: [&str; 5] = [
    "python_archival",
    "native_scalar_w1",
    "native_auto_w1",
    "native_auto_w2",
    "native_auto_w4",
];
const REPEATS: usize = 5;

fn fail_context<E: std::fmt::Display>(what: &str, error: E) -> String {
    format!("{what}: {error}")
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| fail_context("JSON", e))?;
    fs::write(path, bytes).map_err(|e| fail_context("write JSON", e))
}

fn checksum(path: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg("--")
        .arg(path)
        .output()
        .map_err(|e| fail_context("sha256sum launch", e))?;
    if !output.status.success() {
        return Err(format!(
            "sha256sum {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8(output.stdout).map_err(|e| fail_context("SHA UTF8", e))?;
    let digest = text.split_whitespace().next().ok_or("missing SHA")?;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid SHA output".into());
    }
    Ok(digest.to_owned())
}

fn require_checksum(path: &Path, expected: &str) -> Result<String, String> {
    let got = checksum(path)?;
    if got != expected {
        return Err(format!(
            "immutable input changed at {}: expected {expected}, got {got}",
            path.display()
        ));
    }
    Ok(got)
}

fn process_text(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(out) if out.status.success() => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            text.trim().to_owned()
        }
        Ok(out) => format!("UNAVAILABLE: status {:?}", out.status.code()),
        Err(error) => format!("UNAVAILABLE: {error}"),
    }
}

fn avx2_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

fn time_field(text: &str, key: &str) -> Result<u64, String> {
    let prefix = format!("{key}=");
    text.lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .ok_or_else(|| format!("missing GNU time field {key}"))?
        .parse::<u64>()
        .map_err(|e| fail_context("GNU time integer", e))
}

fn median(values: &[u64]) -> u64 {
    let mut ordered = values.to_vec();
    ordered.sort_unstable();
    ordered[ordered.len() / 2]
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: C08_receipt_benchmark ABSOLUTE_REPO_ROOT NEW_OUTPUT_DIRECTORY".into());
    }
    let root = fs::canonicalize(&args[1]).map_err(|e| fail_context("repo root", e))?;
    let output_dir = PathBuf::from(&args[2]);
    if !output_dir.is_absolute() {
        return Err("output directory must be absolute".into());
    }
    let python = root.join(PY_REL);
    let frozen = root.join(FROZEN_REL);
    let native = root.join("target/release/metroflow-akm3-k06");
    let python_sha = require_checksum(&python, PY_SHA)?;
    let frozen_sha = require_checksum(&frozen, FROZEN_SHA)?;
    let native_sha = checksum(&native)?;
    let frozen_bytes = fs::read(&frozen).map_err(|e| fail_context("frozen output read", e))?;
    let expected: Value =
        serde_json::from_slice(&frozen_bytes).map_err(|e| fail_context("frozen JSON", e))?;
    if expected["status"] != "VERIFIED_SCOPED" || expected["original_cohorts"] != 153036 {
        return Err("frozen full-audit contract changed".into());
    }
    let input_paths = [
        "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json",
        "artifacts/akm2_g06_service_certificate_20261129/C07_service.json",
        "artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json",
        "artifacts/akm3_k06_timetable_20261129/C07_matrix.json",
    ];
    let input_pins = [
        "2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3",
        "f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175",
        "96e70c586082c3f9f29158f54fdc182319a01165785400b15defc5127dfbc7b6",
        "a511ba481344f6dcaf27ff6f0517344a80ca4ddc386f942c29d44a76399c5fba",
    ];
    for (path, pin) in input_paths.iter().zip(input_pins) { require_checksum(&root.join(path), pin)?; }
    // create_dir, not create_dir_all, prevents accidental overwrite on retries.
    fs::create_dir(&output_dir).map_err(|e| fail_context("new output directory", e))?;
    let start_unix_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| fail_context("wall clock", e))?
        .as_secs();
    let cpu = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("model name"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "UNAVAILABLE".to_owned());
    let meta = json!({
        "schema": "metroflow_k06_receipt_fresh_process_benchmark_v1",
        "root": root,
        "output_directory": output_dir,
        "start_unix_s": start_unix_s,
        "repeats_per_mode": REPEATS,
        "modes": MODES,
        "order": "cyclic rotation; mode index = (repeat + slot) mod 5",
        "timing": "Rust Instant around /usr/bin/time child and complete output capture; includes process startup and wrapper",
        "rss": "GNU time max_rss_kib for measured child",
        "comparison_scope": "same complete195-line independent receipt audit; native additionally rejects truncation, overflow and ambiguous route costs; all153036cohorts visited",
        "input_sha256": {
            "archival_python": python_sha,
            "frozen_output": frozen_sha,
            "native_binary": native_sha,
            "source_paths": input_paths, "source_pins": input_pins
        },
        "host": {
            "uname": process_text("uname", &["-a"]),
            "cpu": cpu,
            "available_parallelism": std::thread::available_parallelism().map(|n| n.get()).ok(),
            "avx2": avx2_available(),
            "rustc": process_text("rustc", &["-V"]),
            "python": process_text("python3", &["--version"])
        }
    });
    write_json(&output_dir.join("metadata.json"), &meta)?;
    let mut journal =
        File::create(output_dir.join("runs.jsonl")).map_err(|e| fail_context("journal", e))?;
    let mut runs = Vec::<Value>::with_capacity(REPEATS * MODES.len());
    let mut native_reference: Option<Vec<u8>> = None;
    let mut native_reference_file: Option<String> = None;

    for repeat in 0..REPEATS {
        for slot in 0..MODES.len() {
            let mode_index = (repeat + slot) % MODES.len();
            let mode = MODES[mode_index];
            let stem = format!("repeat_{:02}_slot_{:02}_{mode}", repeat + 1, slot + 1);
            let stdout_name = format!("{stem}.stdout.json");
            let stderr_name = format!("{stem}.stderr.txt");
            let time_name = format!("{stem}.time.txt");
            let time_path = output_dir.join(&time_name);
            let mut argv = if mode_index == 0 {
                { let mut v=vec!["python3".to_owned(), python.to_string_lossy().into_owned()]; v.extend(input_paths.iter().map(|x| root.join(x).to_string_lossy().into_owned())); v }
            } else {
                let (workers, vector_mode) = match mode_index {
                    1 => ("1", "scalar"),
                    2 => ("1", "auto"),
                    3 => ("2", "auto"),
                    4 => ("4", "auto"),
                    _ => unreachable!(),
                };
                vec![
                    native.to_string_lossy().into_owned(),
                    "audit-receipt".to_owned(),
                    root.join(input_paths[0]).to_string_lossy().into_owned(),
                    root.join(input_paths[1]).to_string_lossy().into_owned(),
                    root.join(input_paths[2]).to_string_lossy().into_owned(),
                    root.join(input_paths[3]).to_string_lossy().into_owned(),
                    workers.to_owned(),
                    vector_mode.to_owned(),
                ]
            };
            let mut command = Command::new("/usr/bin/time");
            command
                .current_dir(&root)
                .args(["-f", "max_rss_kib=%M\nexit=%x\nelapsed_s=%e", "-o"])
                .arg(&time_path)
                .args(&argv);
            let started = Instant::now();
            let output = command.output().map_err(|e| {
                fail_context(&format!("launch repeat {} mode {mode}", repeat + 1), e)
            })?;
            let elapsed = started.elapsed();
            let wall_ns =
                u64::try_from(elapsed.as_nanos()).map_err(|e| fail_context("wall ns", e))?;
            fs::write(output_dir.join(&stdout_name), &output.stdout)
                .map_err(|e| fail_context("raw stdout", e))?;
            fs::write(output_dir.join(&stderr_name), &output.stderr)
                .map_err(|e| fail_context("raw stderr", e))?;
            let raw_time =
                fs::read_to_string(&time_path).map_err(|e| fail_context("raw GNU time", e))?;
            let rss = time_field(&raw_time, "max_rss_kib")?;
            let time_exit = time_field(&raw_time, "exit")?;
            let semantic = serde_json::from_slice::<Value>(&output.stdout)
                .map(|value| value == expected)
                .unwrap_or(false);
            let native_bytes_equal = if mode_index == 0 {
                None
            } else if let Some(reference) = &native_reference {
                Some(reference == &output.stdout)
            } else {
                native_reference = Some(output.stdout.clone());
                native_reference_file = Some(stdout_name.clone());
                Some(true)
            };
            let success = output.status.success()
                && time_exit == 0
                && semantic
                && native_bytes_equal.unwrap_or(true);
            // Keep a failed completed run in the journal before stopping.
            let row = json!({
                "repeat": repeat + 1,
                "slot": slot + 1,
                "mode": mode,
                "argv": std::mem::take(&mut argv),
                "wall_ns": wall_ns,
                "peak_rss_kib": rss,
                "exit_code": output.status.code(),
                "gnu_time_exit": time_exit,
                "semantic_identity": semantic,
                "native_byte_identity": native_bytes_equal,
                "stdout_file": stdout_name,
                "stderr_file": stderr_name,
                "time_file": time_name
            });
            writeln!(journal, "{row}").map_err(|e| fail_context("journal append", e))?;
            journal
                .flush()
                .map_err(|e| fail_context("journal flush", e))?;
            runs.push(row);
            if !success {
                return Err(format!(
                    "benchmark identity/execution failure repeat {} mode {mode}; raw files retained",
                    repeat + 1
                ));
            }
        }
    }
    for (path, pin) in input_paths.iter().zip(input_pins) { require_checksum(&root.join(path), pin)?; }
    let python_after = require_checksum(&python, PY_SHA)?;
    let frozen_after = require_checksum(&frozen, FROZEN_SHA)?;
    let native_after = require_checksum(&native, &native_sha)?;
    let mut modes = Vec::with_capacity(MODES.len());
    for mode in MODES {
        let rows: Vec<&Value> = runs.iter().filter(|row| row["mode"] == mode).collect();
        if rows.len() != REPEATS {
            return Err(format!("incomplete repetition count for {mode}"));
        }
        let walls: Vec<u64> = rows
            .iter()
            .map(|row| row["wall_ns"].as_u64().unwrap())
            .collect();
        let rss: Vec<u64> = rows
            .iter()
            .map(|row| row["peak_rss_kib"].as_u64().unwrap())
            .collect();
        modes.push(json!({
            "mode": mode,
            "repeats": rows.len(),
            "wall_ns": walls,
            "peak_rss_kib": rss,
            "median_wall_ns": median(&walls),
            "median_peak_rss_kib": median(&rss)
        }));
    }
    let summary = json!({
        "schema": "metroflow_k06_receipt_fresh_process_benchmark_v1",
        "status": "MATCHED_COMPATIBILITY_OUTPUT",
        "scope": meta["comparison_scope"],
        "timing": meta["timing"],
        "repeats_per_mode": REPEATS,
        "processes": runs.len(),
        "semantic_matches": runs.iter().filter(|r| r["semantic_identity"] == true).count(),
        "native_byte_matches": runs.iter().filter(|r| r["native_byte_identity"] == true).count(),
        "native_reference_file": native_reference_file,
        "input_sha256_after": {
            "archival_python": python_after,
            "frozen_output": frozen_after,
            "native_binary": native_after
        },
        "modes": modes,
        "runs": runs
    });
    write_json(&output_dir.join("summary.json"), &summary)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).map_err(|e| fail_context("summary JSON", e))?
    );
    Ok(())
}
