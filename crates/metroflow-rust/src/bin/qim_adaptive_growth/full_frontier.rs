//! Actual epoch15 -> 16 continuation of the frozen selected economic frontier.
//! This is a feasibility/causal-lineage gate, not another policy-winner claim.
use super::*;
use crate::adaptive_growth::{copy_new, ENGINE};

const FRONTIER_SPEC: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
const FRONTIER_CASE: &str = "valley_weekday_s7";
const FRONTIER_MATRIX_SHA: &str =
    "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
const ORIGIN_CHECKPOINT: &str = "/home/cosmosapjw/metroflow_q04_exchange_raw_20261204/checkpoint";
const SOURCE_LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_gridrank_20261204/checkpoint_sources.json"
));
const ORIGIN_LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_exchange_20261204/checkpoint_sources.json"
));
const ARCHIVED_FILES: [(&str, &str); 10] = [
    ("balanced/manifest.json", "manifest_sha256"),
    ("balanced/mm.json", "mm_sha256"),
    ("day/day.json", "day_sha256"),
    ("day/access_0.json", "access_sha256"),
    ("state.json", "state_sha256"),
    ("economic.json", "economic_sha256"),
    ("allocation.json", "allocation_sha256"),
    ("receipt.json", "receipt_sha256"),
    ("snapshot.json", "snapshot_sha256"),
    ("day/run.execution.json", "execution_sha256"),
];
const ENTRY_GATES: [&str; 10] = [
    "local_correction_evidence",
    "all_18_days_admitted",
    "all_12_original_mean_curve_pairs",
    "all_5_gain_magnitudes",
    "same_qualified_fine_winner",
    "source_correct_28800_restart_to_86400",
    "baseline_same_grid_replay",
    "selected_finest_two_fresh_replays",
    "numeric_predicate_controls",
    "source_preserved",
];

fn checkpoint_inventory(cp: &Path) -> R<Value> {
    let lock: Value = serde_json::from_str(SOURCE_LOCK)?;
    let mut result = json!({"checkpoint_dir":path(cp)?,"policy":"exchange_j50"});
    for (f, key) in ARCHIVED_FILES {
        let h = file_sha(&cp.join(f))?;
        require(
            lock["files"][format!("exchange_j50/{f}")] == h,
            &format!("frozen selected checkpoint bytes: {f}"),
        )?;
        result[key] = json!(h);
    }
    Ok(result)
}

fn entry_prerequisite(entry: &Value, selected: &Value) -> R<()> {
    require(
        entry["schema"] == "metroflow-nodewait-native-prerequisite-v1"
            && entry["complete_prerequisite_pass"].as_bool() == Some(true)
            && entry["selected_policy"] == "exchange_j50"
            && entry["selected_source"]["policy"] == "exchange_j50"
            && entry["selected_index"].as_u64() == Some(2),
        "native selected-entry prerequisite",
    )?;
    for g in ENTRY_GATES {
        require(
            entry["gates"][g].as_bool() == Some(true),
            &format!("native entry predicate absent or false: {g}"),
        )?;
    }
    for (_, key) in ARCHIVED_FILES.into_iter().take(9) {
        require(
            !selected[key].is_null() && entry["selected_source"][key] == selected[key],
            &format!("native entry selected source mismatch: {key}"),
        )?;
    }
    Ok(())
}

/// The historical day is checked against its historical executable, never
/// labelled as a run of the current executable. Fresh observations are mandatory.
fn archived_source(cp: &Path, selected: &Value) -> R<Source> {
    let lock: Value = serde_json::from_str(SOURCE_LOCK)?;
    let m = read(&cp.join("balanced/manifest.json"))?;
    let mm = read(&cp.join("balanced/mm.json"))?;
    let day = read(&cp.join("day/day.json"))?;
    let access = read(&cp.join("day/access_0.json"))?;
    identity(&m, &mm)?;
    let hash = json!({
        "manifest_sha256":selected["manifest_sha256"],
        "mm_sha256":selected["mm_sha256"],
        "day_sha256":selected["day_sha256"],
        "access_sha256":selected["access_sha256"],
        "static_identity":m["static"]["identity"],
        "schedule_identity":m["calendar"]["schedule_identity"],
        "mm_identity":mm["identity"]
    });
    require(
        mm["case"] == FRONTIER_CASE
            && day["manifest_sha256"] == hash["manifest_sha256"]
            && day["executable_sha256"] == lock["bins"][ENGINE]
            && day["multimodal"]["input_identity"] == mm["identity"]
            && string(&day["run_spec"])?.rsplit_once(";mm=").map(|x| x.1)
                == mm["identity"].as_str()
            && num(&day["time_s"])? == 86400.
            && num(&day["step_s"])? == 5.
            && num(&day["threads"])? == 1.
            && access["binding"]["city_identity"] == mm["city_identity"]
            && access["binding"]["manifest_static_identity"] == m["static"]["identity"]
            && access["binding"]["run_spec"] == day["run_spec"]
            && access["binding"]["model_identity"] == day["model_identity"]
            && num(&access["binding"]["end_s"])? == 86400.
            && !access["full"]["choice_by_purpose_od"].is_null()
            && access["full"]["choice_by_purpose_od"] == day["qim_choice_by_purpose_od"],
        "historical source binding",
    )?;
    Ok(Source {
        dir: cp.to_owned(),
        m,
        mm,
        day,
        access,
        hash,
    })
}

/// Reconstruct cumulative consumption from the original atlas. The latest
/// allocation's residual is a cross-check, not the origin for another reset.
fn reserve_ledger(sites: &[Site], origin: &Value, last: &Value) -> R<Value> {
    let original = indexed(origin)?;
    let prior = indexed(last)?;
    require(
        sites.len() == original.len() && sites.len() == prior.len(),
        "persistent reserve support",
    )?;
    let (mut initial, mut remaining, mut used, mut area) = (0i64, 0i64, 0i64, 0i64);
    for site in sites {
        let o = original
            .get(site.id.as_str())
            .ok_or("original reserve site")?;
        let p = prior.get(site.id.as_str()).ok_or("prior reserve site")?;
        let j0 = i(&o["base_job"])?;
        let s0 = i(&o["base_service"])?;
        let k = i(&o["atlas_capacity"])?;
        let r0 = i(&o["reserve"])?;
        require(
            k == site.capacity && r0 == k - j0 && site.job >= j0 && site.service >= s0,
            "original reserve geometry",
        )?;
        let r = persistent_remaining(k, site.job, site.service, s0)?;
        let n = (site.job - j0)
            .checked_add(site.service - s0)
            .ok_or("reserve use overflow")?;
        require(
            site.reserve == r
                && r0.checked_sub(n) == Some(r)
                && i(&p["atlas_capacity"])? == k
                && i(&p["base_job"])?.checked_add(i(&p["job_added"])?) == Some(site.job)
                && i(&p["base_service"])?.checked_add(i(&p["service_added"])?)
                    == Some(site.service)
                && i(&p["remaining"])? == r
                && i(&p["reserve"])?
                    .checked_sub(i(&p["job_added"])?)
                    .and_then(|x| x.checked_sub(i(&p["service_added"]).ok()?))
                    == Some(r),
            "persistent reserve reset, double charge, or stale allocation",
        )?;
        initial = initial.checked_add(r0).ok_or("origin reserve overflow")?;
        remaining = remaining
            .checked_add(r)
            .ok_or("remaining reserve overflow")?;
        used = used.checked_add(n).ok_or("consumed reserve overflow")?;
        area = area
            .checked_add(
                n.checked_mul(area_cost(site.density)?)
                    .ok_or("cumulative area product")?,
            )
            .ok_or("cumulative area overflow")?;
    }
    require(
        initial.checked_sub(used) == Some(remaining),
        "cumulative reserve equation",
    )?;
    Ok(json!({
        "original":initial, "remaining":remaining, "consumed":used,
        "cumulative_area_units":area, "area_scale":AREA_SCALE,
        "cumulative_net_ha_equiv":area as f64 / AREA_SCALE as f64
    }))
}

fn stock_transition(before: &Value, after: &Value, allocation: &Value) -> R<Value> {
    let j = i(&allocation["jobs_added"])?;
    let s = i(&allocation["service_added"])?;
    require(
        j <= BUD[0]
            && s <= BUD[1]
            && j.checked_add(s) == Some(i(&allocation["total"])?)
            && num(&before["population"])? == P
            && num(&after["population"])? == P
            && num(&after["job_stock"])? == num(&before["job_stock"])? + j as f64
            && num(&after["service_stock"])? == num(&before["service_stock"])? + s as f64
            && num(&after["freight_index"])? == num(&before["freight_index"])?,
        "frontier stock transition",
    )?;
    Ok(json!({
        "population_before":P, "population_after":P,
        "jobs_before":before["job_stock"], "jobs_after":after["job_stock"], "jobs_added":j,
        "services_before":before["service_stock"], "services_after":after["service_stock"],
        "services_added":s, "freight_index":after["freight_index"],
        "freight_kg_before":before["freight_declared_kg"],
        "freight_kg_after":after["freight_declared_kg"]
    }))
}

fn advance(
    ctx: &LandCtx<'_>,
    out: &Path,
    allocation: &Value,
    origin: &Value,
    origin_sha: &str,
    entry_sha: &str,
    historical: &Value,
) -> R<Value> {
    fs::create_dir(out)?;
    write(&out.join("allocation.json"), allocation)?;
    let allocation_sha = file_sha(&out.join("allocation.json"))?;
    let (j, s) = consume(ctx.src, ctx.econ, ctx.snap, origin, allocation)?;
    let mut snap = ctx.snap.clone();
    for b in snap["blocks"].as_array_mut().ok_or("snapshot blocks")? {
        if let Some(v) = j.get(string(&b["id"])?) {
            require(v.fract() == 0., "integer physical jobs")?;
            b["jobs"] = json!(*v as u64);
        }
    }
    seal(&mut snap, "identity")?;
    let h = map(ctx.econ, "freight_attraction_index_by_block")?;
    freight_observation(&ctx.src.day)?;
    let (f, freight_response) = freight_step(
        num(&ctx.econ["freight_declared_kg"])?,
        num(&ctx.src.day["cargo_kg"]["requested"])?,
        num(&ctx.src.day["cargo_kg"]["delivered"])?,
        num(&ctx.src.day["freight"]["consignment_delivery_delay_s"]["mean"])?,
        true,
    )?;
    let (fresh, preparation) =
        prepare_snapshot(snap.clone(), ctx.case, ctx.matrix, 5.).map_err(|e| e.to_string())?;
    let (mut m, report) = lift(ctx.joint, &fresh, &j, &s, &h, f, ctx.rate)?;
    let mut state = ctx.state.clone();
    state.epoch = state.epoch.checked_add(1).ok_or("epoch overflow")?;
    state.time_s += 604800.;
    state.config.increment = 0;
    state.last_projects.clear();
    state.city_identity = string(&snap["identity"])?.to_owned();
    state.services.push("arterial-high".into());
    require(state.epoch == 16, "one actual selected frontier epoch")?;
    let mut economic = json!({
        "schema":"q04_lexland_economic_v1", "identity":"", "epoch":state.epoch,
        "policy":"exchange_j50", "physical_job_snapshot":snap["identity"],
        "population":106000, "jobs_by_block":j, "service_opportunities_by_block":s,
        "freight_attraction_index_by_block":h, "freight_declared_kg_by_block":report["cargo_by_block"],
        "job_stock":sum(&j), "service_stock":sum(&s), "freight_index":sum(&h),
        "freight_declared_kg":f, "freight_response":freight_response,
        "parent_economic_identity":ctx.econ["identity"], "prior":ctx.src.hash,
        "reserve_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "entry_gate_sha256":entry_sha, "historical_selected_source":historical,
        "scope":"persistent original atlas reserve; own completed-day observations; no housing increase"
    });
    seal(&mut economic, "identity")?;
    let stocks = stock_transition(ctx.econ, &economic, allocation)?;
    write(&out.join("economic.json"), &economic)?;
    let growth = json!({
        "status":"APPLIED", "growth_model":"q04_full_frontier_v1", "epoch":state.epoch,
        "city_identity":ctx.state.city_identity, "next_city_identity":state.city_identity,
        "decided_at_s":state.time_s, "observed_day":[ctx.state.time_s,ctx.state.time_s+86400.],
        "population_after":106000, "increment":0, "pending":state.pending,
        "economic_identity":economic["identity"], "prior":ctx.src.hash,
        "allocation_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "entry_gate_sha256":entry_sha, "freight_response":freight_response,
        "stock_transition":stocks, "preparation":preparation
    });
    state.chain.push(growth.clone());
    write(&out.join("growth.json"), &growth)?;
    let mut mm = prepare_lineage(
        ctx.root,
        ctx.matrix,
        ctx.case,
        &fresh,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":state.chain}), ctx.base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&ctx.src.mm, &mm)?;
    mm["q04_land_choice"] = json!({
        "schema":"q04_land_choice_v1", "prior":ctx.src.hash,
        "economic_identity":economic["identity"],
        "economic_sha256":file_sha(&out.join("economic.json"))?,
        "reserve_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "joint_manifest_sha256":ctx.joint_sha,
        "reference_cost_s":ctx.anchor, "prior_cost_s":ctx.prior_cost, "transfer":report
    });
    mm["q04_full_frontier"] = json!({
        "schema":"q04_full_frontier_transition_v1", "entry_gate_sha256":entry_sha,
        "historical_selected_source":historical, "prior":ctx.src.hash,
        "initial_epoch":15, "epoch":16, "law":FRONTIER_SPEC, "step_s":5.,
        "freight_response":freight_response, "stock_transition":stocks
    });
    reseal(&mut m, &mut mm)?;
    identity(&m, &mm)?;
    let prop = out.join("proposal");
    fs::create_dir(&prop)?;
    write(&prop.join("manifest.json"), &m)?;
    write(&prop.join("mm.json"), &mm)?;
    let bal = out.join("balanced");
    ctx.runner.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&prop.join("manifest.json"))?,
            path(&prop.join("mm.json"))?,
            path(&bal)?,
        ],
        &out.join("balance"),
        None,
    )?;
    let bm = read(&bal.join("manifest.json"))?;
    let bmm = read(&bal.join("mm.json"))?;
    identity(&bm, &bmm)?;
    capacity_only(&m, &bm)?;
    let cert = read(&bal.join("update.json"))?;
    let pol = &cert["policy"];
    let tol = num(&pol["absolute_tolerance_persons"])?;
    let t = num(&report["T_new"])?;
    require(
        pol["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
            && pol["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
            && cert["next_mm_identity"] == bmm["identity"]
            && pol == &bmm["work_capacity_choice"]
            && bmm["q04_land_choice"] == mm["q04_land_choice"]
            && bmm["q04_full_frontier"] == mm["q04_full_frontier"]
            && tol == 1e-10 * num(&report["work"])?
            && (num(&pol["minimum_moved_persons"])? - t).abs() <= tol
            && (num(&pol["measured_l1_persons"])? - 2. * t).abs() <= tol
            && transfer::excess(&bm)? <= tol,
        "frontier work-capacity certificate",
    )?;
    let execution = ctx.runner.day_spec(
        &bal.join("manifest.json"),
        &bal.join("mm.json"),
        &out.join("day"),
        86400,
        true,
        FRONTIER_SPEC,
    )?;
    let observed = Source::read_spec(out, ctx.runner, &ctx.case.id, FRONTIER_SPEC, 5.)?;
    economic_binding(&economic, &observed, &snap)?;
    require(
        observed.mm["q04_land_choice"]["economic_sha256"] == file_sha(&out.join("economic.json"))?
            && observed.mm["q04_land_choice"]["reserve_sha256"] == allocation_sha
            && observed.mm["q04_land_choice"]["reserve_origin_sha256"] == origin_sha
            && spec_without_mm(string(&observed.day["run_spec"])?) == ctx.state.run_spec,
        "frontier actual-day binding",
    )?;
    observed.bind_state(&mut state)?;
    require(
        serde_json::to_value(&state.stocks)? == serde_json::to_value(&ctx.state.stocks)?
            && state.pending == ctx.state.pending
            && state.requested_inmigrants == ctx.state.requested_inmigrants,
        "fixed housing and migration memory",
    )?;
    let post = persistent_sites(&observed, &snap, &economic, origin)?;
    let reserve = reserve_ledger(&post, origin, allocation)?;
    require(
        i(&reserve["remaining"])?.checked_add(i(&allocation["total"])?) == Some(24787),
        "epoch16 reserve consumption",
    )?;
    write(&out.join("snapshot.json"), &snap)?;
    write(&out.join("state.json"), &serde_json::to_value(&state)?)?;
    let receipt = json!({
        "schema":"q04_full_frontier_epoch_v1", "passed":true, "epoch":16,
        "policy":"exchange_j50", "prior":ctx.src.hash, "next":observed.hash,
        "allocation_sha256":allocation_sha, "economic_sha256":file_sha(&out.join("economic.json"))?,
        "reserve_origin_sha256":origin_sha, "entry_gate_sha256":entry_sha,
        "rate_after":ctx.rate, "reference_cost_s":ctx.anchor, "prior_cost_s":ctx.prior_cost,
        "stock_transition":stocks, "freight_response":freight_response, "reserve":reserve,
        "metrics":full_metrics(&observed)?, "purpose_observations":purpose_observations(&observed)?,
        "report":report, "capacity":pol, "execution":execution,
        "scope":"one actual seven-day slow epoch represented by one completed 86400s day"
    });
    ctx.src.unchanged()?;
    write(&out.join("receipt.json"), &receipt)?;
    Ok(receipt)
}

fn completed_inventory(dir: &Path, source: &Value) -> R<Value> {
    let mut v = source.clone();
    v["checkpoint_dir"] = json!(path(dir)?);
    for (f, key) in ARCHIVED_FILES {
        v[key] = json!(file_sha(&dir.join(f))?);
    }
    Ok(v)
}

pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out, entry_p] = a else {
        return Err("full-q04-frontier ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR ENTRY_GATE".into());
    };
    let start = Instant::now();
    let root = Path::new(root).canonicalize()?;
    let matrix_p = Path::new(matrix_p).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    let entry_p = Path::new(entry_p).canonicalize()?;
    let selected = checkpoint_inventory(&cp)?;
    let entry_sha = file_sha(&entry_p)?;
    let entry = read(&entry_p)?;
    entry_prerequisite(&entry, &selected)?;
    require(
        Path::new(string(&entry["selected_source"]["checkpoint_dir"])?).canonicalize()? == cp,
        "native entry selected checkpoint path",
    )?;
    require(
        file_sha(&matrix_p)? == FRONTIER_MATRIX_SHA,
        "frozen city matrix",
    )?;
    let (matrix, _) = Matrix::load(&matrix_p)?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == FRONTIER_CASE)
        .ok_or("frontier case")?;
    let runner = Runner::new(Path::new(bins))?;
    let donor = Path::new(ORIGIN_CHECKPOINT).canonicalize()?;
    let origin_p = donor.join("reserve_origin.json");
    let base_p = donor.join("baseline_manifest.json");
    let origin_lock: Value = serde_json::from_str(ORIGIN_LOCK)?;
    let origin_sha = file_sha(&origin_p)?;
    let base_sha = file_sha(&base_p)?;
    require(
        origin_lock["files"]["reserve_origin.json"] == origin_sha
            && origin_lock["files"]["baseline_manifest.json"] == base_sha,
        "original reserve and baseline source bytes",
    )?;
    let origin = read(&origin_p)?;
    let base = read(&base_p)?;
    let old = archived_source(&cp, &selected)?;
    let snap = read(&cp.join("snapshot.json"))?;
    let econ = read(&cp.join("economic.json"))?;
    let state0: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let previous = read(&cp.join("allocation.json"))?;
    let old_receipt = read(&cp.join("receipt.json"))?;
    economic_binding(&econ, &old, &snap)?;
    require(
        state0.epoch == 15
            && state0.time_s == 15. * 604800.
            && state0.city_identity == string(&snap["identity"])?
            && state0.run_city_identity == string(&old.mm["city_identity"])?
            && state0.manifest_static_identity == string(&old.m["static"]["identity"])?
            && state0.mm_identity == string(&old.mm["identity"])?
            && state0.run_spec == spec_without_mm(string(&old.day["run_spec"])?)
            && state0.stocks.iter().map(|s| s.residents()).sum::<u64>() == 106000
            && num(&econ["epoch"])? == 15.
            && num(&econ["job_stock"])? == 49000.
            && num(&econ["service_stock"])? == 46000.
            && num(&econ["freight_declared_kg"])? == 21000.
            && econ["policy"] == "exchange_j50"
            && previous["policy"] == "exchange_j50"
            && old_receipt["passed"].as_bool() == Some(true)
            && old_receipt["epoch"].as_u64() == Some(15)
            && old_receipt["policy"] == "exchange_j50"
            && old_receipt["next"] == old.hash
            && econ["reserve_sha256"] == selected["allocation_sha256"]
            && old_receipt["allocation_sha256"] == selected["allocation_sha256"]
            && old_receipt["economic_sha256"] == selected["economic_sha256"]
            && old.mm["q04_land_choice"]["economic_sha256"] == selected["economic_sha256"]
            && old.mm["q04_land_choice"]["reserve_sha256"] == selected["allocation_sha256"]
            && econ["reserve_origin_sha256"] == origin_sha
            && old_receipt["reserve_origin_sha256"] == origin_sha
            && old.mm["q04_land_choice"]["reserve_origin_sha256"] == origin_sha,
        "selected epoch15 economic/physical/source closure",
    )?;
    let old_sites = persistent_sites(&old, &snap, &econ, &origin)?;
    let old_reserve = reserve_ledger(&old_sites, &origin, &previous)?;
    require(
        i(&old_reserve["original"])? == 30787
            && i(&old_reserve["remaining"])? == 24787
            && i(&old_reserve["consumed"])? == 6000,
        "selected cumulative reserve",
    )?;
    let rate_before = num(&old_receipt["rate_after"])?;
    let anchor = num(&old_receipt["reference_cost_s"])?;
    require(
        (0.075..=0.225).contains(&rate_before)
            && anchor > 0.
            && anchor <= 86400.
            && num(&old.mm["q04_land_choice"]["reference_cost_s"])? == anchor,
        "retained rate/reference state",
    )?;

    // Inputs have passed the native prerequisite and all historical closure
    // checks before any new output or physical child is created.
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    copy_new(&origin_p, &out.join("reserve_origin.json"))?;
    copy_new(&base_p, &out.join("baseline_manifest.json"))?;
    copy_new(&entry_p, &out.join("ENTRY_GATE.json"))?;
    let config = json!({
        "schema":"q04_full_frontier_config_v1", "case":FRONTIER_CASE,
        "selected_policy":"exchange_j50", "pareto_reference_lambda":16,
        "budgets":{"jobs":1000,"services":500}, "housing_population":106000,
        "initial_epoch":15, "new_epochs":1, "slow_epoch_s":604800,
        "representative_day_s":86400, "step_s":5., "law":FRONTIER_SPEC,
        "routing":"fixed", "rate_law":"existing q04 transfer::rate",
        "rate_reference":0.15, "rate_relaxation":0.5, "rate_cost_scale_s":7200.,
        "freight_response":"existing capped freight_step; own completed-day observations",
        "matrix_sha256":FRONTIER_MATRIX_SHA, "entry_gate_sha256":entry_sha,
        "origin_source":path(&origin_p)?, "origin_sha256":origin_sha,
        "baseline_manifest_source":path(&base_p)?, "baseline_manifest_sha256":base_sha,
        "selected_source":selected, "binary_sha256":runner.hashes,
        "python_scientific_runtime":"none", "engine_workers":1,
        "scope":"selected economic frontier continuation, not a new winner selection"
    });
    write(&out.join("config.json"), &config)?;

    let baseline = out.join("baseline_15");
    fs::create_dir(&baseline)?;
    fs::create_dir(baseline.join("balanced"))?;
    for f in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "snapshot.json",
        "economic.json",
        "allocation.json",
    ] {
        copy_new(&cp.join(f), &baseline.join(f))?;
    }
    let baseline_execution = runner.day_spec(
        &baseline.join("balanced/manifest.json"),
        &baseline.join("balanced/mm.json"),
        &baseline.join("day"),
        86400,
        true,
        FRONTIER_SPEC,
    )?;
    let src = Source::read_spec(&baseline, &runner, &case.id, FRONTIER_SPEC, 5.)?;
    economic_binding(&econ, &src, &snap)?;
    require(
        src.hash["manifest_sha256"] == old.hash["manifest_sha256"]
            && src.hash["mm_sha256"] == old.hash["mm_sha256"]
            && src.m == old.m
            && src.mm == old.mm,
        "fresh baseline must preserve selected physical and slow inputs",
    )?;
    let mut state = state0.clone();
    src.bind_state(&mut state)?;
    let mut compare_state = state0.clone();
    compare_state.run_city_identity = state.run_city_identity.clone();
    compare_state.manifest_static_identity = state.manifest_static_identity.clone();
    compare_state.mm_identity = state.mm_identity.clone();
    compare_state.run_spec = state.run_spec.clone();
    require(
        serde_json::to_value(&state)? == serde_json::to_value(&compare_state)?,
        "baseline changed slow state",
    )?;
    write(&baseline.join("state.json"), &serde_json::to_value(&state)?)?;
    let sites = persistent_sites(&src, &snap, &econ, &origin)?;
    let before = reserve_ledger(&sites, &origin, &previous)?;
    require(before == old_reserve, "rebase changed persistent reserve")?;
    let baseline_receipt = json!({
        "schema":"q04_full_frontier_rebase_v1", "passed":true, "epoch":15,
        "historical_selected_source":selected, "historical_observation":old.hash,
        "next":src.hash, "entry_gate_sha256":entry_sha,
        "preserved":{"slow_stocks":true,"snapshot":true,"choices":true,
            "latent_rate":true,"origin_and_cumulative_reserve":true},
        "rate_after":rate_before, "reference_cost_s":anchor,
        "reserve_origin_sha256":origin_sha, "reserve":before,
        "economic_sha256":file_sha(&baseline.join("economic.json"))?,
        "allocation_sha256":file_sha(&baseline.join("allocation.json"))?,
        "historical_metrics":full_metrics(&old)?,
        "metrics":full_metrics(&src)?, "purpose_observations":purpose_observations(&src)?,
        "previous_law":old.day["run_spec"], "new_law":src.day["run_spec"],
        "execution":baseline_execution,
        "scope":"actual current-executable anchored day; no slow epoch advanced"
    });
    write(&baseline.join("receipt.json"), &baseline_receipt)?;
    let baseline_input = completed_inventory(&baseline, &src.hash)?;
    println!(
        "{}",
        json!({"stage":"frontier_baseline_15","passed":true,
        "source":src.hash,"reserve":before,"metrics":baseline_receipt["metrics"]})
    );

    // Repeat the selected rule using this baseline's actual OD sufficient
    // statistics. There is no reuse of an archived direction or candidate row.
    let times = tau(&sites, &src)?;
    let reference = candidate(&sites, &times, 16)?;
    let reference_x = from_record(&sites, &reference)?;
    let direction = directions(&sites, &times, &reference_x)?;
    let allocation = exchanged(
        &sites,
        &times,
        &reference,
        &reference_x,
        &direction,
        "exchange_j50",
    )?;
    consume(&src, &econ, &snap, &origin, &allocation)?;
    write(
        &out.join("candidates.json"),
        &json!({
            "schema":"q04_full_frontier_allocation_v1", "prior":src.hash,
            "origin_sha256":origin_sha, "sites":sites, "tau":times,
            "reference":reference, "directions":direction, "selected":allocation,
            "scope":"retained selected rule, no new outcome ranking"
        }),
    )?;
    let joint = out.join("joint");
    runner.launch(
        UPDATE,
        &[
            "joint".into(),
            path(&baseline.join("balanced/manifest.json"))?,
            path(&baseline.join("balanced/mm.json"))?,
            path(&baseline.join("day/access_0.json"))?,
            path(&baseline.join("day/day.json"))?,
            "7200".into(),
            path(&joint)?,
        ],
        &out.join("joint"),
        None,
    )?;
    let jm = read(&joint.join("manifest.json"))?;
    let jmm = read(&joint.join("mm.json"))?;
    identity(&jm, &jmm)?;
    let update = read(&joint.join("update.json"))?;
    require(
        update["prior_manifest_sha256"] == src.hash["manifest_sha256"]
            && update["prior_day_sha256"] == src.hash["day_sha256"]
            && update["policy"]["prior_access_sha256"] == src.hash["access_sha256"]
            && update["next_mm_identity"] == jmm["identity"],
        "frontier joint update consumes own completed baseline",
    )?;
    let joint_sha = file_sha(&joint.join("manifest.json"))?;
    let prior_cost = transfer::service_cost(&src.access)?.ok_or("missing service observations")?;
    let rate_after = transfer::rate(rate_before, 0.15, Some(prior_cost), anchor);
    require(
        rate_after.is_finite() && (0.075..=0.225).contains(&rate_after),
        "frontier rate update domain",
    )?;
    let ctx = LandCtx {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        src: &src,
        snap: &snap,
        state: &state,
        econ: &econ,
        base: &base,
        joint: &jm,
        joint_sha: &joint_sha,
        rate: rate_after,
        anchor,
        prior_cost,
        origin: Some((&origin, &origin_sha)),
    };
    let epoch = out.join("epoch_16");
    let next = advance(
        &ctx,
        &epoch,
        &allocation,
        &origin,
        &origin_sha,
        &entry_sha,
        &selected,
    )?;
    let after = &next["reserve"];
    let used = i(&allocation["total"])?;
    require(
        i(&before["remaining"])?.checked_sub(used) == Some(i(&after["remaining"])?)
            && i(&before["consumed"])?.checked_add(used) == Some(i(&after["consumed"])?)
            && i(&before["cumulative_area_units"])?
                .checked_add(area_units(&sites, &from_record(&sites, &allocation)?)?)
                == Some(i(&after["cumulative_area_units"])?),
        "selected frontier cumulative reserve and area recurrence",
    )?;
    let final_input = completed_inventory(&epoch, &next["next"])?;
    let final_state: State = serde_json::from_value(read(&epoch.join("state.json"))?)?;
    require(
        final_state.epoch == state.epoch + 1
            && final_state.time_s == state.time_s + 604800.
            && final_state.chain.len() == state.chain.len() + 1,
        "one real slow-state transition",
    )?;
    old.unchanged()?;
    src.unchanged()?;
    require(
        checkpoint_inventory(&cp)? == selected
            && file_sha(&origin_p)? == origin_sha
            && file_sha(&base_p)? == base_sha
            && file_sha(&entry_p)? == entry_sha
            && file_sha(&out.join("reserve_origin.json"))? == origin_sha
            && file_sha(&out.join("baseline_manifest.json"))? == base_sha
            && file_sha(&out.join("ENTRY_GATE.json"))? == entry_sha
            && file_sha(&matrix_p)? == FRONTIER_MATRIX_SHA,
        "frontier immutable input closure",
    )?;
    for (bin, h) in &runner.hashes {
        require(
            file_sha(&runner.bin.join(bin))? == *h,
            "frontier current binary changed",
        )?;
    }
    let gate = json!({
        "schema":"metroflow-full-q04-frontier-v1", "complete_frontier_pass":true,
        "selected_policy":"exchange_j50", "initial_epoch":15, "final_epoch":16,
        "new_actual_epochs":1, "actual_full_days":2,
        "entry_gate_path":path(&entry_p)?, "entry_gate_sha256":entry_sha,
        "config_sha256":file_sha(&out.join("config.json"))?,
        "initial_source":selected, "baseline_source":baseline_input, "final_source":final_input,
        "origin_source":path(&origin_p)?, "baseline_manifest_source":path(&base_p)?,
        "reserve":{"origin_sha256":origin_sha,"original":before["original"],
            "before":before["remaining"],"after":after["remaining"],
            "consumed_before":before["consumed"],"consumed_after":after["consumed"],
            "cumulative_area_before_units":before["cumulative_area_units"],
            "cumulative_area_after_units":after["cumulative_area_units"],"area_scale":AREA_SCALE},
        "stock_transition":next["stock_transition"], "freight_response":next["freight_response"],
        "rate":{"before":rate_before,"after":rate_after,
            "fixed_reference_cost_s":anchor,"own_prior_cost_s":prior_cost},
        "baseline_metrics":baseline_receipt["metrics"], "final_metrics":next["metrics"],
        "allocation_sha256":next["allocation_sha256"],
        "law":FRONTIER_SPEC, "canonical_law":final_state.run_spec,
        "step_s":5., "binary_sha256":runner.hashes,
        "gates":{"native_selected_entry":true,"fresh_actual_baseline":true,
            "retained_selected_allocation_rule":true,"certified_feasible_allocation":true,
            "persistent_original_reserve":true,"own_lagged_joint_choice":true,
            "own_freight_response":true,"fixed_housing":true,"actual_new_epoch":true,
            "full_day_source_and_fate_closure":true,"historical_inputs_preserved":true},
        "elapsed_s":start.elapsed().as_secs_f64(),
        "scope":"selected frontier continuation only; full Q04 completion requires all other contract conjuncts"
    });
    write(&out.join("FRONTIER_GATE.json"), &gate)?;
    println!("{gate}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry_fixture() -> (Value, Value) {
        let lock: Value = serde_json::from_str(SOURCE_LOCK).unwrap();
        let mut selected = json!({"checkpoint_dir":"/frozen/exchange_j50","policy":"exchange_j50"});
        for (f, key) in ARCHIVED_FILES {
            selected[key] = lock["files"][format!("exchange_j50/{f}")].clone();
        }
        let mut gates = json!({});
        for g in ENTRY_GATES {
            gates[g] = json!(true);
        }
        let entry = json!({
            "schema":"metroflow-nodewait-native-prerequisite-v1",
            "complete_prerequisite_pass":true,
            "selected_policy":"exchange_j50","selected_index":2,
            "selected_source":selected,"gates":gates
        });
        (entry, selected)
    }

    #[test]
    fn frontier_native_entry_requires_every_original_conjunct() {
        let (good, selected) = entry_fixture();
        entry_prerequisite(&good, &selected).unwrap();
        for g in ENTRY_GATES {
            let mut bad = good.clone();
            bad["gates"][g] = json!(false);
            assert!(entry_prerequisite(&bad, &selected).is_err(), "{g}");
            bad["gates"][g] = json!("true");
            assert!(entry_prerequisite(&bad, &selected).is_err(), "{g}");
            bad["gates"].as_object_mut().unwrap().remove(g);
            assert!(entry_prerequisite(&bad, &selected).is_err(), "{g}");
        }
        let mut bad = good.clone();
        bad["complete_prerequisite_pass"] = json!(false);
        assert!(entry_prerequisite(&bad, &selected).is_err());
        bad = good;
        bad["selected_index"] = json!(2.0);
        assert!(entry_prerequisite(&bad, &selected).is_err());
    }

    #[test]
    fn frontier_native_entry_rejects_a_source_swap_beyond_scalar_metrics() {
        let (good, selected) = entry_fixture();
        for (_, key) in ARCHIVED_FILES.into_iter().take(9) {
            let mut bad = good.clone();
            bad["selected_source"][key] = json!("another completed source");
            assert!(entry_prerequisite(&bad, &selected).is_err(), "{key}");
        }
        let mut bad = good;
        bad["selected_policy"] = json!("exchange_j25");
        assert!(entry_prerequisite(&bad, &selected).is_err());
    }

    fn reserve_fixture() -> (Vec<Site>, Value, Value) {
        let sites = vec![Site {
            id: "a".into(),
            job: 80,
            service: 70,
            capacity: 200,
            reserve: 100,
            area_m2: 10000.,
            density: 250.,
            cap: [100, 100],
            score: [Q, Q],
            requested: [100, 100],
            completed: [100, 100],
        }];
        let origin = json!({"rows":[{
            "block":"a","base_job":50,"base_service":50,
            "atlas_capacity":200,"reserve":150
        }]});
        let last = json!({"rows":[{
            "block":"a","base_job":60,"base_service":65,
            "job_added":20,"service_added":5,"atlas_capacity":200,
            "reserve":125,"remaining":100
        }]});
        (sites, origin, last)
    }

    #[test]
    fn frontier_reserve_keeps_all_historical_service_consumption() {
        let (sites, origin, last) = reserve_fixture();
        let good = reserve_ledger(&sites, &origin, &last).unwrap();
        assert_eq!(good["original"], 150);
        assert_eq!(good["remaining"], 100);
        assert_eq!(good["consumed"], 50);
        assert_eq!(good["cumulative_area_units"], 6300);

        // Wrong implementation capacity-current_jobs recreates all service land.
        let mut reset = sites.clone();
        reset[0].reserve = reset[0].capacity - reset[0].job;
        let mut reset_record = last.clone();
        reset_record["rows"][0]["remaining"] = json!(120);
        reset_record["rows"][0]["reserve"] = json!(145);
        assert!(reserve_ledger(&reset, &origin, &reset_record).is_err());

        // A stale allocation can have the same aggregate residual but cannot
        // serve as the provenance of the actual job/service stocks.
        let mut stale = last.clone();
        stale["rows"][0]["base_service"] = json!(64);
        assert!(reserve_ledger(&sites, &origin, &stale).is_err());

        let mut duplicated = origin.clone();
        duplicated["rows"]
            .as_array_mut()
            .unwrap()
            .push(origin["rows"][0].clone());
        assert!(reserve_ledger(&sites, &duplicated, &last).is_err());
    }

    #[test]
    fn frontier_stock_gate_rejects_extra_budget_and_population_drift() {
        let before = json!({
            "population":106000,"job_stock":49000,"service_stock":46000,
            "freight_index":43000,"freight_declared_kg":21000
        });
        let after = json!({
            "population":106000,"job_stock":50000,"service_stock":46500,
            "freight_index":43000,"freight_declared_kg":21000
        });
        let allocation = json!({"jobs_added":1000,"service_added":500,"total":1500});
        stock_transition(&before, &after, &allocation).unwrap();
        let mut too_many = allocation.clone();
        let mut grown = after.clone();
        too_many["jobs_added"] = json!(1001);
        too_many["total"] = json!(1501);
        grown["job_stock"] = json!(50001);
        assert!(stock_transition(&before, &grown, &too_many).is_err());
        grown = after.clone();
        grown["population"] = json!(106001);
        assert!(stock_transition(&before, &grown, &allocation).is_err());
        grown = after;
        grown["service_stock"] = json!(46501);
        assert!(stock_transition(&before, &grown, &allocation).is_err());
    }
}

#[path = "full_completion.rs"]
mod full_completion;
pub(super) fn completion_run(a:&[String])->R<()> { full_completion::run(a) }
