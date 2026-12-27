//! QIM research identity runner (qim-engine-v1 + qim-road-v3).
//! usage: metroflow-qim-run MANIFEST END_S RECEIPT [DIGEST_TIMES_CSV] [SPEC]
//! SPEC = <law>[;key=value]*, law in spatial-queue (default), point-queue, kinematic-wave,
//! v03-bulk; keys w, admission (whole|v2), replica, freight (consolidated|legacy),
//! capacity_kg, max_stops. With admit=offer, wait_clock=offer measures source waiting
//! from the actual offer even when the road processes it during the following pass.
//! Builds the unchanged original V03 registry from MANIFEST, runs the separate QIM
//! law from t=0 to END_S and writes a JSON receipt. It never writes an original
//! checkpoint and never touches the original acceptance lane.
use _metroflow_rust::{
    active_ablation_flags, configure_qim_threads, qim_resume_state_with_digests_and_drain,
    qim_save_state_with_digests, run_qim_native, run_qim_native_with_drain,
    run_qim_stream_checkpointed,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::Instant;

fn digest(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut buf = vec![0; 1 << 20];
    let mut hash = Sha256::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn rss() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|s| s.strip_prefix("VmHWM:"))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}
fn parse_leading_threads(raw: Vec<String>) -> Result<(Option<usize>, Vec<String>), Box<dyn std::error::Error>> {
    let mut out = Vec::with_capacity(raw.len());
    let mut iter = raw.into_iter();
    if let Some(exe) = iter.next() {
        out.push(exe);
    }
    let mut threads: Option<usize> = None;
    let mut leading = true;
    while let Some(arg) = iter.next() {
        if leading {
            if let Some(val) = arg.strip_prefix("--threads=") {
                if threads.is_some() {
                    return Err("duplicate --threads option".into());
                }
                threads = Some(val.parse::<usize>().map_err(|_| "invalid --threads value")?);
                continue;
            }
            if arg == "--threads" {
                if threads.is_some() {
                    return Err("duplicate --threads option".into());
                }
                let val = iter.next().ok_or("missing value for --threads")?;
                threads = Some(val.parse::<usize>().map_err(|_| "invalid --threads value")?);
                continue;
            }
            leading = false;
        }
        out.push(arg);
    }
    Ok((threads, out))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (cli_threads, a) = parse_leading_threads(std::env::args().collect())?;
    let active_threads = configure_qim_threads(cli_threads).map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
    let ablate_flags = active_ablation_flags();
    if a.get(1).is_some_and(|x| x == "--stream") {
        if !(8..=10).contains(&a.len()) {
            return Err(
                "usage: --stream MANIFEST END RECEIPT INTERVAL DIGEST_TIMES SPEC [STATE_OUT | MID_TIME MID_STATE_OUT]"
                    .into(),
            );
        }
        let started = Instant::now();
        let output = Path::new(&a[4]);
        let checkpoint = (a.len()==9).then(||a[8].as_str());
        let intermediate = if a.len()==10 { Some((a[8].parse::<f64>()?,a[9].as_str())) } else { None };
        if intermediate.is_some_and(|(_,p)|Path::new(p)==output) {return Err("intermediate state aliases receipt".into());}
        if output.exists()
            || checkpoint.is_some_and(|p| Path::new(p).exists() || Path::new(p) == output)
        {
            return Err("stream output or checkpoint exists or aliases receipt".into());
        }
        const MAX_MANIFEST: u64 = 64 * 1024 * 1024;
        let mut raw = Vec::new();
        File::open(&a[2])?
            .take(MAX_MANIFEST + 1)
            .read_to_end(&mut raw)?;
        if raw.len() as u64 > MAX_MANIFEST {
            return Err("stream manifest exceeds 64 MiB".into());
        }
        let manifest_hash = format!("{:x}", Sha256::digest(&raw));
        let input: serde_json::Value = serde_json::from_slice(&raw)?;
        drop(raw);
        let times: Vec<f64> = if a[6].is_empty() {
            Vec::new()
        } else {
            a[6].split(',')
                .map(|x| x.trim().parse())
                .collect::<Result<_, _>>()?
        };
        let mut writer = BufWriter::with_capacity(65536, std::io::stdout().lock());
        let mut out = run_qim_stream_checkpointed(
            input,
            a[3].parse()?,
            &times,
            &a[7],
            a[5].parse()?,
            &manifest_hash,
            &mut writer,
            checkpoint, intermediate,
        )?;
        if digest(Path::new(&a[2]))? != manifest_hash {
            return Err("manifest changed during stream".into());
        }
        out["schema"] = json!("metroflow_qim_receipt_v1");
        out["manifest_sha256"] = json!(manifest_hash);
        out["executable_sha256"] = json!(digest(&std::env::current_exe()?)?);
        out["peak_rss_bytes"] = json!(rss());
        out["wall_s"] = json!(started.elapsed().as_secs_f64());
        out["threads"] = json!(active_threads);
        if !ablate_flags.is_empty() {
            out["ablation_flags"] = json!(ablate_flags);
        }
        out["python_runtime_dependency"] = json!("none");
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)?;
        serde_json::to_writer_pretty(&mut f, &out)?;
        f.sync_all()?;
        drop(f);
        let terminal = json!({"kind":"end","schema":"metroflow_qim_stream_v1","frames":out["stream"]["frames"],
            "time_s":out["time_s"],"state_sha256":out["state_digests"].as_array().and_then(|x|x.last()).ok_or("missing final digest")?["sha256"],
            "receipt_sha256":digest(output)?,"checkpoint":out.get("stream_checkpoint")});
        serde_json::to_writer(&mut writer, &terminal)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        return Ok(());
    }
    // --save MANIFEST AT_S LAW STATE_OUT RECEIPT [DIGEST_TIMES_CSV]
    // [--drain-to DRAIN_END_S DRAIN_JSON] --resume MANIFEST STATE_IN END_S LAW RECEIPT [DIGEST_TIMES_CSV PRIOR_RECEIPT]
    let mut drain_to: Option<(f64, String)> = None;
    let mut pos_args = Vec::with_capacity(a.len());
    let mut idx = 0usize;
    while idx < a.len() {
        if a[idx] == "--drain-to" {
            if drain_to.is_some() {
                return Err("duplicate --drain-to option".into());
            }
            let d_end = a.get(idx + 1).ok_or("missing DRAIN_END_S for --drain-to")?.parse::<f64>()?;
            let d_out = a.get(idx + 2).ok_or("missing DRAIN_JSON for --drain-to")?.clone();
            if Path::new(&d_out).exists() {
                return Err("drain output exists".into());
            }
            drain_to = Some((d_end, d_out));
            idx += 3;
            continue;
        }
        pos_args.push(a[idx].clone());
        idx += 1;
    }
    let a = pos_args;
    if a.get(1).is_some_and(|x| x == "--save" || x == "--resume") {
        let valid_len = (a[1] == "--save" && drain_to.is_none() && (a.len() == 7 || a.len() == 8))
            || (a[1] == "--resume" && (a.len() == 7 || a.len() == 9));
        if !valid_len {
            return Err("usage: --save MANIFEST AT_S LAW STATE_OUT RECEIPT [DIGEST_TIMES_CSV] | [--drain-to DRAIN_END_S DRAIN_JSON] --resume MANIFEST STATE_IN END_S LAW RECEIPT [DIGEST_TIMES_CSV PRIOR_RECEIPT]".into());
        }
        let started = Instant::now();
        if Path::new(&a[6]).exists() {
            return Err("output exists".into());
        }
        let manifest_hash = digest(Path::new(&a[2]))?;
        let input: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
        let parse_csv = |s: &str| -> Result<Vec<f64>, Box<dyn std::error::Error>> {
            if s.trim().is_empty() {
                return Ok(Vec::new());
            }
            s.split(',')
                .map(|x| x.trim().parse::<f64>().map_err(|e| -> Box<dyn std::error::Error> { e.into() }))
                .collect()
        };
        let (mut out, drain_doc) = if a[1] == "--save" {
            if Path::new(&a[5]).exists() {
                return Err("state output exists".into());
            }
            let times = a.get(7).map(|s| parse_csv(s)).transpose()?.unwrap_or_default();
            (
                qim_save_state_with_digests(input, a[3].parse()?, &a[4], &a[5], &times)
                    .map_err(|e| e.to_string())?,
                None,
            )
        } else {
            let times = a.get(7).map(|s| parse_csv(s)).transpose()?.unwrap_or_default();
            let prior_digests: Option<Vec<serde_json::Value>> = if let Some(pp) = a.get(8) {
                let pd: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(pp)?))?;
                Some(
                    pd["state_digests"]
                        .as_array()
                        .ok_or("prior receipt missing state_digests")?
                        .clone(),
                )
            } else {
                None
            };
            qim_resume_state_with_digests_and_drain(
                input,
                &a[3],
                a[4].parse()?,
                &a[5],
                &times,
                prior_digests.as_deref(),
                drain_to.as_ref().map(|(d, _)| *d),
            )
            .map_err(|e| e.to_string())?
        };
        let exe_sha = digest(&std::env::current_exe()?)?;
        out["schema"] = json!("metroflow_qim_restart_receipt_v1");
        out["mode"] = json!(a[1]);
        out["manifest_sha256"] = json!(manifest_hash);
        out["executable_sha256"] = json!(exe_sha);
        out["peak_rss_bytes"] = json!(rss());
        out["wall_s"] = json!(started.elapsed().as_secs_f64());
        out["threads"] = json!(active_threads);
        if !ablate_flags.is_empty() {
            out["ablation_flags"] = json!(ablate_flags);
        }
        serde_json::to_writer_pretty(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&a[6])?,
            &out,
        )?;
        if let (Some((_, d_out)), Some(mut d)) = (drain_to, drain_doc) {
            d["manifest_sha256"] = json!(manifest_hash);
            d["executable_sha256"] = json!(exe_sha);
            d["receipt_sha256"] = json!(digest(Path::new(&a[6]))?);
            serde_json::to_writer_pretty(
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&d_out)?,
                &d,
            )?;
        }
        println!(
            "{}",
            serde_json::to_string(
                &json!({"mode": a[1], "state_digests": out["state_digests"], "sha256": out["sha256"], "wall_s": out["wall_s"]})
            )?
        );
        return Ok(());
    }
    if !(4..=6).contains(&a.len()) {
        return Err(
            "usage: metroflow-qim-run [--threads N] [--drain-to DRAIN_END_S DRAIN_JSON] MANIFEST END_S RECEIPT [DIGEST_TIMES_CSV] [SPEC]".into(),
        );
    }
    let started = Instant::now();
    if Path::new(&a[3]).exists() {
        return Err("output exists".into());
    }
    let manifest_hash = digest(Path::new(&a[1]))?;
    let input: serde_json::Value = serde_json::from_reader(BufReader::new(File::open(&a[1])?))?;
    let end: f64 = a[2].parse()?;
    let times: Vec<f64> = match a.get(4) {
        Some(s) if !s.is_empty() => s
            .split(',')
            .map(|x| x.trim().parse::<f64>())
            .collect::<Result<_, _>>()?,
        _ => Vec::new(),
    };
    let law = a.get(5).map(String::as_str).unwrap_or("spatial-queue");
    let (mut out, drain_doc) = if let Some((d_end, _)) = &drain_to {
        let (r, d) = run_qim_native_with_drain(input, end, &times, law, *d_end).map_err(|e| e.to_string())?;
        (r, Some(d))
    } else {
        (run_qim_native(input, end, &times, law).map_err(|e| e.to_string())?, None)
    };
    if digest(Path::new(&a[1]))? != manifest_hash {
        return Err("manifest changed".into());
    }
    let exe_sha = digest(&std::env::current_exe()?)?;
    out["schema"] = json!("metroflow_qim_receipt_v1");
    out["manifest_sha256"] = json!(manifest_hash);
    out["executable_sha256"] = json!(exe_sha);
    out["peak_rss_bytes"] = json!(rss());
    out["wall_s"] = json!(started.elapsed().as_secs_f64());
    out["threads"] = json!(active_threads);
    if !ablate_flags.is_empty() {
        out["ablation_flags"] = json!(ablate_flags);
    }
    out["python_runtime_dependency"] = json!("none");
    serde_json::to_writer_pretty(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&a[3])?,
        &out,
    )?;
    if let (Some((_, d_out)), Some(mut d)) = (drain_to, drain_doc) {
        d["manifest_sha256"] = json!(manifest_hash);
        d["executable_sha256"] = json!(exe_sha);
        d["receipt_sha256"] = json!(digest(Path::new(&a[3]))?);
        serde_json::to_writer_pretty(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&d_out)?,
            &d,
        )?;
    }
    let short = json!({"time_s": out["time_s"], "wall_s": out["wall_s"], "peak_rss_bytes": out["peak_rss_bytes"],
        "max_atoms_on_road": out["max_atoms_on_road"], "max_node_iterations_per_step": out["max_node_iterations_per_step"],
        "persons": out["persons"], "vehicles": out["vehicles"]});
    println!("{}", serde_json::to_string(&short)?);
    Ok(())
}
