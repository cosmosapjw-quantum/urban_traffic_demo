//! Pure-Rust performance profiler, CPU idle-fraction judge, and `ABBAAB+6P` scheduler (`C06`, `A08`).
//!
//! Replaces legacy `run_c10_profile.py` completely with zero Python invocation:
//! - Parses Linux `/proc/stat` aggregate `cpu` line summing ONLY columns `0..8`
//!   (`user, nice, system, idle, iowait, irq, softirq, steal`), excluding `guest` (`col 8`)
//!   and `guest_nice` (`col 9`) which Linux already folds into `user` and `nice`.
//! - Fails closed on zero elapsed time, zero tick denominator, counter regression,
//!   or `delta_idle > delta_total`.
//! - Enforces sustained quiet gate (`idle >= 0.77`, 2 consecutive 5 s windows), sample
//!   acceptance (`idle >= 0.75`), `wall_s < 600.0`, `peak_rss_bytes < 4 GiB`, exact `A == B`
//!   `state_digests` parity, deterministic medians, and `B_over_A` / `P_over_A` ratios.
use crate::{file_sha, read_json, require, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub const DEFAULT_PRE_QUIET_MIN_IDLE: f64 = 0.77;
pub const DEFAULT_SAMPLE_MIN_IDLE: f64 = 0.75;
pub const DEFAULT_MAX_WALL_S: f64 = 600.0;
pub const DEFAULT_MAX_RSS_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub const ABBAAB_6P_SLOTS: &[&str] = &["0A", "1B", "2B", "3A", "4A", "5B", "6P"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuStat {
    /// Sum of columns `0..8` (deduplicated: excludes `guest` and `guest_nice`).
    pub total: u64,
    /// `idle (col 3) + iowait (col 4)`.
    pub idle_all: u64,
    /// Optional raw `guest (col 8) + guest_nice (col 9)` kept purely for diagnostic comparison.
    pub guest_total: u64,
}

impl CpuStat {
    pub fn legacy_naive_10col_total(self) -> u64 {
        self.total.saturating_add(self.guest_total)
    }
}

pub fn parse_proc_stat_cpu(content: &str) -> Result<CpuStat> {
    let line = content
        .lines()
        .find(|l| l.starts_with("cpu "))
        .ok_or("missing aggregate 'cpu ' line in /proc/stat")?;
    let cols: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .map(|tok| tok.parse::<u64>().map_err(|_| format!("invalid /proc/stat integer: {tok}")))
        .collect::<Result<Vec<_>>>()?;
    require(
        cols.len() >= 8,
        &format!("/proc/stat aggregate cpu line has {} cols (< 8)", cols.len()),
    )?;
    let total = cols[0..8]
        .iter()
        .try_fold(0u64, |acc, &x| acc.checked_add(x))
        .ok_or("/proc/stat total tick overflow")?;
    let idle_all = cols[3]
        .checked_add(cols[4])
        .ok_or("/proc/stat idle+iowait overflow")?;
    require(idle_all <= total, "/proc/stat idle+iowait exceeds total")?;
    let guest = cols.get(8).copied().unwrap_or(0);
    let guest_nice = cols.get(9).copied().unwrap_or(0);
    let guest_total = guest
        .checked_add(guest_nice)
        .ok_or("/proc/stat guest overflow")?;
    Ok(CpuStat {
        total,
        idle_all,
        guest_total,
    })
}

pub fn read_proc_stat_cpu() -> Result<CpuStat> {
    let s = fs::read_to_string("/proc/stat").map_err(|e| format!("read /proc/stat: {e}"))?;
    parse_proc_stat_cpu(&s)
}

pub fn compute_idle_fraction(before: CpuStat, after: CpuStat, elapsed_ns: u128) -> Result<f64> {
    require(elapsed_ns > 0, "CPU sample elapsed time must be > 0")?;
    require(
        after.total >= before.total,
        "CPU counter regression: after.total < before.total",
    )?;
    require(
        after.idle_all >= before.idle_all,
        "CPU counter regression: after.idle_all < before.idle_all",
    )?;
    let d_total = after.total - before.total;
    require(d_total > 0, "CPU sample zero denominator: delta_total == 0")?;
    let d_idle = after.idle_all - before.idle_all;
    require(
        d_idle <= d_total,
        "CPU sample invalid: delta_idle > delta_total",
    )?;
    Ok(d_idle as f64 / d_total as f64)
}

/// Diagnostic helper showing the bias of naive `sum(cols[0..10])` when `guest > 0`.
pub fn compute_legacy_naive_idle_fraction(before: CpuStat, after: CpuStat) -> Result<f64> {
    let t0 = before.legacy_naive_10col_total();
    let t1 = after.legacy_naive_10col_total();
    require(t1 > t0 && after.idle_all >= before.idle_all, "invalid naive cpu delta")?;
    Ok((after.idle_all - before.idle_all) as f64 / (t1 - t0) as f64)
}

pub fn wait_for_sustained_quiet(
    min_idle: f64,
    windows: usize,
    window_dur: Duration,
    max_attempts: usize,
) -> Result<Vec<f64>> {
    require(
        min_idle.is_finite() && (0.0..=1.0).contains(&min_idle) && windows > 0 && max_attempts > 0,
        "invalid quiet-gate parameters",
    )?;
    let mut streak = 0usize;
    let mut history = Vec::new();
    for _ in 0..max_attempts {
        let t0 = Instant::now();
        let c0 = read_proc_stat_cpu()?;
        thread::sleep(window_dur);
        let c1 = read_proc_stat_cpu()?;
        let idle = compute_idle_fraction(c0, c1, t0.elapsed().as_nanos())?;
        history.push(idle);
        if idle >= min_idle {
            streak += 1;
            if streak >= windows {
                return Ok(history);
            }
        } else {
            streak = 0;
        }
    }
    Err(format!(
        "quiet gate failed after {max_attempts} windows (min_idle={min_idle}, last={:?})",
        history.last()
    ))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleDecision {
    pub accepted: bool,
    pub discard_reason: Option<String>,
}

pub fn decide_sample_accept(
    idle_fraction: f64,
    min_idle: f64,
    exit_code: i32,
    wall_s: f64,
    max_wall_s: f64,
    peak_rss_bytes: u64,
    max_rss_bytes: u64,
) -> SampleDecision {
    if exit_code != 0 {
        return SampleDecision {
            accepted: false,
            discard_reason: Some(format!("nonzero_exit:{exit_code}")),
        };
    }
    if !idle_fraction.is_finite() || idle_fraction < min_idle {
        return SampleDecision {
            accepted: false,
            discard_reason: Some(format!("low_idle:{idle_fraction:.6}<{min_idle:.6}")),
        };
    }
    if !wall_s.is_finite() || wall_s <= 0.0 || wall_s >= max_wall_s {
        return SampleDecision {
            accepted: false,
            discard_reason: Some(format!("wall_budget:{wall_s:.6}>={max_wall_s:.6}")),
        };
    }
    if peak_rss_bytes == 0 || peak_rss_bytes >= max_rss_bytes {
        return SampleDecision {
            accepted: false,
            discard_reason: Some(format!("rss_budget:{peak_rss_bytes}>={max_rss_bytes}")),
        };
    }
    SampleDecision {
        accepted: true,
        discard_reason: None,
    }
}

pub fn median(vals: &[f64]) -> Result<f64> {
    require(!vals.is_empty(), "cannot compute median of empty slice")?;
    let mut s = vals.to_vec();
    for &x in &s {
        require(x.is_finite(), "non-finite value in median")?;
    }
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    Ok(if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    })
}

pub fn ratio(num: f64, den: f64) -> Result<f64> {
    require(
        num.is_finite() && den.is_finite() && den > 0.0,
        "invalid ratio inputs",
    )?;
    let r = num / den;
    require(r.is_finite(), "non-finite ratio result")?;
    Ok(r)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SlotAttempt {
    pub slot: String,
    pub arm: String,
    pub attempt: u32,
    pub exit_code: i32,
    pub wall_s: f64,
    pub solver_wall_s: f64,
    pub idle_fraction: f64,
    pub peak_rss_bytes: u64,
    pub state_digests_sha: Vec<(String, String)>,
    pub accepted: bool,
    pub discard_reason: Option<String>,
    pub binary_sha256: String,
    pub spec: String,
    pub out_rel: String,
}

pub fn aggregate_and_verify(
    attempts: &[SlotAttempt],
    min_idle: f64,
    max_wall_s: f64,
    max_rss_bytes: u64,
    require_full_schedule: bool,
) -> Result<Value> {
    let mut accepted_by_slot: BTreeMap<String, SlotAttempt> = BTreeMap::new();
    let mut discarded = Vec::new();
    for a in attempts {
        let dec = decide_sample_accept(
            a.idle_fraction,
            min_idle,
            a.exit_code,
            a.wall_s,
            max_wall_s,
            a.peak_rss_bytes,
            max_rss_bytes,
        );
        require(
            dec.accepted == a.accepted,
            &format!(
                "attempt {}#{} stored accepted={} contradicts Rust re-judgement {}",
                a.slot, a.attempt, a.accepted, dec.accepted
            ),
        )?;
        if dec.accepted {
            require(
                !accepted_by_slot.contains_key(&a.slot),
                &format!("duplicate accepted sample for slot {}", a.slot),
            )?;
            accepted_by_slot.insert(a.slot.clone(), a.clone());
        } else {
            discarded.push(json!({
                "slot": a.slot,
                "attempt": a.attempt,
                "idle_fraction": a.idle_fraction,
                "wall_s": a.wall_s,
                "reason": dec.discard_reason,
            }));
        }
    }
    if require_full_schedule {
        for &slot in ABBAAB_6P_SLOTS {
            require(
                accepted_by_slot.contains_key(slot),
                &format!("missing accepted sample for required slot {slot}"),
            )?;
        }
    }
    let mut walls_a = Vec::new();
    let mut walls_b = Vec::new();
    let mut walls_p = Vec::new();
    let mut ref_ab_digests: Option<&[(String, String)]> = None;
    let mut max_rss_bp = 0u64;
    let mut min_idle_acc = 1.0_f64;
    for (slot, a) in &accepted_by_slot {
        min_idle_acc = min_idle_acc.min(a.idle_fraction);
        match a.arm.as_str() {
            "A" => {
                walls_a.push(a.wall_s);
                if let Some(ref_d) = ref_ab_digests {
                    require(
                        a.state_digests_sha.as_slice() == ref_d,
                        &format!("state parity mismatch in accepted slot {slot} (arm A)"),
                    )?;
                } else {
                    ref_ab_digests = Some(&a.state_digests_sha);
                }
            }
            "B" => {
                walls_b.push(a.wall_s);
                max_rss_bp = max_rss_bp.max(a.peak_rss_bytes);
                if let Some(ref_d) = ref_ab_digests {
                    require(
                        a.state_digests_sha.as_slice() == ref_d,
                        &format!("state parity mismatch in accepted slot {slot} (arm B != A)"),
                    )?;
                } else {
                    ref_ab_digests = Some(&a.state_digests_sha);
                }
            }
            "P" => {
                walls_p.push(a.wall_s);
                max_rss_bp = max_rss_bp.max(a.peak_rss_bytes);
            }
            other => return Err(format!("unknown arm: {other}")),
        }
    }
    let med_a = if walls_a.is_empty() { None } else { Some(median(&walls_a)?) };
    let med_b = if walls_b.is_empty() { None } else { Some(median(&walls_b)?) };
    let med_p = if walls_p.is_empty() { None } else { Some(median(&walls_p)?) };
    let b_over_a = match (med_b, med_a) {
        (Some(b), Some(a)) => Some(ratio(b, a)?),
        _ => None,
    };
    let p_over_a = match (med_p, med_a) {
        (Some(p), Some(a)) => Some(ratio(p, a)?),
        _ => None,
    };
    Ok(json!({
        "schema": "metroflow.q16.perf_summary.v1",
        "slots_accepted": accepted_by_slot.keys().cloned().collect::<Vec<_>>(),
        "total_attempts": attempts.len(),
        "discarded_count": discarded.len(),
        "discarded": discarded,
        "a_eq_b_state_parity": !walls_a.is_empty() && !walls_b.is_empty(),
        "min_accepted_idle_fraction": min_idle_acc,
        "max_rss_bytes_b_or_p": max_rss_bp,
        "median_wall_s_A": med_a,
        "median_wall_s_B": med_b,
        "median_wall_s_P": med_p,
        "B_over_A": b_over_a,
        "P_over_A": p_over_a,
        "walls_A": walls_a,
        "walls_B": walls_b,
        "walls_P": walls_p,
    }))
}

fn parse_vmhwm_bytes(status_text: &str) -> Option<u64> {
    for line in status_text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kib: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return kib.checked_mul(1024);
        }
    }
    None
}

fn extract_state_digests(day_path: &Path) -> Result<Vec<(String, String)>> {
    let day = read_json(day_path)?;
    let arr = day["state_digests"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("perf receipt missing state_digests")?;
    let mut out = Vec::with_capacity(arr.len());
    for d in arr {
        let t = d["time_s"]
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or("perf digest invalid time_s")?;
        let s = d["sha256"]
            .as_str()
            .filter(|h| h.len() == 64)
            .ok_or("perf digest invalid sha256")?;
        out.push((format!("{t:.3}"), s.to_owned()));
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct PerfConfig {
    pub grid: String,
    pub bin_a: PathBuf,
    pub bin_b: PathBuf,
    pub manifest: PathBuf,
    pub mm: PathBuf,
    pub out_dir: PathBuf,
    pub horizon_s: f64,
    pub digest_times: String,
    pub spec_ab: String,
    pub spec_p: String,
    pub pre_quiet_min_idle: f64,
    pub quiet_window_ms: u64,
    pub quiet_windows: usize,
    pub sample_min_idle: f64,
    pub max_wall_s: f64,
    pub max_rss_bytes: u64,
    pub max_retries_per_slot: u32,
}

fn run_one_slot_attempt(
    cfg: &PerfConfig,
    slot: &str,
    arm: &str,
    attempt: u32,
    bin: &Path,
    bin_sha: &str,
    spec: &str,
) -> Result<SlotAttempt> {
    let rel = format!("{}_{}_try{}", cfg.grid, slot, attempt);
    let slot_dir = cfg.out_dir.join(&rel);
    fs::create_dir_all(&slot_dir).map_err(|e| e.to_string())?;
    let day_p = slot_dir.join("day.json");
    let full_spec = format!("{spec};mm={}", cfg.mm.to_string_lossy());
    let mut cmd = Command::new(bin);
    cmd.args([
        "--threads=1",
        &cfg.manifest.to_string_lossy(),
        &cfg.horizon_s.to_string(),
        &day_p.to_string_lossy(),
        &cfg.digest_times,
        &full_spec,
    ])
    .env("RAYON_NUM_THREADS", "1")
    .env_remove("METROFLOW_QIM_EVENT_FAST")
    .env_remove("METROFLOW_QIM_CYCLE_TRACE")
    .env_remove("METROFLOW_QIM_MOVE_TRACE")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let c0 = read_proc_stat_cpu()?;
    let t0 = Instant::now();
    let child = cmd.spawn().map_err(|e| format!("spawn {}: {e}", bin.display()))?;
    let pid = child.id();
    let stop = Arc::new(AtomicBool::new(false));
    let peak_vmhwm = Arc::new(AtomicU64::new(0));
    let stop_bg = Arc::clone(&stop);
    let peak_bg = Arc::clone(&peak_vmhwm);
    let status_path = format!("/proc/{pid}/status");
    let mon = thread::spawn(move || {
        while !stop_bg.load(Ordering::Relaxed) {
            if let Ok(txt) = fs::read_to_string(&status_path) {
                if let Some(b) = parse_vmhwm_bytes(&txt) {
                    peak_bg.fetch_max(b, Ordering::Relaxed);
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
    });
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let elapsed = t0.elapsed();
    let c1 = read_proc_stat_cpu()?;
    stop.store(true, Ordering::Relaxed);
    let _ = mon.join();
    fs::write(slot_dir.join("stdout.log"), &output.stdout).ok();
    fs::write(slot_dir.join("stderr.log"), &output.stderr).ok();

    let wall_s = elapsed.as_secs_f64();
    let idle_fraction = compute_idle_fraction(c0, c1, elapsed.as_nanos())?;
    let exit_code = output.status.code().unwrap_or(-1);
    let mut solver_wall_s = wall_s;
    let mut rss = peak_vmhwm.load(Ordering::Relaxed);
    let mut digests = Vec::new();
    if exit_code == 0 && day_p.is_file() {
        let day = read_json(&day_p)?;
        if let Some(sw) = day["wall_s"].as_f64().filter(|x| x.is_finite() && *x > 0.0) {
            solver_wall_s = sw;
        }
        if let Some(dr) = day["peak_rss_bytes"].as_u64() {
            rss = rss.max(dr);
        }
        digests = extract_state_digests(&day_p)?;
    }
    let dec = decide_sample_accept(
        idle_fraction,
        cfg.sample_min_idle,
        exit_code,
        wall_s,
        cfg.max_wall_s,
        rss,
        cfg.max_rss_bytes,
    );
    Ok(SlotAttempt {
        slot: slot.to_owned(),
        arm: arm.to_owned(),
        attempt,
        exit_code,
        wall_s,
        solver_wall_s,
        idle_fraction,
        peak_rss_bytes: rss,
        state_digests_sha: digests,
        accepted: dec.accepted,
        discard_reason: dec.discard_reason,
        binary_sha256: bin_sha.to_owned(),
        spec: spec.to_owned(),
        out_rel: rel,
    })
}

pub fn run_abbaab_6p(cfg: &PerfConfig) -> Result<Value> {
    fs::create_dir_all(&cfg.out_dir).map_err(|e| e.to_string())?;
    let sha_a = file_sha(&cfg.bin_a)?;
    let sha_b = file_sha(&cfg.bin_b)?;
    let ledger_p = cfg.out_dir.join("attempts.jsonl");
    let mut attempts: Vec<SlotAttempt> = Vec::new();
    if ledger_p.is_file() {
        let f = fs::File::open(&ledger_p).map_err(|e| e.to_string())?;
        for line in BufReader::new(f).lines() {
            let s = line.map_err(|e| e.to_string())?;
            if !s.trim().is_empty() {
                let row: SlotAttempt = serde_json::from_str(&s).map_err(|e| e.to_string())?;
                attempts.push(row);
            }
        }
    }
    for &slot in ABBAAB_6P_SLOTS {
        if attempts.iter().any(|x| x.slot == slot && x.accepted) {
            continue;
        }
        let arm = &slot[1..2];
        let (bin, sha, spec) = match arm {
            "A" => (&cfg.bin_a, sha_a.as_str(), cfg.spec_ab.as_str()),
            "B" => (&cfg.bin_b, sha_b.as_str(), cfg.spec_ab.as_str()),
            "P" => (&cfg.bin_b, sha_b.as_str(), cfg.spec_p.as_str()),
            _ => unreachable!(),
        };
        let mut ok = false;
        let start_try = attempts
            .iter()
            .filter(|x| x.slot == slot)
            .map(|x| x.attempt)
            .max()
            .unwrap_or(0)
            + 1;
        for attempt in start_try..(start_try + cfg.max_retries_per_slot) {
            let _quiet = wait_for_sustained_quiet(
                cfg.pre_quiet_min_idle,
                cfg.quiet_windows,
                Duration::from_millis(cfg.quiet_window_ms),
                60,
            )?;
            let row = run_one_slot_attempt(cfg, slot, arm, attempt, bin, sha, spec)?;
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&ledger_p)
                .map_err(|e| e.to_string())?;
            writeln!(f, "{}", serde_json::to_string(&row).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let acc = row.accepted;
            attempts.push(row);
            if acc {
                ok = true;
                break;
            }
        }
        require(ok, &format!("slot {slot} exhausted retries without accepted sample"))?;
    }
    let summary = aggregate_and_verify(
        &attempts,
        cfg.sample_min_idle,
        cfg.max_wall_s,
        cfg.max_rss_bytes,
        true,
    )?;
    let out = json!({
        "schema": "metroflow.q16.perf_report.v1",
        "grid": cfg.grid,
        "bin_a_sha256": sha_a,
        "bin_b_sha256": sha_b,
        "spec_ab": cfg.spec_ab,
        "spec_p": cfg.spec_p,
        "pre_quiet_min_idle": cfg.pre_quiet_min_idle,
        "sample_min_idle": cfg.sample_min_idle,
        "max_wall_s": cfg.max_wall_s,
        "max_rss_bytes": cfg.max_rss_bytes,
        "summary": summary,
        "attempts": attempts,
    });
    fs::write(
        cfg.out_dir.join("summary.json"),
        serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Pure-Rust fresh-vs-cache-hit verification timing using `metroflow qim-exec-replay` directly.
pub fn measure_fresh_vs_hit_replay(
    bin_dir: &Path,
    manifest: &Path,
    mm: &Path,
    until_s: f64,
    digest_times: &str,
    cache_dir: &Path,
) -> Result<Value> {
    let mf = bin_dir.join("metroflow");
    let run = |isolated: bool| -> Result<(f64, bool)> {
        let mut cmd = Command::new(&mf);
        cmd.args([
            "--bin-dir",
            &bin_dir.to_string_lossy(),
            "qim-exec-replay",
            "--manifest",
            &manifest.to_string_lossy(),
            "--mm",
            &mm.to_string_lossy(),
            "--until",
            &until_s.to_string(),
            "--digest-times",
            digest_times,
            "--cache-dir",
            &cache_dir.to_string_lossy(),
        ]);
        if isolated {
            cmd.arg("--isolated");
        }
        let t0 = Instant::now();
        let out = cmd.output().map_err(|e| e.to_string())?;
        let wall = t0.elapsed().as_secs_f64();
        require(
            out.status.success(),
            &format!("replay timing failed: {}", String::from_utf8_lossy(&out.stderr)),
        )?;
        let j: Value = crate::parse_json_strict_bytes(&out.stdout)?;
        Ok((wall, j["reused"].as_bool().unwrap_or(false)))
    };
    let (fresh_populate_s, reused0) = run(false)?;
    let (hit_verify_s, reused1) = run(false)?;
    let (isolated_fresh_s, reused2) = run(true)?;
    require(!reused0 && reused1 && !reused2, "unexpected cache reuse flags during timing")?;
    Ok(json!({
        "until_s": until_s,
        "fresh_populate_s": fresh_populate_s,
        "cache_hit_verify_s": hit_verify_s,
        "isolated_fresh_s": isolated_fresh_s,
    }))
}

/// CLI entrypoint shared by `metroflow qim-profile` and `metroflow-q16-perf`.
pub fn cli_main(args: &[String]) -> Result<Value> {
    let mode = args.first().map(String::as_str).ok_or("usage: qim-profile <selftest|run|reaggregate|replay-bench> ...")?;
    match mode {
        "selftest" => {
            let s0 = parse_proc_stat_cpu("cpu 100 10 20 800 50 5 10 5 40 10\n")?;
            let s1 = parse_proc_stat_cpu("cpu 120 10 25 950 55 5 10 5 55 15\n")?;
            let dedup = compute_idle_fraction(s0, s1, 1_000_000)?;
            let naive = compute_legacy_naive_idle_fraction(s0, s1)?;
            let c_stat = read_proc_stat_cpu()?;
            Ok(json!({
                "schema": "metroflow.q16.perf_selftest.v1",
                "dedup_idle": dedup,
                "naive_10col_idle": naive,
                "guest_double_count_bias": dedup - naive,
                "host_proc_stat_total": c_stat.total,
                "host_proc_stat_guest_total": c_stat.guest_total,
                "python_used": false
            }))
        }
        "reaggregate" => {
            require(args.len() >= 2, "usage: qim-profile reaggregate SUMMARY_JSON [--partial]")?;
            let partial = args.iter().any(|x| x == "--partial");
            let doc = read_json(Path::new(&args[1]))?;
            let attempts: Vec<SlotAttempt> = serde_json::from_value(doc["attempts"].clone())
                .map_err(|e| format!("invalid attempts array: {e}"))?;
            let min_idle = doc["sample_min_idle"].as_f64().unwrap_or(DEFAULT_SAMPLE_MIN_IDLE);
            let max_wall = doc["max_wall_s"].as_f64().unwrap_or(DEFAULT_MAX_WALL_S);
            let max_rss = doc["max_rss_bytes"].as_u64().unwrap_or(DEFAULT_MAX_RSS_BYTES);
            aggregate_and_verify(&attempts, min_idle, max_wall, max_rss, !partial)
        }
        "replay-bench" => {
            let mut bin_dir = None;
            let mut manifest = None;
            let mut mm = None;
            let mut until_s = None;
            let mut digest_times = String::new();
            let mut cache_dir = None;
            let mut i = 1usize;
            while i < args.len() {
                require(i + 1 < args.len(), &format!("missing value for {}", args[i]))?;
                match args[i].as_str() {
                    "--bin-dir" => bin_dir = Some(PathBuf::from(&args[i + 1])),
                    "--manifest" => manifest = Some(PathBuf::from(&args[i + 1])),
                    "--mm" => mm = Some(PathBuf::from(&args[i + 1])),
                    "--until" => until_s = Some(args[i + 1].parse::<f64>().map_err(|_| "bad --until")?),
                    "--digest-times" => digest_times = args[i + 1].clone(),
                    "--cache-dir" => cache_dir = Some(PathBuf::from(&args[i + 1])),
                    other => return Err(format!("unknown option: {other}")),
                }
                i += 2;
            }
            measure_fresh_vs_hit_replay(
                &bin_dir.ok_or("missing --bin-dir")?,
                &manifest.ok_or("missing --manifest")?,
                &mm.ok_or("missing --mm")?,
                until_s.ok_or("missing --until")?,
                &digest_times,
                &cache_dir.ok_or("missing --cache-dir")?,
            )
        }
        "run" => {
            let mut grid = None;
            let mut bin_a = None;
            let mut bin_b = None;
            let mut manifest = None;
            let mut mm = None;
            let mut out_dir = None;
            let mut horizon_s = 86400.0;
            let mut digest_times = "28800,43200,64800,86400".to_owned();
            let mut spec_ab =
                "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;cycle_guard=off"
                    .to_owned();
            let mut spec_p =
                "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors"
                    .to_owned();
            let mut pre_quiet_min_idle = DEFAULT_PRE_QUIET_MIN_IDLE;
            let mut quiet_window_ms = 5000u64;
            let mut quiet_windows = 2usize;
            let mut sample_min_idle = DEFAULT_SAMPLE_MIN_IDLE;
            let mut max_wall_s = DEFAULT_MAX_WALL_S;
            let mut max_rss_bytes = DEFAULT_MAX_RSS_BYTES;
            let mut max_retries = 8u32;
            let mut i = 1usize;
            while i < args.len() {
                require(i + 1 < args.len(), &format!("missing value for {}", args[i]))?;
                let v = &args[i + 1];
                match args[i].as_str() {
                    "--grid" => grid = Some(v.clone()),
                    "--bin-a" => bin_a = Some(PathBuf::from(v)),
                    "--bin-b" => bin_b = Some(PathBuf::from(v)),
                    "--manifest" => manifest = Some(PathBuf::from(v)),
                    "--mm" => mm = Some(PathBuf::from(v)),
                    "--out-dir" => out_dir = Some(PathBuf::from(v)),
                    "--horizon" => horizon_s = v.parse().map_err(|_| "bad --horizon")?,
                    "--digest-times" => digest_times = v.clone(),
                    "--spec-ab" => spec_ab = v.clone(),
                    "--spec-p" => spec_p = v.clone(),
                    "--pre-quiet-min-idle" => pre_quiet_min_idle = v.parse().map_err(|_| "bad --pre-quiet-min-idle")?,
                    "--quiet-window-ms" => quiet_window_ms = v.parse().map_err(|_| "bad --quiet-window-ms")?,
                    "--quiet-windows" => quiet_windows = v.parse().map_err(|_| "bad --quiet-windows")?,
                    "--sample-min-idle" => sample_min_idle = v.parse().map_err(|_| "bad --sample-min-idle")?,
                    "--max-wall-s" => max_wall_s = v.parse().map_err(|_| "bad --max-wall-s")?,
                    "--max-rss-bytes" => max_rss_bytes = v.parse().map_err(|_| "bad --max-rss-bytes")?,
                    "--max-retries" => max_retries = v.parse().map_err(|_| "bad --max-retries")?,
                    other => return Err(format!("unknown option: {other}")),
                }
                i += 2;
            }
            let cfg = PerfConfig {
                grid: grid.ok_or("missing --grid")?,
                bin_a: bin_a.ok_or("missing --bin-a")?,
                bin_b: bin_b.ok_or("missing --bin-b")?,
                manifest: manifest.ok_or("missing --manifest")?,
                mm: mm.ok_or("missing --mm")?,
                out_dir: out_dir.ok_or("missing --out-dir")?,
                horizon_s,
                digest_times,
                spec_ab,
                spec_p,
                pre_quiet_min_idle,
                quiet_window_ms,
                quiet_windows,
                sample_min_idle,
                max_wall_s,
                max_rss_bytes,
                max_retries_per_slot: max_retries,
            };
            run_abbaab_6p(&cfg)
        }
        other => Err(format!("unknown qim-profile subcommand: {other}")),
    }
}
