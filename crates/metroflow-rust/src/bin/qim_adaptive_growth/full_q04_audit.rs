//! Read-only, all-epoch recomputation of a frozen full-Q04 campaign.
//! This validator accepts a pinned ORIGINAL controller executable; it does not
//! relax the execution/resume command's exact-current-controller requirement.
use super::*;

const C03_CONTROLLER_SHA: &str = "69979cdda759df78f717d1d997090f7ceb75137673c5988632bda2bbd9694ac4";
const ENGINE_SHA: &str = "83a83a69fc0efa5e79924f692a58af510054952804f0408ccb167f24ff273c0a";

fn envelope(e: &Envelope, r: &Runner, controller: &Path) -> R<()> {
    e.job.check()?;
    require(
        e.schema == "full_q04_envelope_v1"
            && e.contract_sha256 == CONTRACT_SHA
            && e.matrix_sha256 == MATRIX_SHA
            && e.source_case == case_id(&e.job.case_directory)?
            && e.executables == r.hashes
            && e.controller_sha256 == C03_CONTROLLER_SHA
            && file_sha(controller)? == C03_CONTROLLER_SHA
            && r.hashes[ENGINE] == ENGINE_SHA,
        "read-only audit exact original controller and physical binaries",
    )?;
    check_authority(&e.root, &e.matrix)?;
    require(
        file_sha(&e.baseline_manifest)? == e.baseline_manifest_sha256,
        "audit baseline input changed",
    )?;
    for (p, h) in &e.initial_files {
        require(
            file_sha(Path::new(p))? == *h,
            "audit historical input changed",
        )?;
    }
    Ok(())
}
fn recompute_placement(old: &Loaded, now: &Loaded, env: &Envelope, rec: &Value) -> R<Value> {
    if env.job.kind == Kind::Witness {
        require(
            value(&now.state.stocks)? == value(&old.state.stocks)?
                && now.snapshot == old.snapshot
                && fixed_choices(&now.source.m)? == fixed_choices(&old.source.m)?
                && now.state.pending == old.state.pending,
            "witness fixed stock/snapshot/mode/time/destination audit",
        )?;
        if !env.job.adaptive_rate {
            require(
                now.source.hash == old.source.hash && value(&now.state)? == value(&old.state)?,
                "frozen arm changed actual physical inputs or retained state",
            )?;
            let reuse = read(&now.ep.join("reuse.json"))?;
            // The complete key is recomputed below by inspect_job with its runner;
            // no path or metadata field alone is accepted as evidence of equality.
            require(
                reuse["origin_source"] == old.source.hash
                    && reuse["not_an_independent_verification_process"] == true,
                "frozen arm reuse declaration",
            )?;
        }
        return Ok(json!({"fixed_population":103000,"fixed_choices":true,"exact_snapshot":true}));
    }
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    let mut prior = old.state.clone();
    prior.config.increment = now.cp.previous_growth;
    let (mut expected, snapshot, fresh, mut growth) = step(
        &matrix,
        case,
        &prior,
        old.snapshot.clone(),
        &old.source.access,
    )
    .map_err(|e| e.to_string())?;
    growth["next_service"] = json!("arterial-high");
    growth["full_q04_calibrated_response"] = rec["response"].clone();
    expected.services.push("arterial-high".into());
    *expected
        .chain
        .last_mut()
        .ok_or("audit missing actual allocation chain")? = growth.clone();
    now.source.bind_state(&mut expected)?;
    require(
        value(&expected)? == value(&now.state)?
            && snapshot == now.snapshot
            && fresh == read(&now.ep.join("fresh_manifest.json"))?
            && growth == read(&now.ep.join("growth.json"))?,
        "actual native Rule-B allocation recomputation differs from saved execution",
    )?;
    let ju = read(&now.ep.join("joint/update.json"))?;
    require(
        ju["prior_manifest_sha256"] == old.source.hash["manifest_sha256"]
            && ju["prior_day_sha256"] == old.source.hash["day_sha256"]
            && ju["policy"]["prior_access_sha256"] == old.source.hash["access_sha256"],
        "audit joint choice own-prior source",
    )?;
    let jm = read(&now.ep.join("joint/manifest.json"))?;
    let jmm = read(&now.ep.join("joint/mm.json"))?;
    identity(&jm, &jmm)?;
    require(
        ju["next_mm_identity"] == jmm["identity"],
        "audit joint output identity",
    )?;
    let mut moved = fresh;
    let transfer = transfer::transfer_q04(
        &jm,
        &mut moved,
        &case.day,
        old.cp.latent_rate,
        now.cp.latent_rate,
    )?;
    require(
        transfer == rec["transfer"],
        "actual service integerization/choice transfer recomputation",
    )?;
    Ok(
        json!({"recomputed_native_B":true,"recomputed_native_transfer":true,
        "requested":now.cp.previous_growth,"placed":pop(&now.state)?-pop(&old.state)?,
        "prior_pending":old.state.pending,"pending":now.state.pending}),
    )
}
fn inspect_job(dir: &Path, r: &Runner, controller: &Path, expected: &Job) -> R<Value> {
    let env: Envelope = object(&dir.join("job.json"))?;
    envelope(&env, r, controller)?;
    require(
        env.job == *expected,
        "actual campaign job differs from frozen declaration",
    )?;
    let eh = file_sha(&dir.join("job.json"))?;
    require(
        current_index(dir, &env)? == expected.updates && !dir.join("resume.json").exists(),
        "complete original trajectory coverage",
    )?;
    let tr = read(&dir.join("trajectory.json"))?;
    require(
        tr["schema"] == "full_q04_trajectory_v1"
            && tr["contract_sha256"] == CONTRACT_SHA
            && tr["job"] == value(expected)?
            && tr["envelope_sha256"] == eh
            && tr["start_update"] == 0
            && tr["completed_updates"] == expected.updates
            && tr["target_updates"] == expected.updates
            && tr["complete"] == true,
        "trajectory declaration/coverage",
    )?;
    let stored_rows = records(&tr["epochs"])?;
    require(
        stored_rows.len() == expected.updates as usize + 1,
        "missing/duplicate trajectory rows",
    )?;
    let mut old: Option<Loaded> = None;
    let mut rows = Vec::new();
    let mut first_source = Value::Null;
    let mut final_cp = Value::Null;
    for n in 0..=expected.updates {
        let ep = epoch_dir(dir, n);
        let now = load_epoch(&ep, &env, &eh, r)?;
        require(
            now.cp.update_index == n,
            "directory/checkpoint index mismatch",
        )?;
        let ch = file_sha(&ep.join("checkpoint.json"))?;
        let rh = file_sha(&ep.join("receipt.json"))?;
        let rec = read(&ep.join("receipt.json"))?;
        require(
            stored_rows[n as usize]["update_index"] == n
                && stored_rows[n as usize]["checkpoint_sha256"] == ch
                && stored_rows[n as usize]["receipt_sha256"] == rh
                && stored_rows[n as usize]["receipt"] == rec,
            "trajectory raw row mismatch",
        )?;
        let met = metrics(&now.source, &env.job)?;
        require(
            rec["metrics"] == met,
            "stored metrics differ from native actual outputs",
        )?;
        let placement = if let Some(prev) = &old {
            require(
                rec["prior_checkpoint_dir"] == json!(prev.ep)
                    && rec["prior_checkpoint_sha256"]
                        == file_sha(&prev.ep.join("checkpoint.json"))?,
                "non-contiguous own trajectory",
            )?;
            let p = recompute_placement(prev, &now, &env, &rec)?;
            if expected.kind == Kind::Witness && !expected.adaptive_rate {
                let a = physical_key(
                    &prev.source,
                    &prev.state,
                    &prev.snapshot,
                    &prev.cp.params,
                    prev.cp.latent_rate,
                    expected.spec(),
                    r,
                )?;
                let b = physical_key(
                    &now.source,
                    &now.state,
                    &now.snapshot,
                    &now.cp.params,
                    now.cp.latent_rate,
                    expected.spec(),
                    r,
                )?;
                let reuse = read(&ep.join("reuse.json"))?;
                require(
                    a == b
                        && reuse["full_physical_key"] == a
                        && reuse["full_physical_key_sha256"] == digest(&a)?,
                    "actual full reuse identity",
                )?;
            }
            p
        } else {
            let (matrix, _) = Matrix::load(&env.matrix)?;
            let case = case_for(&matrix, &env.source_case)?;
            check_reference(&now.cp.reference, r, case, expected.kind == Kind::Witness)?;
            let central = resp(response::fit_params(
                r0(case)?,
                now.cp.reference.service_cost_s,
                now.cp.reference.work_cost_s,
                0.5,
            ))?;
            let calibration = resp(response::calibration_report(&central))?;
            let initialization = read(&ep.join("initialization.json"))?;
            require(
                calibration["pass"] == true
                    && initialization["nominal_calibration"] == calibration
                    && initialization["params"] == value(&now.cp.params)?
                    && initialization["reference"] == value(&now.cp.reference)?,
                "actual synthetic calibration/anchor binding",
            )?;
            first_source = now.source.hash.clone();
            json!({"initial_population":pop(&now.state)?,"calibration":calibration})
        };
        now.source.unchanged()?;
        require(
            file_sha(&ep.join("state.json"))? == now.cp.state_sha256
                && file_sha(&ep.join("snapshot.json"))? == now.cp.snapshot_sha256,
            "retained state changed during audit",
        )?;
        rows.push(
            json!({"n":n,"native_epoch":now.cp.native_epoch,"checkpoint_sha256":ch,
            "receipt_sha256":rh,"source":now.source.hash,"params":now.cp.params,
            "latent_rate":now.cp.latent_rate,"requested_growth":now.cp.previous_growth,
            "population":pop(&now.state)?,"pending":now.state.pending,"metrics":met,
            "allocation":placement}),
        );
        final_cp = value(&now.cp)?;
        old = Some(now);
    }
    let last = old.ok_or("empty trajectory")?;
    let memory = resp(response::memory_budget(
        &last.cp.service_observation_mask,
        last.cp.params.alpha,
    ))?;
    let premise =
        expected.kind != Kind::Long || (memory.n_eff == 26 && memory.initial_weight_upper < 1e-3);
    require(
        premise
            && tr["observed_memory"] == value(&memory)?
            && tr["effective_observation_premise"] == premise
            && tr["passed"] == true
            && tr["final_source"] == last.source.hash,
        "actual observed memory/final source",
    )?;
    Ok(
        json!({"job":expected,"envelope_sha256":eh,"trajectory_sha256":file_sha(&dir.join("trajectory.json"))?,
        "initial_source":first_source,"final_source":last.source.hash,"final_epoch_dir":last.ep,
        "final_checkpoint":final_cp,"memory":memory,"rows":rows,"passed":true}),
    )
}
pub(super) fn run(a: &[String]) -> R<()> {
    if a.len() != 3 {
        return Err("full-q04-audit CAMPAIGN ORIGINAL_BIN_DIR NEW_REPORT_JSON".into());
    }
    let dir = Path::new(&a[0]).canonicalize()?;
    let bins = Path::new(&a[1]).canonicalize()?;
    let out = Path::new(&a[2]);
    require(!out.exists(), "audit output exists")?;
    let r = Runner::new(&bins)?;
    let controller = bins.join("metroflow-qim-luti");
    let jobs = jobs_read(&dir.join("jobs.json"))?;
    let mut rows = Vec::new();
    for job in &jobs {
        rows.push(inspect_job(&dir.join(&job.id), &r, &controller, job)?);
    }
    let report = json!({"schema":"full_q04_native_all_epoch_audit_v1","contract_sha256":CONTRACT_SHA,
        "campaign":dir,"jobs_sha256":file_sha(&dir.join("jobs.json"))?,
        "original_controller_sha256":file_sha(&controller)?,"validator_sha256":file_sha(&std::env::current_exe()?)?,
        "physical_binaries":r.hashes,"coverage":13,"jobs":rows,"passed":true,
        "native_allocation_recomputed":true,"full_q04_completion":false});
    write(out, &report)?;
    Ok(())
}
