//! First-party native control entry point. All physical calculation stays in
//! the existing Rust backends. No Python subprocess or implicit fallback.
use metroflow_control::{
    compare, inventory, plan, plan4, q03_campaign, qim_acceptance, qim_plan, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
const BACKENDS: &[(&str, &str)] = &[
    ("city", "metroflow-native-city"),
    ("calendar-audit", "metroflow-calendar-audit"),
    ("qim-run", "metroflow-qim-run"),
    ("qim-luti", "metroflow-qim-luti"),
    ("qim-mm-prepare", "metroflow-qim-mm-prepare"),
    ("qim-transit-plan", "metroflow-qim-transit-plan"),
    ("qim-access-audit", "metroflow-qim-access-audit"),
    ("qim-feedback-control", "metroflow-qim-feedback-control"),
    ("qim-policy-compare", "metroflow-qim-policy-compare"),
    ("qim-luti-report", "metroflow-qim-luti-report"),
    ("qim-trip-report", "metroflow-qim-trip-report"),
    ("qim-mode-next", "metroflow-qim-mode-next"),
    ("atlas", "metroflow-atlas-generate"),
    ("atlas-parity", "metroflow-atlas-parity"),
    ("prepare-frozen", "metroflow-frozen-prepare"),
    ("run", "metroflow-native-run"),
    ("akm", "metroflow-akm-native"),
    ("d07", "metroflow-akm-d07"),
    ("d08", "metroflow-akm-d08"),
    ("support", "metroflow-akm-support"),
    ("feedback", "metroflow-feedback-audit"),
    ("next-epoch", "metroflow-next-epoch"),
    ("restored", "metroflow-restored-generate"),
    ("campaign", "metroflow-v03-campaign"),
    ("frozen-road-audit", "metroflow-frozen-road-audit"),
    ("causal-bottleneck", "metroflow-causal-bottleneck"),
    ("geometry-bench", "metroflow-geometry-bench"),
    ("zero-alloc-bench", "metroflow-zero-alloc-bench"),
    ("marked-diverge", "metroflow-marked-diverge"),
    ("headless", "metroflow-headless"),
    ("prepare", "metroflow-prepare"),
    ("verify", "metroflow-verify"),
    ("active-city", "metroflow-active-city"),
    ("active-city-observed", "metroflow-active-city-observed"),
    ("active-lab", "metroflow-active-lab"),
    ("active-micro", "metroflow-active-micro"),
    ("d05", "metroflow-akm-d05-lab"),
    ("d05-factorial", "metroflow-akm-d05-factorial"),
    ("d11", "metroflow-akm-d11"),
    ("d13", "metroflow-akm-d13"),
    ("discriminators", "metroflow-akm-discriminators"),
    ("backend-audit", "metroflow-backend-audit"),
    ("preflight-bench", "metroflow-preflight-bench"),
    ("gcm", "metroflow-gcm-lab"),
    ("g04", "metroflow-akm2-g04"),
    ("g05", "metroflow-akm2-g05"),
    ("g06", "metroflow-akm2-g06"),
    ("g07", "metroflow-akm2-g07"),
    ("g08", "metroflow-akm2-g08"),
    ("g09", "metroflow-akm2-g09"),
    ("g10", "metroflow-akm2-g10"),
    ("g11", "metroflow-akm2-g11"),
    ("k01", "metroflow-akm3-k01"),
    ("k02", "metroflow-akm3-k02"),
    ("k03", "metroflow-akm3-k03"),
    ("k04", "metroflow-akm3-k04"),
    ("k05", "metroflow-akm3-k05"),
    ("k06", "metroflow-akm3-k06"),
    ("k07", "metroflow-akm3-k07"),
    ("k08", "metroflow-akm3-k08"),
    ("k09", "metroflow-akm3-k09"),
    ("k10", "metroflow-akm3-k10"),
    ("k11", "metroflow-akm3-k11"),
    ("k12", "metroflow-akm3-k12"),
    ("k13", "metroflow-akm3-k12"),
    ("k14", "metroflow-akm3-k14"),
    ("k15", "metroflow-akm3-k15"),
    ("akm4-corridor", "metroflow-akm4-corridor"),
    ("akm4-junction", "metroflow-akm4-junction"),
    ("akm4-footprint", "metroflow-akm4-footprint"),
    ("akm4-marked-rank", "metroflow-akm4-marked-rank"),
    ("akm4-service", "metroflow-akm4-service"),
    ("akm4-shared-service", "metroflow-akm4-shared-service"),
    ("akm4-ready-dispatch", "metroflow-akm4-ready-dispatch"),
    ("akm4-adaptive-split", "metroflow-akm4-adaptive-split"),
    ("akm4-remerge", "metroflow-akm4-remerge"),
    ("akm4-e3", "metroflow-akm4-e3"),
    ("akm4-e4", "metroflow-akm4-e4"),
    ("akm4-e5", "metroflow-akm4-e5"),
    ("akm4-e6", "metroflow-akm4-e6"),
    ("akm4-e6-audit", "metroflow-akm4-e6-audit"),
    ("e8-stage-audit", "metroflow-e8-stage-audit"),
    ("akm4-e7", "metroflow-akm4-e7"),
    ("akm4-observer", "metroflow-akm4-observer"),
    ("akm4-e1", "metroflow-akm4-e1"),
    ("akm4-e2", "metroflow-akm4-e2"),
    ("two-speed", "metroflow-two-speed"),
    ("active-meso", "metroflow-two-speed"),
];
fn print(v: &Value) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(v).map_err(|e| e.to_string())?
    );
    Ok(())
}
fn binary_dir() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("METROFLOW_NATIVE_BIN_DIR") {
        return Ok(p.into());
    }
    Ok(std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .ok_or("no executable directory")?
        .to_path_buf())
}
fn backend(dir: &Path, alias: &str) -> Result<PathBuf> {
    let (_, name) = BACKENDS
        .iter()
        .find(|(k, _)| *k == alias)
        .ok_or_else(|| format!("unknown native backend {alias}"))?;
    Ok(dir.join(name))
}
fn launch(dir: &Path, alias: &str, args: &[String]) -> Result<u8> {
    let exe = backend(dir, alias)?;
    if !exe.is_file() {
        eprintln!(
            "Rust backend {} unavailable; no Python fallback.",
            exe.display()
        );
        return Ok(127);
    }
    match Command::new(&exe).args(args).status() {
        Ok(s) => {
            if let Some(c) = s.code() {
                Ok(c.clamp(0, 255) as u8)
            } else {
                #[cfg(unix)]
                {
                    use std::os::unix::process::ExitStatusExt;
                    return Ok((128 + s.signal().unwrap_or(0)).clamp(0, 255) as u8);
                }
                #[cfg(not(unix))]
                {
                    Ok(1)
                }
            }
        }
        Err(e) => {
            eprintln!(
                "Rust backend {} could not execute: {e}; no Python fallback.",
                exe.display()
            );
            Ok(126)
        }
    }
}
fn root_arg(a: &[String]) -> Result<PathBuf> {
    match a {
        [] => Ok(PathBuf::from(".")),
        [k, v] if k == "--root" => Ok(v.into()),
        _ => Err("expected [--root REPO]".into()),
    }
}
fn list(dir: &Path) -> Value {
    json!({"schema":"metroflow_native_capabilities_v1","control_language":"Rust","python_runtime_dependency":"none",
        "plan_authority":qim_plan::AUTHORITY,"release_authority":qim_plan::AUTHORITY,
        "default_manifest_engine":"qim","default_qim_spec":qim_plan::DEFAULT_SPEC,
        "original_v03":"SUPERSEDED_HISTORICAL_BLOCKED","historic_plan_command":"plan-akm4","frontend":"optional Python display only",
        "backends":BACKENDS.iter().map(|(k,v)|json!({"alias":k,"binary":v,"present":dir.join(v).is_file()})).collect::<Vec<_>>()})
}
fn manifest(dir: &Path, args: &[String]) -> Result<u8> {
    let mut m = BTreeMap::<&str, &str>::new();
    let keys = [
        "--manifest",
        "--until",
        "--threads",
        "--checkpoint",
        "--out",
        "--engine",
        "--resume",
        "--prior-receipt",
        "--source-sha256",
        "--mm",
        "--spec",
        "--digest-times",
        "--stream-interval",
    ];
    for a in args.chunks(2) {
        require(a.len()==2&&keys.contains(&a[0].as_str()),"invalid manifest argument; use --manifest --until --checkpoint --out [--threads --engine --resume --prior-receipt --source-sha256]")?;
        require(
            m.insert(a[0].as_str(), a[1].as_str()).is_none(),
            "duplicate manifest argument",
        )?;
    }
    let get = |k: &str| m.get(k).copied().ok_or_else(|| format!("missing {k}"));
    let manifest = get("--manifest")?;
    let until = get("--until")?;
    let out = get("--out")?;
    let end = until.parse::<f64>().map_err(|_| "invalid --until")?;
    require(end.is_finite() && end >= 0., "invalid physical horizon")?;
    let explicit_threads = m.get("--threads").copied();
    let parsed_threads: usize = explicit_threads
        .unwrap_or("1")
        .parse::<usize>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or("invalid thread count")?;
    let threads_str = parsed_threads.to_string();
    let engine = m.get("--engine").copied().unwrap_or("qim");
    if engine == "qim" {
        let thread_prefix: Option<String> =
            explicit_threads.map(|_| format!("--threads={parsed_threads}"));
        require(end > 0., "QIM requires positive horizon")?;
        require(
            m.get("--resume").is_some() == m.get("--prior-receipt").is_some()
                && m.get("--source-sha256").is_none(),
            "QIM resume requires bound --prior-receipt; no unbound source SHA",
        )?;
        let mm = get("--mm")?;
        let spec = m.get("--spec").copied().unwrap_or(qim_plan::DEFAULT_SPEC);
        require(
            !spec.contains("mm=") && !mm.contains(';') && !spec.is_empty(),
            "invalid QIM spec or sidecar",
        )?;
        let spec = format!("{spec};mm={mm}");
        if let Some(interval)=m.get("--stream-interval").copied() {
            let period=interval.parse::<f64>().map_err(|_|"invalid stream interval")?;
            require(period.is_finite()&&period>0.&&m.get("--resume").is_none(),"stream requires positive interval and fresh run")?;
            let mut args = Vec::new();
            if let Some(flag) = thread_prefix { args.push(flag); }
            args.extend(["--stream",manifest,until,out,interval,m.get("--digest-times").copied().unwrap_or(""),&spec].map(str::to_owned));
            if let Some(path)=m.get("--checkpoint"){args.push((*path).to_owned());}
            return launch(dir,"qim-run",&args);
        }
        let mut args: Vec<String> = Vec::new();
        if let Some(flag) = thread_prefix { args.push(flag); }
        let rest: Vec<String> = match (m.get("--resume").copied(), m.get("--checkpoint").copied()) {
            (Some(_), Some(_)) => return Err("QIM resume does not save a second checkpoint".into()),
            (Some(resume), None) => {
                require(
                    m.get("--spec").is_none(),
                    "QIM resume uses the prior receipt law",
                )?;
                let prior_path = get("--prior-receipt")?;
                let previous = metroflow_control::read_json(Path::new(prior_path))?;
                let sidecar = metroflow_control::read_json(Path::new(mm))?;
                let original_save=previous["schema"]=="metroflow_qim_restart_receipt_v1"&&previous["mode"]=="--save";
                let last=previous["state_digests"].as_array().and_then(|x|x.last());
                let stream_save=previous["schema"]=="metroflow_qim_receipt_v1"&&previous["stream"]["schema"]=="metroflow_qim_stream_v1"
                    && previous["stream_checkpoint"].is_object()
                    && last.is_some_and(|v|v["sha256"]==previous["stream_checkpoint"]["sha256"]&&v["state_bytes"]==previous["stream_checkpoint"]["state_bytes"]&&v["time_s"]==previous["time_s"])
                    && previous["stream_checkpoint"]["time_s"]==previous["time_s"]
                    && previous["stream_checkpoint"]["state_bytes"].as_u64()==Some(std::fs::metadata(resume).map_err(|e|e.to_string())?.len());
                let saved_sha=if original_save{&previous["sha256"]}else{&previous["stream_checkpoint"]["sha256"]};
                require(
                    (original_save||stream_save)
                        && *saved_sha == metroflow_control::file_sha(Path::new(resume))?
                        && previous["manifest_sha256"]
                            == metroflow_control::file_sha(Path::new(manifest))?
                        && previous["time_s"]
                            .as_f64()
                            .is_some_and(|t| t.is_finite() && t >= 0. && t < end),
                    "prior save receipt does not bind checkpoint, manifest, or horizon",
                )?;
                let prior_spec = previous["run_spec"].as_str().ok_or("prior run_spec")?;
                let (law, identity) = prior_spec
                    .rsplit_once(";mm=")
                    .ok_or("prior sidecar identity")?;
                require(
                    sidecar["identity"] == identity && !law.contains("mm="),
                    "prior multimodal identity differs",
                )?;
                let resume_spec = format!("{law};mm={mm}");
                let mut v = ["--resume", manifest, resume, until, &resume_spec, out]
                    .map(str::to_owned)
                    .to_vec();
                if let Some(dt_csv) = m.get("--digest-times").copied().filter(|s| !s.trim().is_empty()) {
                    // Validate strictly before launching resume
                    let _ = metroflow_control::qim_exec_replay::parse_digest_times(dt_csv, end)?;
                    v.push(dt_csv.to_owned());
                    v.push(prior_path.to_owned());
                }
                v
            }
            (None, Some(checkpoint)) => {
                let mut v = ["--save", manifest, until, &spec, checkpoint, out]
                    .map(str::to_owned)
                    .to_vec();
                if let Some(dt_csv) = m.get("--digest-times").copied().filter(|s| !s.trim().is_empty()) {
                    let max_t = dt_csv
                        .split(',')
                        .map(|s| s.trim().parse::<f64>().unwrap_or(end))
                        .fold(end, f64::max);
                    let _ = metroflow_control::qim_exec_replay::parse_digest_times(dt_csv, max_t)?;
                    v.push(dt_csv.to_owned());
                }
                v
            }
            (None, None) => [
                manifest,
                until,
                out,
                m.get("--digest-times").copied().unwrap_or(""),
                &spec,
            ]
            .map(str::to_owned)
            .to_vec(),
        };
        args.extend(rest);
        return launch(dir, "qim-run", &args);
    }
    require(
        m.get("--mm").is_none() && m.get("--spec").is_none() && m.get("--digest-times").is_none() && m.get("--stream-interval").is_none(),
        "QIM options require --engine qim",
    )?;
    let chk = get("--checkpoint")?;
    require(
        ["exact", "akm", "hybrid", "interface", "pilot", "cohort"].contains(&engine),
        "unknown or not implemented engine; AKM3 integrated city is planned",
    )?;
    let resume = m.get("--resume").copied();
    let prior = m.get("--prior-receipt").copied();
    let source = m.get("--source-sha256").copied();
    let mut argv = Vec::<String>::new();
    let alias = if engine == "exact" {
        require(
            resume.is_some() == prior.is_some() && source.is_none(),
            "exact resume requires --resume and --prior-receipt",
        )?;
        argv.extend([manifest, until, threads_str.as_str(), out, chk].map(str::to_owned));
        if let (Some(r), Some(p)) = (resume, prior) {
            argv.extend([p, r].map(str::to_owned));
        }
        "run"
    } else {
        require(
            prior.is_none() && resume.is_some() == source.is_some(),
            "AKM resume requires --resume and --source-sha256",
        )?;
        let prefix = if engine == "akm" {
            String::new()
        } else {
            format!("{engine}-")
        };
        argv.push(format!(
            "{prefix}{}",
            if resume.is_some() { "resume" } else { "fresh" }
        ));
        argv.extend(
            [
                manifest,
                resume.unwrap_or("-"),
                source.unwrap_or("-"),
                until,
                threads_str.as_str(),
                chk,
                out,
            ]
            .map(str::to_owned),
        );
        "akm"
    };
    launch(dir, alias, &argv)
}
fn run() -> Result<u8> {
    let mut a: Vec<_> = std::env::args().skip(1).collect();
    let mut dir = binary_dir()?;
    if a.first().is_some_and(|x| x == "--bin-dir") {
        require(a.len() >= 3, "--bin-dir requires a path and command")?;
        dir = PathBuf::from(a.remove(1));
        a.remove(0);
    }
    match a.first().map(String::as_str) {
        None | Some("help" | "--help" | "-h") => {
            println!("metroflow [--bin-dir DIR] capabilities\nmetroflow plan validate|validate-repo|next|render [--root REPO]\nmetroflow plan-akm4|plan-akm4-first|plan-akm4-second|plan-akm4-third|plan-akm4-fourth|plan-akm4-fifth|plan-akm4-sixth|plan-akm4-seventh|plan-akm4-eighth|plan-akm3 validate|next|render [--root REPO]\nmetroflow qim-acceptance --root REPO --out NEW_DIR [--case CASE [--manifest FILE --mm FILE]]\nmetroflow qim-q03-campaign --root REPO --inputs INPUT_ROOT --out NEW_DIR [--case CASE]\nmetroflow native list|ALIAS [ARGS...]\nmetroflow run --manifest FILE --mm SIDECAR --until SECONDS --out FILE [--threads N] [--checkpoint FILE | --resume FILE --prior-receipt FILE] [--spec LAW] [--digest-times CSV]\nmetroflow run --engine exact|akm|hybrid|interface|pilot|cohort --manifest FILE --until SECONDS --checkpoint FILE --out FILE [--threads N]\nmetroflow qim-replay RECEIPT EXPECTED_SHA256 BINS [--parallel]\nmetroflow qim-spatial CITY CITY_SHA MANIFEST MANIFEST_SHA RECEIPT RECEIPT_SHA [--parallel]\nmetroflow qim-review CITY CITY_SHA MANIFEST MANIFEST_SHA RECEIPT RECEIPT_SHA STREAM STREAM_SHA NEW_OUT LABEL\nmetroflow qim-review-compare BASE_OUT DETOUR_OUT BASE_MM DETOUR_MM NEW_COMPARISON_JSON\nmetroflow qim-review-validate NEW_RUNS_ROOT OLD_CAMPAIGN_ROOT OUTPUT_JSON\nmetroflow inventory [--root REPO]\nmetroflow compare-v1-report DIRECTORY");
            println!("metroflow corpus verify --manifest FILE --raw-dir DIR");
            Ok(0)
        }
        Some("corpus") => {
            let usage = "metroflow corpus verify --manifest FILE --raw-dir DIR";
            let (manifest, raw) = match &a[1..] {
                [cmd, k1, file, k2, dir] if cmd == "verify" && k1 == "--manifest" && k2 == "--raw-dir" => (file, dir),
                [cmd, k1, dir, k2, file] if cmd == "verify" && k1 == "--raw-dir" && k2 == "--manifest" => (file, dir),
                _ => return Err(usage.into()),
            };
            print(&metroflow_control::qim_corpus::verify(Path::new(manifest), Path::new(raw))?)?;
            Ok(0)
        }
        Some("capabilities") if a.len() == 1 => {
            print(&list(&dir))?;
            Ok(0)
        }
        Some(
            "plan" | "plan-qim" | "plan-akm4" | "plan-akm3" | "plan-akm4-first"
            | "plan-akm4-second" | "plan-akm4-third" | "plan-akm4-fourth" | "plan-akm4-fifth"
            | "plan-akm4-sixth" | "plan-akm4-seventh" | "plan-akm4-eighth",
        ) if a.len() >= 2 => {
            let root = root_arg(&a[2..])?;
            let r = if matches!(a[0].as_str(), "plan" | "plan-qim") {
                qim_plan::command(&root, &a[1])?
            } else if a[0] == "plan-akm4-first" {
                plan4::command_first(&root, &a[1])?
            } else if a[0] == "plan-akm4-second" {
                plan4::command_second(&root, &a[1])?
            } else if a[0] == "plan-akm4-third" {
                plan4::command_third(&root, &a[1])?
            } else if a[0] == "plan-akm4-fourth" {
                plan4::command_fourth(&root, &a[1])?
            } else if a[0] == "plan-akm4-fifth" {
                plan4::command_fifth(&root, &a[1])?
            } else if a[0] == "plan-akm4-sixth" {
                plan4::command_sixth(&root, &a[1])?
            } else if a[0] == "plan-akm4-seventh" {
                plan4::command_seventh(&root, &a[1])?
            } else if a[0] == "plan-akm4-eighth" {
                plan4::command_eighth(&root, &a[1])?
            } else if a[0] == "plan-akm4"
                && (root.join("docs/akm4/PLAN.json").is_file()
                    || root.join("docs/akm4/ACTIVE_CYCLE").exists())
            {
                plan4::command(&root, &a[1])?
            } else {
                plan::command(&root, &a[1])?
            };
            print(&r)?;
            Ok(0)
        }
        Some("qim-q03-campaign") => {
            let r = q03_campaign::command(&dir, &a[1..])?;
            print(&r)?;
            Ok(if r["passed"] == true { 0 } else { 2 })
        }
        Some("qim-acceptance") => {
            let r = qim_acceptance::command(&dir, &a[1..])?;
            print(&r)?;
            Ok(if r["status"] == "VERIFIED_SCOPED" {
                0
            } else {
                2
            })
        }
        Some("qim-review-validate") => { print(&metroflow_control::q05_validate::command(&a[1..])?)?; Ok(0) },
        Some("qim-converge") if a.get(1).map(String::as_str) == Some("physics-audit") => {
            let report = metroflow_control::qim_physics_audit::command(&a[2..])?;
            print(&report)?;
            Ok(if report["pass"] == true { 0 } else { 2 })
        }
        Some("qim-converge") => { print(&metroflow_control::qim_converge::command(&a[1..])?)?; Ok(0) },
        Some("qim-realize") => { print(&metroflow_control::qim_converge::qim_realize(&a[1..])?)?; Ok(0) },
        Some("qim-scenario") => { print(&metroflow_control::qim_converge::qim_scenario(&a[1..])?)?; Ok(0) },
        Some("qim-day-summary") => { print(&metroflow_control::qim_converge::qim_day_summary(&a[1..])?)?; Ok(0) },
        Some("qim-realization-compare") => {
            let (doc, ok) = metroflow_control::qim_converge::qim_realization_compare(&a[1..])?;
            print(&doc)?;
            Ok(if ok { 0 } else { 1 })
        }
        Some("qim-link-volumes") => { print(&metroflow_control::qim_converge::qim_link_volumes(&a[1..])?)?; Ok(0) },
        Some("qim-zones") => { print(&metroflow_control::qim_zones::command(&a[1..])?)?; Ok(0) },
        Some("qim-review") => { print(&metroflow_control::qim_review::command(&a[1..])?)?; Ok(0) },
        Some("qim-review-compare") => { print(&metroflow_control::qim_review::compare(&a[1..])?)?; Ok(0) },
        Some("qim-spatial") => {
            print(&metroflow_control::qim_spatial::command(&a[1..])?)?;
            Ok(0)
        }
        Some("qim-replay") => {
            print(&metroflow_control::qim_replay::command(&a[1..])?)?;
            Ok(0)
        }
        Some("qim-ledger") => {
            print(&metroflow_control::qim_exec_replay::qim_ledger_command(&a[1..])?)?;
            Ok(0)
        }
        Some("qim-exec-replay") => {
            print(&metroflow_control::qim_exec_replay::qim_exec_replay_command(&dir, &a[1..])?)?;
            Ok(0)
        }
        Some("qim-profile") => {
            print(&metroflow_control::q16_perf::cli_main(&a[1..])?)?;
            Ok(0)
        }
        Some("q15") => {
            let mut root = PathBuf::from(".");
            let mut require_approved = false;
            let mut i = 1usize;
            while i < a.len() {
                if a[i] == "--root" && i + 1 < a.len() {
                    root = PathBuf::from(&a[i + 1]);
                    i += 2;
                } else if a[i] == "--require-approved" {
                    require_approved = true;
                    i += 1;
                } else {
                    return Err("usage: metroflow q15 [--root DIR] [--require-approved]".into());
                }
            }
            let p = qim_plan::validate_repo(&root)?;
            require(p["version"] == "1.5.4", "wrong plan version for q15 gate")?;
            let items = metroflow_control::q15_gate::validate(&root, &p, require_approved)?;
            print(&json!({
                "version": p["version"],
                "candidate": p["q15_evidence_sha256"],
                "status": p["production_release_status"],
                "release_accepted": p["release_accepted"],
                "candidate_items": items
            }))?;
            Ok(0)
        }
        Some("q16") => {
            let mut root = PathBuf::from(".");
            let mut require_approved = false;
            let mut i = 1usize;
            while i < a.len() {
                if a[i] == "--root" && i + 1 < a.len() {
                    root = PathBuf::from(&a[i + 1]);
                    i += 2;
                } else if a[i] == "--require-approved" {
                    require_approved = true;
                    i += 1;
                } else {
                    return Err("usage: metroflow q16 [--root DIR] [--require-approved]".into());
                }
            }
            let p = qim_plan::validate_repo(&root)?;
            require(p["version"] == "1.5.5", "wrong plan version for q16 gate")?;
            let items = metroflow_control::q16_gate::validate(&root, &p, require_approved)?;
            print(&json!({
                "version": p["version"],
                "candidate": p["q16_evidence_sha256"],
                "status": p["production_release_status"],
                "release_accepted": p["release_accepted"],
                "candidate_items": items
            }))?;
            Ok(0)
        }
        Some("q17") => {
            let mut root = PathBuf::from(".");
            let mut require_approved = false;
            let mut evidence_root_sha: Option<String> = None;
            let mut installed_manifest: Option<String> = None;
            let mut installed_manifest_sha: Option<String> = None;
            let mut i = 1usize;
            while i < a.len() {
                match a[i].as_str() {
                    "--root" if i + 1 < a.len() => {
                        root = PathBuf::from(&a[i + 1]);
                        i += 2;
                    }
                    "--require-approved" => {
                        require_approved = true;
                        i += 1;
                    }
                    "--evidence-root-sha256" if i + 1 < a.len() => {
                        evidence_root_sha = Some(a[i + 1].clone());
                        i += 2;
                    }
                    "--installed-manifest" if i + 1 < a.len() => {
                        installed_manifest = Some(a[i + 1].clone());
                        i += 2;
                    }
                    "--installed-manifest-sha256" if i + 1 < a.len() => {
                        installed_manifest_sha = Some(a[i + 1].clone());
                        i += 2;
                    }
                    _ => return Err("usage: metroflow q17 [--root DIR] [--require-approved] [--evidence-root-sha256 HEX] [--installed-manifest FILE --installed-manifest-sha256 HEX]".into()),
                }
            }
            let p = qim_plan::validate_repo(&root)?;
            require(p["version"] == "1.5.6", "wrong plan version for q17 gate")?;
            let im_pair = match (&installed_manifest, &installed_manifest_sha) {
                (Some(mp), Some(ms)) => Some((Path::new(mp.as_str()), ms.as_str())),
                (None, None) => None,
                _ => return Err("--installed-manifest and --installed-manifest-sha256 must be supplied together".into()),
            };
            let items = metroflow_control::q17_gate::validate(
                &root,
                &p,
                metroflow_control::q17_gate::GateOptions {
                    require_approved,
                    evidence_root_sha256: evidence_root_sha.as_deref(),
                    installed_manifest: im_pair,
                },
            ).map_err(|e| {
                eprintln!("{}", e.to_compact_json_line());
                e.to_string()
            })?;
            print(&json!({
                "ok": true,
                "version": p["version"],
                "candidate": p["q17_evidence_sha256"],
                "status": p["production_release_status"],
                "release_accepted": p["release_accepted"],
                "candidate_items": items
            }))?;
            Ok(0)
        }
        Some("inventory") => {
            print(&inventory::audit(&root_arg(&a[1..])?)?)?;
            Ok(0)
        }
        Some("compare-v1-report") if a.len() == 2 => {
            let r = compare::matched_report(Path::new(&a[1]))?;
            print(&r)?;
            Ok(if r["status"] == "FAILED" { 2 } else { 0 })
        }
        Some("native") if a.len() >= 2 => {
            if a[1] == "list" && a.len() == 2 {
                print(&list(&dir))?;
                Ok(0)
            } else {
                launch(&dir, &a[1], &a[2..])
            }
        }
        Some("run") => manifest(&dir, &a[1..]),
        _ => Err("unknown command; metroflow --help".into()),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(c) => ExitCode::from(c),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
