//! Pure-Rust Q17 performance reaggregator CLI (`C06`).
use metroflow_control::{
    q17_error::{q17_err, Q17Error},
    q17_perf,
};
use std::{path::Path, process::ExitCode};

fn run() -> Result<serde_json::Value, Q17Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("reaggregate") || args.len() < 2 {
        return Err(q17_err(
            "PERF_ARM_MISSING",
            "perf_coverage",
            "summary.arms",
            "usage: metroflow-q17-perf reaggregate SUMMARY_JSON [--attempts-jsonl FILE] [--partial]",
        ));
    }
    let partial = args.iter().any(|x| x == "--partial");
    let mut raw_att = None;
    let mut i = 2usize;
    while i < args.len() {
        if args[i] == "--attempts-jsonl" && i + 1 < args.len() {
            raw_att = Some(Path::new(args[i + 1].as_str()));
            i += 2;
        } else {
            i += 1;
        }
    }
    q17_perf::verify_perf_file_q17(Path::new(&args[1]), raw_att, !partial)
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
