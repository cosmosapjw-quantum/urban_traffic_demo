//! Fixed-input full-day objective refinement. Empirical and certified decisions are distinct.
use super::*;
const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_gridrank_20261204/checkpoint_sources.json"
));
pub(super) const NAMES: [&str; 6] = [
    "pareto_16",
    "exchange_j25",
    "exchange_j50",
    "exchange_s25",
    "exchange_s50",
    "exchange_joint50",
];
pub(super) const LEVELS: [(&str, f64); 3] = [("dt5", 5.), ("dt2.5", 2.5), ("dt1.25", 1.25)];
const ETA: f64 = 3600.;
fn count(v: &Value) -> R<u64> {
    let x = num(v)?;
    require(
        x.fract() == 0. && x <= 9007199254740992.,
        "exact count domain",
    )?;
    Ok(x as u64)
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6f64.max(1e-10 * a.abs().max(b.abs()))
}
fn certified_intervals(rows: &Value) -> R<Value> {
    // These integer endpoints require a caller's independent certification.
    let a = rows.as_array().ok_or("interval array")?;
    require(!a.is_empty(), "empty interval set")?;
    let mut pairs = vec![];
    for v in a {
        let y = v["y"].as_i64().ok_or("exact integer y")? as i128;
        let e = v["error"].as_i64().ok_or("exact integer radius")? as i128;
        require(y >= 0 && e >= 0, "nonnegative interval inputs")?;
        let f = v["certified_feasible"]
            .as_bool()
            .ok_or("certified feasibility flag")?;
        pairs.push((y - e, y + e, f));
    }
    let u = pairs
        .iter()
        .filter(|x| x.2)
        .map(|x| x.1)
        .min()
        .ok_or("no certified feasible incumbent")?;
    // Unknown feasibility retained if objective interval cannot exclude.
    let keep = pairs
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (x.0 <= u).then_some(i))
        .collect::<Vec<_>>();
    Ok(
        json!({"scope":"conditional on supplied independently certified integer enclosures and feasibility flags","keep":keep,"incumbent_upper":i64::try_from(u)?}),
    )
}
pub(super) fn intervals(a: &[String]) -> R<()> {
    let [p] = a else {
        return Err("grid-certified-intervals INPUT_JSON".into());
    };
    println!("{}", certified_intervals(&read(Path::new(p))?)?);
    Ok(())
}
/// Fixed inputs and explicit candidate laws. The default retains the original
/// causal-source clock; event and anchored clocks each require exact selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CandidateClock {
    OuterSteps,
    Events,
    Anchors,
}
#[derive(Clone, Debug)]
pub(super) struct CandidateSpec {
    launch: String,
    canonical: String,
    clock: CandidateClock,
}
impl CandidateSpec {
    pub(super) const SHORT: &'static str =
        "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal";
    pub(super) const EVENT_SHORT: &'static str =
        "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=events";
    pub(super) const ANCHOR_SHORT: &'static str =
        "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
    const LEGACY_CANONICAL: &'static str = "kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;wait_clock=offer;transfers=live";

    pub(super) fn from_source(old_spec: &str, requested: Option<&str>) -> R<Self> {
        require(
            spec_without_mm(old_spec) == Self::LEGACY_CANONICAL,
            "candidate source law differs from frozen legacy contract",
        )?;
        let causal = Self::LEGACY_CANONICAL.replace(";source=event;", ";source=causal;");
        let event_clock = format!("{causal};clock=events");
        let anchor_clock = format!("{causal};clock=anchors");
        let launch = requested.unwrap_or(Self::SHORT);
        let (clock, canonical) = if launch == Self::SHORT || launch == causal {
            (CandidateClock::OuterSteps, causal)
        } else if launch == Self::EVENT_SHORT || launch == event_clock {
            (CandidateClock::Events, event_clock)
        } else if launch == Self::ANCHOR_SHORT || launch == anchor_clock {
            (CandidateClock::Anchors, anchor_clock)
        } else {
            return Err(
                "candidate spec must be an exact frozen causal law, optionally clock=events or clock=anchors, without mm"
                    .into(),
            );
        };
        Ok(Self {
            launch: launch.to_owned(),
            canonical,
            clock,
        })
    }
    pub(super) fn launch(&self) -> &str {
        &self.launch
    }
    pub(super) fn canonical(&self) -> &str {
        &self.canonical
    }
    pub(super) fn clock_name(&self) -> &'static str {
        match self.clock {
            CandidateClock::OuterSteps => "outer_steps",
            CandidateClock::Events => "events",
            CandidateClock::Anchors => "anchors",
        }
    }
    pub(super) fn required_model_identity_tokens(&self) -> &'static [&'static str] {
        match self.clock {
            CandidateClock::OuterSteps => &["+source-causal-v1"],
            CandidateClock::Events => &["+source-causal-v1", "+clock-events-v1"],
            CandidateClock::Anchors => {
                &["+source-causal-v1", "+clock-events-v1", "+clock-anchors-v1"]
            }
        }
    }
    fn matches_model_identity(&self, identity: &str) -> bool {
        let required = self.required_model_identity_tokens();
        required.iter().all(|token| {
            identity
                .split('+')
                .any(|part| part == token.trim_start_matches('+'))
        }) && identity
            .split('+')
            .filter(|part| part.starts_with("clock-"))
            .all(|part| {
                required
                    .iter()
                    .any(|token| part == token.trim_start_matches('+'))
            })
    }
}

/// The historical reader remains bound to its historical source law. A new law
/// is admitted only through an explicit typed contract.
enum ExpectedRunSpec<'a> {
    LegacySource,
    Candidate(&'a CandidateSpec),
}
fn matches_run_spec(actual: &str, old: &str, expected: &ExpectedRunSpec<'_>) -> bool {
    let canonical = spec_without_mm(actual);
    match expected {
        ExpectedRunSpec::LegacySource => canonical == spec_without_mm(old),
        ExpectedRunSpec::Candidate(candidate) => canonical == candidate.canonical,
    }
}
fn load_grid(dir: &Path, r: &Runner, step: f64, old: &Source) -> R<(Value, Value)> {
    load_grid_checked(dir, r, step, old, ExpectedRunSpec::LegacySource)
}
pub(super) fn load_candidate_grid(
    dir: &Path,
    r: &Runner,
    step: f64,
    old: &Source,
    candidate: &CandidateSpec,
) -> R<(Value, Value)> {
    let (mut metrics, day) =
        load_grid_checked(dir, r, step, old, ExpectedRunSpec::Candidate(candidate))?;
    metrics["run_spec"] = day["run_spec"].clone();
    metrics["model_identity"] = day["model_identity"].clone();
    metrics["late_event_audit"] = day
        .get("causal_event_audit")
        .cloned()
        .unwrap_or(Value::Null);
    metrics["clock_event_audit"] = day.get("clock_event_audit").cloned().unwrap_or(Value::Null);
    Ok((metrics, day))
}
fn load_grid_checked(
    dir: &Path,
    r: &Runner,
    step: f64,
    old: &Source,
    expected: ExpectedRunSpec<'_>,
) -> R<(Value, Value)> {
    let mp = dir.join("balanced/manifest.json");
    let xp = dir.join("balanced/mm.json");
    let dp = dir.join("day/day.json");
    let ap = dir.join("day/access_0.json");
    let m = read(&mp)?;
    let mm = read(&xp)?;
    let d = read(&dp)?;
    let a = read(&ap)?;
    identity(&m, &mm)?;
    let mut em = old.m.clone();
    let mut ex = old.mm.clone();
    em["static"]["step_s"] = json!(step);
    ex["manifest_static_identity"] = json!(seal(&mut em["static"], "identity")?);
    seal(&mut ex, "identity")?;
    require(
        m == em && mm == ex,
        "frozen physical input changed beyond grid",
    )?;
    let spec = string(&d["run_spec"])?;
    if let ExpectedRunSpec::Candidate(candidate) = &expected {
        require(
            CandidateSpec::from_source(string(&old.day["run_spec"])?, Some(candidate.launch()))?
                .canonical()
                == candidate.canonical()
                && candidate.matches_model_identity(string(&d["model_identity"])?)
                && d["model_identity"] != old.day["model_identity"],
            "explicit causal candidate identity",
        )?;
    }
    require(
        mm["case"] == "valley_weekday_s7"
            && d["manifest_sha256"] == file_sha(&mp)?
            && d["executable_sha256"] == r.hashes[ENGINE]
            && d["multimodal"]["input_identity"] == mm["identity"]
            && spec.rsplit_once(";mm=").map(|x| x.1) == mm["identity"].as_str()
            && matches_run_spec(spec, string(&old.day["run_spec"])?, &expected)
            && num(&d["time_s"])? == 86400.
            && num(&d["step_s"])? == step
            && count(&d["steps"])? == (86400. / step) as u64
            && count(&d["threads"])? == 1
            && d["python_runtime_dependency"] == "none"
            && a["binding"]["city_identity"] == mm["city_identity"]
            && a["binding"]["manifest_static_identity"] == m["static"]["identity"]
            && a["binding"]["run_spec"] == d["run_spec"]
            && a["binding"]["model_identity"] == d["model_identity"]
            && num(&a["binding"]["end_s"])? == 86400.
            && a["full"]["choice_by_purpose_od"].is_array()
            && a["full"]["choice_by_purpose_od"] == d["qim_choice_by_purpose_od"]
            && a["full"]["choice_by_purpose_hour"].is_object()
            && a["full"]["choice_by_purpose_hour"] == d["qim_choice_by_purpose_hour"]
            && d["calendar_totals_fluid"] == old.day["calendar_totals_fluid"],
        "finer day/access/input binding",
    )?;
    let audit = scan_with_calendar(dir, 1, CalendarCheck::Intrinsic)?;
    require(
        audit.records == 1 && audit.violations == 0,
        "intrinsic full-day audit",
    )?;
    let summary = audit.files[0].summary.as_ref().ok_or("missing summary")?;
    let demand = transfer::total(&m)?;
    require(
        (summary.requested as f64 - demand).abs() <= 1. + 1e-9
            && summary.residents == 106000
            && near(num(&d["calendar_totals_fluid"][0])?, 2. * demand),
        "full-day calendar mass",
    )?;
    let f = &a["full"]["totals"];
    let n = count(&f["requested"])?;
    let k = count(&f["completed"])?;
    let u = count(&f["unreachable"])?;
    require(
        n > 0
            && k <= n
            && u == n - k
            && count(&f["unsupported"])? == 0
            && count(&f["unfinished"])? == 0
            && count(&f["stranded"])? == 0
            && summary.requested == n
            && summary.completed == k,
        "full-day fate admission",
    )?;
    let mut purposes = BTreeMap::<String, (u64, u64)>::new();
    for v in a["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("OD array")?
    {
        let p: String = serde_json::from_str(string(&v[2])?)?;
        require(
            ["work", "school", "service"].contains(&p.as_str()),
            "unknown purpose",
        )?;
        let nr = count(&v[3])?;
        let cr = count(&v[4])?;
        require(nr > 0 && cr <= nr, "purpose count")?;
        let z = purposes.entry(p).or_default();
        z.0 = z.0.checked_add(nr).ok_or("purpose count overflow")?;
        z.1 = z.1.checked_add(cr).ok_or("purpose count overflow")?;
    }
    require(
        purposes.len() == 3
            && purposes.values().map(|z| z.0).sum::<u64>() == n
            && purposes.values().map(|z| z.1).sum::<u64>() == k,
        "purpose closure",
    )?;
    let mut cls = vec![];
    let mut source = 0.;
    let mut node = 0.;
    let mut hold = 0.;
    let mut offered = 0.;
    let led = d["road_ledger_by_class"].as_array().ok_or("class ledger")?;
    require(
        led.len() == 3
            && d["vehicles"]["offered"]
                .as_array()
                .is_some_and(|v| v.len() == 3)
            && d["vehicles"]["completed"]
                .as_array()
                .is_some_and(|v| v.len() == 3),
        "class ledger shape",
    )?;
    for (i, v) in led.iter().enumerate() {
        require(
            v.as_array().is_some_and(|z| z.len() == 5),
            "road ledger width",
        )?;
        let a = count(&v[0])?;
        let b = count(&v[1])?;
        require(
            a == b
                && a == count(&d["vehicles"]["offered"][i])?
                && b == count(&d["vehicles"]["completed"][i])?,
            "road mass closure",
        )?;
        let s = num(&v[2])?;
        let q = num(&v[3])?;
        let h = num(&v[4])?;
        source += s;
        node += q;
        hold += h;
        offered += a as f64;
        cls.push(json!({"class":(["car","freight","bus"][i]),"offered":a,"source_wait_vehicle_s":s,"node_wait_vehicle_s":q,"transfer_hold_vehicle_s":h}));
    }
    require(
        offered > 0.
            && near(offered, num(&d["road_totals"][0])?)
            && near(offered, num(&d["road_totals"][1])?)
            && near(source, num(&d["road_totals"][4])?)
            && near(hold, num(&d["road_totals"][5])?)
            && count(&d["vehicles"]["on_road"])? == 0
            && count(&d["vehicles"]["pending_entry"])? == 0,
        "road totals closure",
    )?;
    let fr = &d["freight"];
    let cargo = num(&d["cargo_kg"]["requested"])?;
    require(
        near(cargo, num(&d["cargo_kg"]["delivered"])?)
            && near(cargo, num(&fr["plan"]["cargo_kg"])?)
            && num(&fr["plan"]["max_truck_load_kg"])? <= 2000. + 1e-7
            && count(&fr["consignments"])? == count(&fr["consignments_delivered"])?
            && count(&fr["trucks_dispatched"])? == count(&fr["trucks_completed"])?
            && count(&fr["truck_legs_on_road_or_pending"])? == 0,
        "freight closure",
    )?;
    let exec = read(&dir.join("day/run.execution.json"))?;
    require(
        exec["exit"] == 0
            && exec["bin"] == ENGINE
            && exec["sha256"] == r.hashes[ENGINE]
            && num(&exec["wall_s"])? <= 7200.
            && num(&exec["peak_rss_bytes"])? <= CAP as f64
            && num(&d["peak_rss_bytes"])? <= CAP as f64,
        "child receipt",
    )?;
    // Historical objective groups (source+node) in ledger order; separate hold.
    let wait = led
        .iter()
        .map(|v| num(&v[2]).and_then(|x| Ok(x + num(&v[3])?)))
        .collect::<R<Vec<_>>>()?
        .into_iter()
        .sum::<f64>();
    require(near(wait, source + node), "wait partition")?;
    let metrics = json!({"passed":true,"step_s":step,"requested":n,"completed":k,"failures":u,"purposes":purposes,"offered":offered,
        "source_wait_vehicle_s":source,"node_wait_vehicle_s":node,"wait_vehicle_s":wait,"transfer_hold_vehicle_s":hold,
        "wait_plus_hold_vehicle_s":wait+hold,"wait_per_offered_s":wait/offered,"classes":cls,"execution":exec,
        "manifest_sha256":file_sha(&mp)?,"mm_sha256":file_sha(&xp)?,"day_sha256":file_sha(&dp)?,"access_sha256":file_sha(&ap)?});
    Ok((metrics, d))
}
fn run_grid(cp: &Path, r: &Runner, out: &Path, step: f64) -> R<Value> {
    let old = Source::read(cp, r, "valley_weekday_s7")?;
    fs::create_dir(out)?;
    let b = out.join("balanced");
    fs::create_dir(&b)?;
    let mut m = old.m.clone();
    let mut mm = old.mm.clone();
    m["static"]["step_s"] = json!(step);
    mm["manifest_static_identity"] = json!(seal(&mut m["static"], "identity")?);
    seal(&mut mm, "identity")?;
    identity(&m, &mm)?;
    write(&b.join("manifest.json"), &m)?;
    write(&b.join("mm.json"), &mm)?;
    r.day(
        &b.join("manifest.json"),
        &b.join("mm.json"),
        &out.join("day"),
        86400,
        true,
    )?;
    let (mut row, _) = load_grid(out, r, step, &old)?;
    row["policy"] = json!(cp
        .file_name()
        .and_then(|x| x.to_str())
        .ok_or("policy path")?);
    old.unchanged()?;
    write(&out.join("metrics.json"), &row)?;
    Ok(row)
}
fn metric(row: &Value) -> R<(u64, u64, f64)> {
    require(row["passed"] == true, "unadmitted grid")?;
    let (n, f, y) = (
        count(&row["requested"])?,
        count(&row["failures"])?,
        num(&row["wait_vehicle_s"])?,
    );
    require(n > 0 && f <= n, "grid counts")?;
    Ok((n, f, y))
}
fn feasible_gain(a: &Value, b: &Value) -> R<Option<f64>> {
    let (n0, f0, y0) = metric(a)?;
    let (n, f, y) = metric(b)?;
    let g = y0 - y;
    Ok(
        (f <= f0 && (f as u128) * (n0 as u128) <= (f0 as u128) * (n as u128) && g >= ETA)
            .then_some(g),
    )
}
fn best(rows: &[Value], allowed: &[usize]) -> R<usize> {
    let mut j = 0;
    let mut g = 0.;
    for &i in allowed {
        require(i < rows.len(), "candidate index")?;
        if let Some(v) = feasible_gain(&rows[0], &rows[i])? {
            if v > g || (v == g && i < j) {
                j = i;
                g = v;
            }
        }
    }
    Ok(j)
}
fn ranking(rows: &[Value]) -> R<Vec<usize>> {
    let mut r = rows
        .iter()
        .enumerate()
        .map(|(i, v)| Ok((i, metric(v)?.2)))
        .collect::<R<Vec<_>>>()?;
    r.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    Ok(r.into_iter().map(|x| x.0).collect())
}
pub(super) fn summarize(levels: &[Vec<Value>]) -> R<Value> {
    require(
        levels.len() == 3 && levels.iter().all(|r| r.len() == NAMES.len()),
        "complete grid matrix",
    )?;
    let all = (0..NAMES.len()).collect::<Vec<_>>();
    let mut ranks = vec![];
    let mut winners = vec![];
    for v in levels {
        ranks.push(ranking(v)?);
        winners.push(best(v, &all)?);
    }
    let mut common = 0;
    let mut gmin = 0.;
    let mut candidates = vec![];
    for i in 0..NAMES.len() {
        let g = levels
            .iter()
            .map(|v| Ok(metric(&v[0])?.2 - metric(&v[i])?.2))
            .collect::<R<Vec<_>>>()?;
        let g2 = feasible_gain(&levels[1][0], &levels[1][i])?;
        let g3 = feasible_gain(&levels[2][0], &levels[2][i])?;
        if let (Some(a), Some(b)) = (g2, g3) {
            let v = a.min(b);
            if v > gmin {
                gmin = v;
                common = i;
            }
        }
        let tol = 3600f64.max(0.05 * g[1].abs().max(g[2].abs()));
        let d1 = g[1] - g[0];
        let d2 = g[2] - g[1];
        let p = if d1 * d2 > 0. && d1.abs() > d2.abs() {
            Some((d1.abs() / d2.abs()).log2())
        } else {
            None
        };
        candidates.push(json!({"policy":NAMES[i],"gain_vehicle_s":g,"qualified_on_two_fine":g2.is_some()&&g3.is_some(),
            "magnitude_consistent":(g[2]-g[1]).abs()<=tol,"magnitude_tolerance_vehicle_s":tol,"apparent_gain_order":p}));
    }
    let mut reversals = vec![];
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let mut rev = vec![];
        let mut ties = vec![];
        for i in 0..NAMES.len() {
            for j in i + 1..NAMES.len() {
                let x = metric(&levels[a][i])?.2 - metric(&levels[a][j])?.2;
                let y = metric(&levels[b][i])?.2 - metric(&levels[b][j])?.2;
                if x * y < 0. {
                    rev.push([i, j]);
                } else if x == 0. || y == 0. {
                    ties.push([i, j]);
                }
            }
        }
        reversals.push(json!({"levels":[a,b],"reversed_pairs":rev,"tied_pairs":ties}));
    }
    let mut screening = vec![];
    for a in [0usize, 1] {
        let mut keep = vec![0];
        for &i in &ranks[a] {
            if i != 0 && feasible_gain(&levels[a][0], &levels[a][i])?.is_some() {
                keep.push(i);
                if keep.len() == 3 {
                    break;
                }
            }
        }
        let j = best(&levels[2], &keep)?;
        let avoid = (0..NAMES.len())
            .filter(|i| !keep.contains(i))
            .map(|i| num(&levels[2][i]["execution"]["wall_s"]))
            .collect::<R<Vec<_>>>()?
            .iter()
            .sum::<f64>();
        screening.push(json!({"coarse_level":a,"retained_indices":keep,"finest_selected_index":j,"full_finest_index":winners[2],
            "finest_regret_vehicle_s":metric(&levels[2][j])?.2-metric(&levels[2][winners[2]])?.2,
            "counterfactual_avoided_fine_child_wall_s_sum":avoid,"certified":false}));
    }
    Ok(
        json!({"rankings":ranks,"grid_best_indices":winners,"empirical_selected_index":common,"empirical_selected_policy":NAMES[common],
        "min_observed_gain_vehicle_s":gmin,"candidate_gains":candidates,"pair_reversals":reversals,"screening":screening,
        "certified_error_bounds_available":false,"scope":"empirical finite full-day grid comparison; no continuum or safe pruning certificate"}),
    )
}
fn strip_runtime(mut d: Value) -> R<Value> {
    for h in d["hourly"].as_array_mut().ok_or("hourly")? {
        h.as_object_mut().ok_or("hour row")?.remove("wall_s");
    }
    let o = d.as_object_mut().ok_or("day object")?;
    for k in ["wall_s", "peak_rss_bytes", "timing_s"] {
        o.remove(k);
    }
    Ok(d)
}
/// Historical source admission shared by the original and candidate campaigns.
/// Every lock, allocation and coarse scientific check remains mandatory.
pub(super) fn locked_coarse(cp: &Path, r: &Runner) -> R<(Value, Vec<Value>)> {
    let lock: Value = serde_json::from_str(LOCK)?;
    for (k, v) in lock["files"].as_object().ok_or("source files")? {
        require(
            file_sha(&cp.join(k))? == string(v)?,
            &format!("checkpoint hash {k}"),
        )?;
    }
    for (k, v) in &r.hashes {
        require(v == string(&lock["bins"][k])?, "helper hash")?;
    }
    let camp = read(&cp.join("campaign.json"))?;
    let cand = read(&cp.join("candidates.json"))?;
    require(
        camp["passed"] == true
            && camp["selection"] == read(&cp.join("selection.json"))?
            && camp["allocations"] == cand["allocations"]
            && camp["prior"] == cand["prior"]
            && read(&cp.join("reviewed_parity.json"))?["passed"] == true,
        "source campaign",
    )?;
    let mut coarse = vec![];
    for (i, n) in NAMES.iter().enumerate() {
        let p = cp.join(n);
        let old = Source::read(&p, &r, "valley_weekday_s7")?;
        let rc = read(&p.join("receipt.json"))?;
        let al = read(&p.join("allocation.json"))?;
        require(
            rc == camp["arms"][i]
                && rc["next"] == old.hash
                && rc["policy"] == *n
                && rc["passed"] == true
                && al == camp["allocations"][i]
                && al["total"] == 1500
                && al["score"] == 1500000000
                && al["certificate"]["area_units"] == 307440,
            "locked allocation",
        )?;
        let (mut v, _) = load_grid(&p, &r, 5., &old)?;
        require(
            near(
                num(&v["wait_vehicle_s"])?,
                num(&rc["metrics"]["road_wait_vehicle_s"])?,
            ) && count(&v["requested"])? == count(&rc["metrics"]["requested"])?
                && count(&v["completed"])? == count(&rc["metrics"]["completed"])?,
            "coarse reference science",
        )?;
        v["policy"] = json!(n);
        coarse.push(v);
    }
    Ok((lock, coarse))
}
pub(super) fn verify_locked_files(cp: &Path, lock: &Value) -> R<()> {
    for (k, v) in lock["files"].as_object().ok_or("files")? {
        require(
            file_sha(&cp.join(k))? == string(v)?,
            "locked source changed",
        )?;
    }
    Ok(())
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [cp, bins, out] = a else {
        return Err("adaptive-gridrank CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let cp = Path::new(cp).canonicalize()?;
    let r = Runner::new(Path::new(bins))?;
    let (lock, coarse) = locked_coarse(&cp, &r)?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    write(&out.join("coarse.json"), &json!(coarse))?;
    let start = Instant::now();
    let mut levels = vec![coarse];
    for (label, step) in LEVELS.into_iter().skip(1) {
        let dest = out.join(label);
        fs::create_dir(&dest)?;
        let mut rows = vec![];
        for lo in [0usize, 2, 4] {
            let pair = std::thread::scope(|scope| {
                let mut h = vec![];
                for n in &NAMES[lo..lo + 2] {
                    let p = cp.join(n);
                    let q = dest.join(n);
                    let r = &r;
                    h.push(
                        scope.spawn(move || run_grid(&p, r, &q, step).map_err(|e| e.to_string())),
                    );
                }
                h.into_iter().map(|v| v.join()).collect::<Vec<_>>()
            });
            for (i, v) in pair.into_iter().enumerate() {
                let row = v.map_err(|_| "grid worker panic")?.unwrap_or_else(
                    |e| json!({"passed":false,"policy":NAMES[lo+i],"step_s":step,"error":e}),
                );
                println!(
                    "{}",
                    json!({"policy":row["policy"],"step_s":step,"passed":row["passed"],"wait_vehicle_s":row["wait_vehicle_s"],"error":row["error"]})
                );
                rows.push(row);
            }
        }
        write(&dest.join("level.json"), &json!(rows))?;
        levels.push(rows);
    }
    let complete = levels.iter().flatten().all(|x| x["passed"] == true);
    let mut summary = Value::Null;
    let mut refinements = vec![];
    let mut parity = Value::Null;
    if complete {
        summary = summarize(&levels)?;
        for (idx, n) in NAMES.iter().enumerate() {
            let old = Source::read(&cp.join(n), &r, "valley_weekday_s7")?;
            let d2 = read(&out.join("dt2.5").join(n).join("day/day.json"))?;
            let d3 = read(&out.join("dt1.25").join(n).join("day/day.json"))?;
            let mut pairs = vec![];
            for (j, (x, y)) in [(&old.day, &d2), (&d2, &d3)].into_iter().enumerate() {
                let dem = levels[j + 1][idx]["offered"].as_f64().ok_or("offered")?;
                pairs.push(verify::refinement(x, y, dem, 24)?);
            }
            refinements.push(json!({"policy":n,"pairs":pairs}));
        }
        let mut rows = vec![];
        for (refname, arm) in [("base", NAMES[0]), ("selected", NAMES[2])] {
            let p = cp.join("fine_pair").join(refname);
            let q = out.join("dt2.5").join(arm);
            require(
                file_sha(&p.join("manifest.json"))? == file_sha(&q.join("balanced/manifest.json"))?
                    && file_sha(&p.join("mm.json"))? == file_sha(&q.join("balanced/mm.json"))?
                    && file_sha(&p.join("access_0.json"))?
                        == file_sha(&q.join("day/access_0.json"))?
                    && strip_runtime(read(&p.join("day.json"))?)?
                        == strip_runtime(read(&q.join("day/day.json"))?)?,
                "previous finer pair replay",
            )?;
            rows.push(json!({"policy":arm,"passed":true}));
        }
        parity = json!(rows);
    }
    verify_locked_files(&cp, &lock)?;
    let result = json!({"schema":"q04_gridrank_v1","passed":complete,"levels":levels,"analysis":summary,"full_day_refinements":refinements,
        "previous_dt2_5_pair_parity":parity,"new_full_days":12,"elapsed_s":start.elapsed().as_secs_f64()});
    write(&out.join("campaign.json"), &result)?;
    require(complete, "incomplete finer-grid census")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn causal_contract_is_explicit_and_frozen() {
        let old = format!("{};mm=original", CandidateSpec::LEGACY_CANONICAL);
        let candidate = CandidateSpec::from_source(&old, None).unwrap();
        assert_eq!(candidate.launch(), CandidateSpec::SHORT);
        assert_eq!(candidate.clock, CandidateClock::OuterSteps);
        assert_eq!(
            candidate.required_model_identity_tokens(),
            &["+source-causal-v1"]
        );
        assert!(!candidate.canonical().contains(";clock="));
        assert!(candidate.canonical().contains(";source=causal;"));
        assert!(CandidateSpec::from_source(&old, Some(candidate.canonical())).is_ok());
        for bad in [
            SPEC.to_owned(),
            format!("{};w=6", CandidateSpec::SHORT),
            format!("{};mm=untrusted", CandidateSpec::SHORT),
            CandidateSpec::SHORT.replace("source=causal", "source=weighted"),
        ] {
            assert!(CandidateSpec::from_source(&old, Some(&bad)).is_err());
        }
        assert!(CandidateSpec::from_source(&old.replace("w=5", "w=6"), None).is_err());
    }
    #[test]
    fn event_clock_contract_requires_exact_explicit_selection() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        let default = CandidateSpec::from_source(&old, None).unwrap();
        let events = CandidateSpec::from_source(&old, Some(CandidateSpec::EVENT_SHORT)).unwrap();
        assert_eq!(default.clock, CandidateClock::OuterSteps);
        assert_eq!(events.clock, CandidateClock::Events);
        assert_eq!(
            events.canonical(),
            format!("{};clock=events", default.canonical())
        );
        assert_eq!(
            CandidateSpec::from_source(&old, Some(events.canonical()))
                .unwrap()
                .clock,
            CandidateClock::Events
        );
        assert_eq!(
            events.required_model_identity_tokens(),
            &["+source-causal-v1", "+clock-events-v1"]
        );
        assert!(events.matches_model_identity("qim-engine-v2+source-causal-v1+clock-events-v1"));
        assert!(!events.matches_model_identity("qim-engine-v2+source-causal-v1"));
        assert!(!events.matches_model_identity("qim-engine-v2+clock-events-v1"));
        assert!(!events.matches_model_identity("qim-engine-v2+source-causal-v1+clock-events-v10"));
    }
    #[test]
    fn anchor_clock_contract_requires_exact_explicit_selection() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        let default = CandidateSpec::from_source(&old, None).unwrap();
        let anchors = CandidateSpec::from_source(&old, Some(CandidateSpec::ANCHOR_SHORT)).unwrap();
        assert_eq!(default.clock, CandidateClock::OuterSteps);
        assert_eq!(anchors.launch(), CandidateSpec::ANCHOR_SHORT);
        assert_eq!(anchors.clock, CandidateClock::Anchors);
        assert_eq!(anchors.clock_name(), "anchors");
        assert_eq!(
            anchors.canonical(),
            format!("{};clock=anchors", default.canonical())
        );
        assert_eq!(
            CandidateSpec::from_source(&old, Some(anchors.canonical()))
                .unwrap()
                .clock,
            CandidateClock::Anchors
        );
        assert_eq!(
            anchors.required_model_identity_tokens(),
            &["+source-causal-v1", "+clock-events-v1", "+clock-anchors-v1"]
        );
    }
    #[test]
    fn anchor_clock_rejects_unfrozen_or_mixed_options() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        for bad in [
            format!("{};clock=anchor", CandidateSpec::SHORT),
            format!("{};clock=anchors", CandidateSpec::EVENT_SHORT),
            format!("{};clock=events", CandidateSpec::ANCHOR_SHORT),
            format!("{};clock=anchors", CandidateSpec::ANCHOR_SHORT),
            format!("{};w=6", CandidateSpec::ANCHOR_SHORT),
            format!("{};mm=untrusted", CandidateSpec::ANCHOR_SHORT),
            CandidateSpec::ANCHOR_SHORT.replace("source=causal", "source=event"),
        ] {
            assert!(
                CandidateSpec::from_source(&old, Some(&bad)).is_err(),
                "{bad}"
            );
        }
    }
    #[test]
    fn clock_law_mixtures_are_rejected() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        let contracts = [
            CandidateSpec::from_source(&old, None).unwrap(),
            CandidateSpec::from_source(&old, Some(CandidateSpec::EVENT_SHORT)).unwrap(),
            CandidateSpec::from_source(&old, Some(CandidateSpec::ANCHOR_SHORT)).unwrap(),
        ];
        let identities = [
            "qim-engine-v2+source-causal-v1",
            "qim-engine-v2+source-causal-v1+clock-events-v1",
            "qim-engine-v2+source-causal-v1+clock-events-v1+clock-anchors-v1",
        ];
        for (i, candidate) in contracts.iter().enumerate() {
            for (j, reported) in contracts.iter().enumerate() {
                let output = format!("{};mm=new", reported.canonical());
                assert_eq!(
                    candidate.matches_model_identity(identities[j]),
                    i == j,
                    "model identity from {} under {}",
                    reported.clock_name(),
                    candidate.clock_name()
                );
                assert_eq!(
                    matches_run_spec(&output, &old, &ExpectedRunSpec::Candidate(candidate)),
                    i == j,
                    "run spec from {} under {}",
                    reported.clock_name(),
                    candidate.clock_name()
                );
                assert!(!matches_run_spec(
                    &output,
                    &old,
                    &ExpectedRunSpec::LegacySource
                ));
            }
        }
        for bad in [
            "qim-engine-v2+clock-events-v1+clock-anchors-v1",
            "qim-engine-v2+source-causal-v1+clock-anchors-v1",
            "qim-engine-v2+source-causal-v1+clock-events-v10+clock-anchors-v1",
            "qim-engine-v2+source-causal-v1+clock-events-v1+clock-anchors-v10",
            "qim-engine-v2+source-causal-v1+clock-events-v1+clock-anchors-v1+clock-events-v2",
            "qim-engine-v2+source-causal-v1+clock-events-v1+clock-anchors-v1+clock-anchors-v2",
            "qim-engine-v2+source-causal-v1+clock-events-v1+clock-anchors-v1+clock-other-v1",
        ] {
            for candidate in &contracts {
                assert!(!candidate.matches_model_identity(bad), "{bad}");
            }
        }
    }
    #[test]
    fn invalid_clocks_and_cross_variant_outputs_are_rejected() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        let default = CandidateSpec::from_source(&old, None).unwrap();
        let events = CandidateSpec::from_source(&old, Some(CandidateSpec::EVENT_SHORT)).unwrap();
        for bad in [
            format!("{};clock=step", CandidateSpec::SHORT),
            format!("{};clock=event", CandidateSpec::SHORT),
            format!("{};clock=events", CandidateSpec::EVENT_SHORT),
            format!("{};w=6", CandidateSpec::EVENT_SHORT),
            format!("{};mm=untrusted", CandidateSpec::EVENT_SHORT),
            CandidateSpec::EVENT_SHORT.replace("source=causal", "source=event"),
        ] {
            assert!(
                CandidateSpec::from_source(&old, Some(&bad)).is_err(),
                "{bad}"
            );
        }
        let event_output = format!("{};mm=new", events.canonical());
        let default_output = format!("{};mm=new", default.canonical());
        assert!(!matches_run_spec(
            &event_output,
            &old,
            &ExpectedRunSpec::Candidate(&default)
        ));
        assert!(!matches_run_spec(
            &default_output,
            &old,
            &ExpectedRunSpec::Candidate(&events)
        ));
        assert!(!matches_run_spec(
            &event_output,
            &old,
            &ExpectedRunSpec::LegacySource
        ));
        assert!(matches_run_spec(
            &event_output,
            &old,
            &ExpectedRunSpec::Candidate(&events)
        ));
        assert!(default.matches_model_identity("qim-engine-v2+source-causal-v1"));
        assert!(!default.matches_model_identity("qim-engine-v2+source-causal-v1+clock-events-v1"));
    }
    #[test]
    fn legacy_reader_does_not_admit_candidate_law() {
        let old = format!("{};mm=old", CandidateSpec::LEGACY_CANONICAL);
        let candidate = CandidateSpec::from_source(&old, None).unwrap();
        let actual = format!("{};mm=new", candidate.canonical());
        assert!(!matches_run_spec(
            &actual,
            &old,
            &ExpectedRunSpec::LegacySource
        ));
        assert!(matches_run_spec(
            &actual,
            &old,
            &ExpectedRunSpec::Candidate(&candidate)
        ));
        assert!(!matches_run_spec(
            &old,
            &old,
            &ExpectedRunSpec::Candidate(&candidate)
        ));
        assert!(matches_run_spec(
            &old.replace(";mm=old", ";mm=new"),
            &old,
            &ExpectedRunSpec::LegacySource
        ));
    }
    #[test]
    fn certified_intervals_retain_ties_and_unknown_feasibility() {
        let v = json!([{"y":10,"error":2,"certified_feasible":true},{"y":13,"error":1,"certified_feasible":false},{"y":14,"error":1,"certified_feasible":true}]);
        assert_eq!(certified_intervals(&v).unwrap()["keep"], json!([0, 1]));
        assert!(
            certified_intervals(&json!([{"y":1,"error":0,"certified_feasible":false}])).is_err()
        );
    }
    #[test]
    fn multigrid_rule_rejects_fine_only_improvement() {
        let mut l = vec![];
        for j in 0..3 {
            let mut v = vec![];
            for i in 0..6 {
                let y = match i {
                    0 => 100000.,
                    1 => {
                        if j == 1 {
                            80000.
                        } else {
                            101000.
                        }
                    }
                    2 => 90000.,
                    3 => 80000.,
                    _ => 110000.,
                };
                let failures = if i == 3 { 3 } else { 2 };
                v.push(json!({"passed":true,"requested":100,"failures":failures,"wait_vehicle_s":y,"execution":{"wall_s":1.}}));
            }
            l.push(v);
        }
        assert_eq!(summarize(&l).unwrap()["empirical_selected_index"], 2);
    }
}
