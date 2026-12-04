//! Full-Q04 native campaigns under the pre-outcome R03 contract.
//! Parent module owns process limits, explicit-law Source/Runner and CLI wiring.
//! A checkpoint is published last, only after its actual day (or bound exact reuse)
//! has passed. Failed directories are retained and never silently overwritten.
use super::full_response::{self as response, Params};
use super::*;
use _metroflow_rust::frozen_city::Case;
use _metroflow_rust::qim_luti::{apply_road_patch, State};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const CONTRACT_SHA: &str = "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556";
const CONTRACT_REL: &str = "artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json";
const MATRIX_SHA: &str = "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
const LOCK_REL: &str = "artifacts/qim_q04_factorial_20261203/checkpoint_sources.json";
const LOCK_SHA: &str = "b86699c4c2b695fa684acf8f5567bd8ba0643c678fc1bed3a66f6d3e37c60c51";
const GROWTH_SPEC: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
const ROAD_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off";
const ROAD_BASE: &str =
    "/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests/valley_weekday_s7.dt5.json";
const ROAD_ZERO: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_20261204/artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/road_h0.json";
const ROAD_ONE: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_20261204/artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/road_h1.json";
const CROSSING: &str = "b:g9:20>g9:22|0";
const DAY: u64 = 86400;
const WEEK: u64 = 604800;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Long,
    Sensitivity,
    Witness,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Job {
    schema: String,
    contract_sha256: String,
    id: String,
    kind: Kind,
    case_directory: String,
    updates: u32,
    alpha: f64,
    theta_multiplier: f64,
    theta_growth_multiplier: f64,
    crossing: bool,
    adaptive_rate: bool,
    #[serde(default)]
    baseline_epoch: Option<PathBuf>,
    #[serde(default)]
    common_reference_epoch: Option<PathBuf>,
}
impl Job {
    fn spec(&self) -> &'static str {
        if self.kind == Kind::Witness {
            ROAD_SPEC
        } else {
            GROWTH_SPEC
        }
    }
    fn check(&self) -> R<()> {
        require(
            self.schema == "full_q04_job_v1" && self.contract_sha256 == CONTRACT_SHA,
            "job schema/contract",
        )?;
        require(
            !self.id.is_empty()
                && self
                    .id
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || x == b'_' || x == b'-'),
            "safe job id",
        )?;
        require(
            ["valley_v3", "river_v3", "coastal_v3"].contains(&self.case_directory.as_str()),
            "declared city directory",
        )?;
        match self.kind {
            Kind::Long => require(
                self.updates == 26
                    && self.alpha == 0.5
                    && self.theta_multiplier == 1.0
                    && self.theta_growth_multiplier == 1.0
                    && self.adaptive_rate
                    && !self.crossing
                    && self.baseline_epoch.is_none()
                    && self.common_reference_epoch.is_none(),
                "long job contract",
            )?,
            Kind::Sensitivity => {
                let p = (
                    self.alpha,
                    self.theta_multiplier,
                    self.theta_growth_multiplier,
                );
                require(
                    self.case_directory == "valley_v3"
                        && self.updates == 3
                        && self.adaptive_rate
                        && !self.crossing
                        && self.common_reference_epoch.is_none()
                        && [
                            (0.25, 1.0, 1.0),
                            (0.75, 1.0, 1.0),
                            (0.5, 0.5, 1.0),
                            (0.5, 2.0, 1.0),
                            (0.5, 1.0, 0.5),
                            (0.5, 1.0, 2.0),
                        ]
                        .contains(&p),
                    "sensitivity cell",
                )?;
            }
            Kind::Witness => require(
                self.case_directory == "valley_v3"
                    && self.updates == 12
                    && self.alpha == 0.5
                    && self.theta_multiplier == 1.0
                    && self.theta_growth_multiplier == 1.0
                    && self.baseline_epoch.is_none(),
                "witness job contract",
            )?,
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: String,
    contract_sha256: String,
    job: Job,
    root: PathBuf,
    matrix: PathBuf,
    matrix_sha256: String,
    checkpoint_root: PathBuf,
    initial_files: BTreeMap<String, String>,
    source_case: String,
    baseline_manifest: PathBuf,
    baseline_manifest_sha256: String,
    executables: BTreeMap<String, String>,
    controller_sha256: String,
    source_head: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    dir: PathBuf,
    source: Value,
    service_cost_s: f64,
    work_cost_s: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    contract_sha256: String,
    envelope_sha256: String,
    job_id: String,
    update_index: u32,
    native_epoch: u32,
    slow_time_s: u64,
    params: Params,
    latent_rate: f64,
    previous_growth: u64,
    service_observation_mask: Vec<bool>,
    work_observation_mask: Vec<bool>,
    initial_population: u64,
    initial_pending: u64,
    initial_requested_inmigrants: u64,
    cumulative_requested: u64,
    source: Value,
    state_sha256: String,
    snapshot_sha256: String,
    reference: Reference,
    #[serde(default)]
    trips_sha256: Option<String>,
}
struct Loaded {
    ep: PathBuf,
    cp: Checkpoint,
    state: State,
    snapshot: Value,
    source: Source,
}
fn resp<T>(x: Result<T, String>) -> R<T> {
    x.map_err(Into::into)
}
fn object<T: serde::de::DeserializeOwned>(p: &Path) -> R<T> {
    Ok(serde_json::from_value(read(p)?)?)
}
fn value<T: Serialize>(x: &T) -> R<Value> {
    Ok(serde_json::to_value(x)?)
}
fn digest<T: Serialize>(x: &T) -> R<String> {
    Ok(sha(&serde_json::to_vec(x)?))
}
fn pop(s: &State) -> R<u64> {
    s.stocks.iter().try_fold(0u64, |n, b| {
        n.checked_add(b.residents())
            .ok_or_else(|| "population overflow".into())
    })
}
fn uadd(a: u64, b: u64, label: &str) -> R<u64> {
    a.checked_add(b)
        .ok_or_else(|| format!("{label} overflow").into())
}
fn count(v: &Value) -> R<u64> {
    if let Some(x) = v.as_u64() {
        return Ok(x);
    }
    let x = num(v)?;
    require(x.fract() == 0.0 && x <= (1u64 << 53) as f64, "exact count")?;
    Ok(x as u64)
}
fn records(v: &Value) -> R<&Vec<Value>> {
    v.as_array().ok_or("expected array".into())
}
fn case_for<'a>(m: &'a Matrix, name: &str) -> R<&'a Case> {
    m.cases
        .iter()
        .find(|c| c.id == name)
        .ok_or("case absent from matrix".into())
}
fn case_id(dir: &str) -> R<&'static str> {
    match dir {
        "valley_v3" => Ok("valley_weekday_s7"),
        "river_v3" => Ok("river_weekday_s17"),
        "coastal_v3" => Ok("coastal_weekend_s41"),
        _ => Err("unrecognized case".into()),
    }
}
fn r0(case: &Case) -> R<f64> {
    match case.day.as_str() {
        "weekday" => Ok(0.15),
        "weekend" => Ok(0.4),
        _ => Err("day type".into()),
    }
}
fn epoch_dir(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("epoch_{n}"))
}
fn check_authority(root: &Path, matrix: &Path) -> R<()> {
    require(
        file_sha(&root.join(CONTRACT_REL))? == CONTRACT_SHA,
        "full-Q04 contract changed",
    )?;
    require(file_sha(matrix)? == MATRIX_SHA, "release matrix changed")?;
    require(
        file_sha(&root.join(LOCK_REL))? == LOCK_SHA,
        "historical checkpoint lock changed",
    )
}
fn validate_envelope(e: &Envelope, runner: &Runner) -> R<()> {
    e.job.check()?;
    require(
        e.schema == "full_q04_envelope_v1"
            && e.contract_sha256 == CONTRACT_SHA
            && e.matrix_sha256 == MATRIX_SHA
            && e.source_case == case_id(&e.job.case_directory)?
            && e.executables == runner.hashes
            && e.controller_sha256 == file_sha(&std::env::current_exe()?)?,
        "envelope/controller/executable mismatch",
    )?;
    check_authority(&e.root, &e.matrix)?;
    require(
        file_sha(&e.baseline_manifest)? == e.baseline_manifest_sha256,
        "baseline manifest changed",
    )?;
    for (p, h) in &e.initial_files {
        require(file_sha(Path::new(p))? == *h, "historical source changed")?;
    }
    Ok(())
}
fn canonical_new(p: &Path) -> R<PathBuf> {
    fs::create_dir(p)?;
    Ok(p.canonicalize()?)
}
fn execution_ref(ep: &Path) -> R<Value> {
    let p = ep.join("day/run.execution.json");
    if p.is_file() {
        Ok(json!({"path":p,"sha256":file_sha(&p)?,"execution":read(&p)?}))
    } else {
        let p = ep.join("reuse.json");
        require(
            p.is_file(),
            "neither actual execution nor exact reuse evidence",
        )?;
        Ok(json!({"path":p,"sha256":file_sha(&p)?,"reuse":read(&p)?}))
    }
}
fn copy_science(from: &Path, to: &Path, with_trips: bool) -> R<()> {
    fs::create_dir(to.join("balanced"))?;
    fs::create_dir(to.join("day"))?;
    for f in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "day/day.json",
        "day/access_0.json",
    ] {
        copy_new(&from.join(f), &to.join(f))?;
    }
    if with_trips {
        copy_new(&from.join("day/trips.csv"), &to.join("day/trips.csv"))?;
    }
    Ok(())
}
fn physical_key(
    source: &Source,
    state: &State,
    snapshot: &Value,
    p: &Params,
    latent: f64,
    spec: &str,
    runner: &Runner,
) -> R<Value> {
    Ok(
        json!({"manifest_sha256":source.hash["manifest_sha256"],"mm_sha256":source.hash["mm_sha256"],
        "native_stock_state_sha256":digest(state)?,"snapshot_sha256":digest(snapshot)?,"params":p,"latent_rate":latent,
        "law":spec,"step_s":5,"horizon_s":DAY,"threads":1,"engine_sha256":runner.hashes[ENGINE],
        "observations":{"full_access":true,"choice":true,"destination":true,"state_digest_times_s":[0,28800,86400],
            "trip_table":spec==ROAD_SPEC,"trip_cells":if spec==ROAD_SPEC {json!([1586])} else {json!([])}}}),
    )
}
fn purpose_count(access: &Value, purpose: &str) -> R<u64> {
    let encoded = serde_json::to_string(purpose)?;
    records(&access["full"]["choice_by_purpose_od"])?
        .iter()
        .filter(|x| x[2] == encoded)
        .try_fold(0, |n, x| uadd(n, count(&x[3])?, "purpose requests"))
}
fn completed_by_day(done: f64) -> R<bool> {
    require(done.is_nan() || (done.is_finite() && done >= 0.), "malformed trip completion")?;
    Ok(done.is_finite() && done <= DAY as f64)
}
fn crossing_count(source: &Source, expected: bool) -> R<u64> {
    let links = records(&source.m["static"]["link_ids"])?;
    let pos: Vec<_> = links
        .iter()
        .enumerate()
        .filter(|(_, x)| *x == CROSSING)
        .map(|(i, _)| i)
        .collect();
    require(
        if expected {
            pos == vec![1586]
        } else {
            pos.is_empty()
        },
        "crossing stable ID/index",
    )?;
    let p = source.dir.join("day/trips.csv");
    let mut csv = csv::Reader::from_path(&p)?;
    let h = csv.headers()?.clone();
    let ix = |name: &str| -> R<usize> {
        h.iter()
            .position(|x| x == name)
            .ok_or_else(|| format!("trip CSV column {name}").into())
    };
    let (id, mode, complete, mask, enroute) = (
        ix("id")?,
        ix("mode")?,
        ix("complete")?,
        ix("final_mask")?,
        ix("enroute_switches")?,
    );
    let mut seen = BTreeSet::new();
    let mut used = 0u64;
    let mut car_rows = 0u64;
    for row in csv.records() {
        let row = row?;
        let k: u64 = row.get(id).ok_or("trip id")?.parse()?;
        require(seen.insert(k), "duplicate trip ID")?;
        let m: u64 = row.get(mode).ok_or("trip mode")?.parse()?;
        let done: f64 = row.get(complete).ok_or("trip completion")?.parse()?;
        let bits: u64 = row.get(mask).ok_or("trip mask")?.parse()?;
        let ns: u64 = row.get(enroute).ok_or("trip switches")?.parse()?;
        require(ns == 0 && bits <= 1 && m <= 2, "departure-only trip evidence")?;
        let completed = completed_by_day(done)?;
        if m == 0 {
            car_rows = uadd(car_rows, 1, "car rows")?;
            if completed && bits & 1 == 1 {
                used = uadd(used, 1, "crossing use")?;
            }
        }
    }
    require(
        car_rows == count(&source.day["route_choice"]["car_trips"])?
            && seen.len() as u64 == count(&source.day["vehicles"]["trips_created"])?,
        "trip table created-vehicle coverage",
    )?;
    require(expected || used == 0, "control uses absent crossing")?;
    Ok(used)
}
fn metrics(source: &Source, job: &Job) -> R<Value> {
    let f = &source.access["full"]["totals"];
    let req = count(&f["requested"])?;
    let done = count(&f["completed"])?;
    let unreachable = count(&f["unreachable"])?;
    let unsupported = count(&f["unsupported"])?;
    let unfinished = count(&f["unfinished"])?;
    let stranded = count(&f["stranded"])?;
    let classified = uadd(
        uadd(done, unreachable, "fates")?,
        uadd(unsupported, unfinished, "fates")?,
        "fates",
    )?;
    require(
        req > 0 && classified == req && stranded <= unfinished && unsupported == 0,
        "full person fate closure",
    )?;
    let offers = records(&source.day["vehicles"]["offered"])?;
    let sinks = records(&source.day["vehicles"]["completed"])?;
    require(
        offers.len() == 3 && sinks.len() == 3,
        "vehicle class coverage",
    )?;
    let mut offered = 0;
    let mut completed = 0;
    for (a, b) in offers.iter().zip(sinks) {
        let a = count(a)?;
        let b = count(b)?;
        require(b <= a, "vehicle completion excess")?;
        offered = uadd(offered, a, "vehicle offers")?;
        completed = uadd(completed, b, "vehicle completions")?;
    }
    let retained = uadd(
        count(&source.day["vehicles"]["on_road"])?,
        count(&source.day["vehicles"]["pending_entry"])?,
        "vehicle retained",
    )?;
    require(
        uadd(completed, retained, "vehicle fate closure")? == offered,
        "vehicle fate closure",
    )?;
    let cargo_req = num(&source.day["cargo_kg"]["requested"])?;
    let cargo_done = num(&source.day["cargo_kg"]["delivered"])?;
    require(
        cargo_done <= cargo_req + 1e-9 * cargo_req.max(1.),
        "cargo excess",
    )?;
    let mut wait = 0.;
    let mut hold = 0.;
    let led = records(&source.day["road_ledger_by_class"])?;
    require(led.len() == 3, "road ledger classes")?;
    for row in led {
        require(records(row)?.len() == 5, "road ledger columns")?;
        for x in records(row)? {
            num(x)?;
        }
        wait += num(&row[2])? + num(&row[3])?;
        hold += num(&row[4])?;
    }
    require(wait.is_finite() && hold.is_finite(), "finite wait ledger")?;
    for row in records(&source.day["offer_entry_audit"]["rows"])? {
        require(
            num(&row["entries_before_offer"])? == 0. && num(&row["releases_after_offer"])? == 0.,
            "causal offer audit",
        )?;
    }
    let mut v = json!({"requested":req,"completed":done,"unreachable":unreachable,"unfinished":unfinished,"stranded":stranded,
        "unsupported":unsupported,"service_requested":purpose_count(&source.access,"service")?,"work_requested":purpose_count(&source.access,"work")?,
        "road_vehicles_offered":offered,"car_vehicles_offered":offers[0],"road_wait_vehicle_s":wait,"source_hold_vehicle_s":hold,
        "cargo_requested_kg":cargo_req,"cargo_delivered_kg":cargo_done,
        "service_cost_s":resp(response::purpose_cost(&source.access,"service"))?,
        "work_cost_s":resp(response::purpose_cost(&source.access,"work"))?});
    if job.kind == Kind::Witness {
        require(
            source.day["route_choice"]["active"] == true
                && count(&source.day["route_choice"]["trips_switched_en_route"])? == 0,
            "active departure-only routing required",
        )?;
        v["completed_car_crossing_use"] = json!(crossing_count(source, job.crossing)?);
    }
    Ok(v)
}
fn make_params(case: &Case, job: &Job, reference: &Reference) -> R<Params> {
    let mut p = resp(response::fit_params(
        r0(case)?,
        reference.service_cost_s,
        reference.work_cost_s,
        job.alpha,
    ))?;
    p.theta_s *= job.theta_multiplier;
    p.theta_growth_s *= job.theta_growth_multiplier;
    resp(p.validate())?;
    Ok(p)
}
fn check_reference(reference: &Reference, runner: &Runner, case: &Case, witness: bool) -> R<()> {
    let s = Source::read_spec(
        &reference.dir,
        runner,
        &case.id,
        if witness { ROAD_SPEC } else { GROWTH_SPEC },
        5.,
    )?;
    require(s.hash == reference.source, "reference source changed")?;
    require(
        resp(response::purpose_cost(&s.access, "service"))? == Some(reference.service_cost_s)
            && resp(response::purpose_cost(&s.access, "work"))? == Some(reference.work_cost_s),
        "fixed anchor readback",
    )?;
    if witness {
        let m = metrics(
            &s,
            &Job {
                schema: "full_q04_job_v1".into(),
                contract_sha256: CONTRACT_SHA.into(),
                id: "reference".into(),
                kind: Kind::Witness,
                case_directory: "valley_v3".into(),
                updates: 12,
                alpha: 0.5,
                theta_multiplier: 1.,
                theta_growth_multiplier: 1.,
                crossing: false,
                adaptive_rate: false,
                baseline_epoch: None,
                common_reference_epoch: None,
            },
        )?;
        require(
            m["completed_car_crossing_use"] == 0,
            "reference must be bottleneck-only",
        )?;
    }
    s.unchanged()
}
fn load_epoch(ep: &Path, env: &Envelope, envelope_sha: &str, runner: &Runner) -> R<Loaded> {
    let cp: Checkpoint = object(&ep.join("checkpoint.json"))?;
    require(
        cp.schema == "full_q04_checkpoint_v1"
            && cp.contract_sha256 == CONTRACT_SHA
            && cp.envelope_sha256 == envelope_sha
            && cp.job_id == env.job.id
            && cp.update_index <= env.job.updates
            && cp.service_observation_mask.len() == cp.update_index as usize
            && cp.work_observation_mask.len() == cp.update_index as usize,
        "checkpoint config/coverage",
    )?;
    require(
        file_sha(&ep.join("state.json"))? == cp.state_sha256
            && file_sha(&ep.join("snapshot.json"))? == cp.snapshot_sha256,
        "checkpoint state bytes",
    )?;
    let state: State = object(&ep.join("state.json"))?;
    let snapshot = read(&ep.join("snapshot.json"))?;
    let source = Source::read_spec(ep, runner, &env.source_case, env.job.spec(), 5.)?;
    require(
        cp.source == source.hash
            && state.epoch == cp.native_epoch
            && state.config.case == env.source_case
            && state.city_identity == string(&snapshot["identity"])?
            && state.mm_identity == string(&source.mm["identity"])?
            && state.manifest_static_identity == string(&source.m["static"]["identity"])?
            && state.run_city_identity == string(&source.m["calendar"]["city_identity"])?
            && state.run_spec == spec_without_mm(string(&source.day["run_spec"])?)
            && pop(&state)? as f64 == num(&source.m["calendar"]["config"][0])?,
        "complete slow-state binding",
    )?;
    require(
        pop(&state)?.checked_add(state.pending)
            == cp
                .initial_population
                .checked_add(cp.initial_pending)
                .and_then(|x| x.checked_add(cp.cumulative_requested))
            && state.requested_inmigrants
                == uadd(
                    cp.initial_requested_inmigrants,
                    cp.cumulative_requested,
                    "requested ledger",
                )?,
        "cumulative slow population ledger",
    )?;
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    require(
        cp.params == make_params(case, &env.job, &cp.reference)?,
        "checkpoint calibrated parameters",
    )?;
    resp(response::update_rate(cp.latent_rate, None, &cp.params))?;
    if env.job.kind == Kind::Witness {
        require(
            cp.previous_growth == 0 && cp.cumulative_requested == 0 && cp.native_epoch == 3,
            "fixed witness stocks",
        )?;
        if !env.job.adaptive_rate {
            require(cp.latent_rate == r0(case)?, "frozen witness rate")?;
        }
        require(
            cp.trips_sha256.as_deref() == Some(file_sha(&ep.join("day/trips.csv"))?.as_str()),
            "trip evidence identity",
        )?;
    } else {
        require(
            (500..=1500).contains(&cp.previous_growth) && cp.native_epoch == 3 + cp.update_index,
            "growth checkpoint epoch/request",
        )?;
    }
    require(
        cp.initial_population == 103000
            && cp.initial_pending == 0
            && cp.slow_time_s
                == uadd(
                    1814400,
                    u64::from(cp.update_index) * WEEK,
                    "declared slow time",
                )?,
        "initial population/time contract",
    )?;
    if cp.update_index > 0 {
        let rec = read(&ep.join("receipt.json"))?;
        let prior_dir = PathBuf::from(string(&rec["prior_checkpoint_dir"])?);
        require(
            file_sha(&prior_dir.join("checkpoint.json"))?
                == string(&rec["prior_checkpoint_sha256"])?,
            "prior checkpoint identity",
        )?;
        let prev: Checkpoint = object(&prior_dir.join("checkpoint.json"))?;
        require(
            prev.update_index + 1 == cp.update_index
                && prev.envelope_sha256 == cp.envelope_sha256
                && prev.job_id == cp.job_id
                && prev.params == cp.params
                && rec["prior"] == prev.source
                && rec["next"] == cp.source
                && rec["update_index"].as_u64() == Some(u64::from(cp.update_index)),
            "own-prior checkpoint chain",
        )?;
        require(
            file_sha(&prior_dir.join("day/access_0.json"))?
                == string(&prev.source["access_sha256"])?,
            "prior observation bytes",
        )?;
        let prior_access = read(&prior_dir.join("day/access_0.json"))?;
        let c = resp(response::purpose_cost(&prior_access, "service"))?;
        let w = resp(response::purpose_cost(&prior_access, "work"))?;
        let rate = if env.job.adaptive_rate {
            resp(response::update_rate(prev.latent_rate, c, &cp.params))?
        } else {
            prev.latent_rate
        };
        let requested = if env.job.kind == Kind::Witness {
            0
        } else {
            resp(response::update_growth(prev.previous_growth, w, &cp.params))?
        };
        let mut sm = prev.service_observation_mask;
        sm.push(env.job.adaptive_rate && c.is_some());
        let mut wm = prev.work_observation_mask;
        wm.push(env.job.kind != Kind::Witness && w.is_some());
        require(
            rate == cp.latent_rate
                && requested == cp.previous_growth
                && cp.cumulative_requested
                    == uadd(
                        prev.cumulative_requested,
                        requested,
                        "recomputed cumulative request",
                    )?
                && cp.service_observation_mask == sm
                && cp.work_observation_mask == wm
                && rec["response"]["service_cost_s"] == json!(c)
                && rec["response"]["work_cost_s"] == json!(w),
            "actual prior observation/response consumption",
        )?;
    }
    metrics(&source, &env.job)?;
    Ok(Loaded {
        ep: ep.to_owned(),
        cp,
        state,
        snapshot,
        source,
    })
}
fn write_checkpoint(ep: &Path, cp: &Checkpoint, state: &State, snapshot: &Value) -> R<()> {
    write(&ep.join("state.json"), &value(state)?)?;
    write(&ep.join("snapshot.json"), snapshot)?;
    require(
        file_sha(&ep.join("state.json"))? == cp.state_sha256
            && file_sha(&ep.join("snapshot.json"))? == cp.snapshot_sha256,
        "checkpoint publication hashes",
    )?;
    // This is the sole completion marker. All state/physics and receipts precede it.
    write(&ep.join("checkpoint.json"), &value(cp)?)
}
fn state_sha(state: &State) -> R<String> {
    digest(&value(state)?)
}
fn historical(
    root: &Path,
    checkpoint_root: &Path,
    job: &Job,
) -> R<(PathBuf, BTreeMap<String, String>)> {
    let lock = read(&root.join(LOCK_REL))?;
    let city = job
        .case_directory
        .strip_suffix("_v3")
        .ok_or("case suffix")?;
    let row = &lock["cases"][city];
    require(
        row["directory"] == job.case_directory,
        "historical source directory",
    )?;
    let dir = checkpoint_root.join(&job.case_directory).canonicalize()?;
    let mut files = BTreeMap::new();
    for (name, h) in row["files"].as_object().ok_or("checkpoint lock files")? {
        let p = dir.join(name);
        let h = string(h)?;
        require(file_sha(&p)? == h, "historical pinned file mismatch")?;
        files.insert(path(&p)?, h.to_owned());
    }
    require(files.len() == 15, "complete historical source lock")?;
    Ok((dir, files))
}
fn patch_roads(m: &mut Value, crossing: bool) -> R<Value> {
    for (p, h) in [
        (
            ROAD_BASE,
            "adf06da234307ab75f83733aea18f05643b7beda20b17213c9015b5df4ff854c",
        ),
        (
            ROAD_ZERO,
            "daf73a30e758772e8a4b51cd0a05bc96cb3bf906f88f8cab29d2ae7ebb2b72f7",
        ),
        (
            ROAD_ONE,
            "13198469d23bcbbbcd915200d9304d0e53fbe04b229203a0704733920660f6f3",
        ),
    ] {
        require(file_sha(Path::new(p))? == h, "road patch bytes")?;
    }
    let patch = Some((
        ROAD_BASE.to_owned(),
        if crossing { ROAD_ONE } else { ROAD_ZERO }.to_owned(),
    ));
    let report = apply_road_patch(m, &patch).map_err(|e| e.to_string())?;
    let links = records(&m["static"]["link_ids"])?;
    require(
        if crossing {
            links.len() == 1587 && links[1586] == CROSSING
        } else {
            links.len() == 1586 && !links.iter().any(|x| x == CROSSING)
        },
        "patched crossing geometry",
    )?;
    Ok(report)
}
fn baseline(
    root: &Path,
    matrix_p: &Path,
    cp_root: &Path,
    bins: &Path,
    job: Job,
    out: &Path,
) -> R<Value> {
    job.check()?;
    let root = root.canonicalize()?;
    let matrix_p = matrix_p.canonicalize()?;
    let cp_root = cp_root.canonicalize()?;
    check_authority(&root, &matrix_p)?;
    let runner = Runner::new(bins)?;
    let (historical_dir, initial_files) = historical(&root, &cp_root, &job)?;
    let (matrix, _) = Matrix::load(&matrix_p)?;
    let case = case_for(&matrix, case_id(&job.case_directory)?)?;
    let old_ep = historical_dir.join("epoch_3");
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
        "historical baseline stock/choice binding",
    )?;
    let source_head = Command::new("git")
        .args(["-C", path(&root)?.as_str(), "rev-parse", "HEAD"])
        .output()?;
    require(source_head.status.success(), "source HEAD")?;
    let env = Envelope {
        schema: "full_q04_envelope_v1".into(),
        contract_sha256: CONTRACT_SHA.into(),
        job: job.clone(),
        root: root.clone(),
        matrix: matrix_p.clone(),
        matrix_sha256: MATRIX_SHA.into(),
        checkpoint_root: cp_root,
        initial_files,
        source_case: case.id.clone(),
        baseline_manifest: historical_dir.join("baseline_manifest.json"),
        baseline_manifest_sha256: file_sha(&historical_dir.join("baseline_manifest.json"))?,
        executables: runner.hashes.clone(),
        controller_sha256: file_sha(&std::env::current_exe()?)?,
        source_head: String::from_utf8(source_head.stdout)?.trim().into(),
    };
    let out = canonical_new(out)?;
    write(&out.join("job.json"), &value(&env)?)?;
    let envelope_sha = file_sha(&out.join("job.json"))?;
    let ep = canonical_new(&epoch_dir(&out, 0))?;
    let result = (|| -> R<Value> {
        let (execution, initialization, latent) = if job.kind == Kind::Sensitivity {
            let from = job
                .baseline_epoch
                .clone()
                .unwrap_or(
                    out.parent()
                        .ok_or("job parent")?
                        .join("long_valley/epoch_0"),
                )
                .canonicalize()?;
            let origin_env: Envelope =
                object(&from.parent().ok_or("baseline parent")?.join("job.json"))?;
            validate_envelope(&origin_env, &runner)?;
            require(
                origin_env.job.kind == Kind::Long && origin_env.source_case == case.id,
                "sensitivity baseline must be common long-city n0",
            )?;
            let old = load_epoch(
                &from,
                &origin_env,
                &file_sha(&from.parent().unwrap().join("job.json"))?,
                &runner,
            )?;
            require(
                old.cp.update_index == 0 && old.cp.latent_rate == old_rate,
                "sensitivity initial state",
            )?;
            copy_science(&from, &ep, false)?;
            state = old.state;
            let reuse = json!({"schema":"full_q04_baseline_reuse_v1","actual_process":false,"origin":from,
                "origin_checkpoint_sha256":file_sha(&old.ep.join("checkpoint.json"))?,"source":old.source.hash,
                "execution":execution_ref(&old.ep)?,"scope":"identical completed pre-response source shared before sensitivity parameter application"});
            write(&ep.join("reuse.json"), &reuse)?;
            (
                reuse,
                json!({"kind":"shared_pre_response_baseline","source":old.source.hash}),
                old_rate,
            )
        } else {
            fs::create_dir(ep.join("balanced"))?;
            let mut m = old_m.clone();
            let mut mm = old_mm.clone();
            let initialization = if job.kind == Kind::Witness {
                let report =
                    transfer::transfer_q04(&old_m, &mut m, &case.day, old_rate, r0(case)?)?;
                let patch = patch_roads(&mut m, job.crossing)?;
                state.config.increment = 0;
                state.config.road_patch = Some((
                    ROAD_BASE.into(),
                    if job.crossing { ROAD_ONE } else { ROAD_ZERO }.into(),
                ));
                mm["full_q04_initialization"] = json!({"schema":"full_q04_witness_initial_v1","old":old_rec["next"],
                    "old_rate":old_rate,"new_rate":r0(case)?,"road_patch":patch,"transfer":report});
                reseal(&mut m, &mut mm)?;
                json!({"kind":"explicit_witness_rate_r0_and_counterfactual_road","old_rate":old_rate,"new_rate":r0(case)?,
                    "road_patch":patch,"transfer":report})
            } else {
                json!({"kind":"explicit_selected_law_baseline","old_rate_preserved":old_rate,
                "historical_law":state.run_spec,"historical_reference_cost_s":old_rec["reference_cost_s"]})
            };
            identity(&m, &mm)?;
            write(&ep.join("balanced/manifest.json"), &m)?;
            write(&ep.join("balanced/mm.json"), &mm)?;
            let execution = runner.day_spec(
                &ep.join("balanced/manifest.json"),
                &ep.join("balanced/mm.json"),
                &ep.join("day"),
                DAY,
                true,
                job.spec(),
            )?;
            (
                execution,
                initialization,
                if job.kind == Kind::Witness {
                    r0(case)?
                } else {
                    old_rate
                },
            )
        };
        let source = Source::read_spec(&ep, &runner, &case.id, job.spec(), 5.)?;
        source.bind_state(&mut state)?;
        let measured_service = resp(response::purpose_cost(&source.access, "service"))?
            .ok_or("missing baseline service cost")?;
        let measured_work = resp(response::purpose_cost(&source.access, "work"))?
            .ok_or("missing baseline work cost")?;
        let reference = if job.kind == Kind::Witness && (job.crossing || job.adaptive_rate) {
            let from = job
                .common_reference_epoch
                .clone()
                .unwrap_or(
                    out.parent()
                        .ok_or("job parent")?
                        .join("witness_h0a0/epoch_0"),
                )
                .canonicalize()?;
            let ref_env: Envelope =
                object(&from.parent().ok_or("reference parent")?.join("job.json"))?;
            validate_envelope(&ref_env, &runner)?;
            require(
                ref_env.job.kind == Kind::Witness
                    && !ref_env.job.crossing
                    && !ref_env.job.adaptive_rate,
                "common reference H0A0",
            )?;
            let baseline_cp = load_epoch(
                &from,
                &ref_env,
                &file_sha(&from.parent().unwrap().join("job.json"))?,
                &runner,
            )?;
            require(
                baseline_cp.cp.update_index == 0 && baseline_cp.cp.latent_rate == r0(case)?,
                "common reference n0/r0",
            )?;
            require(
                source.m["calendar"] == baseline_cp.source.m["calendar"],
                "witness identical initial demand/choices",
            )?;
            baseline_cp.cp.reference
        } else {
            Reference {
                dir: ep.clone(),
                source: source.hash.clone(),
                service_cost_s: measured_service,
                work_cost_s: measured_work,
            }
        };
        check_reference(&reference, &runner, case, job.kind == Kind::Witness)?;
        let params = make_params(case, &job, &reference)?;
        let central = resp(response::fit_params(
            r0(case)?,
            reference.service_cost_s,
            reference.work_cost_s,
            0.5,
        ))?;
        let calibration = resp(response::calibration_report(&central))?;
        require(
            calibration["pass"] == true,
            "central synthetic calibration failed",
        )?;
        let measured = metrics(&source, &job)?;
        let cp = Checkpoint {
            schema: "full_q04_checkpoint_v1".into(),
            contract_sha256: CONTRACT_SHA.into(),
            envelope_sha256: envelope_sha.clone(),
            job_id: job.id.clone(),
            update_index: 0,
            native_epoch: state.epoch,
            slow_time_s: state.time_s as u64,
            params: params.clone(),
            latent_rate: latent,
            previous_growth: if job.kind == Kind::Witness { 0 } else { 1000 },
            service_observation_mask: vec![],
            work_observation_mask: vec![],
            initial_population: pop(&state)?,
            initial_pending: state.pending,
            initial_requested_inmigrants: state.requested_inmigrants,
            cumulative_requested: 0,
            source: source.hash.clone(),
            state_sha256: state_sha(&state)?,
            snapshot_sha256: digest(&snapshot)?,
            reference,
            trips_sha256: if job.kind == Kind::Witness {
                Some(file_sha(&ep.join("day/trips.csv"))?)
            } else {
                None
            },
        };
        write(
            &ep.join("initialization.json"),
            &json!({"old_input":old_rec["next"],"old_state_sha256":file_sha(&old_ep.join("state.json"))?,
            "old_receipt_sha256":file_sha(&old_ep.join("receipt.json"))?,"transition":initialization,"new_source":source.hash,
            "params":params,"reference":cp.reference,"prior_latent_rate_preserved":job.kind!=Kind::Witness,
            "nominal_calibration":calibration,"parameter_perturbation":{"alpha":job.alpha,"theta_multiplier":job.theta_multiplier,"theta_growth_multiplier":job.theta_growth_multiplier}}),
        )?;
        let receipt = json!({"schema":"full_q04_epoch_v1","job_id":job.id,"update_index":0,"native_epoch":state.epoch,
            "initialization":true,"source":source.hash,"metrics":measured,"execution":execution,"params":params,"latent_rate":latent,"passed":true});
        write(&ep.join("receipt.json"), &receipt)?;
        write_checkpoint(&ep, &cp, &state, &snapshot)?;
        source.unchanged()?;
        println!(
            "{}",
            json!({"job":job.id,"update":0,"epoch_dir":ep,"metrics":measured})
        );
        Ok(receipt)
    })();
    if let Err(e) = &result {
        write(
            &ep.join("failure.json"),
            &json!({"schema":"full_q04_failure_v1","stage":"baseline","job":job.id,"error":e.to_string(),"passed":false}),
        )?;
    }
    result
}

fn fixed_choices(m: &Value) -> R<Value> {
    let mut targets = records(&m["calendar"]["targets"])?.clone();
    for row in &mut targets {
        let a = row.as_array_mut().ok_or("target row")?;
        require(a.len() == 7, "target width")?;
        a[3] = Value::Null;
    }
    Ok(
        json!({"labels":m["calendar"]["labels"],"modes":m["calendar"]["modes"],
        "profiles":m["calendar"]["profiles"],"destination_choice":m["calendar"]["destination_choice"],"targets_except_quota":targets}),
    )
}
fn balance(runner: &Runner, ep: &Path, fresh: &Value, mm: &Value, report: &Value) -> R<Value> {
    let prop = ep.join("proposal");
    fs::create_dir(&prop)?;
    write(&prop.join("manifest.json"), fresh)?;
    write(&prop.join("mm.json"), mm)?;
    let bal = ep.join("balanced");
    runner.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&prop.join("manifest.json"))?,
            path(&prop.join("mm.json"))?,
            path(&bal)?,
        ],
        &ep.join("balance"),
        None,
    )?;
    let bm = read(&bal.join("manifest.json"))?;
    let bmm = read(&bal.join("mm.json"))?;
    identity(&bm, &bmm)?;
    capacity_only(fresh, &bm)?;
    let cert = read(&bal.join("update.json"))?;
    let policy = &cert["policy"];
    let tol = num(&policy["absolute_tolerance_persons"])?;
    let t = num(&report["T_new"])?;
    require(
        policy["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
            && policy["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
            && cert["next_mm_identity"] == bmm["identity"]
            && policy == &bmm["work_capacity_choice"],
        "capacity provenance",
    )?;
    require(
        (num(&policy["minimum_moved_persons"])? - t).abs() <= tol
            && (num(&policy["measured_l1_persons"])? - 2. * t).abs() <= tol
            && transfer::excess(&bm)? <= tol
            && tol == 1e-10 * num(&report["work"])?,
        "capacity bound",
    )?;
    Ok(policy.clone())
}
fn next_epoch(
    env: &Envelope,
    envelope_sha: &str,
    runner: &Runner,
    old: Loaded,
    ep: &Path,
) -> R<Value> {
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    old.source.unchanged()?;
    let n = old
        .cp
        .update_index
        .checked_add(1)
        .ok_or("update index overflow")?;
    require(n <= env.job.updates, "advance beyond predeclared horizon")?;
    let ep = canonical_new(ep)?;
    let result = (|| -> R<Value> {
        let cost = resp(response::purpose_cost(&old.source.access, "service"))?;
        let work = resp(response::purpose_cost(&old.source.access, "work"))?;
        let nr = if env.job.adaptive_rate {
            resp(response::update_rate(
                old.cp.latent_rate,
                cost,
                &old.cp.params,
            ))?
        } else {
            old.cp.latent_rate
        };
        let requested = if env.job.kind == Kind::Witness {
            0
        } else {
            resp(response::update_growth(
                old.cp.previous_growth,
                work,
                &old.cp.params,
            ))?
        };
        let cumulative = uadd(
            old.cp.cumulative_requested,
            requested,
            "cumulative requests",
        )?;
        uadd(
            old.state.requested_inmigrants,
            requested,
            "native request accumulator",
        )?;
        let response_rec = json!({"schema":"full_q04_response_application_v1","prior_source":old.source.hash,"params":old.cp.params,
            "service_cost_s":cost,"work_cost_s":work,"service_observed":cost.is_some(),"work_observed":work.is_some(),
            "service_update_applied":env.job.adaptive_rate && cost.is_some(),
            "growth_update_applied":env.job.kind!=Kind::Witness && work.is_some(),
            "prior_rate":old.cp.latent_rate,"next_rate":nr,"prior_growth":old.cp.previous_growth,"requested_growth":requested,
            "continuous_requested_growth":if env.job.kind!=Kind::Witness {work.map(|w|resp(response::growth_continuous(w,&old.cp.params))).transpose()?}else{None}});
        write(&ep.join("response.json"), &response_rec)?;
        // Only the deterministic physical day may be reused. The slow response,
        // masks and provenance below are still evaluated at this new index.
        // Reconstruct before copying: equality of copied values alone is no proof.
        let exact_day_reuse = if env.job.kind == Kind::Witness
            && requested == 0 && nr.to_bits() == old.cp.latent_rate.to_bits() {
            let mut proposed = old.source.m.clone();
            transfer::transfer_q04(&old.source.m, &mut proposed, &case.day, old.cp.latent_rate, nr)?;
            proposed == old.source.m
        } else { false };
        let (mut state, snapshot, transfer_report, capacity, execution) = if exact_day_reuse {
            // R06 exact reuse: no population, choices, rate, law, grid or observer change.
            // The representative observation index is not a physical engine input.
            copy_science(&old.ep, &ep, true)?;
            let copied = Source::read_spec(&ep, runner, &case.id, env.job.spec(), 5.)?;
            let a = physical_key(
                &old.source,
                &old.state,
                &old.snapshot,
                &old.cp.params,
                old.cp.latent_rate,
                env.job.spec(),
                runner,
            )?;
            let b = physical_key(
                &copied,
                &old.state,
                &old.snapshot,
                &old.cp.params,
                nr,
                env.job.spec(),
                runner,
            )?;
            require(
                a == b
                    && copied.hash == old.source.hash
                    && nr == old.cp.latent_rate
                    && requested == 0,
                "fixed witness exact reuse key",
            )?;
            let reuse = json!({"schema":"full_q04_exact_day_reuse_v1","actual_process":false,"origin":old.ep,
                "origin_source":old.source.hash,"full_physical_key":a,"full_physical_key_sha256":digest(&a)?,
                "original_execution":execution_ref(&old.ep)?,"not_an_independent_verification_process":true,"reuse_reason":"same_rate_and_reconstructed_identical_manifest"});
            write(&ep.join("reuse.json"), &reuse)?;
            (
                old.state.clone(),
                old.snapshot.clone(),
                json!({"unchanged_rate":nr,"population":pop(&old.state)?,"physical_day_only_reuse":true}),
                json!({"unchanged_feasible_input":true}),
                reuse,
            )
        } else if env.job.kind == Kind::Witness {
            let mut m = old.source.m.clone();
            let mut mm = old.source.mm.clone();
            let tr =
                transfer::transfer_q04(&old.source.m, &mut m, &case.day, old.cp.latent_rate, nr)?;
            require(
                fixed_choices(&m)? == fixed_choices(&old.source.m)?,
                "witness changed fixed choices",
            )?;
            let excess = transfer::excess(&m)?;
            let tol = 1e-10 * num(&tr["work"])?;
            require(excess <= tol, "fixed witness work capacity")?;
            mm["full_q04_response"] = response_rec.clone();
            reseal(&mut m, &mut mm)?;
            identity(&m, &mm)?;
            fs::create_dir(ep.join("balanced"))?;
            write(&ep.join("balanced/manifest.json"), &m)?;
            write(&ep.join("balanced/mm.json"), &mm)?;
            let ex = runner.day_spec(
                &ep.join("balanced/manifest.json"),
                &ep.join("balanced/mm.json"),
                &ep.join("day"),
                DAY,
                true,
                env.job.spec(),
            )?;
            (
                old.state.clone(),
                old.snapshot.clone(),
                tr,
                json!({"fixed_choices_no_capacity_change":true,"excess_persons":excess,"tolerance_persons":tol}),
                ex,
            )
        } else {
            let joint = ep.join("joint");
            runner.launch(
                UPDATE,
                &[
                    "joint".into(),
                    path(&old.ep.join("balanced/manifest.json"))?,
                    path(&old.ep.join("balanced/mm.json"))?,
                    path(&old.ep.join("day/access_0.json"))?,
                    path(&old.ep.join("day/day.json"))?,
                    "7200".into(),
                    path(&joint)?,
                ],
                &ep.join("joint"),
                None,
            )?;
            let jm = read(&joint.join("manifest.json"))?;
            let jmm = read(&joint.join("mm.json"))?;
            identity(&jm, &jmm)?;
            let ju = read(&joint.join("update.json"))?;
            require(
                ju["prior_manifest_sha256"] == old.source.hash["manifest_sha256"]
                    && ju["prior_day_sha256"] == old.source.hash["day_sha256"]
                    && ju["policy"]["prior_access_sha256"] == old.source.hash["access_sha256"]
                    && ju["next_mm_identity"] == jmm["identity"],
                "own-prior joint choice",
            )?;
            let mut prior = old.state.clone();
            prior.config.increment = requested;
            let (mut next, snapshot, mut fresh, mut growth) = step(
                &matrix,
                case,
                &prior,
                old.snapshot.clone(),
                &old.source.access,
            )
            .map_err(|e| e.to_string())?;
            require(
                pop(&next)?
                    .checked_sub(pop(&old.state)?)
                    .and_then(|x| x.checked_add(next.pending))
                    == old.state.pending.checked_add(requested)
                    && next.requested_inmigrants
                        == uadd(old.state.requested_inmigrants, requested, "native requests")?,
                "actual Rule-B placed/pending/request closure",
            )?;
            growth["next_service"] = json!("arterial-high");
            growth["full_q04_calibrated_response"] = response_rec.clone();
            next.services.push("arterial-high".into());
            *next.chain.last_mut().ok_or("missing growth chain")? = growth.clone();
            let base = read(&env.baseline_manifest)?;
            let mut mm = prepare_lineage(
                &env.root,
                &matrix,
                case,
                &fresh,
                Service::parse("arterial-high").map_err(|e| e.to_string())?,
                false,
                Some((&json!({"chain":next.chain}), &base)),
            )
            .map_err(|e| e.to_string())?;
            same_supply(&old.source.mm, &mm)?;
            write(&ep.join("fresh_manifest.json"), &fresh)?;
            write(&ep.join("growth.json"), &growth)?;
            let tr = transfer::transfer_q04(&jm, &mut fresh, &case.day, old.cp.latent_rate, nr)?;
            mm["full_q04_response"] = json!({"response":response_rec,"prior":old.source.hash,
                "joint_manifest_sha256":file_sha(&joint.join("manifest.json"))?,"growth_sha256":file_sha(&ep.join("growth.json"))?,
                "transfer":tr});
            reseal(&mut fresh, &mut mm)?;
            let capacity = balance(runner, &ep, &fresh, &mm, &tr)?;
            let ex = runner.day_spec(
                &ep.join("balanced/manifest.json"),
                &ep.join("balanced/mm.json"),
                &ep.join("day"),
                DAY,
                true,
                env.job.spec(),
            )?;
            (next, snapshot, tr, capacity, ex)
        };
        let source = Source::read_spec(&ep, runner, &case.id, env.job.spec(), 5.)?;
        source.bind_state(&mut state)?;
        require(
            state
                .stocks
                .iter()
                .zip(&old.state.stocks)
                .all(|(a, b)| a.id == b.id && a.residents() >= b.residents())
                && state.stocks.len() == old.state.stocks.len(),
            "stock support/non-removal",
        )?;
        if env.job.kind == Kind::Witness {
            require(
                value(&state.stocks)? == value(&old.state.stocks)?
                    && pop(&state)? == 103000
                    && state.pending == 0,
                "fixed witness population",
            )?;
        }
        require(
            pop(&state)?.checked_add(state.pending)
                == old
                    .cp
                    .initial_population
                    .checked_add(old.cp.initial_pending)
                    .and_then(|x| x.checked_add(cumulative)),
            "finite cumulative housing balance",
        )?;
        let observed = metrics(&source, &env.job)?;
        let mut mask = old.cp.service_observation_mask.clone();
        mask.push(env.job.adaptive_rate && cost.is_some());
        let mut work_mask = old.cp.work_observation_mask.clone();
        work_mask.push(env.job.kind != Kind::Witness && work.is_some());
        let memory = resp(response::memory_budget(&mask, old.cp.params.alpha))?;
        let cp = Checkpoint {
            schema: "full_q04_checkpoint_v1".into(),
            contract_sha256: CONTRACT_SHA.into(),
            envelope_sha256: envelope_sha.into(),
            job_id: env.job.id.clone(),
            update_index: n,
            native_epoch: state.epoch,
            slow_time_s: uadd(old.cp.slow_time_s, WEEK, "slow time")?,
            params: old.cp.params.clone(),
            latent_rate: nr,
            previous_growth: requested,
            service_observation_mask: mask,
            work_observation_mask: work_mask,
            initial_population: old.cp.initial_population,
            initial_pending: old.cp.initial_pending,
            initial_requested_inmigrants: old.cp.initial_requested_inmigrants,
            cumulative_requested: cumulative,
            source: source.hash.clone(),
            state_sha256: state_sha(&state)?,
            snapshot_sha256: digest(&snapshot)?,
            reference: old.cp.reference.clone(),
            trips_sha256: if env.job.kind == Kind::Witness {
                Some(file_sha(&ep.join("day/trips.csv"))?)
            } else {
                None
            },
        };
        let receipt = json!({"schema":"full_q04_epoch_v1","job_id":env.job.id,"update_index":n,"native_epoch":state.epoch,
            "prior_checkpoint_dir":old.ep,"prior_checkpoint_sha256":file_sha(&old.ep.join("checkpoint.json"))?,
            "prior":old.source.hash,"next":source.hash,"response":response_rec,"transfer":transfer_report,"capacity":capacity,
            "metrics":observed,"population":pop(&state)?,"pending":state.pending,"cumulative_requested":cumulative,
            "observed_rate_memory":memory,"execution":execution,"passed":true});
        write(&ep.join("receipt.json"), &receipt)?;
        write_checkpoint(&ep, &cp, &state, &snapshot)?;
        old.source.unchanged()?;
        source.unchanged()?;
        println!(
            "{}",
            json!({"job":env.job.id,"update":n,"native_epoch":state.epoch,"population":pop(&state)?,"metrics":observed})
        );
        Ok(receipt)
    })();
    if let Err(e) = &result {
        write(
            &ep.join("failure.json"),
            &json!({"schema":"full_q04_failure_v1","job":env.job.id,"update_index":n,
            "prior_source":old.source.hash,"error":e.to_string(),"passed":false}),
        )?;
    }
    result
}
fn current_index(dir: &Path, env: &Envelope) -> R<u32> {
    let start = if dir.join("resume.json").is_file() {
        count(&read(&dir.join("resume.json"))?["start_update"])? as u32
    } else {
        0
    };
    let mut indices = BTreeSet::new();
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        let name = e.file_name();
        let name = name.to_str().ok_or("UTF8 epoch directory")?;
        if let Some(n) = name.strip_prefix("epoch_") {
            let n: u32 = n.parse()?;
            require(
                e.file_type()?.is_dir() && e.path().join("checkpoint.json").is_file(),
                "partial epoch retained; use explicit resume into a fresh directory",
            )?;
            require(
                n >= start && n <= env.job.updates && indices.insert(n),
                "unexpected/duplicate epoch",
            )?;
        }
    }
    let last = *indices.iter().next_back().ok_or("no completed baseline")?;
    require(
        indices.iter().copied().eq(start..=last),
        "missing checkpoint coverage",
    )?;
    Ok(last)
}
fn advance(dir: &Path, bins: &Path, target: u32) -> R<Value> {
    let dir = dir.canonicalize()?;
    let env: Envelope = object(&dir.join("job.json"))?;
    let runner = Runner::new(bins)?;
    validate_envelope(&env, &runner)?;
    let env_sha = file_sha(&dir.join("job.json"))?;
    let current = current_index(&dir, &env)?;
    require(
        target >= current && target <= env.job.updates,
        "target update range",
    )?;
    let loaded = load_epoch(&epoch_dir(&dir, current), &env, &env_sha, &runner)?;
    let (matrix, _) = Matrix::load(&env.matrix)?;
    let case = case_for(&matrix, &env.source_case)?;
    check_reference(
        &loaded.cp.reference,
        &runner,
        case,
        env.job.kind == Kind::Witness,
    )?;
    drop(loaded);
    for n in current + 1..=target {
        let prior = load_epoch(&epoch_dir(&dir, n - 1), &env, &env_sha, &runner)?;
        next_epoch(&env, &env_sha, &runner, prior, &epoch_dir(&dir, n))?;
        require(
            file_sha(&dir.join("job.json"))? == env_sha,
            "job configuration changed during execution",
        )?;
    }
    let final_state = load_epoch(&epoch_dir(&dir, target), &env, &env_sha, &runner)?;
    let memory = resp(response::memory_budget(
        &final_state.cp.service_observation_mask,
        final_state.cp.params.alpha,
    ))?;
    let complete = target == env.job.updates;
    let premise =
        env.job.kind != Kind::Long || (memory.n_eff == 26 && memory.initial_weight_upper < 1e-3);
    let first = if dir.join("resume.json").is_file() {
        count(&read(&dir.join("resume.json"))?["start_update"])? as u32
    } else {
        0
    };
    let mut rows = vec![];
    for n in first..=target {
        let ep = epoch_dir(&dir, n);
        rows.push(json!({"update_index":n,"checkpoint_sha256":file_sha(&ep.join("checkpoint.json"))?,
            "receipt_sha256":file_sha(&ep.join("receipt.json"))?,"receipt":read(&ep.join("receipt.json"))?}));
    }
    let report = json!({"schema":"full_q04_trajectory_v1","contract_sha256":CONTRACT_SHA,"scope":"campaign component; not full Q04 completion",
        "job":env.job,"envelope_sha256":env_sha,"start_update":first,"completed_updates":target,"target_updates":env.job.updates,
        "complete":complete,"observed_memory":memory,"effective_observation_premise":premise,
        "final_epoch_dir":final_state.ep,"final_source":final_state.source.hash,"epochs":rows,"passed":complete && premise});
    let file = if complete {
        dir.join("trajectory.json")
    } else {
        dir.join(format!("progress_{target}.json"))
    };
    if file.is_file() {
        require(read(&file)? == report, "existing progress disagrees")?;
    } else {
        write(&file, &report)?;
    }
    require(
        !complete || premise,
        "26 effective service observations not established",
    )?;
    Ok(report)
}
fn resume(source: &Path, bins: &Path, target: u32, out: &Path) -> R<Value> {
    let source = source.canonicalize()?;
    let old_dir = source.parent().ok_or("checkpoint parent")?;
    let env: Envelope = object(&old_dir.join("job.json"))?;
    let runner = Runner::new(bins)?;
    validate_envelope(&env, &runner)?;
    let old = load_epoch(
        &source,
        &env,
        &file_sha(&old_dir.join("job.json"))?,
        &runner,
    )?;
    require(
        target > old.cp.update_index && target <= env.job.updates,
        "resume target",
    )?;
    let out = canonical_new(out)?;
    copy_new(&old_dir.join("job.json"), &out.join("job.json"))?;
    write(
        &out.join("resume.json"),
        &json!({"schema":"full_q04_resume_v1","source_epoch":source,"source_checkpoint_sha256":file_sha(&source.join("checkpoint.json"))?,
        "start_update":old.cp.update_index,"original_envelope_sha256":file_sha(&old_dir.join("job.json"))?,
        "restored_fields":"latent/previous_growth/both anchors/Params/masks/stock/pending/factors/infrastructure/source","actual_fresh_controller_process":true}),
    )?;
    let ep = canonical_new(&epoch_dir(&out, old.cp.update_index))?;
    copy_science(&source, &ep, env.job.kind == Kind::Witness)?;
    for f in [
        "state.json",
        "snapshot.json",
        "receipt.json",
        "checkpoint.json",
    ] {
        copy_new(&source.join(f), &ep.join(f))?;
    }
    write(
        &ep.join("reuse.json"),
        &json!({"schema":"full_q04_slow_checkpoint_import_v1","actual_process":false,"origin":source,
        "original_execution":execution_ref(&source)?,"scope":"restore retained completed source, then execute new slow transition"}),
    )?;
    drop(old);
    advance(&out, bins, target)
}
fn planned_jobs() -> Vec<Job> {
    let make = |id: &str,
                kind: Kind,
                city: &str,
                updates: u32,
                alpha: f64,
                tm: f64,
                tg: f64,
                crossing: bool,
                adaptive_rate: bool| Job {
        schema: "full_q04_job_v1".into(),
        contract_sha256: CONTRACT_SHA.into(),
        id: id.into(),
        kind,
        case_directory: city.into(),
        updates,
        alpha,
        theta_multiplier: tm,
        theta_growth_multiplier: tg,
        crossing,
        adaptive_rate,
        baseline_epoch: None,
        common_reference_epoch: None,
    };
    let mut v = vec![
        make(
            "long_valley",
            Kind::Long,
            "valley_v3",
            26,
            0.5,
            1.,
            1.,
            false,
            true,
        ),
        make(
            "long_river",
            Kind::Long,
            "river_v3",
            26,
            0.5,
            1.,
            1.,
            false,
            true,
        ),
        make(
            "long_coastal",
            Kind::Long,
            "coastal_v3",
            26,
            0.5,
            1.,
            1.,
            false,
            true,
        ),
    ];
    for (i, (a, t, g)) in [
        (0.25, 1., 1.),
        (0.75, 1., 1.),
        (0.5, 0.5, 1.),
        (0.5, 2., 1.),
        (0.5, 1., 0.5),
        (0.5, 1., 2.),
    ]
    .into_iter()
    .enumerate()
    {
        v.push(make(
            &format!("sensitivity_{}", i + 1),
            Kind::Sensitivity,
            "valley_v3",
            3,
            a,
            t,
            g,
            false,
            true,
        ));
    }
    for h in [false, true] {
        for a in [false, true] {
            v.push(make(
                &format!("witness_h{}a{}", u8::from(h), u8::from(a)),
                Kind::Witness,
                "valley_v3",
                12,
                0.5,
                1.,
                1.,
                h,
                a,
            ));
        }
    }
    v
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Jobs {
    schema: String,
    contract_sha256: String,
    jobs: Vec<Job>,
}
fn plan(out: &Path) -> R<Value> {
    let jobs = planned_jobs();
    for j in &jobs {
        j.check()?;
    }
    let v = value(&Jobs {
        schema: "full_q04_jobs_v1".into(),
        contract_sha256: CONTRACT_SHA.into(),
        jobs,
    })?;
    write(out, &v)?;
    Ok(v)
}
fn jobs_read(p: &Path) -> R<Vec<Job>> {
    let v: Jobs = object(p)?;
    require(
        v.schema == "full_q04_jobs_v1" && v.contract_sha256 == CONTRACT_SHA,
        "suite schema/contract",
    )?;
    let expected = planned_jobs();
    require(v.jobs.len() == expected.len(), "suite coverage")?;
    let mut seen = BTreeSet::new();
    for job in &v.jobs {
        job.check()?;
        require(seen.insert(job.id.clone()), "duplicate suite job")?;
        let canonical = expected
            .iter()
            .find(|x| x.id == job.id)
            .ok_or("unexpected job ID")?;
        let mut normalized = job.clone();
        normalized.baseline_epoch = None;
        normalized.common_reference_epoch = None;
        require(
            normalized == *canonical,
            "suite cell differs from fixed contract",
        )?;
        require(
            job.baseline_epoch.is_none() && job.common_reference_epoch.is_none(),
            "suite source dependencies are resolved internally",
        )?;
    }
    Ok(expected)
}
/// Each worker owns at most one whole job at a time. Atomic Relaxed is enough
/// for unique index assignment: inputs are immutable, outputs stay worker-local,
/// and scoped joins publish them before deterministic index ordering.
fn two_workers<T, U, F>(jobs: &[T], run: F) -> R<Vec<(usize, U)>>
where
    T: Sync,
    U: Send,
    F: Fn(&T) -> U + Sync,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let mut rows = std::thread::scope(|scope| -> R<Vec<(usize, U)>> {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    let mut completed = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(index) else { break };
                        // A returned Err is a job result, not a worker stop.
                        completed.push((index, run(job)));
                    }
                    completed
                })
            })
            .collect();
        let mut all = Vec::with_capacity(jobs.len());
        for handle in handles {
            all.extend(
                handle
                    .join()
                    .map_err(|_| "native trajectory worker panic")?,
            );
        }
        Ok(all)
    })?;
    rows.sort_by_key(|(index, _)| *index);
    require(
        rows.len() == jobs.len()
            && rows
                .iter()
                .enumerate()
                .all(|(expected, (actual, _))| expected == *actual),
        "native queue job coverage",
    )?;
    Ok(rows)
}

fn suite(
    root: &Path,
    matrix: &Path,
    checkpoints: &Path,
    bins: &Path,
    jobs_file: &Path,
    out: &Path,
) -> R<Value> {
    let jobs = jobs_read(jobs_file)?;
    let out = canonical_new(out)?;
    copy_new(jobs_file, &out.join("jobs.json"))?;
    let mut results = BTreeMap::<String, Value>::new();
    let mut ready = BTreeSet::<String>::new();
    // Four common source baselines first. Neither sensitivity nor the three
    // remaining road arms can observe a partially constructed reference.
    for phase in [true, false] {
        let batch: Vec<_> = jobs
            .iter()
            .filter(|j| (j.kind == Kind::Long || j.id == "witness_h0a0") == phase)
            .collect();
        for chunk in batch.chunks(2) {
            let rows = std::thread::scope(|s| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|&j| {
                        let dst = out.join(&j.id);
                        let job = j.clone();
                        s.spawn(move || {
                            (
                                job.id.clone(),
                                baseline(root, matrix, checkpoints, bins, job, &dst)
                                    .map_err(|e| e.to_string()),
                            )
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join()).collect::<Vec<_>>()
            });
            for row in rows {
                let (id, r) = row.map_err(|_| "baseline worker panic")?;
                match r {
                    Ok(v) => {
                        ready.insert(id.clone());
                        results.insert(
                            id,
                            json!({"baseline":v,"passed":false,"stage":"baseline_complete"}),
                        );
                    }
                    Err(e) => {
                        results.insert(
                            id,
                            json!({"passed":false,"stage":"baseline_failed","error":e}),
                        );
                    }
                }
            }
        }
    }
    let mut active: Vec<_> = jobs.iter().filter(|j| ready.contains(&j.id)).collect();
    // Resolve the uncertain induced-demand witness before occupying both workers
    // with long trajectories; declarations and scientific within-job order stay fixed.
    active.sort_by_key(|j| (match j.kind { Kind::Witness=>0, Kind::Long=>1, Kind::Sensitivity=>2 },
        if j.kind==Kind::Witness && j.crossing && j.adaptive_rate {0}else{1}));
    let rows = two_workers(&active, |&j| {
        let dir = out.join(&j.id);
        (
            j.id.clone(),
            advance(&dir, bins, j.updates).map_err(|e| e.to_string()),
        )
    })?;
    for (_, (id, result)) in rows {
        results.insert(
            id,
            match result {
                Ok(v) => v,
                Err(e) => json!({"passed":false,"stage":"advance_failed","error":e}),
            },
        );
    }
    let passed = results.len() == 13 && results.values().all(|v| v["passed"] == true);
    let report = json!({"schema":"full_q04_campaign_component_v1","contract_sha256":CONTRACT_SHA,"jobs_sha256":file_sha(&out.join("jobs.json"))?,
        "native_scientific_orchestration":true,"max_concurrent_physical_children":2,"scope":"long/sensitivity/witness component, frontier and numerical acceptance separate",
        "jobs":results,"passed":passed});
    write(&out.join("campaign.json"), &report)?;
    require(
        passed,
        "full-Q04 campaign component incomplete; partial evidence retained",
    )?;
    Ok(report)
}
pub(super) fn run(a: &[String]) -> R<()> {
    let result=match a.first().map(String::as_str) {
        Some("plan") if a.len()==2=>plan(Path::new(&a[1]))?,
        Some("baseline") if a.len()==7=>baseline(Path::new(&a[1]),Path::new(&a[2]),Path::new(&a[3]),Path::new(&a[4]),
            object(Path::new(&a[5]))?,Path::new(&a[6]))?,
        Some("job") if a.len()==7=>{
            let job:Job=object(Path::new(&a[5]))?;let updates=job.updates;
            baseline(Path::new(&a[1]),Path::new(&a[2]),Path::new(&a[3]),Path::new(&a[4]),job,Path::new(&a[6]))?;
            advance(Path::new(&a[6]),Path::new(&a[4]),updates)?
        }
        Some("advance") if a.len()==4=>advance(Path::new(&a[1]),Path::new(&a[2]),a[3].parse()?)?,
        Some("resume") if a.len()==5=>resume(Path::new(&a[1]),Path::new(&a[2]),a[3].parse()?,Path::new(&a[4]))?,
        Some("suite") if a.len()==7=>suite(Path::new(&a[1]),Path::new(&a[2]),Path::new(&a[3]),Path::new(&a[4]),Path::new(&a[5]),Path::new(&a[6]))?,
        _=>return Err("full-q04 plan NEW_JOBS_JSON | baseline/job ROOT MATRIX CHECKPOINT_ROOT BIN_DIR JOB_JSON NEW_DIR | advance JOB_DIR BIN_DIR TARGET_UPDATES | resume CHECKPOINT_EPOCH_DIR BIN_DIR TARGET_UPDATES NEW_DIR | suite ROOT MATRIX CHECKPOINT_ROOT BIN_DIR JOBS_JSON NEW_DIR".into()),
    };
    println!("{result}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_suite_has_exact_parameter_coverage() {
        let jobs = planned_jobs();
        assert_eq!(jobs.len(), 13);
        for j in &jobs {
            j.check().unwrap();
        }
        assert_eq!(jobs.iter().filter(|j| j.kind == Kind::Long).count(), 3);
        assert_eq!(
            jobs.iter().filter(|j| j.kind == Kind::Sensitivity).count(),
            6
        );
        assert_eq!(jobs.iter().filter(|j| j.kind == Kind::Witness).count(), 4);
        let mut wrong = jobs[0].clone();
        wrong.updates = 12;
        assert!(wrong.check().is_err());
        let mut wrong = jobs[0].clone();
        wrong.theta_multiplier = 2.;
        assert!(wrong.check().is_err());
    }
    #[test]
    fn exact_count_does_not_accept_fractional_or_negative_values() {
        assert_eq!(count(&json!(3)).unwrap(), 3);
        assert_eq!(count(&json!(3.0)).unwrap(), 3);
        assert!(count(&json!(3.5)).is_err());
        assert!(count(&json!(-1)).is_err());
    }
    #[test]
    fn native_queue_keeps_two_workers_busy_and_records_failed_jobs() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc, Barrier, Mutex,
        };
        use std::time::Duration;

        let jobs: Vec<usize> = (0..13).collect();
        let visits: Vec<AtomicUsize> = jobs.iter().map(|_| AtomicUsize::new(0)).collect();
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let first_two = Barrier::new(2);
        let (signal, receive) = mpsc::channel();
        let receive = Mutex::new(receive);
        let results = two_workers(&jobs, |&job| {
            let concurrent = active.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(concurrent, Ordering::SeqCst);
            assert!(concurrent <= 2);
            if job < 2 {
                first_two.wait();
            }
            // Job0 remains live while the other worker must drain jobs1..12.
            // A chunks(2) scheduler would time out instead of reaching job12.
            if job == 0 {
                receive
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
            visits[job].fetch_add(1, Ordering::SeqCst);
            if job == 12 {
                signal.send(()).unwrap();
            }
            active.fetch_sub(1, Ordering::SeqCst);
            if job == 3 {
                Err("declared job failure")
            } else {
                Ok(job * 2)
            }
        })
        .unwrap();

        assert_eq!(peak.load(Ordering::SeqCst), 2);
        assert_eq!(active.load(Ordering::SeqCst), 0);
        assert!(visits.iter().all(|n| n.load(Ordering::SeqCst) == 1));
        assert_eq!(results.len(), jobs.len());
        for (expected, (actual, value)) in results.into_iter().enumerate() {
            assert_eq!(actual, expected);
            if actual == 3 {
                assert_eq!(value, Err("declared job failure"));
            } else {
                assert_eq!(value, Ok(actual * 2));
            }
        }
        let empty: Vec<(usize, ())> =
            two_workers::<usize, (), _>(&[], |_| panic!("empty queue ran a job")).unwrap();
        assert!(empty.is_empty());
    }
}

#[path = "full_q04_audit.rs"]
mod audit;
pub(super) fn audit_run(a:&[String])->R<()> { audit::run(a) }
pub(super) fn audit_value(campaign:&Path, bins:&Path, producer_sha:&str)->R<Value> { audit::audit_value(campaign,bins,producer_sha) }
pub(super) fn audit_capacity(
    proposal:&Value, proposal_mm:&Value, balanced:&Value, balanced_mm:&Value,
    certificate:&Value, recorded:&Value, transfer_report:&Value,
    proposal_sha:&str, sidecar_sha:&str,
)->R<Value> { audit::capacity_consumer(proposal,proposal_mm,balanced,balanced_mm,
    certificate,recorded,transfer_report,proposal_sha,sidecar_sha) }


#[cfg(test)] mod completion_horizon_tests {
 use super::*;
 #[test] fn future_egress_is_not_yet_completed_or_malformed() {
  assert!(completed_by_day(86400.).unwrap()); assert!(!completed_by_day(86400.000001).unwrap());
  assert!(!completed_by_day(f64::NAN).unwrap()); assert!(completed_by_day(-1.).is_err());
  assert!(completed_by_day(f64::INFINITY).is_err()); assert!(completed_by_day(f64::NEG_INFINITY).is_err());
 }
}
