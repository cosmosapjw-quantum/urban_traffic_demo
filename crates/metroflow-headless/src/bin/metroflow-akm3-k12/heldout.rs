//! K13 uses the K12 native supervisor primitives and the unchanged K11 solver.
use super::*;
const K12_PIN: &str = "b801f820b318f99cdab3a86bcc3591954a860363ccc2991f0af660696e4c7a24";
fn source_case(h: &str) -> Result<(&'static str, u64, u64)> {
    match h {
        metroflow_headless::service_feasibility::RIVER_SHA => {
            Ok(("river_weekday_s17", 3158, 120000))
        }
        metroflow_headless::service_feasibility::COASTAL_SHA => {
            Ok(("coastal_weekend_s41", 2696, 100000))
        }
        _ => Err("K13 held-out source pin".into()),
    }
}
fn plan(args: &[PathBuf; 6], step: u64) -> Result<k11::PreflightPlan> {
    req(hash(&args[3])? == K12_PIN, "K12 predecessor pin")?;
    source_case(&hash(&args[0])?)?;
    k11::build_heldout(
        &fs::read(&args[0]).map_err(err)?,
        &fs::read(&args[1]).map_err(err)?,
        &fs::read(&args[2]).map_err(err)?,
        step,
    )
}
fn check_plan(v: &Value, w: &Value, source_sha: &str, step: u64) -> Result<()> {
    let (_, links, persons) = source_case(source_sha)?;
    req(
        v["source_sha"] == source_sha
            && v["law_identity"] == k11::MODEL
            && v["model_identity"] == k11::HELDOUT_MODEL
            && v["links"] == links
            && v["census"]["source_population"] == 100000
            && v["step"] == step,
        "heldout plan identity",
    )?;
    let c = &v["census"];
    let q = 16_000_000_000u64;
    req(
        c["source_car_q"] == persons * 3 * q / 5
            && c["source_bus_q"] == persons * q / 4
            && c["source_noncar_q"] == persons * 3 * q / 20
            && c["source_cargo_g"] == 1000000,
        "heldout exact source totals",
    )?;
    for k in [
        "source_sha",
        "source_city",
        "source_schedule",
        "topology_sha",
        "registry_sha256",
        "heldout_registry",
        "census",
        "runs",
        "person_cohorts",
        "carrier_groups",
        "links",
        "nodes",
        "law_identity",
    ] {
        req(
            v.get(k).is_some_and(|x| w.get(k) == Some(x)),
            &format!("heldout plan mismatch {k}"),
        )?;
    }
    if step == 4 {
        req(
            v["input_sha"] == w["input_sha"],
            "coarse input SHA mismatch",
        )?;
    }
    Ok(())
}
fn probe(args: [PathBuf; 6]) -> Result<Value> {
    let cap = impose_cap()?;
    let begin = Instant::now();
    let p = plan(&args, 4)?;
    let v = k11::plan_receipt(&p)?;
    check_plan(&v, &v, &hash(&args[0])?, 4)?;
    // The export is for the independent oracle, not a scientific runtime input.
    let f = File::create_new(&args[5]).map_err(err)?;
    let mut z = zstd::stream::write::Encoder::new(std::io::BufWriter::with_capacity(65536, f), 3)
        .map_err(err)?;
    serde_json::to_writer(&mut z, &p).map_err(err)?;
    let mut f = z.finish().map_err(err)?;
    f.flush().map_err(err)?;
    f.get_ref().sync_all().map_err(err)?;
    Ok(
        json!({"schema":"metroflow_akm3_k13_probe_v0","status":"HELDOUT_PLAN_PINNED","plan":v,"plan_archive_sha256":hash(&args[5])?,"plan_archive_bytes":fs::metadata(&args[5]).map_err(err)?.len(),"address_space_limit_bytes":cap,"total_s":begin.elapsed().as_secs_f64(),"release_accepted":false}),
    )
}
fn worker_heldout(mode: &str, args: [PathBuf; 6]) -> Result<Value> {
    let begin = Instant::now();
    let cap = k11::address_cap()?;
    let step = if mode == "fine8" { 2 } else { 4 };
    let p = plan(&args, step)?;
    let pr = k11::plan_receipt(&p)?;
    let expected = read(&args[4])?;
    let out = &args[5];
    check_plan(&pr, &expected["plan"], &hash(&args[0])?, step)?;
    let prep = begin.elapsed().as_secs_f64();
    let (mut v, cp) = match mode {
        "full" => {
            let cp = out.join("full.bin");
            let v = k11::execute_heldout_prefix(
                p,
                86400,
                &cp,
                None,
                &out.join("full.progress.jsonl"),
                Some(&out.join("cut20.bin")),
                Some(&out.join("cut8.bin")),
            )?;
            (v, cp)
        }
        "replay" => {
            let cp = out.join("replay.bin");
            let v = k11::execute_heldout_prefix(
                p,
                86400,
                &cp,
                Some(&out.join("cut20.bin")),
                &out.join("replay.progress.jsonl"),
                None,
                None,
            )?;
            (v, cp)
        }
        "fine8" => {
            let cp = out.join("fine8.bin");
            let v = k11::execute_heldout_prefix(
                p,
                28800,
                &cp,
                None,
                &out.join("fine8.progress.jsonl"),
                None,
                None,
            )?;
            (v, cp)
        }
        "recover-full" | "recover-replay" => {
            let cp = out.join(if mode == "recover-full" {
                "full.bin"
            } else {
                "replay.bin"
            });
            let v = k11::recover_terminal(p, &cp)?;
            (v, cp)
        }
        "inspect" => {
            let cp = out.join("full.bin");
            let v = k11::recover(p, &cp)?;
            (v, cp)
        }
        _ => return Err("K13 worker mode".into()),
    };
    v["prepare_s"] = json!(prep);
    v["checkpoint_sha256"] = json!(hash(&cp)?);
    v["checkpoint_file_bytes"] = json!(fs::metadata(&cp).map_err(err)?.len());
    v["total_s"] = json!(begin.elapsed().as_secs_f64());
    v["address_space_limit_bytes"] = json!(cap);
    Ok(v)
}
fn child_heldout(mode: &str, args: &[PathBuf; 6], limit: Duration) -> Result<ChildOutcome> {
    let mut c = Command::new(std::env::current_exe().map_err(err)?);
    c.arg("worker-heldout").arg(mode).args(args);
    launch(
        c,
        &args[5].join(format!("{mode}.json")),
        &args[5].join(format!("{mode}.stderr")),
        limit,
    )
}
fn verify_heldout(
    v: &Value,
    w: &Value,
    source: &str,
    start: u64,
    end: u64,
    step: u64,
) -> Result<()> {
    check_plan(&v["plan"], w, source, step)?;
    req(
        v["status"] == "WEIGHTED_PREFIX_EXECUTED_SCOPED"
            && v["model_identity"] == k11::HELDOUT_MODEL
            && v["start_s"].as_f64() == Some(start as f64)
            && v["time_s"] == end
            && v["release_accepted"] == false
            && v["original_transport_ticks"] == 0
            && v["python_runtime_dependency"] == "none",
        "heldout run clock/scope",
    )?;
    let n = (end - start) * 32 / step;
    let ex = v["executed_steps"].as_u64().ok_or("executed steps")?;
    let skip = v["skipped_steps"].as_u64().ok_or("skipped steps")?;
    req(
        v["logical_steps"] == n && ex.checked_add(skip) == Some(n) && valid_resources(v),
        "heldout logical steps/resources",
    )?;
    let rows = v["phases"].as_array().ok_or("phase rows")?;
    let (mut prev, mut e, mut s) = (start, 0u64, 0u64);
    for r in rows {
        let t = r["tick"].as_u64().ok_or("phase tick")?;
        let a = r["executed_steps"].as_u64().ok_or("phase executed")?;
        let b = r["skipped_steps"].as_u64().ok_or("phase skipped")?;
        req(
            t % 32 == 0
                && t / 32 > prev
                && r["phase_start_s"].as_f64() == Some(prev as f64)
                && r["time_s"].as_f64() == Some(t as f64 / 32.)
                && a.checked_add(b) == Some((t / 32 - prev) * 32 / step),
            "phase clock census",
        )?;
        req(
            r["canonical_state_bytes"]
                .as_u64()
                .is_some_and(|z| z <= 2 * 1024u64.pow(3))
                && r["checkpoint_bytes"]
                    .as_u64()
                    .is_some_and(|z| z <= 512 * 1024u64.pow(2)),
            "phase codec bounds",
        )?;
        e += a;
        s += b;
        prev = t / 32;
    }
    req(prev == end && e == ex && s == skip, "heldout phase total")
}
fn campaign_heldout(args: [PathBuf; 6]) -> Result<Value> {
    let cap = impose_cap()?;
    let begin = Instant::now();
    let out = &args[5];
    fs::create_dir(out).map_err(err)?;
    let exe = std::env::current_exe().map_err(err)?;
    let before = args[..5]
        .iter()
        .map(|p| hash(p))
        .collect::<Result<Vec<_>>>()?;
    let binary = hash(&exe)?;
    let (case, _, _) = source_case(&before[0])?;
    let expected = read(&args[4])?;
    let want = &expected["plan"];
    check_plan(want, want, &before[0], 4)?;
    let mut r = json!({"schema":"metroflow_akm3_k13_campaign_v0","status":"RUNNING","case":case,"model_identity":k11::HELDOUT_MODEL,"law_identity":k11::MODEL,"input_sha256":want["input_sha"],"source_files_sha256":before,"executable_sha256":binary,"address_space_limit_bytes":cap,"wall_limit_s":WALL,"full_run_attempts":0,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,"research_full_day_verified":false,"children":{}});
    let rp = out.join("RECEIPT.json");
    atomic(&rp, &r)?;
    let run = (|| -> Result<()> {
        r["stage"] = json!("full");
        r["full_run_attempts"] = json!(1);
        atomic(&rp, &r)?;
        let remain = Duration::from_secs(WALL)
            .checked_sub(begin.elapsed())
            .ok_or("full deadline")?;
        let f = child_heldout("full", &args, remain)?;
        r["children"]["full"] = json!(f);
        req(
            f.success,
            if f.timed_out {
                "full timeout"
            } else {
                "full child nonzero"
            },
        )?;
        let full = read(&out.join("full.json"))?;
        verify_heldout(&full, want, &before[0], 0, 86400, 4)?;
        req(
            hash(&out.join("full.bin"))?
                == full["checkpoint_sha256"]
                    .as_str()
                    .ok_or("final file hash")?,
            "final checkpoint bytes",
        )?;
        let cut = hash(&out.join("cut20.bin"))?;
        let cut8 = hash(&out.join("cut8.bin"))?;
        let elapsed = begin.elapsed().as_secs_f64();
        req(elapsed <= WALL as f64, "full wall limit")?;
        r["full_elapsed_including_preparation_io_validation_s"] = json!(elapsed);
        r["full"] = full;
        r["cut20_sha256"] = json!(cut);
        r["cut8_sha256"] = json!(cut8);
        r["stage"] = json!("replay");
        atomic(&rp, &r)?;
        let z = child_heldout("replay", &args, Duration::from_secs(240))?;
        r["children"]["replay"] = json!(z);
        req(
            z.success,
            if z.timed_out {
                "replay timeout"
            } else {
                "replay child nonzero"
            },
        )?;
        let v = read(&out.join("replay.json"))?;
        verify_heldout(&v, want, &before[0], 72000, 86400, 4)?;
        req(
            hash(&out.join("replay.bin"))?
                == r["full"]["checkpoint_sha256"]
                    .as_str()
                    .ok_or("final hash")?
                && v["checkpoint_sha256"] == r["full"]["checkpoint_sha256"]
                && hash(&out.join("cut20.bin"))? == cut,
            "heldout same-run suffix byte mismatch",
        )?;
        req(
            match_phase(
                r["full"]["phases"].as_array().unwrap().last().unwrap(),
                v["phases"].as_array().unwrap().last().unwrap(),
            ),
            "heldout suffix state mismatch",
        )?;
        r["replay"] = v;
        r["checkpoint_bytes_equal"] = json!(true);
        r["stage"] = json!("recovery");
        atomic(&rp, &r)?;
        for mode in ["recover-full", "recover-replay"] {
            let z = child_heldout(mode, &args, Duration::from_secs(120))?;
            r["children"][mode] = json!(z);
            req(
                z.success,
                if z.timed_out {
                    "terminal recovery timeout"
                } else {
                    "terminal recovery nonzero"
                },
            )?;
            let v = read(&out.join(format!("{mode}.json")))?;
            req(
                v["status"] == "RECOVERED_FULL_DAY_RESEARCH_ONLY"
                    && v["checkpoint_sha256"] == r["full"]["checkpoint_sha256"]
                    && valid_resources(&v)
                    && match_phase(
                        r["full"]["phases"].as_array().unwrap().last().unwrap(),
                        &v["snapshot"],
                    ),
                "heldout terminal recovery",
            )?;
            req(v["terminal_ledger"].is_object(), "terminal ledger")?;
            r[mode] = v;
        }
        req(
            r["recover-full"]["terminal_ledger"] == r["recover-replay"]["terminal_ledger"],
            "heldout terminal ledger mismatch",
        )?;
        req(
            args[..5]
                .iter()
                .map(|p| hash(p))
                .collect::<Result<Vec<_>>>()?
                == before
                && hash(&exe)? == binary,
            "heldout inputs changed",
        )?;
        r["terminal_ledger"] = r["recover-full"]["terminal_ledger"].clone();
        r["research_full_day_verified"] = json!(true);
        r["status"] = json!("VERIFIED_SCOPED_FULL_DAY");
        r["stage"] = json!("complete");
        Ok(())
    })();
    if let Err(e) = run {
        r["status"] = json!(if e.contains("timeout")
            || e.contains("deadline")
            || e.contains("wall limit")
        {
            "BLOCKED_RESOURCE"
        } else {
            "BLOCKED_EXECUTION_OR_VALIDATION"
        });
        r["failure"] = json!(e);
        if out.join("full.bin").is_file() {
            if let Ok(z) = child_heldout("inspect", &args, Duration::from_secs(120)) {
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
    atomic(&rp, &r)?;
    Ok(r)
}
pub(super) fn dispatch(mode: &str, a: &[std::ffi::OsString]) -> Result<Value> {
    let path = |i: usize| PathBuf::from(&a[i]);
    match mode{
        "probe-heldout" if a.len()==7=>probe(std::array::from_fn(|i|path(i+1))),
        "campaign-heldout" if a.len()==7=>campaign_heldout(std::array::from_fn(|i|path(i+1))),
        "worker-heldout" if a.len()==8=>worker_heldout(a[1].to_str().ok_or("worker mode")?,std::array::from_fn(|i|path(i+2))),
        "refine-heldout" if a.len()==7=>{
            impose_cap()?;let args=std::array::from_fn(|i|path(i+1));let r=child_heldout("fine8",&args,Duration::from_secs(WALL))?;
            if !r.success{return Ok(json!({"status":"BLOCKED_REFINEMENT","child":r,"release_accepted":false}));}
            let v=read(&args[5].join("fine8.json"))?;verify_heldout(&v,&read(&args[4])?["plan"],&hash(&args[0])?,0,28800,2)?;
            Ok(json!({"status":"VERIFIED_SCOPED_REFINEMENT_PREFIX","fine":v,"child":r,"release_accepted":false}))
        },
        _=>Err("K13 usage: probe-heldout MANIFEST K06 K10 K12 UNUSED PLAN_ARCHIVE | campaign-heldout/refine-heldout MANIFEST K06 K10 K12 PROBE OUTDIR | worker-heldout MODE MANIFEST K06 K10 K12 PROBE OUTDIR".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_unregistered_source_and_incomplete_plan() {
        assert!(source_case("not-original").is_err());
        assert!(check_plan(
            &json!({}),
            &json!({}),
            metroflow_headless::service_feasibility::RIVER_SHA,
            4
        )
        .is_err());
    }
}
