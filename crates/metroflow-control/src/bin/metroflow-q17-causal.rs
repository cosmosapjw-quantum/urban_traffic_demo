//! Pure-Rust Q17 causal proof verifier CLI (`C02`).
use metroflow_control::{
    q10_gate::read_strict_json,
    q17_causal::{self, exact_families_json},
    q17_error::{q17_err, Q17Error},
};
use serde_json::json;
use std::{path::Path, process::ExitCode};

fn run() -> Result<serde_json::Value, Q17Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("verify-trace") => {
            if args.len() != 3 || args[1] != "--trace" {
                return Err(q17_err("RING_INCOMPLETE", "causal_trace", "snapshot.edges", "usage: metroflow-q17-causal verify-trace --trace FILE"));
            }
            let doc = read_strict_json(Path::new(&args[2]))
                .map_err(|e| q17_err("TRACE_EMPTY", "causal_trace", "trace.snapshots", e))?;
            let n = q17_causal::verify_cycle_trace_q17(&doc)?;
            Ok(json!({"ok": true, "snapshots_verified": n}))
        }
        Some("verify") => {
            let mut dom = None;
            let mut pref = None;
            let mut br = None;
            let mut minp = None;
            let mut i = 1usize;
            while i + 1 < args.len() {
                match args[i].as_str() {
                    "--domain" => dom = Some(Path::new(&args[i + 1])),
                    "--prefix" => pref = Some(Path::new(&args[i + 1])),
                    "--branches" => br = Some(Path::new(&args[i + 1])),
                    "--minimum" => minp = Some(Path::new(&args[i + 1])),
                    other => return Err(q17_err("DECISIONS_MISSING", "causal_domain", "domain.decisions", format!("unknown flag {other}"))),
                }
                i += 2;
            }
            let fam = q17_causal::verify_causal_bundle_q17(
                dom.ok_or_else(|| q17_err("DECISIONS_MISSING", "causal_domain", "domain.decisions", "missing --domain"))?,
                pref.ok_or_else(|| q17_err("PREFIX_BINDING_MISMATCH", "causal_domain", "prefix_state_sha256", "missing --prefix"))?,
                br.ok_or_else(|| q17_err("BRANCH_TABLE_INCOMPLETE", "causal_branch", "branches.tsv", "missing --branches"))?,
                minp.ok_or_else(|| q17_err("MINIMAL_FAMILY_INCOMPLETE", "causal_minima", "minimum.families", "missing --minimum"))?,
            )?;
            Ok(json!({"ok": true, "families": exact_families_json(&fam)}))
        }
        _ => Err(q17_err("DECISIONS_MISSING", "causal_domain", "domain.decisions", "usage: metroflow-q17-causal <verify|verify-trace> ...")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e.to_compact_json_line());
            ExitCode::from(e.rc)
        }
    }
}
