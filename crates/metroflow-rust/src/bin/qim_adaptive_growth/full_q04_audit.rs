//! Read-only, all-epoch recomputation of a frozen full-Q04 campaign.
//! This validator accepts a pinned ORIGINAL controller executable; it does not
//! relax the execution/resume command's exact-current-controller requirement.
use super::*;

#[cfg(test)]
#[path = "full_q04_capacity_actual_controls.rs"]
mod actual_capacity_controls;

// Reuse the native joint input-domain/product-measure certificate. These are
// pure read-only calculations, not an invocation of the preparation binary.
#[path = "../qim_joint_choice/mod.rs"]
mod joint_certificate;
type Result<T> = R<T>;
const H: f64 = 86400.;
fn n(v: &Value) -> Result<u64> {
    Ok(_metroflow_rust::qim_access_audit::count(
        v.as_number().ok_or("count number")?,
    )?)
}

const ENGINE_SHA: &str = "4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad";

fn consumed_pair(
    expected_m: &Value,
    expected_mm: &Value,
    actual_m: &Value,
    actual_mm: &Value,
    label: &str,
) -> R<()> {
    identity(expected_m, expected_mm)?;
    identity(actual_m, actual_mm)?;
    require(expected_m == actual_m && expected_mm == actual_mm, label)
}
fn exact_history_set(
    actual: &BTreeMap<String, String>,
    expected: &BTreeMap<String, String>,
) -> R<()> {
    require(
        expected.len() == 15 && actual == expected,
        "complete mandatory historical file set",
    )
}
fn response_value(
    prior_source: &Value,
    params: &Params,
    prior_rate: f64,
    prior_growth: u64,
    adaptive: bool,
    witness: bool,
    c: Option<f64>,
    w: Option<f64>,
) -> R<Value> {
    let nr = if adaptive {
        resp(response::update_rate(prior_rate, c, params))?
    } else {
        prior_rate
    };
    let requested = if witness {
        0
    } else {
        resp(response::update_growth(prior_growth, w, params))?
    };
    Ok(
        json!({"schema":"full_q04_response_application_v1","prior_source":prior_source,"params":params,
        "service_cost_s":c,"work_cost_s":w,"service_observed":c.is_some(),"work_observed":w.is_some(),
        "service_update_applied":adaptive&&c.is_some(),"growth_update_applied":!witness&&w.is_some(),
        "prior_rate":prior_rate,"next_rate":nr,"prior_growth":prior_growth,"requested_growth":requested,
        "continuous_requested_growth":if witness {None}else{w.map(|x|resp(response::growth_continuous(x,params))).transpose()?}}),
    )
}
fn response_binding(
    expected: &Value,
    recorded: &Value,
    separate: &Value,
    next_rate: f64,
    requested: u64,
) -> R<()> {
    require(
        expected == recorded
            && expected == separate
            && num(&expected["next_rate"])?.to_bits() == next_rate.to_bits()
            && count(&expected["requested_growth"])? == requested,
        "complete response metadata/consumer binding",
    )
}
fn actual_response(old: &Loaded, now: &Loaded, env: &Envelope, rec: &Value) -> R<Value> {
    let c = resp(response::purpose_cost(&old.source.access, "service"))?;
    let w = resp(response::purpose_cost(&old.source.access, "work"))?;
    let expected = response_value(
        &old.source.hash,
        &old.cp.params,
        old.cp.latent_rate,
        old.cp.previous_growth,
        env.job.adaptive_rate,
        env.job.kind == Kind::Witness,
        c,
        w,
    )?;
    response_binding(
        &expected,
        &rec["response"],
        &read(&now.ep.join("response.json"))?,
        now.cp.latent_rate,
        now.cp.previous_growth,
    )?;
    Ok(expected)
}
fn measured_child(p: &Path, r: &Runner, bin: &str, args: Vec<String>) -> R<Value> {
    let v = read(p)?;
    require(
        v["bin"] == bin
            && v["sha256"] == r.hashes[bin]
            && v["args"] == json!(args)
            && v["exit"].as_i64() == Some(0)
            && num(&v["wall_s"])? <= 7200.
            && count(&v["peak_rss_bytes"])? <= CAP
            && count(&v["child_pid"])? > 0
            && v["started_unix_ns"].as_u64().is_some_and(|x| x > 0)
            && v["observation_environment"] == json!([]),
        "actual native preparation invocation/resources",
    )?;
    Ok(v)
}
fn joint_inputs(old: &Loaded, now: &Loaded, r: &Runner) -> R<(Value, Value, Value)> {
    let dir = now.ep.join("joint");
    measured_child(
        &now.ep.join("joint.execution.json"),
        r,
        UPDATE,
        vec![
            "joint".into(),
            path(&old.ep.join("balanced/manifest.json"))?,
            path(&old.ep.join("balanced/mm.json"))?,
            path(&old.ep.join("day/access_0.json"))?,
            path(&old.ep.join("day/day.json"))?,
            "7200".into(),
            path(&dir)?,
        ],
    )?;
    let jm = read(&dir.join("manifest.json"))?;
    let jmm = read(&dir.join("mm.json"))?;
    let ju = read(&dir.join("update.json"))?;
    identity(&jm, &jmm)?;
    let policy = &ju["policy"];
    require(
        policy["model"] == "qim_common_day_factorized_choice_v1"
            && num(&policy["theta_s"])? == 7200.
            && num(&policy["relaxation"])? == 0.5
            && num(&policy["failure_cost_s"])? == H,
        "declared joint policy",
    )?;
    joint_certificate::validate_fates(&old.source.access["full"]["totals"])?;
    let cross = joint_certificate::validate_purposes(
        &old.source.access["full"]["choice_by_purpose_hour"],
        &old.source.access["full"]["choice_by_purpose_od"],
    )?;
    let certificate = joint_certificate::compare(&old.source.m, &jm)?;
    require(
        policy["certificate"] == certificate && policy["cross_purpose"] == cross,
        "joint certificate must describe the actual prepared calendar",
    )?;
    for p in [
        policy,
        &policy["mode"],
        &policy["time"],
        &policy["destination"],
    ] {
        require(
            p["prior_schedule_identity"] == old.source.m["calendar"]["schedule_identity"]
                && p["prior_mm_identity"] == old.source.mm["identity"]
                && p["prior_access_sha256"] == old.source.hash["access_sha256"],
            "joint policy own-prior observation binding",
        )?;
    }
    let expected_update = json!({"policy":policy,"prior_manifest_sha256":old.source.hash["manifest_sha256"],
        "prior_day_sha256":old.source.hash["day_sha256"],"next_schedule_identity":jm["calendar"]["schedule_identity"],
        "next_static_identity":jm["static"]["identity"],"next_mm_identity":jmm["identity"]});
    require(ju == expected_update, "complete joint update metadata")?;
    let mut expected_mm = old.source.mm.clone();
    expected_mm["mode_choice"] = policy["mode"].clone();
    expected_mm["time_choice"] = policy["time"].clone();
    expected_mm["destination_choice"] = policy["destination"].clone();
    expected_mm["joint_choice"] = policy.clone();
    expected_mm["manifest_static_identity"] = jm["static"]["identity"].clone();
    seal(&mut expected_mm, "identity")?;
    require(
        expected_mm == jmm,
        "joint sidecar must consume exactly its bound policy and unchanged supply",
    )?;
    Ok((jm, jmm, ju))
}
fn witness_inputs(
    old_m: &Value,
    old_mm: &Value,
    day: &str,
    prior_rate: f64,
    next_rate: f64,
    response_record: &Value,
) -> R<(Value, Value, Value, Value)> {
    let mut m = old_m.clone();
    let mut mm = old_mm.clone();
    let transfer = transfer::transfer_q04(old_m, &mut m, day, prior_rate, next_rate)?;
    require(
        fixed_choices(&m)? == fixed_choices(old_m)?,
        "witness retains initial choice factors",
    )?;
    let excess = transfer::excess(&m)?;
    let tolerance = 1e-10 * num(&transfer["work"])?;
    require(
        excess <= tolerance,
        "witness continuous work-capacity excess",
    )?;
    mm["full_q04_response"] = response_record.clone();
    reseal(&mut m, &mut mm)?;
    Ok((
        m,
        mm,
        transfer,
        json!({"fixed_choices_no_capacity_change":true,"excess_persons":excess,"tolerance_persons":tolerance}),
    ))
}

fn reuse_fixed_point(
    old_m: &Value,
    day: &str,
    prior_rate: f64,
    next_rate: f64,
    requested: u64,
) -> R<Value> {
    let mut candidate = old_m.clone();
    let transfer = transfer::transfer_q04(old_m, &mut candidate, day, prior_rate, next_rate)?;
    require(
        next_rate.to_bits() == prior_rate.to_bits() && requested == 0 && candidate == *old_m,
        "reuse must be an actual exact transfer fixed point",
    )?;
    Ok(transfer)
}

type AuditTarget = (u64, u64, u64, f64, f64, bool, Vec<(u64, f64)>);
type AuditChoices = Vec<(u64, u64, Vec<(u64, f64)>)>;
struct WorkInput {
    population: f64,
    demand: f64,
    capacity: f64,
    work: u64,
    homes: BTreeMap<u64, f64>,
    stocks: BTreeMap<u64, f64>,
    weights: BTreeMap<u64, BTreeMap<u64, f64>>,
    census: Value,
}
fn near(a: f64, b: f64, tolerance: f64, label: &str) -> R<()> {
    require(
        a.is_finite()
            && b.is_finite()
            && tolerance.is_finite()
            && tolerance >= 0.
            && (a - b).abs() <= tolerance,
        label,
    )
}
fn work_input(m: &Value) -> R<WorkInput> {
    let c = &m["calendar"];
    let labels: Vec<String> = serde_json::from_value(c["labels"].clone())?;
    require(
        labels.iter().collect::<BTreeSet<_>>().len() == labels.len(),
        "work ledger unique labels",
    )?;
    let mut homes = BTreeMap::new();
    let raw_homes: Vec<(u64, f64, u64)> = serde_json::from_value(c["homes"].clone())?;
    for (id, mass, _) in raw_homes {
        require(
            id < labels.len() as u64
                && mass.is_finite()
                && mass > 0.
                && homes.insert(id, mass).is_none(),
            "work ledger positive unique homes",
        )?;
    }
    let population = num(&c["config"][0])?;
    require(
        population > 0. && !homes.is_empty(),
        "work population domain",
    )?;
    near(
        homes.values().sum(),
        population,
        1e-12 * population,
        "work home population census",
    )?;
    let targets: Vec<AuditTarget> = serde_json::from_value(c["targets"].clone())?;
    let mut purposes = BTreeMap::new();
    let mut census = Vec::new();
    let mut work = None;
    for t in &targets {
        let label = labels.get(t.0 as usize).ok_or("work purpose label")?;
        let name: String = serde_json::from_str(label)?;
        require(
            !t.5 && t.3.is_finite() && t.3 >= 0. && t.4.is_finite() && t.4 > 0.,
            "continuous target domain",
        )?;
        let mut stocks = BTreeMap::new();
        for (id, stock) in &t.6 {
            require(
                *id < labels.len() as u64
                    && stock.is_finite()
                    && *stock >= 0.
                    && stocks.insert(*id, *stock).is_none(),
                "work stock support",
            )?;
        }
        near(
            t.6.iter().map(|x| x.1).sum(),
            t.4,
            1e-12 * t.4,
            "work physical stock census",
        )?;
        require(
            purposes.insert(t.0, stocks).is_none(),
            "duplicate work purpose",
        )?;
        if name == "work" {
            require(
                work.replace((t.0, t.3, t.4)).is_none(),
                "duplicate work target",
            )?;
        }
        census.push(json!([name, t.6.len(), t.4, t.3]));
    }
    let (work, demand, capacity) = work.ok_or("work target missing")?;
    require(
        demand > 0. && demand <= capacity,
        "continuous work production/capacity domain",
    )?;
    let stocks: BTreeMap<_, _> = purposes[&work]
        .iter()
        .filter(|(_, x)| **x > 0.)
        .map(|(id, x)| (*id, *x))
        .collect();
    require(!stocks.is_empty(), "positive work support")?;
    let choices: AuditChoices =
        serde_json::from_value(c.get("destination_choice").cloned().unwrap_or(json!([])))?;
    let mut seen = BTreeSet::new();
    let mut weights = BTreeMap::new();
    for (home, purpose, row) in choices {
        require(
            homes.contains_key(&home) && seen.insert((home, purpose)) && !row.is_empty(),
            "duplicate/unknown continuous choice row",
        )?;
        let stock = purposes.get(&purpose).ok_or("choice purpose absent")?;
        let mut values = BTreeMap::new();
        let mut base = 0.;
        let mut actual = 0.;
        for (id, w) in row {
            let j = *stock.get(&id).ok_or("choice destination absent")?;
            require(
                j > 0. && w.is_finite() && w > 0. && values.insert(id, w).is_none(),
                "positive unique continuous choice weight",
            )?;
            base += j;
            actual += w;
        }
        near(
            actual,
            base,
            1e-12 * base,
            "normalized serialized destination row",
        )?;
        if purpose == work {
            values.retain(|id, w| *w != stocks[id]);
            weights.insert(home, values);
        }
    }
    Ok(WorkInput {
        population,
        demand,
        capacity,
        work,
        homes,
        stocks,
        weights,
        census: json!({"homes":seen_home_count(c)?,"population":population,"targets":census}),
    })
}
fn seen_home_count(c: &Value) -> R<usize> {
    Ok(records(&c["homes"])?.len())
}
/// Independent serialized-input ledger; no integer realized-work cap is inferred.
fn work_movement(before: &Value, after: &Value) -> R<Value> {
    let a = work_input(before)?;
    let b = work_input(after)?;
    require(
        a.population == b.population
            && a.demand == b.demand
            && a.capacity == b.capacity
            && a.work == b.work
            && a.homes == b.homes
            && a.stocks == b.stocks
            && a.census == b.census,
        "continuous balancing changed physical production/stock",
    )?;
    let mut prior: BTreeMap<u64, f64> = a
        .stocks
        .iter()
        .map(|(j, s)| (*j, (a.demand / a.capacity) * s))
        .collect();
    let mut next = prior.clone();
    let mut l1 = 0.;
    let mut row_residual = 0f64;
    let mut prior_overrides = 0usize;
    let mut next_overrides = 0usize;
    for (home, mass) in &a.homes {
        let scale = a.demand * (mass / a.population) / a.capacity;
        require(scale.is_finite() && scale > 0., "continuous row scale")?;
        let empty = BTreeMap::new();
        let x = a.weights.get(home).unwrap_or(&empty);
        let y = b.weights.get(home).unwrap_or(&empty);
        prior_overrides += x.len();
        next_overrides += y.len();
        for (j, w) in x {
            *prior.get_mut(j).ok_or("prior work column")? += scale * (w - a.stocks[j]);
        }
        let mut baseline = 0.;
        let mut actual = 0.;
        for (j, w) in y {
            *next.get_mut(j).ok_or("next work column")? += scale * (w - a.stocks[j]);
            baseline += a.stocks[j];
            actual += w;
        }
        row_residual = row_residual.max(scale * (actual - baseline).abs());
        let support: BTreeSet<_> = x.keys().chain(y.keys()).copied().collect();
        let mut row_l1 = 0.;
        for j in support {
            row_l1 += scale
                * (y.get(&j).copied().unwrap_or(a.stocks[&j])
                    - x.get(&j).copied().unwrap_or(a.stocks[&j]))
                .abs();
        }
        l1 += row_l1;
    }
    let before_excess: f64 = prior.iter().map(|(j, x)| (x - a.stocks[j]).max(0.)).sum();
    let after_excess: f64 = next.iter().map(|(j, x)| (x - a.stocks[j]).max(0.)).sum();
    let max_after: f64 = next
        .iter()
        .map(|(j, x)| (x - a.stocks[j]).max(0.))
        .fold(0., f64::max);
    let total_residual = (next.values().sum::<f64>() - a.demand).abs();
    require(
        prior
            .values()
            .chain(next.values())
            .all(|x| x.is_finite() && *x >= 0.)
            && l1.is_finite(),
        "finite nonnegative continuous flow ledger",
    )?;
    let columns: Vec<_> = a
        .stocks
        .iter()
        .map(|(j, s)| json!([j, s, prior[j], next[j]]))
        .collect();
    Ok(
        json!({"scope":"continuous_daily_work_capacity_only","demand":a.demand,"capacity":a.capacity,"homes":a.homes.len(),
        "positive_destinations":a.stocks.len(),"dense_cells":a.homes.len()*a.stocks.len(),"stock_census":a.census,
        "before_excess_persons":before_excess,"after_excess_persons":after_excess,"max_after_excess":max_after,
        "minimum_moved_persons":before_excess,"measured_l1_persons":l1,"max_row_residual_persons":row_residual,
        "column_total_residual_persons":total_residual,"prior_overrides":prior_overrides,"next_overrides":next_overrides,"columns":columns}),
    )
}
pub(super) fn capacity_consumer(
    proposal: &Value,
    proposal_mm: &Value,
    balanced: &Value,
    balanced_mm: &Value,
    certificate: &Value,
    recorded: &Value,
    transfer_report: &Value,
    proposal_sha: &str,
    sidecar_sha: &str,
) -> R<Value> {
    identity(proposal, proposal_mm)?;
    identity(balanced, balanced_mm)?;
    capacity_only(proposal, balanced)?;
    let policy = &certificate["policy"];
    require(
        policy["model"] == "qim_sparse_work_capacity_l1_v1"
            && policy["scope"] == "continuous_daily_work_capacity_only"
            && policy == recorded
            && policy == &balanced_mm["work_capacity_choice"]
            && policy["prior_manifest_sha256"] == proposal_sha
            && policy["prior_sidecar_sha256"] == sidecar_sha
            && policy["prior_schedule_identity"] == proposal["calendar"]["schedule_identity"]
            && policy["prior_mm_identity"] == proposal_mm["identity"],
        "capacity policy actual-input provenance",
    )?;
    let expected_certificate = json!({"policy":policy,"next_schedule_identity":balanced["calendar"]["schedule_identity"],
        "next_static_identity":balanced["static"]["identity"],"next_mm_identity":balanced_mm["identity"]});
    require(
        certificate == &expected_certificate,
        "balanced update must bind every consumed output identity",
    )?;
    let mut expected_mm = proposal_mm.clone();
    expected_mm["manifest_static_identity"] = balanced["static"]["identity"].clone();
    expected_mm["work_capacity_choice"] = policy.clone();
    seal(&mut expected_mm, "identity")?;
    require(
        expected_mm == *balanced_mm,
        "capacity step changed unpermitted sidecar/supply/response metadata",
    )?;
    let actual = work_movement(proposal, balanced)?;
    let tolerance = 1e-10 * num(&transfer_report["work"])?;
    require(
        num(&policy["absolute_tolerance_persons"])? == tolerance && tolerance > 0.,
        "frozen absolute work-capacity tolerance",
    )?;
    for key in [
        "scope",
        "homes",
        "positive_destinations",
        "dense_cells",
        "stock_census",
        "prior_overrides",
        "next_overrides",
    ] {
        require(
            policy[key] == actual[key],
            &format!("actual capacity certificate field {key}"),
        )?;
    }
    for key in [
        "demand",
        "capacity",
        "before_excess_persons",
        "after_excess_persons",
        "max_after_excess",
        "minimum_moved_persons",
        "measured_l1_persons",
        "max_row_residual_persons",
        "column_total_residual_persons",
    ] {
        near(
            num(&policy[key])?,
            num(&actual[key])?,
            tolerance,
            &format!("actual continuous ledger {key}"),
        )?;
    }
    let cols = records(&policy["columns"])?;
    let measured = records(&actual["columns"])?;
    require(
        cols.len() == measured.len(),
        "complete capacity column coverage",
    )?;
    for (stored, computed) in cols.iter().zip(measured) {
        require(
            records(stored)?.len() == 4 && count(&stored[0])? == count(&computed[0])?,
            "capacity column identity/order",
        )?;
        for i in 1..4 {
            near(
                num(&stored[i])?,
                num(&computed[i])?,
                tolerance,
                "actual continuous capacity column",
            )?;
        }
    }
    let moved = num(&actual["before_excess_persons"])?;
    near(
        moved,
        num(&transfer_report["T_new"])?,
        tolerance,
        "transferred actual excess/minimum movement",
    )?;
    near(
        num(&actual["demand"])?,
        num(&transfer_report["work"])?,
        tolerance,
        "actual transferred work quota",
    )?;
    near(
        num(&actual["measured_l1_persons"])?,
        2. * moved,
        tolerance,
        "actual minimal-L1 movement",
    )?;
    near(
        num(&policy["frozen_cost_change_bound_person_s"])?,
        86400. * moved,
        86400. * tolerance,
        "actual frozen-cost movement bound",
    )?;
    require(
        num(&actual["after_excess_persons"])? <= tolerance
            && num(&actual["max_row_residual_persons"])? <= tolerance
            && num(&actual["column_total_residual_persons"])? <= tolerance
            && transfer::excess(balanced)? <= tolerance,
        "actual consumed continuous work feasibility/row conservation",
    )?;
    let bound = count(&policy["refill_bound"])?;
    require(
        count(&policy["refill_allocations"])? <= bound
            && count(&policy["new_support_upper"])?
                == count(&actual["prior_overrides"])?
                    .checked_add(bound)
                    .ok_or("support overflow")?
            && count(&actual["next_overrides"])? <= count(&policy["new_support_upper"])?
            && bound
                <= count(&actual["homes"])?
                    .checked_add(count(&actual["positive_destinations"])?)
                    .ok_or("dimension overflow")?
                    .saturating_sub(1),
        "actual sparse-capacity support bound",
    )?;
    Ok(actual)
}

fn envelope(e: &Envelope, r: &Runner, controller: &Path, producer_sha: &str) -> R<()> {
    producer_identity(producer_sha, &file_sha(controller)?, &e.controller_sha256)?;
    e.job.check()?;
    require(
        e.schema == "full_q04_envelope_v1"
            && e.contract_sha256 == CONTRACT_SHA
            && e.matrix_sha256 == MATRIX_SHA
            && e.source_case == case_id(&e.job.case_directory)?
            && e.executables == r.hashes
            && r.hashes[ENGINE] == ENGINE_SHA,
        "read-only audit exact original controller and physical binaries",
    )?;
    check_authority(&e.root, &e.matrix)?;
    require(
        file_sha(&e.baseline_manifest)? == e.baseline_manifest_sha256,
        "audit baseline input changed",
    )?;
    let (historical_dir, mandatory_files) = historical(&e.root, &e.checkpoint_root, &e.job)?;
    exact_history_set(&e.initial_files, &mandatory_files)?;
    require(
        e.baseline_manifest.canonicalize()?
            == historical_dir
                .join("baseline_manifest.json")
                .canonicalize()?,
        "baseline path is the frozen historical baseline",
    )?;
    for (p, h) in &e.initial_files {
        require(
            file_sha(Path::new(p))? == *h,
            "audit historical input changed",
        )?;
    }
    Ok(())
}
fn fixed_reference(prior: &Reference, next: &Reference) -> R<()> {
    require(
        value(prior)? == value(next)?,
        "complete fixed reference source/identity changed after n0",
    )
}
fn recompute_placement(
    old: &Loaded,
    now: &Loaded,
    env: &Envelope,
    rec: &Value,
    r: &Runner,
) -> R<Value> {
    fixed_reference(&old.cp.reference, &now.cp.reference)?;
    let response_record = actual_response(old, now, env, rec)?;
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    require(
        rec["prior"] == old.source.hash && rec["next"] == now.source.hash,
        "actual slow-transition source inputs",
    )?;
    if env.job.kind == Kind::Witness {
        let mut expected_state = old.state.clone();
        now.source.bind_state(&mut expected_state)?;
        require(
            value(&expected_state)? == value(&now.state)?
                && now.snapshot == old.snapshot
                && pop(&now.state)? == 103000
                && now.state.pending == 0,
            "witness complete fixed stock/state/snapshot",
        )?;
        if now.ep.join("reuse.json").exists() {
            let transfer = reuse_fixed_point(
                &old.source.m,
                &case.day,
                old.cp.latent_rate,
                now.cp.latent_rate,
                now.cp.previous_growth,
            )?;
            consumed_pair(
                &old.source.m,
                &old.source.mm,
                &now.source.m,
                &now.source.mm,
                "reused physical input differs from the unchanged native candidate",
            )?;
            let a = physical_key(
                &old.source,
                &old.state,
                &old.snapshot,
                &old.cp.params,
                old.cp.latent_rate,
                env.job.spec(),
                r,
            )?;
            let b = physical_key(
                &now.source,
                &now.state,
                &now.snapshot,
                &now.cp.params,
                now.cp.latent_rate,
                env.job.spec(),
                r,
            )?;
            let reuse = read(&now.ep.join("reuse.json"))?;
            let expected_reuse = json!({"schema":"full_q04_exact_day_reuse_v1","actual_process":false,"origin":old.ep,
                "origin_source":old.source.hash,"full_physical_key":a,"full_physical_key_sha256":digest(&a)?,
                "original_execution":execution_ref(&old.ep)?,"not_an_independent_verification_process":true,
                "reuse_reason":"same_rate_and_reconstructed_identical_manifest"});
            require(
                now.source.hash == old.source.hash
                    && value(&now.state)? == value(&old.state)?
                    && a == b
                    && reuse == expected_reuse
                    && rec["execution"] == reuse
                    && now.cp.trips_sha256 == old.cp.trips_sha256
                    && file_sha(&now.ep.join("day/trips.csv"))?
                        == file_sha(&old.ep.join("day/trips.csv"))?
                    && rec["transfer"]
                        == json!({"unchanged_rate":now.cp.latent_rate,"population":pop(&old.state)?,"physical_day_only_reuse":true})
                    && rec["capacity"] == json!({"unchanged_feasible_input":true}),
                "complete physical-day reuse evidence/metadata",
            )?;
            return Ok(
                json!({"fixed_population":103000,"complete_input_reconstructed":true,
                "exact_native_transfer_fixed_point":transfer,"full_reuse_identity":true,
                "fresh_response_recomputed":true,"new_physical_process":false}),
            );
        }
        // A fixed arm may also execute a fresh physical day if exact reuse is unavailable.
        let (m, mm, transfer, capacity) = witness_inputs(
            &old.source.m,
            &old.source.mm,
            &case.day,
            old.cp.latent_rate,
            now.cp.latent_rate,
            &response_record,
        )?;
        consumed_pair(&m,&mm,&now.source.m,&now.source.mm,
            "witness actual consumed quotas/choices/manifest/response sidecar differ from native reconstruction")?;
        require(
            rec["transfer"] == transfer && rec["capacity"] == capacity,
            "witness transfer/continuous capacity receipt differs from actual inputs",
        )?;
        return Ok(
            json!({"fixed_population":103000,"complete_input_reconstructed":true,
            "exact_snapshot":true,"fresh_response_recomputed":true,"transfer":transfer,"capacity":capacity}),
        );
    }
    require(
        !now.ep.join("reuse.json").exists(),
        "growth trajectory cannot reuse an unexecuted day",
    )?;
    let mut prior = old.state.clone();
    prior.config.increment = now.cp.previous_growth;
    let (mut expected, snapshot, mut fresh, mut growth) = step(
        &matrix,
        case,
        &prior,
        old.snapshot.clone(),
        &old.source.access,
    )
    .map_err(|e| e.to_string())?;
    growth["next_service"] = json!("arterial-high");
    growth["full_q04_calibrated_response"] = response_record.clone();
    expected.services.push("arterial-high".into());
    *expected
        .chain
        .last_mut()
        .ok_or("audit missing actual allocation chain")? = growth.clone();
    let base = read(&env.baseline_manifest)?;
    let mut mm = prepare_lineage(
        &env.root,
        &matrix,
        case,
        &fresh,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":expected.chain}), &base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&old.source.mm, &mm)?;
    require(
        snapshot == now.snapshot
            && fresh == read(&now.ep.join("fresh_manifest.json"))?
            && growth == read(&now.ep.join("growth.json"))?,
        "actual native Rule-B allocation/snapshot recomputation",
    )?;
    now.source.bind_state(&mut expected)?;
    require(
        value(&expected)? == value(&now.state)?,
        "actual complete allocated state differs from native recomputation",
    )?;
    let (jm, _, _) = joint_inputs(old, now, r)?;
    let transfer = transfer::transfer_q04(
        &jm,
        &mut fresh,
        &case.day,
        old.cp.latent_rate,
        now.cp.latent_rate,
    )?;
    require(
        transfer == rec["transfer"],
        "actual service integerization/choice transfer recomputation",
    )?;
    mm["full_q04_response"] = json!({"response":response_record,"prior":old.source.hash,
        "joint_manifest_sha256":file_sha(&now.ep.join("joint/manifest.json"))?,
        "growth_sha256":file_sha(&now.ep.join("growth.json"))?,"transfer":transfer});
    reseal(&mut fresh, &mut mm)?;
    let proposal = now.ep.join("proposal");
    let pm = read(&proposal.join("manifest.json"))?;
    let pmm = read(&proposal.join("mm.json"))?;
    consumed_pair(&fresh,&mm,&pm,&pmm,
        "actual proposal differs from native allocation/prepare_lineage/transfer/response reconstruction")?;
    let proposal_sha = file_sha(&proposal.join("manifest.json"))?;
    let sidecar_sha = file_sha(&proposal.join("mm.json"))?;
    measured_child(
        &now.ep.join("balance.execution.json"),
        r,
        BALANCE,
        vec![
            "balance".into(),
            path(&proposal.join("manifest.json"))?,
            path(&proposal.join("mm.json"))?,
            path(&now.ep.join("balanced"))?,
        ],
    )?;
    let actual_capacity = capacity_consumer(
        &pm,
        &pmm,
        &now.source.m,
        &now.source.mm,
        &read(&now.ep.join("balanced/update.json"))?,
        &rec["capacity"],
        &transfer,
        &proposal_sha,
        &sidecar_sha,
    )?;
    Ok(
        json!({"recomputed_native_B":true,"recomputed_native_prepare_lineage":true,"recomputed_native_transfer":true,
        "actual_proposal_bound":true,"actual_balanced_input_bound":true,"actual_continuous_capacity":actual_capacity,
        "proposal_manifest_sha256":proposal_sha,"proposal_mm_sha256":sidecar_sha,
        "requested":now.cp.previous_growth,"placed":pop(&now.state)?-pop(&old.state)?,
        "prior_pending":old.state.pending,"pending":now.state.pending}),
    )
}
fn baseline_inputs(
    now: &Loaded,
    env: &Envelope,
    r: &Runner,
    controller: &Path,
    producer_sha: &str,
    calibration: &Value,
) -> R<Value> {
    let (historic, mandatory) = historical(&env.root, &env.checkpoint_root, &env.job)?;
    exact_history_set(&env.initial_files, &mandatory)?;
    let old_ep = historic.join("epoch_3");
    let mut state: State = object(&old_ep.join("state.json"))?;
    let snapshot = read(&old_ep.join("snapshot.json"))?;
    let old_rec = read(&old_ep.join("receipt.json"))?;
    let old_rate = num(&old_rec["report"]["rate_after"])?;
    let old_m = read(&old_ep.join("balanced/manifest.json"))?;
    let old_mm = read(&old_ep.join("balanced/mm.json"))?;
    identity(&old_m, &old_mm)?;
    require(
        state.epoch == 3
            && pop(&state)? == 103000
            && state.pending == 0
            && state.city_identity == string(&snapshot["identity"])?
            && state.mm_identity == string(&old_mm["identity"])?
            && old_rec["next"]["manifest_sha256"]
                == file_sha(&old_ep.join("balanced/manifest.json"))?
            && old_rec["next"]["mm_sha256"] == file_sha(&old_ep.join("balanced/mm.json"))?,
        "frozen historical population/distribution/choice binding",
    )?;
    let initial_requested = state.requested_inmigrants;
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    let mut m = old_m.clone();
    let mut mm = old_mm.clone();
    let transition = if env.job.kind == Kind::Witness {
        let transfer = transfer::transfer_q04(&old_m, &mut m, &case.day, old_rate, r0(case)?)?;
        let patch = patch_roads(&mut m, env.job.crossing)?;
        state.config.increment = 0;
        state.config.road_patch = Some((
            ROAD_BASE.into(),
            if env.job.crossing {
                ROAD_ONE
            } else {
                ROAD_ZERO
            }
            .into(),
        ));
        mm["full_q04_initialization"] = json!({"schema":"full_q04_witness_initial_v1","old":old_rec["next"],
            "old_rate":old_rate,"new_rate":r0(case)?,"road_patch":patch,"transfer":transfer});
        reseal(&mut m, &mut mm)?;
        json!({"kind":"explicit_witness_rate_r0_and_counterfactual_road","old_rate":old_rate,"new_rate":r0(case)?,
            "road_patch":patch,"transfer":transfer})
    } else if env.job.kind == Kind::Sensitivity {
        let from = env
            .job
            .baseline_epoch
            .clone()
            .unwrap_or(
                now.ep
                    .parent()
                    .and_then(Path::parent)
                    .ok_or("sensitivity campaign parent")?
                    .join("long_valley/epoch_0"),
            )
            .canonicalize()?;
        let origin_file = from
            .parent()
            .ok_or("sensitivity origin job")?
            .join("job.json");
        let origin_env: Envelope = object(&origin_file)?;
        envelope(&origin_env, r, controller, producer_sha)?;
        require(
            origin_env.job.kind == Kind::Long && origin_env.source_case == env.source_case,
            "sensitivity source must be the declared long-city n0",
        )?;
        let origin = load_epoch(&from, &origin_env, &file_sha(&origin_file)?, r)?;
        require(
            origin.cp.update_index == 0
                && origin.cp.latent_rate.to_bits() == old_rate.to_bits()
                && origin.source.hash == now.source.hash
                && value(&origin.state)? == value(&now.state)?
                && origin.snapshot == now.snapshot,
            "sensitivity pre-response actual input/source equality",
        )?;
        let expected_reuse = json!({"schema":"full_q04_baseline_reuse_v1","actual_process":false,"origin":from,
            "origin_checkpoint_sha256":file_sha(&origin.ep.join("checkpoint.json"))?,"source":origin.source.hash,
            "execution":execution_ref(&origin.ep)?,"scope":"identical completed pre-response source shared before sensitivity parameter application"});
        let reuse = read(&now.ep.join("reuse.json"))?;
        require(
            reuse == expected_reuse && read(&now.ep.join("receipt.json"))?["execution"] == reuse,
            "sensitivity baseline reuse provenance",
        )?;
        json!({"kind":"shared_pre_response_baseline","source":origin.source.hash})
    } else {
        json!({"kind":"explicit_selected_law_baseline","old_rate_preserved":old_rate,
            "historical_law":state.run_spec,"historical_reference_cost_s":old_rec["reference_cost_s"]})
    };
    consumed_pair(
        &m,
        &mm,
        &now.source.m,
        &now.source.mm,
        "n0 actual consumed physical input differs from frozen historical reconstruction",
    )?;
    now.source.bind_state(&mut state)?;
    require(
        value(&state)? == value(&now.state)?
            && snapshot == now.snapshot
            && now.cp.latent_rate.to_bits()
                == (if env.job.kind == Kind::Witness {
                    r0(case)?
                } else {
                    old_rate
                })
                .to_bits()
            && now.cp.previous_growth
                == if env.job.kind == Kind::Witness {
                    0
                } else {
                    1000
                }
            && now.cp.initial_population == 103000
            && now.cp.initial_pending == 0
            && now.cp.initial_requested_inmigrants == initial_requested
            && now.cp.cumulative_requested == 0
            && now.cp.service_observation_mask.is_empty()
            && now.cp.work_observation_mask.is_empty(),
        "complete n0 population/state/latent initialization",
    )?;
    let reference = if env.job.kind == Kind::Witness && (env.job.crossing || env.job.adaptive_rate)
    {
        let from = env
            .job
            .common_reference_epoch
            .clone()
            .unwrap_or(
                now.ep
                    .parent()
                    .and_then(Path::parent)
                    .ok_or("witness campaign parent")?
                    .join("witness_h0a0/epoch_0"),
            )
            .canonicalize()?;
        let origin_file = from.parent().ok_or("reference origin")?.join("job.json");
        let origin_env: Envelope = object(&origin_file)?;
        envelope(&origin_env, r, controller, producer_sha)?;
        require(
            origin_env.job.kind == Kind::Witness
                && !origin_env.job.crossing
                && !origin_env.job.adaptive_rate,
            "fixed reference must be the common H0A0 n0",
        )?;
        let origin = load_epoch(&from, &origin_env, &file_sha(&origin_file)?, r)?;
        require(
            origin.cp.update_index == 0
                && origin.cp.latent_rate.to_bits() == r0(case)?.to_bits()
                && origin.source.m["calendar"] == now.source.m["calendar"],
            "common witness n0/r0/demand/choice equality",
        )?;
        origin.cp.reference
    } else {
        Reference {
            dir: now.ep.clone(),
            source: now.source.hash.clone(),
            service_cost_s: resp(response::purpose_cost(&now.source.access, "service"))?
                .ok_or("n0 service cost")?,
            work_cost_s: resp(response::purpose_cost(&now.source.access, "work"))?
                .ok_or("n0 work cost")?,
        }
    };
    require(
        value(&reference)? == value(&now.cp.reference)?,
        "n0 actual fixed-anchor selection",
    )?;
    let expected_initialization = json!({"old_input":old_rec["next"],"old_state_sha256":file_sha(&old_ep.join("state.json"))?,
        "old_receipt_sha256":file_sha(&old_ep.join("receipt.json"))?,"transition":transition,"new_source":now.source.hash,
        "params":now.cp.params,"reference":now.cp.reference,"prior_latent_rate_preserved":env.job.kind!=Kind::Witness,
        "nominal_calibration":calibration,"parameter_perturbation":{"alpha":env.job.alpha,"theta_multiplier":env.job.theta_multiplier,
        "theta_growth_multiplier":env.job.theta_growth_multiplier}});
    require(
        read(&now.ep.join("initialization.json"))? == expected_initialization,
        "complete n0 initialization metadata differs from reconstruction",
    )?;
    Ok(
        json!({"historical_inputs":mandatory,"historical_epoch":3,"exact_historical_state_reconstructed":true,
        "actual_n0_manifest_mm_reconstructed":true,"fixed_anchor_selection_recomputed":true}),
    )
}
fn producer_identity(declared: &str, actual: &str, envelope: &str) -> R<()> {
    require(
        declared.len() == 64
            && declared
                .bytes()
                .all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))
            && actual == declared
            && envelope == declared,
        "explicit original producer SHA must match original executable bytes and envelope",
    )
}
fn receipt_fields(rec: &Value, expected: &Value) -> R<()> {
    require(rec.is_object(), "epoch receipt object")?;
    for (key, value) in expected.as_object().ok_or("receipt expectation object")? {
        require(
            rec.get(key) == Some(value),
            &format!("epoch receipt field differs from actual state: {key}"),
        )?;
    }
    Ok(())
}
fn actual_receipt_fields(now: &Loaded, env: &Envelope, rec: &Value) -> R<()> {
    let mut expected = json!({"schema":"full_q04_epoch_v1","job_id":env.job.id,"update_index":now.cp.update_index,
        "native_epoch":now.cp.native_epoch,"passed":true});
    if now.cp.update_index == 0 {
        expected["initialization"] = json!(true);
        expected["source"] = now.source.hash.clone();
        expected["params"] = value(&now.cp.params)?;
        expected["latent_rate"] = json!(now.cp.latent_rate);
    } else {
        expected["population"] = json!(pop(&now.state)?);
        expected["pending"] = json!(now.state.pending);
        expected["cumulative_requested"] = json!(now.cp.cumulative_requested);
        expected["observed_rate_memory"] = value(&resp(response::memory_budget(
            &now.cp.service_observation_mask,
            now.cp.params.alpha,
        ))?)?;
    }
    receipt_fields(rec, &expected)
}
fn process_evidence_domain(kind: &Kind, index: u32, reuse: bool, execution: bool) -> R<()> {
    require(
        reuse != execution,
        "exactly one physical-process or reuse receipt is required",
    )?;
    if index == 0 {
        require(
            reuse == (*kind == Kind::Sensitivity),
            "only sensitivity n0 may reuse its authenticated common baseline",
        )?;
    } else if *kind != Kind::Witness {
        require(
            execution,
            "growth updates require an actual physical-process receipt",
        )?;
    }
    Ok(())
}
fn actual_day_receipt(now: &Loaded, env: &Envelope, r: &Runner, rec: &Value) -> R<()> {
    process_evidence_domain(
        &env.job.kind,
        now.cp.update_index,
        now.ep.join("reuse.json").exists(),
        now.ep.join("day/run.execution.json").exists(),
    )?;
    if now.ep.join("reuse.json").exists() {
        return require(
            rec["execution"] == read(&now.ep.join("reuse.json"))?,
            "epoch consumes its exact reuse receipt",
        );
    }
    let day = now.ep.join("day");
    let expected_args = json!([
        path(&now.ep.join("balanced/manifest.json"))?,
        "86400",
        path(&day.join("day.json"))?,
        "0,28800,86400",
        format!(
            "{};mm={}",
            env.job.spec(),
            path(&now.ep.join("balanced/mm.json"))?
        )
    ]);
    let observations = if env.job.kind == Kind::Witness {
        json!([
            ["METROFLOW_QIM_TRIP_TABLE", path(&day.join("trips.csv"))?],
            ["METROFLOW_QIM_TRIP_CELLS", "1586"]
        ])
    } else {
        json!([])
    };
    let actual = read(&day.join("run.execution.json"))?;
    require(
        rec["execution"] == actual
            && actual["bin"] == ENGINE
            && actual["sha256"] == r.hashes[ENGINE]
            && actual["args"] == expected_args
            && actual["observation_environment"] == observations
            && actual["exit"].as_i64() == Some(0)
            && num(&actual["wall_s"])? <= 7200.
            && count(&actual["peak_rss_bytes"])? <= CAP
            && count(&actual["child_pid"])? > 0
            && actual["started_unix_ns"].as_u64().is_some_and(|x| x > 0),
        "actual physical process/argv/observer/resource receipt",
    )
}
fn inspect_job(
    dir: &Path,
    r: &Runner,
    controller: &Path,
    producer_sha: &str,
    expected: &Job,
    prefix: Option<u32>,
) -> R<Value> {
    let env: Envelope = object(&dir.join("job.json"))?;
    envelope(&env, r, controller, producer_sha)?;
    require(
        env.job == *expected,
        "actual campaign job differs from frozen declaration",
    )?;
    let eh = file_sha(&dir.join("job.json"))?;
    let last_update = prefix.unwrap_or(expected.updates);
    require(last_update <= expected.updates && !dir.join("resume.json").exists(),
        "declared original trajectory domain")?;
    if prefix.is_some() {
        // Later, disjoint directories may be under construction. They are
        // outside this explicit prefix and cannot grant or invalidate its claim.
        require(epoch_dir(dir,last_update).join("checkpoint.json").is_file(),
            "requested prefix must end at a published complete checkpoint")?;
    } else {
        require(current_index(dir,&env)? == expected.updates,
            "required complete original trajectory coverage")?;
    }
    // Prefix diagnostics never claim the unexecuted horizon or read a changing
    // trajectory summary. Every retained epoch in the requested prefix is still
    // reconstructed by exactly the complete consumer below.
    let tr = if prefix.is_none() { read(&dir.join("trajectory.json"))? } else { Value::Null };
    let stored_rows = if prefix.is_none() {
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
        let rows = records(&tr["epochs"])?;
        require(rows.len() == expected.updates as usize + 1, "missing/duplicate trajectory rows")?;
        Some(rows)
    } else { None };
    let mut old: Option<Loaded> = None;
    let mut rows = Vec::new();
    let mut first_source = Value::Null;
    let mut final_cp = Value::Null;
    for n in 0..=last_update {
        let ep = epoch_dir(dir, n);
        let now = load_epoch(&ep, &env, &eh, r)?;
        require(
            now.cp.update_index == n,
            "directory/checkpoint index mismatch",
        )?;
        let ch = file_sha(&ep.join("checkpoint.json"))?;
        let rh = file_sha(&ep.join("receipt.json"))?;
        let rec = read(&ep.join("receipt.json"))?;
        if let Some(stored_rows) = stored_rows {
            require(
                stored_rows[n as usize]["update_index"] == n
                    && stored_rows[n as usize]["checkpoint_sha256"] == ch
                    && stored_rows[n as usize]["receipt_sha256"] == rh
                    && stored_rows[n as usize]["receipt"] == rec,
                "trajectory raw row mismatch",
            )?;
        }
        actual_receipt_fields(&now, &env, &rec)?;
        actual_day_receipt(&now, &env, r, &rec)?;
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
            let p = recompute_placement(prev, &now, &env, &rec, r)?;
            if expected.kind == Kind::Witness && ep.join("reuse.json").exists() {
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
            let initial_inputs =
                baseline_inputs(&now, &env, r, controller, producer_sha, &calibration)?;
            first_source = now.source.hash.clone();
            json!({"initial_population":pop(&now.state)?,"calibration":calibration,"initial_inputs":initial_inputs})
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
    if prefix.is_some() {
        return Ok(json!({"schema":"full_q04_native_job_prefix_v1","contract_sha256":CONTRACT_SHA,
            "job":expected,"envelope_sha256":eh,"initial_source":first_source,
            "final_source":last.source.hash,"final_epoch_dir":last.ep,"final_checkpoint":final_cp,
            "memory":memory,"rows":rows,"verified_through_update":last_update,
            "declared_required_updates":expected.updates,"prefix_verified":true,
            "full_q04_completion":false,"complete_horizon_claim":false,
            "scope":"read-only diagnostic of the actual completed prefix; no unexecuted update or full-horizon premise is accepted"}));
    }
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
pub(super) fn audit_value(campaign: &Path, original_bins: &Path, producer_sha: &str) -> R<Value> {
    let dir = campaign.canonicalize()?;
    let bins = original_bins.canonicalize()?;
    let r = Runner::new(&bins)?;
    let controller = bins.join("metroflow-qim-luti");
    producer_identity(producer_sha, &file_sha(&controller)?, producer_sha)?;
    let jobs = jobs_read(&dir.join("jobs.json"))?;
    let mut rows = Vec::new();
    for job in &jobs {
        rows.push(inspect_job(
            &dir.join(&job.id),
            &r,
            &controller,
            producer_sha,
            job,
            None,
        )?);
    }
    Ok(
        json!({"schema":"full_q04_native_all_epoch_audit_v1","contract_sha256":CONTRACT_SHA,
        "campaign":dir,"jobs_sha256":file_sha(&dir.join("jobs.json"))?,
        "declared_original_controller_sha256":producer_sha,"original_controller_sha256":file_sha(&controller)?,
        "validator_sha256":file_sha(&std::env::current_exe()?)?,"physical_binaries":r.hashes,
        "coverage":13,"jobs":rows,"passed":true,"native_allocation_recomputed":true,"full_q04_completion":false}),
    )
}
fn prefix_value(job_dir: &Path, bins: &Path, producer_sha: &str, last_update: u32) -> R<Value> {
    let dir = job_dir.canonicalize()?;
    let bins = bins.canonicalize()?;
    let r = Runner::new(&bins)?;
    let controller = bins.join("metroflow-qim-luti");
    producer_identity(producer_sha, &file_sha(&controller)?, producer_sha)?;
    let campaign = dir.parent().ok_or("prefix campaign parent")?;
    let jobs = jobs_read(&campaign.join("jobs.json"))?;
    let id = dir.file_name().and_then(|s| s.to_str()).ok_or("prefix job directory")?;
    let job = jobs.iter().find(|j| j.id == id).ok_or("undeclared prefix job")?;
    inspect_job(&dir, &r, &controller, producer_sha, job, Some(last_update))
}
pub(super) fn run(a: &[String]) -> R<()> {
    match a {
        [campaign,bins,producer,out] => {
            let out=Path::new(out); require(!out.exists(), "audit output exists")?;
            write(out,&audit_value(Path::new(campaign),Path::new(bins),producer)?)
        },
        [cmd,job,bins,producer,last,out] if cmd=="prefix" => {
            let out=Path::new(out); require(!out.exists(), "audit output exists")?;
            write(out,&prefix_value(Path::new(job),Path::new(bins),producer,last.parse()?)?)
        },
        _ => Err("full-q04-audit CAMPAIGN ORIGINAL_BIN_DIR PRODUCER_LUTI_SHA NEW_REPORT_JSON | full-q04-audit prefix JOB_DIR ORIGINAL_BIN_DIR PRODUCER_LUTI_SHA LAST_UPDATE NEW_REPORT_JSON".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Small continuous-input fixtures. Counts, capacities and the expected
    // movement ledger below are prescribed independently of the validator.
    fn fixture() -> (Value, Value) {
        let labels: Vec<_> = [
            "home-a", "home-b", "work", "school", "service", "car", "bus", "active",
        ]
        .iter()
        .map(|x| serde_json::to_string(x).unwrap())
        .collect();
        let mut m = json!({"schema":"metroflow_native_declaration_v1",
            "calendar":{"city_identity":"audit-fixture-city","schedule_identity":"","labels":labels,
                "config":[100.,0.2,0.,0.,0.],"homes":[[0,50.,1],[1,50.,1]],
                "targets":[[2,0,1,50.,100.,false,[[0,50.],[1,50.]]],
                    [3,0,1,5.,100.,false,[[0,50.],[1,50.]]],[4,0,1,15.,100.,false,[[0,50.],[1,50.]]]],
                "profiles":[[[36000.,39600.,1.]],[[46800.,50400.,1.]]],
                "modes":[[5,5,0.5,1.,false],[6,6,0.2,1.,false],[7,7,0.3,1.,false]],"destination_choice":[]},
            "static":{"city_identity":"audit-fixture-city","schedule_identity":"","identity":"",
                "activities":null,"intrazonal_laws":null,"windows":[],"link_ids":[]}});
        let mut mm = json!({"schema":"qim_multimodal_input_v1","identity":"","city_identity":"audit-fixture-city",
            "manifest_static_identity":"","rules":[],"profiles":[],"nodes":[],"xy":[],"walk":[],"bike":[],"doors":[],
            "service":{"fleet":3,"residents_within_s":100},"full_q04_response":{"prior":true}});
        reseal(&mut m, &mut mm).unwrap();
        (m, mm)
    }
    fn fitted() -> Params {
        response::fit_params(0.15, 1000., 2000., 0.5).unwrap()
    }
    fn response_record() -> Value {
        response_value(
            &json!({"access_sha256":"prior"}),
            &fitted(),
            0.15,
            0,
            true,
            true,
            Some(1000.),
            Some(2000.),
        )
        .unwrap()
    }
    #[test]
    fn equal_numeric_anchors_cannot_substitute_a_different_reference_source() {
        let prior = Reference {
            dir: PathBuf::from("common/epoch_0"),
            source: json!({"access_sha256":"a"}),
            service_cost_s: 1000.,
            work_cost_s: 2000.,
        };
        fixed_reference(&prior, &prior).unwrap();
        let mut wrong = prior.clone();
        wrong.dir = PathBuf::from("other/epoch_0");
        assert!(fixed_reference(&prior, &wrong).is_err());
        wrong = prior.clone();
        wrong.source["access_sha256"] = json!("b");
        assert!(fixed_reference(&prior, &wrong).is_err());
    }
    #[test]
    fn explicit_producer_identity_is_independent_of_validator_build() {
        let source = "a".repeat(64);
        let other = "b".repeat(64);
        producer_identity(&source, &source, &source).unwrap();
        assert!(producer_identity(&source, &other, &source).is_err());
        assert!(producer_identity(&source, &source, &other).is_err());
        assert!(producer_identity("", "", "").is_err());
        assert!(producer_identity(&"z".repeat(64), &"z".repeat(64), &"z".repeat(64)).is_err());
    }
    #[test]
    fn epoch_receipt_headers_and_derived_summaries_are_not_trusted() {
        let fields = json!({"schema":"full_q04_epoch_v1","job_id":"long_valley","update_index":1,"native_epoch":4,
            "passed":true,"population":104000,"pending":0,"cumulative_requested":1000,"observed_rate_memory":{"n_eff":1}});
        receipt_fields(&fields, &fields).unwrap();
        for (key, wrong) in [
            ("schema", json!("wrong")),
            ("job_id", json!("other")),
            ("update_index", json!(2)),
            ("native_epoch", json!(3)),
            ("passed", json!(false)),
            ("population", json!(99999)),
            ("pending", json!(1)),
            ("cumulative_requested", json!(0)),
            ("observed_rate_memory", json!({"n_eff":0})),
        ] {
            let mut mutant = fields.clone();
            mutant[key] = wrong;
            assert!(receipt_fields(&mutant, &fields).is_err(), "accepted {key}");
        }
        let n0 = json!({"initialization":true,"source":{"sha":"source"},"params":{"alpha":0.5},"latent_rate":0.15});
        for key in ["initialization", "source", "params", "latent_rate"] {
            let mut mutant = n0.clone();
            mutant.as_object_mut().unwrap().remove(key);
            assert!(
                receipt_fields(&mutant, &n0).is_err(),
                "accepted missing {key}"
            );
        }
    }
    #[test]
    fn physical_process_evidence_cannot_be_skipped_or_shadowed_by_reuse() {
        for kind in [Kind::Long, Kind::Sensitivity, Kind::Witness] {
            for index in [0, 1, 12] {
                assert!(process_evidence_domain(&kind, index, true, true).is_err());
                assert!(process_evidence_domain(&kind, index, false, false).is_err());
            }
        }
        process_evidence_domain(&Kind::Long, 0, false, true).unwrap();
        process_evidence_domain(&Kind::Witness, 0, false, true).unwrap();
        process_evidence_domain(&Kind::Sensitivity, 0, true, false).unwrap();
        assert!(process_evidence_domain(&Kind::Long, 0, true, false).is_err());
        assert!(process_evidence_domain(&Kind::Witness, 0, true, false).is_err());
        assert!(process_evidence_domain(&Kind::Sensitivity, 0, false, true).is_err());
        for kind in [Kind::Long, Kind::Sensitivity] {
            process_evidence_domain(&kind, 1, false, true).unwrap();
            assert!(process_evidence_domain(&kind, 1, true, false).is_err());
        }
        process_evidence_domain(&Kind::Witness, 1, true, false).unwrap();
        process_evidence_domain(&Kind::Witness, 1, false, true).unwrap();
    }
    #[test]
    fn complete_response_flags_parameters_and_requested_count_are_consumed() {
        let expected = response_record();
        let nr = num(&expected["next_rate"]).unwrap();
        response_binding(&expected, &expected, &expected, nr, 0).unwrap();
        for (key, wrong) in [
            ("service_update_applied", json!(false)),
            ("growth_update_applied", json!(true)),
            ("prior_growth", json!(1000)),
            ("requested_growth", json!(1)),
            ("service_observed", json!(false)),
        ] {
            let mut mutant = expected.clone();
            mutant[key] = wrong;
            assert!(
                response_binding(&expected, &mutant, &mutant, nr, 0).is_err(),
                "accepted {key}"
            );
        }
        let mut mutant = expected.clone();
        mutant["params"]["alpha"] = json!(0.25);
        assert!(response_binding(&expected, &mutant, &mutant, nr, 0).is_err());
    }
    #[test]
    fn mandatory_history_is_not_an_attacker_chosen_subset() {
        let full: BTreeMap<_, _> = (0..15)
            .map(|i| (format!("source/{i}"), format!("hash-{i}")))
            .collect();
        exact_history_set(&full, &full).unwrap();
        let mut subset = full.clone();
        subset.remove("source/3");
        assert!(exact_history_set(&subset, &full).is_err());
        let mut replaced = full.clone();
        replaced.insert("source/3".into(), "other-hash".into());
        assert!(exact_history_set(&replaced, &full).is_err());
        assert!(exact_history_set(&subset, &subset).is_err());
    }
    #[test]
    fn witness_quota_mutations_cannot_hide_behind_fixed_choices() {
        let (old, mm) = fixture();
        let (expected, expected_mm, transfer, _) =
            witness_inputs(&old, &mm, "weekday", 0.15, 0.16, &response_record()).unwrap();
        assert_eq!(transfer["service"], json!(16.));
        consumed_pair(
            &expected,
            &expected_mm,
            &expected,
            &expected_mm,
            "reference",
        )
        .unwrap();
        for index in 0..3 {
            let mut mutant = expected.clone();
            let mut mutant_mm = expected_mm.clone();
            mutant["calendar"]["targets"][index][3] =
                json!(num(&mutant["calendar"]["targets"][index][3]).unwrap() + 1.);
            reseal(&mut mutant, &mut mutant_mm).unwrap();
            assert_eq!(
                fixed_choices(&expected).unwrap(),
                fixed_choices(&mutant).unwrap()
            );
            assert!(consumed_pair(
                &expected,
                &expected_mm,
                &mutant,
                &mutant_mm,
                "witness actual input"
            )
            .is_err());
        }
    }
    #[test]
    fn reconstructed_input_rejects_resealed_response_or_supply_changes() {
        let (expected, expected_mm) = fixture();
        for key in ["full_q04_response", "service", "rules"] {
            let mut mutant = expected.clone();
            let mut mutant_mm = expected_mm.clone();
            mutant_mm[key] = json!({"changed":true});
            reseal(&mut mutant, &mut mutant_mm).unwrap();
            assert!(consumed_pair(
                &expected,
                &expected_mm,
                &mutant,
                &mutant_mm,
                "actual proposal"
            )
            .is_err());
        }
    }
    #[test]
    fn memoization_requires_same_latent_bits_and_native_manifest_fixed_point() {
        let (m, _) = fixture();
        reuse_fixed_point(&m, "weekday", 0.15, 0.15, 0).unwrap();
        // Same rounded quota is insufficient: latent state differs.
        assert!(reuse_fixed_point(&m, "weekday", 0.15, 0.150001, 0).is_err());
        assert!(reuse_fixed_point(&m, "weekday", 0.15, 0.15, 1).is_err());
        let mut stale = m.clone();
        stale["calendar"]["homes"][0][2] = json!(0);
        assert!(reuse_fixed_point(&stale, "weekday", 0.15, 0.15, 0).is_err());
        let response = response_record();
        assert_eq!(response["service_update_applied"], true);
        assert_eq!(response["requested_growth"], 0);
    }
    struct CapacityFixture {
        pm: Value,
        pmm: Value,
        bm: Value,
        bmm: Value,
        certificate: Value,
        policy: Value,
        tr: Value,
    }
    fn certificate_for(pm: &Value, pmm: &Value, bm: &mut Value, policy: &Value) -> (Value, Value) {
        let mut bmm = pmm.clone();
        bmm["work_capacity_choice"] = policy.clone();
        reseal(bm, &mut bmm).unwrap();
        let cert = json!({"policy":policy,"next_schedule_identity":bm["calendar"]["schedule_identity"],
            "next_static_identity":bm["static"]["identity"],"next_mm_identity":bmm["identity"]});
        assert_eq!(
            policy["prior_schedule_identity"],
            pm["calendar"]["schedule_identity"]
        );
        (bmm, cert)
    }
    fn capacity_fixture() -> CapacityFixture {
        let (mut pm, mut pmm) = fixture();
        pm["calendar"]["config"][0] = json!(200.);
        pm["calendar"]["homes"] = json!([[0, 100., 1], [1, 100., 1]]);
        pm["calendar"]["targets"][0][3] = json!(100.);
        pm["calendar"]["targets"][1][3] = json!(10.);
        pm["calendar"]["targets"][2][3] = json!(30.);
        pm["calendar"]["destination_choice"] =
            json!([[0, 2, [[0, 75.], [1, 25.]]], [1, 2, [[0, 75.], [1, 25.]]]]);
        reseal(&mut pm, &mut pmm).unwrap();
        let mut bm = pm.clone();
        bm["calendar"]["destination_choice"] = json!([]);
        // Two home rows contribute 37.5/12.5 initially and 25/25 after
        // balancing: overload 25 persons, actual L1 movement 50 persons.
        let policy = json!({"model":"qim_sparse_work_capacity_l1_v1","scope":"continuous_daily_work_capacity_only",
            "demand":100.,"capacity":100.,"homes":2,"positive_destinations":2,"dense_cells":4,
            "prior_overrides":4,"next_overrides":0,"new_support_upper":6,"refill_allocations":2,"refill_bound":2,
            "before_excess_persons":25.,"after_excess_persons":0.,"max_after_excess":0.,
            "minimum_moved_persons":25.,"measured_l1_persons":50.,"max_row_residual_persons":0.,"column_total_residual_persons":0.,
            "absolute_tolerance_persons":1e-8,"frozen_cost_change_bound_person_s":2160000.,
            "stock_census":{"homes":2,"population":200.,"targets":[["work",2,100.,100.],["school",2,100.,10.],["service",2,100.,30.]]},
            "columns":[[0,50.,75.,50.],[1,50.,25.,50.]],"prior_manifest_sha256":"proposal-bytes",
            "prior_sidecar_sha256":"sidecar-bytes","prior_schedule_identity":pm["calendar"]["schedule_identity"],
            "prior_mm_identity":pmm["identity"]});
        let (bmm, certificate) = certificate_for(&pm, &pmm, &mut bm, &policy);
        CapacityFixture {
            pm,
            pmm,
            bm,
            bmm,
            certificate,
            policy,
            tr: json!({"work":100.,"T_new":25.}),
        }
    }
    fn capacity(f: &CapacityFixture) -> R<Value> {
        capacity_consumer(
            &f.pm,
            &f.pmm,
            &f.bm,
            &f.bmm,
            &f.certificate,
            &f.policy,
            &f.tr,
            "proposal-bytes",
            "sidecar-bytes",
        )
    }
    #[test]
    fn actual_capacity_columns_and_minimal_move_ledger_match_external_fixture() {
        let f = capacity_fixture();
        let actual = capacity(&f).unwrap();
        assert_eq!(actual["before_excess_persons"], json!(25.));
        assert_eq!(actual["after_excess_persons"], json!(0.));
        assert_eq!(actual["measured_l1_persons"], json!(50.));
        assert_eq!(
            actual["columns"],
            json!([[0, 50., 75., 50.], [1, 50., 25., 50.]])
        );
    }
    #[test]
    fn feasible_nonminimal_balancing_is_rejected_even_with_self_consistent_report() {
        let mut f = capacity_fixture();
        f.bm["calendar"]["destination_choice"] =
            json!([[0, 2, [[0, 1.], [1, 99.]]], [1, 2, [[0, 99.], [1, 1.]]]]);
        f.policy["next_overrides"] = json!(4);
        f.policy["measured_l1_persons"] = json!(98.);
        (f.bmm, f.certificate) = certificate_for(&f.pm, &f.pmm, &mut f.bm, &f.policy);
        let e = capacity(&f).unwrap_err().to_string();
        assert!(e.contains("actual minimal-L1 movement"), "{e}");
    }
    #[test]
    fn capacity_report_cannot_hide_actual_overload() {
        let mut f = capacity_fixture();
        f.bm["calendar"]["destination_choice"] = f.pm["calendar"]["destination_choice"].clone();
        f.policy["next_overrides"] = json!(4);
        (f.bmm, f.certificate) = certificate_for(&f.pm, &f.pmm, &mut f.bm, &f.policy);
        assert!(capacity(&f).is_err());
    }
    #[test]
    fn capacity_cannot_consume_a_different_proposal_or_change_other_physics() {
        for change in 0..3 {
            let mut f = capacity_fixture();
            match change {
                0 => f.policy["prior_manifest_sha256"] = json!("wrong-proposal"),
                1 => f.bm["calendar"]["targets"][0][3] = json!(99.),
                _ => f.bm["static"]["windows"] = json!([[44, 21600., 86400., 0.1]]),
            }
            (f.bmm, f.certificate) = certificate_for(&f.pm, &f.pmm, &mut f.bm, &f.policy);
            assert!(capacity(&f).is_err());
        }
    }
    #[test]
    fn capacity_update_and_resealed_sidecar_must_bind_actual_outputs() {
        let mut f = capacity_fixture();
        f.certificate["next_mm_identity"] = json!("stale-output");
        assert!(capacity(&f).is_err());
        let mut f = capacity_fixture();
        f.bmm["service"]["fleet"] = json!(4);
        reseal(&mut f.bm, &mut f.bmm).unwrap();
        f.certificate["next_mm_identity"] = f.bmm["identity"].clone();
        assert!(capacity(&f).is_err());
    }
}
