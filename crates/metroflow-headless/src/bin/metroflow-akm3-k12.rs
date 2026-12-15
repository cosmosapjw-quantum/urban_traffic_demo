//! K12 supervised native full day. No scientific Python path or model change.
use metroflow_headless::akm3::dynamic_carriers::original_preflight as k11;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
#[path = "metroflow-akm3-k12/heldout.rs"]
mod heldout;
const CAP: u64 = 6 * 1024u64.pow(3);
const RSS: u64 = 8 * 1024u64.pow(3);
const WALL: u64 = 7200;
const MAX_RECEIPT: u64 = 4 * 1024 * 1024;
const INPUT: &str = "18440444f0f78f3435abff6360b36369917000dc9eee0847bb9de7fd4acc128d";
const K11_SHA: &str = "4fd4583a9da195fb7e0e7b0215cfa19a2491511e62387f585aaf56660485eb1f";
const CUT_SHA: &str = "5f0ee4eab077cdfadfc03402412b799280cd5259fc8d32e5f002b2ec5d952035";
const PHYS_KEYS: &[&str] = &[
    "tick",
    "time_s",
    "state_sha256",
    "canonical_state_bytes",
    "input_sha256",
    "car",
    "bus",
    "cargo",
    "runs",
    "rank",
    "links_used",
    "links_occupied",
    "events",
    "span_rows",
    "source_unassessed_q",
];
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn req(b: bool, msg: &str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn hash(p: &Path) -> Result<String> {
    let mut f = File::open(p).map_err(err)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn read(p: &Path) -> Result<Value> {
    req(
        fs::metadata(p).map_err(err)?.len() <= MAX_RECEIPT,
        "receipt size cap",
    )?;
    serde_json::from_reader(BufReader::new(File::open(p).map_err(err)?)).map_err(err)
}
fn atomic(p: &Path, v: &Value) -> Result<()> {
    let t = p.with_extension("stage");
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&t)
        .map_err(err)?;
    serde_json::to_writer(&mut f, v).map_err(err)?;
    f.write_all(b"\n").and_then(|_| f.sync_all()).map_err(err)?;
    fs::rename(&t, p).map_err(err)?;
    File::open(p.parent().unwrap_or(Path::new(".")))
        .and_then(|f| f.sync_all())
        .map_err(err)
}
#[cfg(target_os = "linux")]
fn impose_cap() -> Result<u64> {
    // Set the soft address-space limit only downward, inherited by children.
    let mut l = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_AS, &mut l) } != 0 {
        return Err(err(std::io::Error::last_os_error()));
    }
    l.rlim_cur = l.rlim_cur.min(l.rlim_max).min(CAP as libc::rlim_t);
    if unsafe { libc::setrlimit(libc::RLIMIT_AS, &l) } != 0 {
        return Err(err(std::io::Error::last_os_error()));
    }
    k11::address_cap()
}
#[cfg(not(target_os = "linux"))]
fn impose_cap() -> Result<u64> {
    Err("Linux RLIMIT_AS required".into())
}
#[derive(Debug, serde::Serialize)]
struct ChildOutcome {
    success: bool,
    timed_out: bool,
    exit_code: Option<i32>,
    signal: Option<i32>,
    wall_s: f64,
}
fn launch(mut c: Command, stdout: &Path, stderr: &Path, limit: Duration) -> Result<ChildOutcome> {
    c.stdout(Stdio::from(File::create_new(stdout).map_err(err)?))
        .stderr(Stdio::from(File::create_new(stderr).map_err(err)?));
    let start = Instant::now();
    let mut child = c.spawn().map_err(err)?;
    let (status, timed_out) = loop {
        if let Some(s) = child.try_wait().map_err(err)? {
            break (s, false);
        }
        if start.elapsed() >= limit {
            child.kill().map_err(err)?;
            break (child.wait().map_err(err)?, true);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    #[cfg(unix)]
    let signal = {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    };
    #[cfg(not(unix))]
    let signal = None;
    Ok(ChildOutcome {
        success: status.success() && !timed_out,
        timed_out,
        exit_code: status.code(),
        signal,
        wall_s: start.elapsed().as_secs_f64(),
    })
}
fn valid_resources(v: &Value) -> bool {
    v["address_space_limit_bytes"]
        .as_u64()
        .is_some_and(|n| n > 0 && n <= CAP)
        && v["peak_as_bytes"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= CAP)
        && v["peak_rss_bytes"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= RSS)
}
fn match_phase(a: &Value, b: &Value) -> bool {
    PHYS_KEYS.iter().all(|&k| {
        a.get(k)
            .is_some_and(|v| !v.is_null() && b.get(k) == Some(v))
    })
}
fn verify_run(v: &Value, start: u64) -> Result<()> {
    req(
        v["status"] == "WEIGHTED_PREFIX_EXECUTED_SCOPED"
            && v["model_identity"] == k11::MODEL
            && v["plan"]["input_sha"] == INPUT
            && v["start_s"].as_f64() == Some(start as f64)
            && v["time_s"] == 86400
            && v["original_transport_ticks"] == 0
            && v["release_accepted"] == false
            && v["python_runtime_dependency"] == "none",
        "full day source or clock mismatch",
    )?;
    let n = (86400 - start) * 8;
    let ex = v["executed_steps"].as_u64().ok_or("executed steps")?;
    let skip = v["skipped_steps"].as_u64().ok_or("skipped steps")?;
    req(
        v["logical_steps"] == n && ex.checked_add(skip) == Some(n) && valid_resources(v),
        "logical steps or resource limit",
    )?;
    let rows = v["phases"].as_array().ok_or("phase array")?;
    let mut prev = start;
    let (mut e, mut s) = (0u64, 0u64);
    for r in rows {
        let end = r["tick"].as_u64().ok_or("phase tick")?;
        req(
            end % 32 == 0
                && end / 32 > prev
                && r["time_s"].as_f64() == Some(end as f64 / 32.)
                && r["phase_start_s"].as_f64() == Some(prev as f64),
            "phase continuity",
        )?;
        let a = r["executed_steps"].as_u64().ok_or("phase executed")?;
        let b = r["skipped_steps"].as_u64().ok_or("phase skipped")?;
        req(
            a.checked_add(b) == Some((end / 32 - prev) * 8),
            "phase step census",
        )?;
        e = e.checked_add(a).ok_or("step overflow")?;
        s = s.checked_add(b).ok_or("step overflow")?;
        prev = end / 32;
    }
    req(prev == 86400 && e == ex && s == skip, "phase total")
}
fn inputs(g: &Path, k: &Path, p: &Path, k11p: &Path) -> Result<k11::PreflightPlan> {
    req(hash(k11p)? == K11_SHA, "K11 disposition identity")?;
    let out = k11::build(
        &fs::read(g).map_err(err)?,
        &fs::read(k).map_err(err)?,
        &fs::read(p).map_err(err)?,
        4,
    )?;
    let v = k11::plan_receipt(&out)?;
    req(
        v["input_sha"] == INPUT
            && v["census"]["source_population"] == 100000
            && v["links"] == 1586
            && v["runs"] == 304672,
        "K11 selected plan differs",
    )?;
    Ok(out)
}
fn worker(mode: &str, g: &Path, k: &Path, p: &Path, k11p: &Path, out: &Path) -> Result<Value> {
    let begin = Instant::now();
    let cap = k11::address_cap()?;
    let plan = inputs(g, k, p, k11p)?;
    let prep = begin.elapsed().as_secs_f64();
    let (mut v, cp) = match mode {
        "full" => {
            let cp = out.join("full.bin");
            let v = k11::execute_prefix_with_cut(
                plan,
                86400,
                &cp,
                None,
                &out.join("full.progress.jsonl"),
                true,
                Some(&out.join("cut20.bin")),
            )?;
            (v, cp)
        }
        "replay" => {
            let cp = out.join("replay.bin");
            let cut = out.join("cut20.bin");
            req(hash(&cut)? == CUT_SHA, "cut binding differs")?;
            let v = k11::execute_prefix(
                plan,
                86400,
                &cp,
                Some(&cut),
                &out.join("replay.progress.jsonl"),
                true,
            )?;
            (v, cp)
        }
        "recover-full" | "recover-replay" => {
            let cp = out.join(if mode == "recover-full" {
                "full.bin"
            } else {
                "replay.bin"
            });
            let v = k11::recover_terminal(plan, &cp)?;
            (v, cp)
        }
        "inspect" => {
            let cp = out.join("full.bin");
            let v = k11::recover(plan, &cp)?;
            (v, cp)
        }
        "probe" => {
            let v = k11::plan_receipt(&plan)?;
            return Ok(
                json!({"status":"PINNED_PLAN_REPRODUCED","plan":v,"address_space_limit_bytes":cap,"total_s":begin.elapsed().as_secs_f64(),"release_accepted":false}),
            );
        }
        _ => return Err("unknown worker mode".into()),
    };
    v["prepare_s"] = json!(prep);
    v["checkpoint_sha256"] = json!(hash(&cp)?);
    v["checkpoint_file_bytes"] = json!(fs::metadata(&cp).map_err(err)?.len());
    v["total_s"] = json!(begin.elapsed().as_secs_f64());
    Ok(v)
}
fn child(mode: &str, args: &[PathBuf; 5], limit: Duration) -> Result<ChildOutcome> {
    let mut c = Command::new(std::env::current_exe().map_err(err)?);
    c.arg("worker").arg(mode).args(args);
    launch(
        c,
        &args[4].join(format!("{mode}.json")),
        &args[4].join(format!("{mode}.stderr")),
        limit,
    )
}
fn campaign(args: [PathBuf; 5]) -> Result<Value> {
    let cap = impose_cap()?;
    let begin = Instant::now();
    let out = &args[4];
    fs::create_dir(out).map_err(err)?;
    let exe = std::env::current_exe().map_err(err)?;
    let before = args[..4]
        .iter()
        .map(|p| hash(p))
        .collect::<Result<Vec<_>>>()?;
    let binary = hash(&exe)?;
    let mut r = json!({"schema":"metroflow_akm3_k12_campaign_v0","status":"RUNNING","model_identity":k11::MODEL,"input_sha256":INPUT,"source_files_sha256":before,"executable_sha256":binary,"address_space_limit_bytes":cap,"wall_limit_s":WALL,"full_run_attempts":0,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,"research_full_day_verified":false,"children":{}});
    let result_path = out.join("RECEIPT.json");
    atomic(&result_path, &r)?;
    let execution = (|| -> Result<()> {
        req(before[3] == K11_SHA, "K11 disposition pin")?;
        let previous = read(&args[3])?;
        let want = previous["weighted_prefix"]["phases"]
            .as_array()
            .ok_or("K11 phases")?;
        r["stage"] = json!("full");
        r["full_run_attempts"] = json!(1);
        atomic(&result_path, &r)?;
        let remain = Duration::from_secs(WALL)
            .checked_sub(begin.elapsed())
            .ok_or("full deadline exhausted")?;
        let f = child("full", &args, remain)?;
        r["children"]["full"] = json!(f);
        if !f.success {
            return Err(if f.timed_out {
                "full wall timeout"
            } else {
                "full child nonzero"
            }
            .into());
        }
        let full = read(&out.join("full.json"))?;
        verify_run(&full, 0)?;
        req(
            hash(&out.join("full.bin"))?
                == full["checkpoint_sha256"].as_str().ok_or("full hash")?,
            "full checkpoint bytes",
        )?;
        req(
            hash(&out.join("cut20.bin"))? == CUT_SHA,
            "same-run cut differs from K11",
        )?;
        let phases = full["phases"].as_array().ok_or("full phases")?;
        req(
            phases.len() == want.len() + 1
                && want.iter().zip(phases).all(|(a, b)| match_phase(a, b)),
            "prior phase state mismatch",
        )?;
        let elapsed = begin.elapsed().as_secs_f64();
        req(elapsed <= WALL as f64, "full wall limit")?;
        r["full_elapsed_including_preparation_io_validation_s"] = json!(elapsed);
        r["full"] = full;
        r["same_k11_phase_states"] = json!(want.len());
        r["cut20_sha256"] = json!(CUT_SHA);
        r["stage"] = json!("replay");
        atomic(&result_path, &r)?;
        let z = child("replay", &args, Duration::from_secs(240))?;
        r["children"]["replay"] = json!(z);
        if !z.success {
            return Err(if z.timed_out {
                "replay timeout"
            } else {
                "replay child nonzero"
            }
            .into());
        }
        let replay = read(&out.join("replay.json"))?;
        verify_run(&replay, 72000)?;
        req(
            hash(&out.join("replay.bin"))?
                == r["full"]["checkpoint_sha256"].as_str().ok_or("full hash")?
                && replay["checkpoint_sha256"] == r["full"]["checkpoint_sha256"],
            "replay final byte mismatch",
        )?;
        req(
            match_phase(
                r["full"]["phases"].as_array().unwrap().last().unwrap(),
                replay["phases"].as_array().unwrap().last().unwrap(),
            ),
            "replay final state mismatch",
        )?;
        r["replay"] = replay;
        r["checkpoint_bytes_equal"] = json!(true);
        r["stage"] = json!("recovery");
        atomic(&result_path, &r)?;
        for mode in ["recover-full", "recover-replay"] {
            let z = child(mode, &args, Duration::from_secs(120))?;
            r["children"][mode] = json!(z);
            req(z.success, "terminal recovery child nonzero")?;
            let v = read(&out.join(format!("{mode}.json")))?;
            req(
                v["status"] == "RECOVERED_FULL_DAY_RESEARCH_ONLY"
                    && v["time_s"] == 86400
                    && v["checkpoint_sha256"] == r["full"]["checkpoint_sha256"]
                    && valid_resources(&v)
                    && match_phase(
                        r["full"]["phases"].as_array().unwrap().last().unwrap(),
                        &v["snapshot"],
                    ),
                "terminal recovery mismatch",
            )?;
            req(v["terminal_ledger"].is_object(), "terminal ledger missing")?;
            r[mode] = v;
        }
        req(
            r["recover-full"]["terminal_ledger"] == r["recover-replay"]["terminal_ledger"],
            "terminal ledger replay mismatch",
        )?;
        let after = args[..4]
            .iter()
            .map(|p| hash(p))
            .collect::<Result<Vec<_>>>()?;
        req(
            after == before && hash(&exe)? == binary,
            "input or executable changed",
        )?;
        r["terminal_ledger"] = r["recover-full"]["terminal_ledger"].clone();
        r["status"] = json!("VERIFIED_SCOPED_FULL_DAY");
        r["research_full_day_verified"] = json!(true);
        r["stage"] = json!("complete");
        Ok(())
    })();
    if let Err(e) = execution {
        r["status"] = json!(if e.contains("timeout")
            || e.contains("deadline")
            || e.contains("wall limit")
        {
            "BLOCKED_RESOURCE"
        } else {
            "BLOCKED_EXECUTION_OR_VALIDATION"
        });
        r["failure"] = json!(e);
        r["last_checkpoint_exists"] = json!(out.join("full.bin").is_file());
        if out.join("full.bin").is_file() {
            if let Ok(z) = child("inspect", &args, Duration::from_secs(120)) {
                r["children"]["inspect"] = json!(z);
                if z.success {
                    if let Ok(v) = read(&out.join("inspect.json")) {
                        r["last_valid_checkpoint"] = v;
                    }
                }
            }
        }
    }
    r["campaign_total_s"] = json!(begin.elapsed().as_secs_f64());
    atomic(&result_path, &r)?;
    Ok(r)
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    let path = |i: usize| PathBuf::from(&a[i]);
    let mode=a.first().and_then(|x|x.to_str()).ok_or("usage: metroflow-akm3-k12 campaign MANIFEST K06 K10 K11 OUTDIR | worker MODE MANIFEST K06 K10 K11 OUTDIR")?;
    let r = match mode {
        "campaign" if a.len() == 6 => campaign(std::array::from_fn(|i| path(i + 1)))?,
        "worker" if a.len() == 7 => worker(
            a[1].to_str().ok_or("worker mode")?,
            &path(2),
            &path(3),
            &path(4),
            &path(5),
            &path(6),
        )?,
        "probe-heldout" | "campaign-heldout" | "worker-heldout" | "refine-heldout" => {
            heldout::dispatch(mode, &a)?
        }
        _ => return Err("K12 usage or arguments".into()),
    };
    println!("{}", serde_json::to_string(&r).map_err(err)?);
    if r["status"]
        .as_str()
        .is_some_and(|s| s.starts_with("BLOCKED"))
    {
        std::process::exit(2)
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_partial_or_missing_physics() {
        assert!(verify_run(&json!({"time_s":72000}), 0).is_err());
        assert!(!match_phase(&json!({}), &json!({})));
        assert!(!valid_resources(&json!({"peak_rss_bytes":0})))
    }
    #[test]
    fn deadline_kills_and_reaps_child() {
        let d = std::env::temp_dir().join(format!("k12-supervisor-test-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let mut c = Command::new("sleep");
        c.arg("2");
        let r = launch(
            c,
            &d.join("stdout"),
            &d.join("stderr"),
            Duration::from_millis(50),
        )
        .unwrap();
        assert!(r.timed_out && !r.success);
        assert!(r.wall_s < 2.0);
        fs::remove_file(d.join("stdout")).unwrap();
        fs::remove_file(d.join("stderr")).unwrap();
        fs::remove_dir(d).unwrap();
    }
}
