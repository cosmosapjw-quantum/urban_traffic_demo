//! Q17 (`v1.5.6`) release gate & semantic mutation auditor CLI.
//! Emits structured JSON errors on stderr and exits with code 2 on rejection.
use metroflow_control::{
    q17_error::{q17_err, Q17Error},
    q17_gate::{self, GateOptions},
    qim_plan,
};
use serde_json::json;
use std::{path::Path, process::ExitCode};

fn run() -> Result<serde_json::Value, Q17Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("verify-mutations") {
        if args.len() != 2 {
            return Err(q17_err(
                "REASON_MISMATCH",
                "audit_meta",
                "observed_reason",
                "usage: metroflow-q17-release-gate verify-mutations MUTATIONS_TSV",
            ));
        }
        let n = q17_gate::verify_mutations_tsv_file(Path::new(&args[1]), None)?;
        return Ok(json!({"ok": true, "mutations_verified": n}));
    }
    let mut root = Path::new(".").to_path_buf();
    let mut require_approved = false;
    let mut evidence_root_sha: Option<String> = None;
    let mut installed_manifest: Option<String> = None;
    let mut installed_manifest_sha: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = Path::new(&args[i + 1]).to_path_buf();
                i += 2;
            }
            "--require-approved" => {
                require_approved = true;
                i += 1;
            }
            "--evidence-root-sha256" if i + 1 < args.len() => {
                evidence_root_sha = Some(args[i + 1].clone());
                i += 2;
            }
            "--installed-manifest" if i + 1 < args.len() => {
                installed_manifest = Some(args[i + 1].clone());
                i += 2;
            }
            "--installed-manifest-sha256" if i + 1 < args.len() => {
                installed_manifest_sha = Some(args[i + 1].clone());
                i += 2;
            }
            other => {
                return Err(q17_err(
                    "REASON_MISMATCH",
                    "audit_meta",
                    "observed_reason",
                    format!("unknown arg: {other}"),
                ));
            }
        }
    }
    let p = qim_plan::validate_repo(&root).map_err(|e| {
        q17_err("CANDIDATE_MISMATCH", "gate_bind", "approval.candidate", e)
    })?;
    if p["version"] != "1.5.6" {
        return Err(q17_err(
            "CANDIDATE_MISMATCH",
            "gate_bind",
            "approval.candidate",
            format!("wrong plan version for q17 gate: {}", p["version"]),
        ));
    }
    let im_pair = match (&installed_manifest, &installed_manifest_sha) {
        (Some(mp), Some(ms)) => Some((Path::new(mp.as_str()), ms.as_str())),
        (None, None) => None,
        _ => {
            return Err(q17_err(
                "INSTALL_MANIFEST_MISMATCH",
                "gate_bind",
                "installed.sha256",
                "--installed-manifest and --installed-manifest-sha256 must be supplied together",
            ));
        }
    };
    let items = q17_gate::validate(
        &root,
        &p,
        GateOptions {
            require_approved,
            evidence_root_sha256: evidence_root_sha.as_deref(),
            installed_manifest: im_pair,
        },
    )?;
    Ok(json!({
        "ok": true,
        "version": p["version"],
        "candidate": p["q17_evidence_sha256"],
        "status": p["production_release_status"],
        "release_accepted": p["release_accepted"],
        "candidate_items": items
    }))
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
