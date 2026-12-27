//! CLI wrapper for Q16 J01 causal counterfactual execution and independent proof verification.
//! Subcommands:
//!   metroflow-q16-causal run --grid NAME --qim-run BIN --manifest FILE --mm FILE --spec SPEC
//!       --prefix-bin FILE --prefix-receipt FILE --domain FILE --work-dir DIR --out-dir DIR
//!       --baseline-40500 SHA [--workers N] [--release-t FLOAT]
//!   metroflow-q16-causal verify --domain FILE --prefix FILE --branches FILE --minimum FILE
//!   metroflow-q16-causal verify-trace --trace FILE

use metroflow_control::q16_causal::{
    execute_exhaustive_campaign, verify_causal_bundle, verify_cycle_trace,
    DEFAULT_RELEASE_T_S, RunConfig,
};
use metroflow_control::read_json_strict;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn take_arg(args: &[String], flag: &str) -> Result<String, String> {
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        if a == flag {
            return iter.next().cloned().ok_or_else(|| format!("missing value for {flag}"));
        }
    }
    Err(format!("missing required flag {flag}"))
}

fn opt_arg(args: &[String], flag: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        if a == flag {
            return iter.next().cloned();
        }
    }
    None
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify-trace") => {
            let trace_path = PathBuf::from(take_arg(&args[2..], "--trace")?);
            let doc = read_json_strict(&trace_path)?;
            verify_cycle_trace(&doc)?;
            println!("{}", serde_json::json!({"ok": true, "mode": "verify-trace", "trace": trace_path}));
            Ok(())
        }
        Some("verify") => {
            let domain = PathBuf::from(take_arg(&args[2..], "--domain")?);
            let prefix = PathBuf::from(take_arg(&args[2..], "--prefix")?);
            let branches = PathBuf::from(take_arg(&args[2..], "--branches")?);
            let minimum = PathBuf::from(take_arg(&args[2..], "--minimum")?);
            verify_causal_bundle(&domain, &prefix, &branches, &minimum)?;
            println!("{}", serde_json::json!({"ok": true, "mode": "verify", "minimum": minimum}));
            Ok(())
        }
        Some("run") => {
            let sub = &args[2..];
            let prefix_json_path = PathBuf::from(take_arg(sub, "--prefix-json")?);
            let prefix_doc = read_json_strict(&prefix_json_path)?;
            let mut start_heads = BTreeMap::new();
            if let Some(obj) = prefix_doc["window_start_heads"].as_object() {
                for (k, v) in obj {
                    if let (Ok(cell), Some(id)) = (k.parse::<usize>(), v.as_u64()) {
                        start_heads.insert(cell, id as u32);
                    }
                }
            }
            let release_t = opt_arg(sub, "--release-t")
                .map(|s| s.parse::<f64>().map_err(|_| "invalid --release-t"))
                .transpose()?
                .unwrap_or(DEFAULT_RELEASE_T_S);
            let workers = opt_arg(sub, "--workers")
                .map(|s| s.parse::<usize>().map_err(|_| "invalid --workers"))
                .transpose()?
                .unwrap_or(4);
            let cfg = RunConfig {
                grid: take_arg(sub, "--grid")?,
                qim_run_bin: PathBuf::from(take_arg(sub, "--qim-run")?),
                manifest: PathBuf::from(take_arg(sub, "--manifest")?),
                mm_path: PathBuf::from(take_arg(sub, "--mm")?),
                spec: take_arg(sub, "--spec")?,
                prefix_bin: PathBuf::from(take_arg(sub, "--prefix-bin")?),
                prefix_receipt: PathBuf::from(take_arg(sub, "--prefix-receipt")?),
                domain_json: PathBuf::from(take_arg(sub, "--domain")?),
                work_dir: PathBuf::from(take_arg(sub, "--work-dir")?),
                out_dir: PathBuf::from(take_arg(sub, "--out-dir")?),
                release_t,
                workers,
                window_start_heads: start_heads,
                baseline_40500_sha256: take_arg(sub, "--baseline-40500")?,
            };
            let proof = execute_exhaustive_campaign(&cfg)?;
            println!("{}", serde_json::to_string_pretty(&proof).map_err(|e| e.to_string())?);
            Ok(())
        }
        _ => Err("usage: metroflow-q16-causal <run|verify|verify-trace> ...".into()),
    }
}
