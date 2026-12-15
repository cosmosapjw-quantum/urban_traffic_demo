//! Full-Q04 physical verification against the frozen R03 contract.
//! Exact effect predicates consume the saved 5 s trajectory at both physical grids.
//! A reused fixed-arm day never counts as an additional independent process.
use super::full_entry::{exact_refinement, waiting_objective, Dyadic};
use super::full_response;
use super::*;
#[path = "full_verify_alias.rs"]
mod alias;
use std::collections::{BTreeSet, HashSet};
use std::io::Read;

// Match the producer's Option<PathBuf>: explicit null selects the immutable
// same-campaign H0A0 n0. It does not mean an absent or unvalidated reference.
fn declared_reference(job: &Value, default: &Path) -> R<PathBuf> {
    match job.get("common_reference_epoch").ok_or("missing common-reference declaration")? {
        Value::Null => Ok(default.to_owned()),
        Value::String(p) if !p.is_empty() => Ok(PathBuf::from(p)),
        _ => Err("invalid common-reference declaration".into()),
    }
}


const CONTRACT_SHA: &str = "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556";
const CONTRACT_REL: &str = "artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json";
const GROWTH_SPEC: &str =
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
const ROAD_SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off";
const CROSSING: &str = "b:g9:20>g9:22|0";
const ARMS: [&str; 4] = [
    "witness_h0a0",
    "witness_h0a1",
    "witness_h1a0",
    "witness_h1a1",
];
const SAVED_INDICES: [u64; 4] = [0, 10, 11, 12];
const MEANS: [&str; 3] = [
    "outward_release_to_completion",
    "return_release_to_completion",
    "road_offer_to_exit",
];
type Inventory = BTreeMap<String, String>;

fn rows<'a>(v: &'a Value, label: &str) -> R<&'a Vec<Value>> {
    v.as_array().ok_or_else(|| label.to_owned().into())
}
fn integer(v: &Value) -> R<u64> {
    if let Some(n) = v.as_u64() {
        require(n <= 1u64 << 53, "count exceeds exact f64 integer domain")?;
        return Ok(n);
    }
    let x = num(v)?;
    require(
        x.fract() == 0. && x <= (1u64 << 53) as f64,
        "integer count required",
    )?;
    Ok(x as u64)
}
fn add_count(a: u64, b: u64) -> R<u64> {
    a.checked_add(b).ok_or("count sum overflow".into())
}
fn hash_syntax(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn object_hash(v: &Value) -> R<String> {
    Ok(sha(&serde_json::to_vec(v)?))
}
fn pin_file(p: &Path, inventory: &mut Inventory) -> R<String> {
    let p = p.canonicalize()?;
    let h = file_sha(&p)?;
    if let Some(old) = inventory.insert(path(&p)?, h.clone()) {
        require(old == h, "consumed file changed during verification")?;
    }
    Ok(h)
}
fn read_pinned(p: &Path, inventory: &mut Inventory) -> R<Value> {
    let before = pin_file(p, inventory)?;
    let v = read(p)?;
    require(
        pin_file(p, inventory)? == before,
        "file changed while reading",
    )?;
    Ok(v)
}
fn inventory_unchanged(inventory: &Inventory) -> R<()> {
    for (p, h) in inventory {
        require(
            file_sha(Path::new(p))? == *h,
            "verification consumed a stale file",
        )?;
    }
    Ok(())
}
fn pin_source(s: &Source, inventory: &mut Inventory) -> R<()> {
    for (p, key) in [
        ("balanced/manifest.json", "manifest_sha256"),
        ("balanced/mm.json", "mm_sha256"),
        ("day/day.json", "day_sha256"),
        ("day/access_0.json", "access_sha256"),
    ] {
        require(
            pin_file(&s.dir.join(p), inventory)? == string(&s.hash[key])?,
            "source file identity",
        )?;
    }
    Ok(())
}
fn science_equal(a: &Value, b: &Value, p: &str) -> R<usize> {
    let timing =
        matches!(
            p,
            "/wall_s"
                | "/peak_rss_bytes"
                | "/timing_s/original_registry_build"
                | "/timing_s/qim_integerize"
                | "/timing_s/simulation"
                | "/timing_s/final_check_encode"
        ) || (p.starts_with("/hourly/") && p.ends_with("/wall_s") && p.split('/').count() == 4);
    if timing {
        num(a)?;
        num(b)?;
        return Ok(0);
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            require(
                x.len() == y.len() && x.keys().eq(y.keys()),
                &format!("replay object coverage {p}"),
            )?;
            let mut n = 0;
            for (k, v) in x {
                n += science_equal(v, &y[k], &format!("{p}/{k}"))?;
            }
            Ok(n)
        }
        (Value::Array(x), Value::Array(y)) => {
            require(x.len() == y.len(), &format!("replay array coverage {p}"))?;
            let mut n = 0;
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                n += science_equal(u, v, &format!("{p}/{i}"))?;
            }
            Ok(n)
        }
        (Value::Number(x), Value::Number(y)) => {
            let same = if x.is_f64() && y.is_f64() {
                let (x, y) = (
                    x.as_f64().ok_or("finite replay number")?,
                    y.as_f64().ok_or("finite replay number")?,
                );
                x.is_finite() && y.is_finite() && x.to_bits() == y.to_bits()
            } else {
                x == y && x.is_f64() == y.is_f64()
            };
            require(same, &format!("replay numeric difference {p}"))?;
            Ok(1)
        }
        _ => {
            require(a == b, &format!("replay value difference {p}"))?;
            Ok(1)
        }
    }
}
/// Same recursive scientific projection used for exact repetitions.
/// Callers performing binary optimization parity must explicitly classify any
/// executable-identity substitution before calling; this helper substitutes none.
pub(super) fn scientific_equal(a: &Value, b: &Value) -> R<()> {
    science_equal(a, b, "").map(|_| ())
}
fn replay_exclusions() -> Value {
    json!([
        "/wall_s",
        "/peak_rss_bytes",
        "/timing_s/original_registry_build",
        "/timing_s/qim_integerize",
        "/timing_s/simulation",
        "/timing_s/final_check_encode",
        "/hourly/*/wall_s"
    ])
}
fn offered(day: &Value) -> R<u64> {
    let a = rows(&day["vehicles"]["offered"], "offered array")?;
    require(a.len() == 3, "exact vehicle class coverage")?;
    a.iter().try_fold(0, |n, x| add_count(n, integer(x)?))
}
fn physical_fates(s: &Source) -> R<()> {
    let f = &s.access["full"]["totals"];
    let requested = integer(&f["requested"])?;
    let completed = integer(&f["completed"])?;
    let unreachable = integer(&f["unreachable"])?;
    let unsupported = integer(&f["unsupported"])?;
    let unfinished = integer(&f["unfinished"])?;
    require(
        requested > 0
            && add_count(
                add_count(completed, unreachable)?,
                add_count(unsupported, unfinished)?,
            )? == requested
            && unsupported == 0
            && integer(&f["stranded"])? <= unfinished,
        "full person fate closure",
    )?;
    let offers = rows(&s.day["vehicles"]["offered"], "vehicle offers")?;
    let complete = rows(&s.day["vehicles"]["completed"], "vehicle completions")?;
    require(
        offers.len() == 3 && complete.len() == 3,
        "vehicle fate class coverage",
    )?;
    let mut done = 0;
    for (o, c) in offers.iter().zip(complete) {
        let (o, c) = (integer(o)?, integer(c)?);
        require(c <= o, "vehicle completion excess")?;
        done = add_count(done, c)?;
    }
    let retained = add_count(
        integer(&s.day["vehicles"]["on_road"])?,
        integer(&s.day["vehicles"]["pending_entry"])?,
    )?;
    require(
        add_count(done, retained)? == offered(&s.day)?,
        "vehicle fate closure",
    )?;
    let cargo = num(&s.day["cargo_kg"]["requested"])?;
    require(
        num(&s.day["cargo_kg"]["delivered"])? <= cargo + 1e-9 * cargo.max(1.),
        "cargo excess",
    )?;
    waiting_objective(&s.day)?;
    for row in rows(&s.day["road_ledger_by_class"], "road ledger")? {
        for v in rows(row, "road ledger row")? {
            num(v)?;
        }
    }
    let audit = rows(&s.day["offer_entry_audit"]["rows"], "offer audit")?;
    require(audit.len() == 3, "offer audit class coverage")?;
    for (row, mode) in audit.iter().zip(["car", "freight", "bus_leg"]) {
        require(
            row["mode"] == mode
                && integer(&row["entries_before_offer"])? == 0
                && integer(&row["releases_after_offer"])? == 0,
            "causal offer audit",
        )?;
    }
    Ok(())
}
fn exec_validate(v: &Value, r: &Runner) -> R<(u64, u64)> {
    require(
        v["bin"] == ENGINE
            && v["exit"].as_i64() == Some(0)
            && v["sha256"] == r.hashes[ENGINE]
            && num(&v["wall_s"])? <= 7200.
            && integer(&v["peak_rss_bytes"])? <= CAP,
        "physical child execution/resource identity",
    )?;
    let pid = integer(&v["child_pid"])?;
    let ns = v["started_unix_ns"]
        .as_u64()
        .ok_or("actual process start missing")?;
    require(pid > 0 && ns > 0, "actual process identity")?;
    Ok((pid, ns))
}
fn expected_observations(dir: &Path, spec: &str) -> R<Value> {
    Ok(if spec == ROAD_SPEC {
        json!([
            ["METROFLOW_QIM_TRIP_TABLE", path(&dir.join("trips.csv"))?],
            ["METROFLOW_QIM_TRIP_CELLS", "1586"]
        ])
    } else {
        json!([])
    })
}
fn full_invocation(v: &Value, ep: &Path, spec: &str) -> R<()> {
    let expected = json!([
        path(&ep.join("balanced/manifest.json"))?,
        "86400",
        path(&ep.join("day/day.json"))?,
        "0,28800,86400",
        format!("{spec};mm={}", path(&ep.join("balanced/mm.json"))?)
    ]);
    require(
        v["args"] == expected
            && v["observation_environment"] == expected_observations(&ep.join("day"), spec)?,
        "full process argv/observer binding",
    )
}
fn bind_full_execution(
    v: &Value,
    ep: &Path,
    source: &Source,
    r: &Runner,
    spec: &str,
    inventory: &mut Inventory,
) -> R<()> {
    exec_validate(v, r)?;
    full_invocation(v, ep, spec)?;
    for (p, key) in [
        ("balanced/manifest.json", "manifest_sha256"),
        ("balanced/mm.json", "mm_sha256"),
        ("day/day.json", "day_sha256"),
        ("day/access_0.json", "access_sha256"),
    ] {
        require(
            pin_file(&ep.join(p), inventory)? == string(&source.hash[key])?,
            "actual process output/input does not match consumed source",
        )?;
    }
    Ok(())
}
fn actual_execution(
    source: &Source,
    r: &Runner,
    spec: &str,
    inventory: &mut Inventory,
) -> R<Value> {
    let mut ep = source.dir.clone();
    let mut seen = BTreeSet::new();
    let mut chain = Vec::new();
    for _ in 0..64 {
        require(seen.insert(ep.canonicalize()?), "reuse origin cycle")?;
        let direct = ep.join("day/run.execution.json");
        let reuse_path = ep.join("reuse.json");
        if direct.is_file() {
            require(
                !reuse_path.exists(),
                "ambiguous direct and reused process evidence",
            )?;
            let v = read_pinned(&direct, inventory)?;
            bind_full_execution(&v, &ep, source, r, spec, inventory)?;
            return Ok(
                json!({"execution":v,"execution_path":direct,"execution_sha256":pin_file(&direct, inventory)?,"actual_source_epoch":ep,"reuse_chain":chain}),
            );
        }
        let reuse = read_pinned(&reuse_path, inventory)?;
        require(
            reuse["schema"] == "full_q04_exact_day_reuse_v1"
                && reuse["actual_process"] == false
                && reuse["not_an_independent_verification_process"] == true
                && reuse["origin_source"] == source.hash,
            "exact day reuse authority",
        )?;
        let origin = PathBuf::from(string(&reuse["origin"])?);
        let cp = read_pinned(&ep.join("checkpoint.json"), inventory)?;
        let prev = read_pinned(&origin.join("checkpoint.json"), inventory)?;
        let state = read_pinned(&ep.join("state.json"), inventory)?;
        let snapshot = read_pinned(&ep.join("snapshot.json"), inventory)?;
        require(
            cp["source"] == source.hash
                && prev["source"] == source.hash
                && cp["params"] == prev["params"]
                && cp["latent_rate"] == prev["latent_rate"]
                && cp["state_sha256"] == prev["state_sha256"]
                && cp["snapshot_sha256"] == prev["snapshot_sha256"]
                && pin_file(&ep.join("state.json"), inventory)? == string(&cp["state_sha256"])?
                && pin_file(&origin.join("state.json"), inventory)?
                    == string(&prev["state_sha256"])?
                && pin_file(&ep.join("snapshot.json"), inventory)?
                    == string(&cp["snapshot_sha256"])?
                && pin_file(&origin.join("snapshot.json"), inventory)?
                    == string(&prev["snapshot_sha256"])?,
            "reuse full state/config binding",
        )?;
        let native: _metroflow_rust::qim_luti::State = serde_json::from_value(state)?;
        let key = json!({"manifest_sha256":source.hash["manifest_sha256"],"mm_sha256":source.hash["mm_sha256"],
            "native_stock_state_sha256":sha(&serde_json::to_vec(&native)?),"snapshot_sha256":object_hash(&snapshot)?,
            "params":cp["params"],"latent_rate":cp["latent_rate"],"law":spec,"step_s":5,"horizon_s":86400,"threads":1,
            "engine_sha256":r.hashes[ENGINE],"observations":{"full_access":true,"choice":true,"destination":true,"state_digest_times_s":[0,28800,86400],"trip_table":spec==ROAD_SPEC,"trip_cells":if spec==ROAD_SPEC {json!([1586])}else{json!([])}}});
        require(
            reuse["full_physical_key"] == key
                && reuse["full_physical_key_sha256"] == object_hash(&key)?,
            "recomputed complete physical reuse key",
        )?;
        let reference = &reuse["original_execution"];
        let p = PathBuf::from(string(&reference["path"])?);
        let expected = if origin.join("day/run.execution.json").is_file() {
            origin.join("day/run.execution.json")
        } else {
            origin.join("reuse.json")
        };
        require(
            p.canonicalize()? == expected.canonicalize()?
                && pin_file(&p, inventory)? == string(&reference["sha256"])?,
            "reuse receipt path/hash",
        )?;
        let raw = read_pinned(&p, inventory)?;
        require(
            if p == origin.join("day/run.execution.json") {
                raw == reference["execution"]
            } else {
                raw == reference["reuse"]
            },
            "reuse receipt contents",
        )?;
        if spec == ROAD_SPEC {
            require(
                pin_file(&ep.join("day/trips.csv"), inventory)? == string(&cp["trips_sha256"])?
                    && pin_file(&origin.join("day/trips.csv"), inventory)?
                        == string(&cp["trips_sha256"])?,
                "reuse trip bytes",
            )?;
        }
        for (p, key) in [
            ("balanced/manifest.json", "manifest_sha256"),
            ("balanced/mm.json", "mm_sha256"),
            ("day/day.json", "day_sha256"),
            ("day/access_0.json", "access_sha256"),
        ] {
            require(
                pin_file(&ep.join(p), inventory)? == string(&source.hash[key])?,
                "reuse source bytes",
            )?;
        }
        chain.push(json!({"path":reuse_path,"sha256":pin_file(&reuse_path, inventory)?,"origin":origin,"full_physical_key_sha256":object_hash(&key)?}));
        ep = origin;
    }
    Err("reuse execution reference depth".into())
}
struct BoundEpoch {
    cp: Value,
    state: Value,
    snapshot: Value,
    envelope: Value,
    evidence: Value,
}
fn bind_epoch(
    source: &Source,
    index: u64,
    spec: &str,
    r: &Runner,
    inventory: &mut Inventory,
) -> R<BoundEpoch> {
    require(
        spec == GROWTH_SPEC || spec == ROAD_SPEC,
        "frozen physical law required",
    )?;
    pin_source(source, inventory)?;
    physical_fates(source)?;
    let job_path = source.dir.parent().ok_or("epoch parent")?.join("job.json");
    let env = read_pinned(&job_path, inventory)?;
    let cp_path = source.dir.join("checkpoint.json");
    let cp = read_pinned(&cp_path, inventory)?;
    let contract = Path::new(string(&env["root"])?).join(CONTRACT_REL);
    require(
        pin_file(&contract, inventory)? == CONTRACT_SHA,
        "frozen full-Q04 contract bytes",
    )?;
    let job = &env["job"];
    let witness = job["kind"] == "witness";
    require(
        env["schema"] == "full_q04_envelope_v1"
            && env["contract_sha256"] == CONTRACT_SHA
            && job["schema"] == "full_q04_job_v1"
            && job["contract_sha256"] == CONTRACT_SHA
            && (witness || job["kind"] == "long")
            && (spec == ROAD_SPEC) == witness
            && env["source_case"] == source.mm["case"]
            && env["executables"] == json!(r.hashes)
            && cp["schema"] == "full_q04_checkpoint_v1"
            && cp["contract_sha256"] == CONTRACT_SHA
            && cp["envelope_sha256"] == pin_file(&job_path, inventory)?
            && cp["job_id"] == job["id"]
            && integer(&cp["update_index"])? == index
            && cp["source"] == source.hash,
        "epoch/job/source contract binding",
    )?;
    require(
        integer(&job["updates"])? == if witness { 12 } else { 26 }
            && num(&job["alpha"])? == 0.5
            && num(&job["theta_multiplier"])? == 1.
            && num(&job["theta_growth_multiplier"])? == 1.
            && job["baseline_epoch"].is_null(),
        "nominal verification job parameters",
    )?;
    let city = string(&job["case_directory"])?;
    let expected_case = match city {
        "valley_v3" => "valley_weekday_s7",
        "river_v3" => "river_weekday_s17",
        "coastal_v3" => "coastal_weekend_s41",
        _ => return Err("unknown frozen city/case mapping".into()),
    };
    require(
        env["source_case"] == expected_case && source.mm["case"] == expected_case,
        "frozen city/case identity",
    )?;
    let nominal = full_response::fit_params(
        if city == "coastal_v3" { 0.4 } else { 0.15 },
        num(&cp["reference"]["service_cost_s"])?,
        num(&cp["reference"]["work_cost_s"])?,
        0.5,
    )?;
    require(
        cp["params"] == serde_json::to_value(&nominal)?,
        "nominal calibrated verification parameters",
    )?;
    require(
        ["valley_v3", "river_v3", "coastal_v3"].contains(&city)
            && (!witness || city == "valley_v3")
            && index <= integer(&job["updates"])?,
        "verification city/index domain",
    )?;
    if witness {
        let a = ARMS
            .iter()
            .position(|x| job["id"] == *x)
            .ok_or("declared witness arm")?;
        require(
            job["crossing"] == (a >= 2) && job["adaptive_rate"] == (a % 2 == 1),
            "witness arm assignment",
        )?;
    } else {
        require(
            job["id"] == format!("long_{}", city.trim_end_matches("_v3"))
                && job["adaptive_rate"] == true
                && job["crossing"] == false
                && job["common_reference_epoch"].is_null(),
            "declared long-city job",
        )?;
    }
    let state_path = source.dir.join("state.json");
    let snapshot_path = source.dir.join("snapshot.json");
    let state = read_pinned(&state_path, inventory)?;
    let snapshot = read_pinned(&snapshot_path, inventory)?;
    require(
        pin_file(&state_path, inventory)? == string(&cp["state_sha256"])?
            && pin_file(&snapshot_path, inventory)? == string(&cp["snapshot_sha256"])?,
        "complete checkpoint state bytes",
    )?;
    let native: _metroflow_rust::qim_luti::State = serde_json::from_value(state.clone())?;
    let population = native
        .stocks
        .iter()
        .try_fold(0u64, |n, s| add_count(n, s.residents()))?;
    require(
        native.epoch as u64 == integer(&cp["native_epoch"])?
            && native.epoch as u64 == if witness { 3 } else { 3 + index }
            && native.config.case == string(&env["source_case"])?
            && native.city_identity == string(&snapshot["identity"])?
            && native.mm_identity == string(&source.mm["identity"])?
            && native.manifest_static_identity == string(&source.m["static"]["identity"])?
            && native.run_city_identity == string(&source.m["calendar"]["city_identity"])?
            && native.run_spec == spec_without_mm(string(&source.day["run_spec"])?)
            && population as f64 == num(&source.m["calendar"]["config"][0])?,
        "native slow state/source identity",
    )?;
    require(
        integer(&cp["initial_population"])? == 103000
            && integer(&cp["initial_pending"])? == 0
            && integer(&cp["slow_time_s"])? == 1814400 + index * 604800
            && add_count(population, native.pending)?
                == add_count(103000, integer(&cp["cumulative_requested"])?)?
            && native.requested_inmigrants
                == add_count(
                    integer(&cp["initial_requested_inmigrants"])?,
                    integer(&cp["cumulative_requested"])?,
                )?,
        "slow population/time closure",
    )?;
    for key in ["service_observation_mask", "work_observation_mask"] {
        let mask = rows(&cp[key], "observation mask")?;
        require(
            mask.len() == index as usize && mask.iter().all(Value::is_boolean),
            "observation mask exact coverage",
        )?;
    }
    if witness {
        require(
            population == 103000
                && native.pending == 0
                && integer(&cp["previous_growth"])? == 0
                && integer(&cp["cumulative_requested"])? == 0
                && native.config.increment == 0
                && pin_file(&source.dir.join("day/trips.csv"), inventory)?
                    == string(&cp["trips_sha256"])?,
            "fixed witness stock/trip identity",
        )?;
    } else {
        require(
            (500..=1500).contains(&integer(&cp["previous_growth"])?),
            "growth request domain",
        )?;
    }
    let evidence = json!({"epoch_dir":source.dir,"checkpoint_sha256":pin_file(&cp_path, inventory)?,"envelope_sha256":cp["envelope_sha256"],"job_id":cp["job_id"],"update_index":index,"source":source.hash,"state_sha256":cp["state_sha256"],"snapshot_sha256":cp["snapshot_sha256"],"trips_sha256":cp["trips_sha256"]});
    Ok(BoundEpoch {
        cp,
        state,
        snapshot,
        envelope: env,
        evidence,
    })
}

fn snapshot_at(v: &Value, t: u64) -> R<Value> {
    let mut matches = rows(&v["state_digests"], "state digests")?
        .iter()
        .filter(|x| x["time_s"].as_f64() == Some(t as f64));
    let row = matches.next().ok_or("required state time absent")?;
    require(
        matches.next().is_none()
            && integer(&row["state_bytes"])? > 0
            && hash_syntax(string(&row["sha256"])?),
        "canonical state digest coverage/hash/size",
    )?;
    Ok(json!({"time_s":t,"state_bytes":row["state_bytes"],"sha256":row["sha256"]}))
}
fn digest_at(v: &Value, t: u64) -> R<String> {
    Ok(string(&snapshot_at(v, t)?["sha256"])?.to_owned())
}
fn report_shape(day: &Value, step: f64, end: u64, full: bool) -> R<()> {
    require(
        day["schema"] == "metroflow_qim_receipt_v1"
            && num(&day["time_s"])? == end as f64
            && num(&day["step_s"])? == step
            && integer(&day["steps"])? == (end as f64 / step) as u64
            && integer(&day["threads"])? == 1
            && day["python_runtime_dependency"] == "none"
            && num(&day["wall_s"])? <= 7200.
            && integer(&day["peak_rss_bytes"])? <= CAP,
        "physical report shape/resources",
    )?;
    let h = rows(&day["hourly"], "hourly report")?;
    require(
        h.len() == (end / 3600) as usize,
        "exact hourly horizon coverage",
    )?;
    for (n, row) in h.iter().enumerate() {
        require(integer(&row["hour"])? == n as u64, "hourly order")?;
        num(&row["sinks"])?;
    }
    for key in MEANS {
        let m = &day["car_travel_time_s"][key];
        let count = integer(&m["count"])?;
        let object = m.as_object().ok_or("travel time summary object")?;
        if count == 0 {
            require(
                object.len() == 1,
                "empty completion summary must contain only count",
            )?;
        } else {
            require(object.len() == 5, "complete travel time summary coverage")?;
            for field in ["mean", "p50", "p95", "max"] {
                num(&m[field])?;
            }
        }
    }
    let d = rows(&day["state_digests"], "state digest report")?;
    if full {
        require(
            end == 86400
                && d.len() == 2
                && integer(&d[0]["time_s"])? == 28800
                && integer(&d[1]["time_s"])? == 86400,
            "full day snapshot coverage/order",
        )?;
        snapshot_at(day, 28800)?;
    } else {
        require(
            d.len() == 1 && integer(&d[0]["time_s"])? == end,
            "refinement final snapshot coverage",
        )?;
    }
    snapshot_at(day, end)?;
    Ok(())
}
fn copy_input(old: &Source, out: &Path) -> R<()> {
    fs::create_dir(out)?;
    fs::create_dir(out.join("balanced"))?;
    for name in ["manifest.json", "mm.json"] {
        copy_new(
            &old.dir.join("balanced").join(name),
            &out.join("balanced").join(name),
        )?;
    }
    Ok(())
}
fn route_restart_equal(a: &Value, b: &Value) -> R<(usize, Value)> {
    let active = a["active"].as_bool().ok_or("route active flag")?;
    require(b["active"] == active, "restart route active domain changed")?;
    if active {
        return Ok((science_equal(a, b, "/route_choice")?, json!([])));
    }
    require(
        a["spec"] == "fixed (observation only)" && b["spec"] == "fixed (observation only)",
        "inactive observer domain",
    )?;
    let exclusions = [
        "/counters/cost_refreshes",
        "/counters/fifo_snapshot_violations",
        "/fifo_snapshot_violations",
        "/max_fifo_snapshot_excess_s",
    ];
    let mut x = a.clone();
    let mut y = b.clone();
    for path in exclusions {
        for v in [&mut x, &mut y] {
            num(v
                .pointer(path)
                .ok_or("inactive observer exclusion absent")?)?;
            let (parent, key) = path.rsplit_once('/').ok_or("observer path")?;
            v.pointer_mut(parent)
                .ok_or("observer parent")?
                .as_object_mut()
                .ok_or("observer object")?
                .remove(key)
                .ok_or("observer diagnostic")?;
        }
    }
    Ok((
        science_equal(&x, &y, "/route_choice")?,
        json!(exclusions.map(|s| format!("/route_choice{s}"))),
    ))
}
fn restart_science(original: &Value, resumed: &Value) -> R<Value> {
    const RETAINED: [&str; 22] = [
        "model_identity",
        "run_spec",
        "replica_scale",
        "road_law",
        "admission",
        "wave_speed_m_s",
        "time_s",
        "integerization",
        "persons",
        "vehicles",
        "cargo_kg",
        "freight",
        "product",
        "multimodal",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
        "causal_event_audit",
        "clock_event_audit",
        "manifest_sha256",
        "executable_sha256",
    ];
    let mut leaves = 0;
    for key in RETAINED {
        require(
            !original[key].is_null() && !resumed[key].is_null(),
            &format!("retained restart field {key}"),
        )?;
        leaves += science_equal(&original[key], &resumed[key], &format!("/{key}"))?;
    }
    let (route_leaves, inactive) =
        route_restart_equal(&original["route_choice"], &resumed["route_choice"])?;
    leaves += route_leaves;
    // Preview workspace counters measure allocation/copy work since process start.
    // They are not part of QIM encode(); the retained physical clock audit above is.
    require(
        original["preview_workspace"].is_object() && resumed["preview_workspace"].is_object(),
        "preview workspace resource diagnostics",
    )?;
    for key in resumed.as_object().ok_or("resume report object")?.keys() {
        require(
            RETAINED.contains(&key.as_str())
                || [
                    "route_choice",
                    "preview_workspace",
                    "schema",
                    "mode",
                    "peak_rss_bytes",
                    "wall_s",
                    "timing_s",
                    "resumed_from_s",
                    "resumed_state_sha256",
                    "state_digests",
                ]
                .contains(&key.as_str()),
            "unclassified field in resumed science report",
        )?;
    }
    Ok(
        json!({"science_leaves":leaves,"retained_fields":RETAINED,"active_routing_fields_excluded":[],
        "inactive_routing_observer_exclusions":inactive,"process_resource_diagnostic_exclusions":["/preview_workspace"],
        "restart_output_scope":"all retained q.report scientific fields and canonical full-state bytes; standalone access/choice exports and pre-restart reporting history are not emitted by --resume"}),
    )
}
fn restart(
    r: &Runner,
    old: &Source,
    spec: &str,
    out: &Path,
    ids: &mut BTreeSet<(u64, u64)>,
    execute: bool,
) -> R<Value> {
    if execute {
        fs::create_dir(out)?;
    }
    let mp = old.dir.join("balanced/manifest.json");
    let mm = old.dir.join("balanced/mm.json");
    let law = format!("{spec};mm={}", path(&mm)?);
    let chk = out.join("state.qim");
    let save = out.join("save.json");
    let resume = out.join("resume.json");
    let save_args = vec![
        "--save".into(),
        path(&mp)?,
        "28800".into(),
        law.clone(),
        path(&chk)?,
        path(&save)?,
    ];
    let es = if execute {
        r.launch(ENGINE, &save_args, &out.join("save"), None)?
    } else {
        read(&out.join("save.execution.json"))?
    };
    require(
        es["args"] == json!(save_args) && es["observation_environment"] == json!([]),
        "save invocation binding",
    )?;
    require(
        ids.insert(exec_validate(&es, r)?),
        "save is not a fresh process",
    )?;
    let s = read(&save)?;
    let hash = file_sha(&chk)?;
    let expected = snapshot_at(&old.day, 28800)?;
    require(
        s["mode"] == "--save"
            && s["sha256"] == hash
            && integer(&s["state_bytes"])? == fs::metadata(&chk)?.len()
            && s["state_bytes"] == expected["state_bytes"]
            && expected["sha256"] == hash
            && num(&s["time_s"])? == 28800.,
        "full-day checkpoint bytes/size/time",
    )?;
    let resume_args = vec![
        "--resume".into(),
        path(&mp)?,
        path(&chk)?,
        "86400".into(),
        law,
        path(&resume)?,
    ];
    let er = if execute {
        r.launch(ENGINE, &resume_args, &out.join("resume"), None)?
    } else {
        read(&out.join("resume.execution.json"))?
    };
    require(
        er["args"] == json!(resume_args) && er["observation_environment"] == json!([]),
        "resume invocation binding",
    )?;
    require(
        ids.insert(exec_validate(&er, r)?),
        "resume is not a fresh process",
    )?;
    let d = read(&resume)?;
    for v in [&s, &d] {
        require(
            v["schema"] == "metroflow_qim_restart_receipt_v1"
                && v["manifest_sha256"] == old.hash["manifest_sha256"]
                && v["executable_sha256"] == r.hashes[ENGINE]
                && v["run_spec"] == old.day["run_spec"]
                && v["model_identity"] == old.day["model_identity"]
                && num(&v["wall_s"])? <= 7200.
                && integer(&v["peak_rss_bytes"])? <= CAP,
            "restart typed binding/resources",
        )?;
    }
    require(
        d["mode"] == "--resume"
            && d["resumed_state_sha256"] == hash
            && num(&d["resumed_from_s"])? == 28800.
            && num(&d["time_s"])? == 86400.
            && rows(&d["state_digests"], "resumed final digest")?.len() == 1
            && snapshot_at(&d, 86400)? == snapshot_at(&old.day, 86400)?
            && file_sha(&chk)? == hash,
        "fresh-process final checkpoint equality",
    )?;
    let science = restart_science(&old.day, &d)?;
    old.unchanged()?;
    Ok(
        json!({"passed":true,"checkpoint_s":28800,"checkpoint_sha256":hash,"final_state_sha256":digest_at(&d,86400)?,
        "science":science,"save_execution":es,"resume_execution":er,"save_sha256":file_sha(&save)?,"resume_sha256":file_sha(&resume)?}),
    )
}
fn grid_inputs(old: &Source, dt: f64) -> R<(Value, Value)> {
    require([10., 5., 2.5].contains(&dt), "frozen physical grids")?;
    let mut m = old.m.clone();
    let mut mm = old.mm.clone();
    m["static"]["step_s"] = json!(dt);
    mm["manifest_static_identity"] = json!(seal(&mut m["static"], "identity")?);
    seal(&mut mm, "identity")?;
    identity(&m, &mm)?;
    if dt == 5. {
        require(
            m == old.m && mm == old.mm,
            "same-input dt5 denominator binding",
        )?;
    }
    Ok((m, mm))
}
fn grid(
    r: &Runner,
    old: &Source,
    spec: &str,
    dt: f64,
    end: u64,
    out: &Path,
    execute: bool,
) -> R<(Value, Value)> {
    if execute {
        fs::create_dir(out)?;
    }
    let (m, mm) = grid_inputs(old, dt)?;
    let mp = out.join("manifest.json");
    let xp = out.join("mm.json");
    if execute {
        write(&mp, &m)?;
        write(&xp, &mm)?;
    }
    require(
        read(&mp)? == m && read(&xp)? == mm,
        "refinement saved-input mutation",
    )?;
    let mh = file_sha(&mp)?;
    let xh = file_sha(&xp)?;
    let exec = if execute {
        r.day_spec(&mp, &xp, &out.join("run"), end, false, spec)?
    } else {
        read(&out.join("run/run.execution.json"))?
    };
    exec_validate(&exec, r)?;
    require(
        exec["args"]
            == json!([
                path(&mp)?,
                end.to_string(),
                path(&out.join("run/day.json"))?,
                "",
                format!("{spec};mm={}", path(&xp)?)
            ])
            && exec["observation_environment"] == expected_observations(&out.join("run"), spec)?,
        "refinement invocation binding",
    )?;
    let d = read(&out.join("run/day.json"))?;
    let binding = _metroflow_rust::qim_spec_binding(&m, &format!("{spec};mm={}", path(&xp)?))
        .map_err(|e| e.to_string())?;
    require(
        d["manifest_sha256"] == mh
            && d["executable_sha256"] == r.hashes[ENGINE]
            && d["multimodal"]["input_identity"] == mm["identity"]
            && d["run_spec"] == binding["run_spec"]
            && d["model_identity"] == binding["model_identity"]
            && file_sha(&mp)? == mh
            && file_sha(&xp)? == xh,
        "refinement physical provenance",
    )?;
    report_shape(&d, dt, end, false)?;
    Ok((
        d,
        json!({"execution":exec,"manifest_sha256":mh,"mm_sha256":xh,"day_sha256":file_sha(&out.join("run/day.json"))?,"source":old.hash,"step_s":dt,"horizon_s":end}),
    ))
}
fn physical_result(
    bins: &Path,
    case: &str,
    epoch: &Path,
    out: &Path,
    spec: &str,
    execute: bool,
) -> R<Value> {
    require(
        spec == GROWTH_SPEC || spec == ROAD_SPEC,
        "frozen physical law required",
    )?;
    let r = Runner::new(bins)?;
    let epoch = epoch.canonicalize()?;
    let out = out.canonicalize()?;
    let old = Source::read_spec(&epoch, &r, case, spec, 5.)?;
    report_shape(&old.day, 5., 86400, true)?;
    let mut inventory = Inventory::new();
    let final_index = if spec == ROAD_SPEC { 12 } else { 26 };
    let bound = bind_epoch(&old, final_index, spec, &r, &mut inventory)?;
    let original = actual_execution(&old, &r, spec, &mut inventory)?;
    let mut ids = BTreeSet::new();
    ids.insert(exec_validate(&original["execution"], &r)?);
    let mut reps =
        vec![json!({"kind":"original_actual_process","binding":original,"source":old.hash})];
    for n in 1..=2 {
        let ep = out.join(format!("repeat_{n}"));
        if execute {
            copy_input(&old, &ep)?;
        }
        let ex = if execute {
            r.day_spec(
                &ep.join("balanced/manifest.json"),
                &ep.join("balanced/mm.json"),
                &ep.join("day"),
                86400,
                true,
                spec,
            )?
        } else {
            read(&ep.join("day/run.execution.json"))?
        };
        require(
            ids.insert(exec_validate(&ex, &r)?),
            "repeat is not an independent process",
        )?;
        let q = Source::read_spec(&ep, &r, case, spec, 5.)?;
        physical_fates(&q)?;
        report_shape(&q.day, 5., 86400, true)?;
        bind_full_execution(&ex, &ep, &q, &r, spec, &mut inventory)?;
        require(
            old.hash["manifest_sha256"] == q.hash["manifest_sha256"]
                && old.hash["mm_sha256"] == q.hash["mm_sha256"],
            "full repeat exact input bytes",
        )?;
        let leaves = science_equal(&old.day, &q.day, "")?;
        let access_leaves = science_equal(&old.access, &q.access, "/access")?;
        require(
            old.hash["access_sha256"] == q.hash["access_sha256"],
            "full access byte replay",
        )?;
        let trips = if spec == ROAD_SPEC {
            let expected = bound.envelope["job"]["crossing"]
                .as_bool()
                .ok_or("witness crossing flag")?;
            crossing_uses(&q, expected)?;
            let old_hash = pin_file(&old.dir.join("day/trips.csv"), &mut inventory)?;
            require(
                pin_file(&ep.join("day/trips.csv"), &mut inventory)? == old_hash,
                "full actual trip-table byte replay",
            )?;
            json!(old_hash)
        } else {
            Value::Null
        };
        reps.push(json!({"kind":"new_independent_process","execution":ex,"source":q.hash,"science_leaves":leaves,"access_leaves":access_leaves,"trips_sha256":trips}));
        q.unchanged()?;
    }
    require(
        ids.len() == 3,
        "three actual independent processes required",
    )?;
    let horizon = match string(&bound.envelope["job"]["case_directory"])? {
        "coastal_v3" => 43200,
        "valley_v3" | "river_v3" => 28800,
        _ => return Err("unknown refinement city".into()),
    };
    let mut days = Vec::new();
    let mut executions = Vec::new();
    for dt in [10., 5., 2.5] {
        let (d, e) = grid(
            &r,
            &old,
            spec,
            dt,
            horizon,
            &out.join(format!("dt{dt}")),
            execute,
        )?;
        require(
            ids.insert(exec_validate(&e["execution"], &r)?),
            "refinement reused an actual process",
        )?;
        days.push(d);
        executions.push(e);
    }
    let prefix = if horizon == 28800 {
        let passed = snapshot_at(&days[1], 28800)? == snapshot_at(&old.day, 28800)?;
        require(
            passed,
            "dt5 horizon differs from original full-day checkpoint",
        )?;
        json!({"compared":true,"passed":passed,"checkpoint_s":28800})
    } else {
        json!({"compared":false,"reason":"original full-day report has no43200s state snapshot"})
    };
    let demand = offered(&old.day)?;
    let pairs = vec![
        exact_refinement(&days[0], &days[1], demand, (horizon / 3600) as usize)?,
        exact_refinement(&days[1], &days[2], demand, (horizon / 3600) as usize)?,
    ];
    let refinement_pass = pairs.iter().all(|x| x["passed"] == true);
    let refinement = json!({"passed":refinement_pass,"pairs":pairs,"execution":executions,"horizon_s":horizon,"denominator_full_dt5":demand,"denominator_source":old.hash,"dt5_full_prefix":prefix});
    if execute {
        write(&out.join("refinement.json"), &refinement)?;
    } else {
        require(
            read(&out.join("refinement.json"))? == refinement,
            "refinement receipt differs from recomputed raw predicates",
        )?;
    }
    require(refinement_pass, "original QIM refinement failed")?;
    let rest = restart(&r, &old, spec, &out.join("restart"), &mut ids, execute)?;
    old.unchanged()?;
    inventory_unchanged(&inventory)?;
    Ok(
        json!({"schema":"metroflow-full-q04-physical-verification-v1","contract_sha256":CONTRACT_SHA,"passed":true,"case":case,
        "epoch_binding":bound.evidence,"source":old.hash,"run_spec":old.day["run_spec"],"binaries":r.hashes,"full_day_s":86400,"repeat_step_s":5,
        "three_independent_processes":reps,"replay_exclusions":replay_exclusions(),"refinement":read(&out.join("refinement.json"))?,"restart":rest,
        "consumed_files":inventory,"scope":"physical obligations for this contract-bound final city/arm input; not a standalone full-Q04 completion verdict"}),
    )
}

fn service_requests(access: &Value) -> R<u64> {
    // This also rejects duplicate OD identities and malformed or out-of-domain rows.
    full_response::purpose_cost(access, "service")?;
    rows(&access["full"]["choice_by_purpose_od"], "purpose OD")?
        .iter()
        .filter(|row| row[2] == "\"service\"")
        .try_fold(0, |n, row| add_count(n, integer(&row[3])?))
}
fn effect_values(days: &[Vec<Source>]) -> R<Value> {
    require(
        days.len() == 4 && days.iter().all(|x| x.len() == 4),
        "witness exact4arms x initial+3late inputs",
    )?;
    // Matrix order is bound by witness_inputs(), not inferred from favorable results.
    let initial = waiting_objective(&days[0][0].day)?.sub(&waiting_objective(&days[2][0].day)?);
    let mut late = Dyadic::zero();
    let mut induced_service = 0i128;
    let mut induced_vehicles = 0i128;
    let mut per_epoch = Vec::new();
    for e in 1..4 {
        let relief = waiting_objective(&days[1][e].day)?.sub(&waiting_objective(&days[3][e].day)?);
        late = late.add(&relief);
        let d: Vec<i128> = days
            .iter()
            .map(|a| service_requests(&a[e].access).map(i128::from))
            .collect::<R<_>>()?;
        let v: Vec<i128> = days
            .iter()
            .map(|a| offered(&a[e].day).map(i128::from))
            .collect::<R<_>>()?;
        let di = (d[3] - d[2]) - (d[1] - d[0]);
        let vi = (v[3] - v[2]) - (v[1] - v[0]);
        induced_service += di;
        induced_vehicles += vi;
        per_epoch.push(json!({"update_index":SAVED_INDICES[e],"wait_relief_exact":relief.to_json(),"service_requests":d,"road_vehicle_offers":v,"service_interaction":di,"road_offer_interaction":vi}));
    }
    let g = json!({"initial_wait_relief_positive":initial.is_positive(),"actual_service_interaction_positive":induced_service>0,
        "actual_road_offer_interaction_positive":induced_vehicles>0,"late_relief_positive":late.is_positive(),"late_relief_less_than_initial":late<initial.mul_u32(3)});
    let passed = g
        .as_object()
        .ok_or("effect gates")?
        .values()
        .all(|x| x == true);
    Ok(
        json!({"passed":passed,"gates":g,"initial_wait_relief_exact":initial.to_json(),"late_wait_relief_sum_exact":late.to_json(),
        "late_window":[10,11,12],"late_service_interaction_sum":induced_service,"late_road_offer_interaction_sum":induced_vehicles,
        "per_late_epoch":per_epoch,"mean_divisor":3,"comparison":"exact dyadic sums; no rounded scalar used for sign decisions"}),
    )
}
fn crossing_csv<Rd: Read>(reader: Rd, expected: bool, created: u64, cars: u64) -> R<u64> {
    let mut csv = csv::Reader::from_reader(reader);
    let h = csv.headers()?.clone();
    let mut names = HashSet::new();
    require(
        h.iter().all(|x| names.insert(x.to_owned())),
        "duplicate trip CSV column",
    )?;
    let idx = |name: &str| -> R<usize> {
        h.iter()
            .position(|x| x == name)
            .ok_or_else(|| format!("trip column {name}").into())
    };
    let (id, mode, complete, mask, enroute, exit) = (
        idx("id")?,
        idx("mode")?,
        idx("complete")?,
        idx("final_mask")?,
        idx("enroute_switches")?,
        idx("exit")?,
    );
    let mut seen = HashSet::new();
    let mut car_rows = 0u64;
    let mut used = 0u64;
    for row in csv.records() {
        let row = row?;
        let k = row.get(id).ok_or("trip id")?.parse::<u64>()?;
        require(
            k < created && seen.insert(k),
            "duplicate or out-of-range trip ID",
        )?;
        let m = row.get(mode).ok_or("trip mode")?.parse::<u64>()?;
        let t = row.get(complete).ok_or("trip complete")?.parse::<f64>()?;
        let bits = row.get(mask).ok_or("trip mask")?.parse::<u64>()?;
        let switches = row.get(enroute).ok_or("enroute switches")?.parse::<u64>()?;
        let exited = row.get(exit).ok_or("trip exit")?.parse::<f64>()?;
        require(
            m <= 2 && switches == 0 && bits <= 1 && (expected || bits == 0),
            "departure-only trip mode/path evidence",
        )?;
        require(
            t.is_nan() || (t.is_finite() && t >= 0.),
            "invalid completion time",
        )?;
        require(
            exited.is_nan() || (exited.is_finite() && (0. ..=86400.).contains(&exited)),
            "invalid actual road exit time",
        )?;
        if t.is_finite() {
            require(
                exited.is_finite() && exited <= t,
                "completion before actual road exit",
            )?;
        }
        if m == 0 {
            car_rows = add_count(car_rows, 1)?;
            // complete is scheduled at road exit + egress. A finite value after the
            // horizon is valid, but is not a completed crossing use at this horizon.
            if t.is_finite() && t <= 86400. && bits == 1 {
                require((0. ..=86400.).contains(&t), "completed crossing time")?;
                used = add_count(used, 1)?;
            }
        }
    }
    require(
        seen.len() as u64 == created && car_rows == cars,
        "trip table exact created-vehicle coverage",
    )?;
    Ok(used)
}
fn crossing_uses(source: &Source, expected: bool) -> R<u64> {
    let links = rows(&source.m["static"]["link_ids"], "road link IDs")?;
    let positions: Vec<_> = links
        .iter()
        .enumerate()
        .filter(|(_, x)| *x == CROSSING)
        .map(|(i, _)| i)
        .collect();
    require(
        if expected {
            positions == vec![1586]
        } else {
            positions.is_empty()
        },
        "crossing stable ID/index",
    )?;
    require(
        source.day["route_choice"]["active"] == true,
        "crossing witness requires active routing",
    )?;
    crossing_csv(
        File::open(source.dir.join("day/trips.csv"))?,
        expected,
        integer(&source.day["vehicles"]["trips_created"])?,
        integer(&source.day["route_choice"]["car_trips"])?,
    )
}
fn clone_source(s: &Source) -> Source {
    Source {
        dir: s.dir.clone(),
        m: s.m.clone(),
        mm: s.mm.clone(),
        day: s.day.clone(),
        access: s.access.clone(),
        hash: s.hash.clone(),
    }
}
fn strip_fields(v: &Value, keys: &[&str]) -> R<Value> {
    let mut out = v.clone();
    let object = out.as_object_mut().ok_or("projection object")?;
    for key in keys {
        object.remove(*key).ok_or("required projection key")?;
    }
    Ok(out)
}
fn fixed_choices(m: &Value) -> R<Value> {
    let mut targets = rows(&m["calendar"]["targets"], "targets")?.clone();
    for row in &mut targets {
        let row = row.as_array_mut().ok_or("target row")?;
        require(row.len() == 7, "target width")?;
        row[3] = Value::Null;
    }
    Ok(
        json!({"labels":m["calendar"]["labels"],"modes":m["calendar"]["modes"],"profiles":m["calendar"]["profiles"],
        "destination_choice":m["calendar"]["destination_choice"],"targets_except_quota":targets}),
    )
}
fn witness_step(
    previous: &Source,
    prev: &BoundEpoch,
    source: &Source,
    current: &BoundEpoch,
    adaptive: bool,
    inventory: &mut Inventory,
) -> R<()> {
    let cp = &current.cp;
    let old = &prev.cp;
    let receipt = read_pinned(&source.dir.join("receipt.json"), inventory)?;
    let prior = PathBuf::from(string(&receipt["prior_checkpoint_dir"])?);
    require(
        prior.canonicalize()? == previous.dir.canonicalize()?
            && receipt["prior_checkpoint_sha256"]
                == pin_file(&previous.dir.join("checkpoint.json"), inventory)?
            && integer(&old["update_index"])? + 1 == integer(&cp["update_index"])?
            && old["envelope_sha256"] == cp["envelope_sha256"]
            && old["job_id"] == cp["job_id"]
            && old["params"] == cp["params"]
            && old["reference"] == cp["reference"]
            && receipt["prior"] == previous.hash
            && receipt["next"] == source.hash
            && receipt["update_index"] == cp["update_index"]
            && receipt["passed"] == true,
        "own-prior witness checkpoint chain",
    )?;
    let params: full_response::Params = serde_json::from_value(cp["params"].clone())?;
    let c = full_response::purpose_cost(&previous.access, "service")?;
    let w = full_response::purpose_cost(&previous.access, "work")?;
    let old_rate = num(&old["latent_rate"])?;
    let rate = if adaptive {
        full_response::update_rate(old_rate, c, &params)?
    } else {
        old_rate
    };
    require(
        num(&cp["latent_rate"])?.to_bits() == rate.to_bits(),
        "actual prior service response",
    )?;
    let mut sm = rows(&old["service_observation_mask"], "prior service mask")?.clone();
    sm.push(json!(adaptive && c.is_some()));
    let mut wm = rows(&old["work_observation_mask"], "prior work mask")?.clone();
    wm.push(json!(false));
    require(
        cp["service_observation_mask"] == json!(sm) && cp["work_observation_mask"] == json!(wm),
        "witness effective observation masks",
    )?;
    let response = json!({"schema":"full_q04_response_application_v1","prior_source":previous.hash,"params":params,
        "service_cost_s":c,"work_cost_s":w,"service_observed":c.is_some(),"work_observed":w.is_some(),
        "service_update_applied":adaptive && c.is_some(),"growth_update_applied":false,"prior_rate":old_rate,"next_rate":rate,
        "prior_growth":0,"requested_growth":0,"continuous_requested_growth":Value::Null});
    require(
        read_pinned(&source.dir.join("response.json"), inventory)? == response
            && receipt["response"] == response,
        "witness response record binding",
    )?;
    require(
        fixed_choices(&previous.m)? == fixed_choices(&source.m)?
            && strip_fields(&previous.m["static"], &["identity", "schedule_identity"])?
                == strip_fields(&source.m["static"], &["identity", "schedule_identity"])?
            && strip_fields(
                &prev.state,
                &[
                    "run_city_identity",
                    "manifest_static_identity",
                    "mm_identity",
                    "run_spec",
                ],
            )? == strip_fields(
                &current.state,
                &[
                    "run_city_identity",
                    "manifest_static_identity",
                    "mm_identity",
                    "run_spec",
                ],
            )?
            && prev.snapshot == current.snapshot,
        "witness fixed choices/physical road/stock/snapshot",
    )?;
    let mut proposed = previous.m.clone();
    transfer::transfer_q04(&previous.m, &mut proposed, "weekday", old_rate, rate)?;
    if source.dir.join("reuse.json").is_file() {
        require(rate.to_bits()==old_rate.to_bits() && proposed==previous.m
            && source.hash==previous.hash && source.mm==previous.mm
            && receipt["transfer"]==json!({"unchanged_rate":rate,"population":103000,"physical_day_only_reuse":true})
            && receipt["capacity"]==json!({"unchanged_feasible_input":true}),
            "witness reuse requires an independently reconstructed unchanged physical input")?;
    } else {
        let mut mm=previous.mm.clone();
        mm["full_q04_response"]=response;
        reseal(&mut proposed,&mut mm)?;
        require(proposed==source.m && mm==source.mm,
            "witness actual demand applies declared lagged response only")?;
    }
    Ok(())
}
fn road_contrast(coarse: &[Vec<Source>], inventory: &mut Inventory) -> R<Value> {
    require(
        coarse.len() == 4 && coarse.iter().all(|x| x.len() == 4),
        "road contrast arm coverage",
    )?;
    for (a, b) in [(0, 1), (2, 3)] {
        require(
            coarse[a][0].m == coarse[b][0].m && coarse[a][0].mm == coarse[b][0].mm,
            "same-road initial response arms must have identical inputs",
        )?;
    }
    let p0 = Path::new("/home/cosmosapjw/metroflow_q04_entry_closure_20261204/artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/road_h0.json");
    let p1 = Path::new("/home/cosmosapjw/metroflow_q04_entry_closure_20261204/artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/road_h1.json");
    require(
        pin_file(p0, inventory)?
            == "daf73a30e758772e8a4b51cd0a05bc96cb3bf906f88f8cab29d2ae7ebb2b72f7"
            && pin_file(p1, inventory)?
                == "13198469d23bcbbbcd915200d9304d0e53fbe04b229203a0704733920660f6f3",
        "declared bottleneck/crossing road bytes",
    )?;
    let h0 = read_pinned(p0, inventory)?;
    let h1 = read_pinned(p1, inventory)?;
    let a = &coarse[0][0];
    let b = &coarse[2][0];
    require(
        strip_fields(&a.m, &["static"])? == strip_fields(&b.m, &["static"])?,
        "crossing contrast changed initial nonroad inputs",
    )?;
    let mut expected = strip_fields(&a.m["static"], &["identity", "schedule_identity"])?;
    let t0 = strip_fields(&h0["static"], &["identity", "schedule_identity"])?;
    let t1 = strip_fields(&h1["static"], &["identity", "schedule_identity"])?;
    let o0 = t0.as_object().ok_or("road0 object")?;
    let o1 = t1.as_object().ok_or("road1 object")?;
    require(o0.keys().eq(o1.keys()), "declared road patch key coverage")?;
    let mut changed = Vec::new();
    for (key, value) in o0 {
        if value != &o1[key] {
            require(
                expected[key] == *value,
                "control is not the declared bottleneck patch preimage",
            )?;
            expected[key] = o1[key].clone();
            changed.push(key.clone());
        }
    }
    require(
        !changed.is_empty()
            && expected == strip_fields(&b.m["static"], &["identity", "schedule_identity"])?,
        "treatment differs by more than the declared added crossing",
    )?;
    let normalize_mm = |mm: &Value| -> R<Value> {
        let mut v = strip_fields(mm, &["identity", "manifest_static_identity"])?;
        v["full_q04_initialization"]
            .as_object_mut()
            .ok_or("witness initialization metadata")?
            .remove("road_patch")
            .ok_or("road patch metadata")?;
        Ok(v)
    };
    require(
        normalize_mm(&a.mm)? == normalize_mm(&b.mm)?,
        "crossing contrast changed multimodal supply/demand inputs",
    )?;
    Ok(
        json!({"passed":true,"declared_control":p0,"declared_treatment":p1,"changed_static_fields":changed,
        "initial_calendars_identical":true,"added_crossing":CROSSING,"watch_index":1586}),
    )
}
fn witness_inputs(
    campaign: &Path,
    r: &Runner,
    inventory: &mut Inventory,
) -> R<(Vec<Vec<Source>>, Value)> {
    let common_dir = campaign.join(ARMS[0]).join("epoch_0");
    let common = Source::read_spec(&common_dir, r, "valley_weekday_s7", ROAD_SPEC, 5.)?;
    let service_anchor = full_response::purpose_cost(&common.access, "service")?
        .ok_or("missing common baseline service anchor")?;
    let work_anchor = full_response::purpose_cost(&common.access, "work")?
        .ok_or("missing common baseline work anchor")?;
    let params = full_response::fit_params(0.15, service_anchor, work_anchor, 0.5)?;
    let parameter_value = serde_json::to_value(&params)?;
    let mut coarse = Vec::new();
    let mut evidence = Vec::new();
    let mut shared_snapshot: Option<Value> = None;
    let mut shared_stocks: Option<Value> = None;
    for (arm, name) in ARMS.iter().enumerate() {
        let mut saved = Vec::new();
        let mut previous: Option<(Source, BoundEpoch)> = None;
        let mut chain = Vec::new();
        for index in 0..=12 {
            let ep = campaign.join(name).join(format!("epoch_{index}"));
            let source = Source::read_spec(&ep, r, "valley_weekday_s7", ROAD_SPEC, 5.)?;
            report_shape(&source.day, 5., 86400, true)?;
            let bound = bind_epoch(&source, index, ROAD_SPEC, r, inventory)?;
            require(
                bound.cp["job_id"] == *name
                    && bound.cp["params"] == parameter_value
                    && Path::new(string(&bound.cp["reference"]["dir"])?).canonicalize()?
                        == common_dir.canonicalize()?
                    && bound.cp["reference"]["source"] == common.hash
                    && num(&bound.cp["reference"]["service_cost_s"])?.to_bits()
                        == service_anchor.to_bits()
                    && num(&bound.cp["reference"]["work_cost_s"])?.to_bits()
                        == work_anchor.to_bits(),
                "pre-intervention common calibration anchor",
            )?;
            let declared = &bound.envelope["job"]["common_reference_epoch"];
            require(
                if arm == 0 {
                    declared.is_null()
                } else {
                    declared_reference(&bound.envelope["job"], &common_dir)?.canonicalize()?
                        == common_dir.canonicalize()?
                },
                "declared common reference job",
            )?;
            if let Some((prior, prev)) = &previous {
                witness_step(prior, prev, &source, &bound, arm % 2 == 1, inventory)?;
            } else {
                require(
                    num(&bound.cp["latent_rate"])? == 0.15
                        && bound.cp["service_observation_mask"] == json!([])
                        && bound.cp["work_observation_mask"] == json!([]),
                    "all witness arms initialized at r0",
                )?;
                if let Some(snapshot) = &shared_snapshot {
                    require(
                        &bound.snapshot == snapshot,
                        "witness initial common snapshot",
                    )?;
                } else {
                    shared_snapshot = Some(bound.snapshot.clone());
                }
                if let Some(stocks) = &shared_stocks {
                    require(
                        &bound.state["stocks"] == stocks,
                        "witness initial common stocks",
                    )?;
                } else {
                    shared_stocks = Some(bound.state["stocks"].clone());
                }
            }
            let used = crossing_uses(&source, arm >= 2)?;
            let execution = actual_execution(&source, r, ROAD_SPEC, inventory)?;
            chain.push(json!({"binding":bound.evidence,"actual_process":execution,"completed_crossing_uses":used}));
            if SAVED_INDICES.contains(&index) {
                saved.push(clone_source(&source));
            }
            source.unchanged()?;
            previous = Some((source, bound));
        }
        require(saved.len() == 4, "saved initial/fixed late-window coverage")?;
        coarse.push(saved);
        evidence.push(json!({"arm":name,"actual_lagged_updates":12,"checkpoint_chain":chain}));
    }
    let contrast = road_contrast(&coarse, inventory)?;
    common.unchanged()?;
    Ok((
        coarse,
        json!({"arms":ARMS,"saved_indices":SAVED_INDICES,"common_reference":{"dir":common_dir,"source":common.hash,
        "service_cost_s":service_anchor,"work_cost_s":work_anchor,"params":parameter_value},"road_contrast":contrast,"chains":evidence}),
    ))
}
fn effects_result(bins: &Path, campaign: &Path, out: &Path, spec: &str, execute: bool) -> R<Value> {
    require(spec == ROAD_SPEC, "frozen infrastructure law required")?;
    let r = Runner::new(bins)?;
    let campaign = campaign.canonicalize()?;
    let out = out.canonicalize()?;
    let mut inventory = Inventory::new();
    let (coarse, binding) = witness_inputs(&campaign, &r, &mut inventory)?;
    let base = effect_values(&coarse)?;
    let cross = crossing_uses(&coarse[2][0], true)?;
    let coarse_receipt = json!({"contract_sha256":CONTRACT_SHA,"effects":base,"completed_crossing_uses":cross,"saved_input_binding":binding,"consumed_files":inventory});
    if execute {
        write(&out.join("coarse_effects.json"), &coarse_receipt)?;
    } else {
        require(
            read(&out.join("coarse_effects.json"))? == coarse_receipt,
            "coarse effects receipt differs from actual sources",
        )?;
    }
    // A failed predeclared sign is preserved; it never selects another window.
    require(
        base["passed"] == true && cross > 0,
        "frozen induced-demand witness failed on5s outputs",
    )?;
    let mut cache = BTreeMap::<String, PathBuf>::new();
    let mut fine = Vec::new();
    let mut executions = Vec::new();
    let mut saved_to_fine = Vec::new();
    for (arm, row) in coarse.iter().enumerate() {
        let mut fr = Vec::new();
        for (column, src) in row.iter().enumerate() {
            let physical_key = json!({"manifest_sha256":src.hash["manifest_sha256"],"mm_sha256":src.hash["mm_sha256"],"law":spec,
                "step_s":2.5,"horizon_s":86400,"threads":1,"engine_sha256":r.hashes[ENGINE],
                "observations":{"full_access":true,"choice":true,"destination":true,"trip_table":true,"trip_cells":[1586]},"digest_times":[0,28800,86400]});
            let key = object_hash(&physical_key)?;
            let cached = cache.get(&key).cloned();
            let reused = cached.is_some();
            let dest = if let Some(p) = cached {
                p
            } else {
                let p = out.join(format!("fine_input_{}", cache.len()));
                if execute {
                    fs::create_dir(&p)?;
                    fs::create_dir(p.join("balanced"))?;
                }
                let (m, mm) = grid_inputs(src, 2.5)?;
                if execute {
                    write(&p.join("balanced/manifest.json"), &m)?;
                    write(&p.join("balanced/mm.json"), &mm)?;
                }
                let e = if execute {
                    r.day_spec(
                        &p.join("balanced/manifest.json"),
                        &p.join("balanced/mm.json"),
                        &p.join("day"),
                        86400,
                        true,
                        spec,
                    )?
                } else {
                    read(&p.join("day/run.execution.json"))?
                };
                exec_validate(&e, &r)?;
                executions
                    .push(json!({"key_sha256":key,"physical_key":physical_key,"execution":e}));
                cache.insert(key.clone(), p.clone());
                p
            };
            let source = Source::read_spec(&dest, &r, "valley_weekday_s7", spec, 2.5)?;
            let (expected_m, expected_mm) = grid_inputs(src, 2.5)?;
            require(
                source.m == expected_m && source.mm == expected_mm,
                "fine rerun is not the same saved slow input",
            )?;
            physical_fates(&source)?;
            report_shape(&source.day, 2.5, 86400, true)?;
            pin_source(&source, &mut inventory)?;
            let run = read_pinned(&dest.join("day/run.execution.json"), &mut inventory)?;
            bind_full_execution(&run, &dest, &source, &r, spec, &mut inventory)?;
            let used = crossing_uses(&source, arm >= 2)?;
            let trips = pin_file(&dest.join("day/trips.csv"), &mut inventory)?;
            saved_to_fine.push(json!({"arm":ARMS[arm],"update_index":SAVED_INDICES[column],"saved_epoch":src.dir,"saved_source":src.hash,
                "fine_epoch":dest,"fine_source":source.hash,"fine_trip_sha256":trips,"completed_crossing_uses":used,
                "physical_key_sha256":key,"identical_input_reuse":reused}));
            fr.push(source);
        }
        fine.push(fr);
    }
    let fv = effect_values(&fine)?;
    let fine_cross = crossing_uses(&fine[2][0], true)?;
    let passed = fv["passed"] == true && fine_cross > 0;
    for source in coarse.iter().chain(&fine).flatten() {
        source.unchanged()?;
    }
    inventory_unchanged(&inventory)?;
    Ok(
        json!({"schema":"metroflow-full-q04-induced-effect-v1","contract_sha256":CONTRACT_SHA,"passed":passed,"coarse":base,"fine":fv,
        "campaign_dir":campaign,"crossing_completed_uses":[cross,fine_cross],"saved_input_binding":binding,"saved_to_fine":saved_to_fine,
        "fine_executions":executions,"unique_fine_inputs":cache.len(),"consumed_files":inventory,
        "scope":"same saved5s slow-trajectory inputs at5/2.5s with the pre-intervention5s anchor; finite-grid effect signs, not continuum certification"}),
    )
}
fn slow_growth_response(prior: &Source, before: &Value, current: &Value, receipt: &Value) -> R<()> {
    require(
        before["params"] == current["params"] && before["reference"] == current["reference"],
        "slow resume keeps calibrated parameters and anchors",
    )?;
    let params: full_response::Params = serde_json::from_value(before["params"].clone())?;
    let c = full_response::purpose_cost(&prior.access, "service")?;
    let w = full_response::purpose_cost(&prior.access, "work")?;
    let rate = full_response::update_rate(num(&before["latent_rate"])?, c, &params)?;
    let growth = full_response::update_growth(integer(&before["previous_growth"])?, w, &params)?;
    let mut sm = rows(
        &before["service_observation_mask"],
        "slow prior service mask",
    )?
    .clone();
    sm.push(json!(c.is_some()));
    let mut wm = rows(&before["work_observation_mask"], "slow prior work mask")?.clone();
    wm.push(json!(w.is_some()));
    require(
        num(&current["latent_rate"])?.to_bits() == rate.to_bits()
            && integer(&current["previous_growth"])? == growth
            && integer(&current["cumulative_requested"])?
                == add_count(integer(&before["cumulative_requested"])?, growth)?
            && current["service_observation_mask"] == json!(sm)
            && current["work_observation_mask"] == json!(wm)
            && receipt["response"]["prior_source"] == prior.hash
            && receipt["response"]["params"] == before["params"]
            && receipt["response"]["service_cost_s"] == json!(c)
            && receipt["response"]["work_cost_s"] == json!(w)
            && num(&receipt["response"]["next_rate"])?.to_bits() == rate.to_bits()
            && integer(&receipt["response"]["requested_growth"])? == growth,
        "restored full slow state consumes its actual prior observations",
    )
}
/// Read-only comparison of saved native epoch13 -> epoch14 with a fresh
/// measured invocation of the original frozen controller, not a claimed flag.
pub(super) fn compare_slow_resume(
    bins: &Path,
    uninterrupted: &Path,
    resumed: &Path,
    controller_receipt: &Path,
) -> R<Value> {
    let r = Runner::new(bins)?;
    let uninterrupted = uninterrupted.canonicalize()?;
    let resumed = resumed.canonicalize()?;
    let controller_receipt = controller_receipt.canonicalize()?;
    let mut inventory = Inventory::new();
    let original = Source::read_spec(&uninterrupted, &r, "valley_weekday_s7", GROWTH_SPEC, 5.)?;
    let fresh = Source::read_spec(&resumed, &r, "valley_weekday_s7", GROWTH_SPEC, 5.)?;
    report_shape(&original.day, 5., 86400, true)?;
    report_shape(&fresh.day, 5., 86400, true)?;
    let a = bind_epoch(&original, 11, GROWTH_SPEC, &r, &mut inventory)?;
    let b = bind_epoch(&fresh, 11, GROWTH_SPEC, &r, &mut inventory)?;
    require(
        a.cp["job_id"] == "long_valley"
            && b.cp["job_id"] == "long_valley"
            && a.envelope == b.envelope,
        "same frozen Valley slow job",
    )?;
    let parent = resumed.parent().ok_or("resumed job directory")?;
    let resume = read_pinned(&parent.join("resume.json"), &mut inventory)?;
    let saved = PathBuf::from(string(&resume["source_epoch"])?);
    let restored = parent.join("epoch_10");
    require(
        resume["schema"] == "full_q04_resume_v1"
            && integer(&resume["start_update"])? == 10
            && resume["actual_fresh_controller_process"] == true
            && resume["source_checkpoint_sha256"]
                == pin_file(&saved.join("checkpoint.json"), &mut inventory)?
            && resume["original_envelope_sha256"] == a.cp["envelope_sha256"],
        "saved native epoch13 restore provenance",
    )?;
    let prior = Source::read_spec(&saved, &r, "valley_weekday_s7", GROWTH_SPEC, 5.)?;
    let copied = Source::read_spec(&restored, &r, "valley_weekday_s7", GROWTH_SPEC, 5.)?;
    let p = bind_epoch(&prior, 10, GROWTH_SPEC, &r, &mut inventory)?;
    let q = bind_epoch(&copied, 10, GROWTH_SPEC, &r, &mut inventory)?;
    require(
        p.cp == q.cp
            && prior.hash == copied.hash
            && p.state == q.state
            && p.snapshot == q.snapshot
            && p.envelope == a.envelope
            && q.envelope == b.envelope,
        "exact full epoch13 restoration",
    )?;
    for (source, bound, previous) in [(&original, &a, &saved), (&fresh, &b, &restored)] {
        let rec = read_pinned(&source.dir.join("receipt.json"), &mut inventory)?;
        require(
            Path::new(string(&rec["prior_checkpoint_dir"])?).canonicalize()?
                == previous.canonicalize()?
                && rec["prior_checkpoint_sha256"]
                    == pin_file(&previous.join("checkpoint.json"), &mut inventory)?
                && rec["prior"] == prior.hash
                && rec["next"] == source.hash
                && integer(&rec["update_index"])? == 11
                && rec["passed"] == true,
            "native13 to14 own-prior linkage",
        )?;
        slow_growth_response(&prior, &p.cp, &bound.cp, &rec)?;
        require(
            read_pinned(&source.dir.join("response.json"), &mut inventory)? == rec["response"],
            "slow response receipt bytes",
        )?;
    }
    let controller = read_pinned(&controller_receipt, &mut inventory)?;
    let controller_hash = pin_file(&r.bin.join("metroflow-qim-luti"), &mut inventory)?;
    require(
        controller["bin"] == "metroflow-qim-luti"
            && controller["sha256"] == controller_hash
            && controller["sha256"] == a.envelope["controller_sha256"]
            && controller["exit"].as_i64() == Some(0)
            && num(&controller["wall_s"])? <= 7200.
            && integer(&controller["peak_rss_bytes"])? <= CAP
            && integer(&controller["child_pid"])? > 0
            && controller["started_unix_ns"]
                .as_u64()
                .is_some_and(|x| x > 0)
            && controller["observation_environment"] == json!([])
            && controller["args"]
                == json!([
                    "full-q04",
                    "resume",
                    path(&saved.canonicalize()?)?,
                    path(&r.bin)?,
                    "11",
                    path(parent)?
                ]),
        "measured fresh frozen controller process/argv/resources",
    )?;
    let original_run = actual_execution(&original, &r, GROWTH_SPEC, &mut inventory)?;
    let resumed_run = actual_execution(&fresh, &r, GROWTH_SPEC, &mut inventory)?;
    require(
        exec_validate(&original_run["execution"], &r)?
            != exec_validate(&resumed_run["execution"], &r)?,
        "slow restart reused an old physical process",
    )?;
    require(
        original.hash["manifest_sha256"] == fresh.hash["manifest_sha256"]
            && original.hash["mm_sha256"] == fresh.hash["mm_sha256"]
            && original.hash["access_sha256"] == fresh.hash["access_sha256"]
            && a.cp["state_sha256"] == b.cp["state_sha256"]
            && a.cp["snapshot_sha256"] == b.cp["snapshot_sha256"],
        "slow restart exact prepared inputs/state/access bytes",
    )?;
    let leaves = science_equal(&original.day, &fresh.day, "")?;
    let access_leaves = science_equal(&original.access, &fresh.access, "/access")?;
    let checkpoint_leaves = science_equal(
        &strip_fields(&a.cp, &["source"])?,
        &strip_fields(&b.cp, &["source"])?,
        "/slow_checkpoint",
    )?;
    science_equal(
        &strip_fields(&a.cp["source"], &["day_sha256"])?,
        &strip_fields(&b.cp["source"], &["day_sha256"])?,
        "/slow_checkpoint/source",
    )?;
    for source in [&original, &fresh, &prior, &copied] {
        source.unchanged()?;
    }
    inventory_unchanged(&inventory)?;
    Ok(
        json!({"schema":"metroflow-full-q04-slow-restart-v1","contract_sha256":CONTRACT_SHA,"passed":true,
        "saved_epoch":saved,"uninterrupted_epoch":uninterrupted,"resumed_epoch":resumed,"controller_receipt":controller_receipt,
        "controller_execution":controller,"saved_update_index":10,"saved_native_epoch":13,"next_update_index":11,"next_native_epoch":14,
        "uninterrupted":a.evidence,"resumed":b.evidence,"original_process":original_run,"fresh_process":resumed_run,
        "science_leaves":leaves,"access_leaves":access_leaves,"checkpoint_leaves":checkpoint_leaves,
        "replay_exclusions":replay_exclusions(),"consumed_files":inventory,
        "scope":"full slow state restore and one native own-prior transition; same frozen controller and physical binaries"}),
    )
}
fn slow(bins: &Path, saved: &Path, uninterrupted: &Path, out: &Path) -> R<Value> {
    let mut r = Runner::new(bins)?;
    let saved = saved.canonicalize()?;
    let uninterrupted = uninterrupted.canonicalize()?;
    let out = out.canonicalize()?;
    let env = read(
        &saved
            .parent()
            .ok_or("saved job directory")?
            .join("job.json"),
    )?;
    let old_cp = read(&saved.join("checkpoint.json"))?;
    let next_cp = read(&uninterrupted.join("checkpoint.json"))?;
    require(
        env["contract_sha256"] == CONTRACT_SHA
            && env["job"]["id"] == "long_valley"
            && integer(&old_cp["update_index"])? == 10
            && integer(&old_cp["native_epoch"])? == 13
            && integer(&next_cp["update_index"])? == 11
            && integer(&next_cp["native_epoch"])? == 14
            && old_cp["envelope_sha256"] == next_cp["envelope_sha256"],
        "predeclared Valley13 to14 slow restart",
    )?;
    let h = file_sha(&r.bin.join("metroflow-qim-luti"))?;
    require(
        env["controller_sha256"] == h,
        "slow restart must use the frozen original controller",
    )?;
    r.hashes.insert("metroflow-qim-luti".into(), h);
    let resumed = out.join("resumed");
    r.launch(
        "metroflow-qim-luti",
        &[
            "full-q04".into(),
            "resume".into(),
            path(&saved)?,
            path(&r.bin)?,
            "11".into(),
            path(&resumed)?,
        ],
        &out.join("controller"),
        None,
    )?;
    compare_slow_resume(
        &r.bin,
        &uninterrupted,
        &resumed.join("epoch_11"),
        &out.join("controller.execution.json"),
    )
}

/// Read-only final consumer: recompute every predicate from raw native outputs.
/// The execute=false paths below perform no process launch or filesystem mutation.
pub(super) fn validate_receipt(bins: &Path, receipt: &Path) -> R<Value> {
    let before = file_sha(receipt)?;
    let v = read(receipt)?;
    require(
        v["contract_sha256"] == CONTRACT_SHA && v["passed"] == true,
        "positive frozen verification receipt required",
    )?;
    let out = receipt.parent().ok_or("verification receipt directory")?;
    let expected = match string(&v["schema"])? {
        "metroflow-full-q04-physical-verification-v1" => {
            let epoch = Path::new(string(&v["epoch_binding"]["epoch_dir"])?);
            let envelope = read(&epoch.parent().ok_or("epoch parent")?.join("job.json"))?;
            let spec = if envelope["job"]["kind"] == "witness" {
                ROAD_SPEC
            } else {
                GROWTH_SPEC
            };
            physical_result(bins, string(&v["case"])?, epoch, out, spec, false)?
        }
        "metroflow-full-q04-induced-effect-v1" => effects_result(
            bins,
            Path::new(string(&v["campaign_dir"])?),
            out,
            ROAD_SPEC,
            false,
        )?,
        "metroflow-full-q04-slow-restart-v1" => compare_slow_resume(
            bins,
            Path::new(string(&v["uninterrupted_epoch"])?),
            Path::new(string(&v["resumed_epoch"])?),
            Path::new(string(&v["controller_receipt"])?),
        )?,
        alias::SCHEMA => alias::evaluate(
            bins,
            Path::new(string(&v["epoch_binding"]["epoch_dir"])?),
            Path::new(string(&v["reference_verification"]["path"])?),
        )?,
        _ => return Err("unsupported full-Q04 verification receipt".into()),
    };
    require(
        v == expected && file_sha(receipt)? == before,
        "verification receipt is stale or differs from actual raw science",
    )?;
    Ok(
        json!({"schema":"metroflow-full-q04-verification-audit-v1","contract_sha256":CONTRACT_SHA,"passed":true,
        "verification_path":receipt,"verification_sha256":before,"verified_schema":v["schema"],
        "source":v["source"],"epoch_binding":v["epoch_binding"],"saved_input_binding":v["saved_input_binding"],
        "scope":"read-only native recomputation of the raw physical/effect predicates; no physical process launched"}),
    )
}
pub(super) fn run(a: &[String]) -> R<()> {
    let (out, result) = match a {
        [cmd, bins, case, ep, out, spec] if cmd == "physical" => {
            let p = PathBuf::from(out); fs::create_dir(&p)?;
            let result = physical_result(Path::new(bins), case, Path::new(ep), &p, spec, true); (p, result)
        }
        [cmd, bins, target, reference, out] if cmd == "physical-alias" => {
            let p = PathBuf::from(out); fs::create_dir(&p)?;
            let result = alias::evaluate(Path::new(bins), Path::new(target), Path::new(reference)); (p, result)
        }
        [cmd, bins, campaign, out, spec] if cmd == "effects" => {
            let p = PathBuf::from(out); fs::create_dir(&p)?;
            let result = effects_result(Path::new(bins), Path::new(campaign), &p, spec, true); (p, result)
        }
        [cmd, bins, saved, uninterrupted, out] if cmd == "slow" => {
            let p = PathBuf::from(out); fs::create_dir(&p)?;
            let result = slow(Path::new(bins), Path::new(saved), Path::new(uninterrupted), &p); (p, result)
        }
        [cmd, bins, receipt, out] if cmd == "audit" => {
            let p = PathBuf::from(out); fs::create_dir(&p)?;
            let result = validate_receipt(Path::new(bins), Path::new(receipt)); (p, result)
        }
        _ => return Err("full-q04-verify physical BIN_DIR CASE EPOCH NEW_DIR SPEC | effects BIN_DIR CAMPAIGN NEW_DIR SPEC | slow BIN_DIR SAVED_EPOCH_10 UNINTERRUPTED_EPOCH_11 NEW_PARENT_DIR | audit BIN_DIR RECEIPT NEW_DIR | physical-alias BIN_DIR TARGET_EPOCH REFERENCE_VERIFICATION NEW_DIR".into()),
    };
    match result {
        Ok(v) => {
            write(&out.join("verification.json"), &v)?;
            println!("{v}");
            require(v["passed"] == true, "full-Q04 verification failed")
        }
        Err(e) => {
            write(
                &out.join("verification_failed.json"),
                &json!({"contract_sha256":CONTRACT_SHA,"passed":false,"error":e.to_string()}),
            )?;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route(active: bool) -> Value {
        json!({"active":active,"spec":if active {"dynamic test law"}else{"fixed (observation only)"},
            "counters":{"cost_refreshes":1441,"fifo_snapshot_violations":7,"departure_switches":0},
            "fifo_snapshot_violations":7,"max_fifo_snapshot_excess_s":3.,"dynamic_routes":0,"car_trips":10})
    }
    #[test]
    fn active_routing_science_cannot_be_excluded() {
        let a = route(true);
        for path in [
            "/counters/cost_refreshes",
            "/counters/fifo_snapshot_violations",
            "/fifo_snapshot_violations",
            "/max_fifo_snapshot_excess_s",
            "/dynamic_routes",
        ] {
            let mut b = a.clone();
            *b.pointer_mut(path).unwrap() = json!(999);
            assert!(route_restart_equal(&a, &b).is_err(), "{path}");
        }
    }
    #[test]
    fn inactive_observer_exclusions_are_narrow_and_explicit() {
        let a = route(false);
        let mut b = a.clone();
        b["counters"]["cost_refreshes"] = json!(961);
        b["counters"]["fifo_snapshot_violations"] = json!(2);
        b["fifo_snapshot_violations"] = json!(2);
        b["max_fifo_snapshot_excess_s"] = json!(1.);
        let (_, excluded) = route_restart_equal(&a, &b).unwrap();
        assert_eq!(excluded.as_array().unwrap().len(), 4);
        b["dynamic_routes"] = json!(1);
        assert!(route_restart_equal(&a, &b).is_err());
        let mut b = a.clone();
        b["active"] = json!(true);
        assert!(route_restart_equal(&a, &b).is_err());
    }
    #[test]
    fn only_enumerated_timing_leaves_are_ignored() {
        let a =
            json!({"wall_s":1.,"hourly":[{"wall_s":1.,"sinks":2}],"route_choice":{"wall_s":1.}});
        let mut b = a.clone();
        b["wall_s"] = json!(2.);
        b["hourly"][0]["wall_s"] = json!(3.);
        assert!(science_equal(&a, &b, "").is_ok());
        b["route_choice"]["wall_s"] = json!(2.);
        assert!(science_equal(&a, &b, "").is_err());
        assert!(science_equal(&json!(-0.0), &json!(0.0), "/cost").is_err());
        assert!(science_equal(&json!(1), &json!(1.0), "/count").is_err());
    }
    fn observation(extra: f64, requests: u64, vehicles: u64) -> Source {
        Source {
            dir: PathBuf::new(),
            m: json!({}),
            mm: json!({}),
            hash: json!({}),
            day: json!({"road_ledger_by_class":[[0.,0.,9007199254740992.,extra,1e100],[0.,0.,0.,0.,0.],[0.,0.,0.,0.,0.]],
                "vehicles":{"offered":[vehicles,0,0]}}),
            access: json!({"full":{"choice_by_purpose_od":[["o","d","\"service\"",requests,requests,0.]]}}),
        }
    }
    fn effect_fixture() -> Vec<Vec<Source>> {
        let mut x: Vec<Vec<_>> = (0..4)
            .map(|_| (0..4).map(|_| observation(0., 10, 10)).collect())
            .collect();
        x[0][0] = observation(4., 10, 10);
        x[1][0] = observation(4., 10, 10);
        for n in 1..4 {
            x[1][n] = observation(1., 11, 11);
            x[3][n] = observation(0., 13, 13);
        }
        x
    }
    #[test]
    fn exact_effects_resolve_cancellation_and_do_not_include_hold() {
        let x = effect_fixture();
        assert_eq!(9007199254740992_f64 + 1., 9007199254740992_f64);
        let result = effect_values(&x).unwrap();
        assert_eq!(result["passed"], true);
        assert_eq!(result["late_service_interaction_sum"], 6);
        assert_eq!(result["late_road_offer_interaction_sum"], 6);
        assert_eq!(
            result["late_wait_relief_sum_exact"],
            Dyadic::from_u64(3).to_json()
        );
        assert_eq!(
            result["initial_wait_relief_exact"],
            Dyadic::from_u64(4).to_json()
        );
    }
    #[test]
    fn effect_zero_and_equality_boundaries_fail_the_frozen_strict_signs() {
        let mut x = effect_fixture();
        for n in 1..4 {
            x[1][n].day["road_ledger_by_class"][0][3] = json!(4.);
        }
        let r = effect_values(&x).unwrap();
        assert_eq!(r["gates"]["late_relief_less_than_initial"], false);
        assert_eq!(r["passed"], false);
        let mut x = effect_fixture();
        for n in 1..4 {
            x[3][n].access["full"]["choice_by_purpose_od"][0][3] = json!(11);
            x[3][n].access["full"]["choice_by_purpose_od"][0][4] = json!(11);
        }
        assert_eq!(
            effect_values(&x).unwrap()["gates"]["actual_service_interaction_positive"],
            false
        );
        let mut x = effect_fixture();
        for n in 1..4 {
            x[3][n].day["vehicles"]["offered"][0] = json!(11);
        }
        assert_eq!(
            effect_values(&x).unwrap()["gates"]["actual_road_offer_interaction_positive"],
            false
        );
        let mut x = effect_fixture();
        x[0][0].day["road_ledger_by_class"][0][3] = json!(0.);
        assert_eq!(
            effect_values(&x).unwrap()["gates"]["initial_wait_relief_positive"],
            false
        );
        let mut x = effect_fixture();
        x[0].pop();
        assert!(effect_values(&x).is_err());
    }
    #[test]
    fn malformed_or_duplicate_purpose_rows_do_not_become_service_evidence() {
        let mut x = effect_fixture();
        let row = x[3][1].access["full"]["choice_by_purpose_od"][0].clone();
        x[3][1].access["full"]["choice_by_purpose_od"]
            .as_array_mut()
            .unwrap()
            .push(row);
        assert!(effect_values(&x).is_err());
        let mut x = effect_fixture();
        x[3][1].access["full"]["choice_by_purpose_od"][0] = json!(["o", "d", "service", 13]);
        assert!(effect_values(&x).is_err());
    }
    fn trip_csv(body: &str, expected: bool, created: u64, cars: u64) -> R<u64> {
        crossing_csv(
            format!("id,mode,complete,final_mask,enroute_switches,exit\n{body}").as_bytes(),
            expected,
            created,
            cars,
        )
    }
    #[test]
    fn future_completion_is_valid_but_cannot_count_as_completed_crossing_use() {
        let rows = "0,0,86400,1,0,86399\n1,0,86401,1,0,86399\n2,0,NaN,1,0,NaN\n";
        assert_eq!(trip_csv(rows, true, 3, 3).unwrap(), 1);
        assert_eq!(trip_csv("0,0,86401,1,0,86399\n", true, 1, 1).unwrap(), 0);
        assert_eq!(trip_csv("0,0,10,0,0,9\n", false, 1, 1).unwrap(), 0);
    }
    #[test]
    fn crossing_csv_rejects_invalid_times_paths_switches_and_coverage() {
        for row in [
            "0,0,-1,1,0,0\n",
            "0,0,inf,1,0,9\n",
            "0,0,10,1,1,9\n",
            "0,0,10,2,0,9\n",
            "0,3,10,1,0,9\n",
            "0,0,10,1,0,NaN\n",
            "0,0,10,1,0,11\n",
            "0,0,90000,1,0,86401\n",
        ] {
            assert!(trip_csv(row, true, 1, 1).is_err(), "{row}");
        }
        assert!(trip_csv("0,0,10,1,0,9\n", false, 1, 1).is_err());
        assert!(trip_csv("0,0,10,1,0,9\n", true, 2, 2).is_err());
        assert!(trip_csv("0,0,10,1,0,9\n0,0,10,1,0,9\n", true, 2, 2).is_err());
        assert!(trip_csv("1,0,10,1,0,9\n", true, 1, 1).is_err());
        assert!(crossing_csv(
            "id,mode,mode,complete,final_mask,enroute_switches,exit\n0,0,0,10,1,0,9\n".as_bytes(),
            true,
            1,
            1
        )
        .is_err());
    }
    fn report(step: f64, hours: u64) -> Value {
        let tt = json!({"count":1,"mean":100.,"p50":100.,"p95":100.,"max":100.});
        json!({"schema":"metroflow_qim_receipt_v1","time_s":hours*3600,"step_s":step,"steps":(hours as f64*3600./step) as u64,
            "threads":1,"python_runtime_dependency":"none","wall_s":1.,"peak_rss_bytes":1024,
            "hourly":(0..hours).map(|hour|json!({"hour":hour,"sinks":10.})).collect::<Vec<_>>(),
            "car_travel_time_s":{"outward_release_to_completion":tt,"return_release_to_completion":{"count":0},"road_offer_to_exit":tt},
            "state_digests":[{"time_s":hours*3600,"state_bytes":1,"sha256":"a".repeat(64)}]})
    }
    #[test]
    fn refinement_requires_exact_horizon_and_rejects_malformed_empty_summaries() {
        let good = report(5., 8);
        assert!(report_shape(&good, 5., 28800, false).is_ok());
        let mut bad = good.clone();
        bad["hourly"]
            .as_array_mut()
            .unwrap()
            .push(json!({"hour":8,"sinks":0.}));
        assert!(report_shape(&bad, 5., 28800, false).is_err());
        let mut bad = good.clone();
        bad["hourly"][1]["hour"] = json!(0);
        assert!(report_shape(&bad, 5., 28800, false).is_err());
        let mut bad = good.clone();
        bad["car_travel_time_s"]["return_release_to_completion"]["mean"] = json!("bad");
        assert!(report_shape(&bad, 5., 28800, false).is_err());
        let mut bad = good.clone();
        bad["state_digests"][0]["sha256"] = json!("not-a-hash");
        assert!(report_shape(&bad, 5., 28800, false).is_err());
    }
    #[test]
    fn original_refinement_boundary_is_inclusive_and_empty_outward_fails() {
        let fine = report(5., 8);
        let mut coarse = report(10., 8);
        coarse["car_travel_time_s"]["outward_release_to_completion"]["mean"] = json!(102.);
        assert_eq!(
            exact_refinement(&coarse, &fine, 1000, 8).unwrap()["passed"],
            true
        );
        coarse["car_travel_time_s"]["outward_release_to_completion"]["mean"] =
            json!(f64::from_bits(102_f64.to_bits() + 1));
        assert_eq!(
            exact_refinement(&coarse, &fine, 1000, 8).unwrap()["passed"],
            false
        );
        let mut coarse = report(10., 8);
        let mut fine = fine;
        coarse["car_travel_time_s"]["outward_release_to_completion"] = json!({"count":0});
        fine["car_travel_time_s"]["outward_release_to_completion"] = json!({"count":0});
        assert_eq!(
            exact_refinement(&coarse, &fine, 1000, 8).unwrap()["passed"],
            false
        );
    }
    #[test]
    fn invocation_binds_exact_source_full_horizon_checkpoints_and_observers() {
        let ep = Path::new("/test/epoch_12");
        let valid = json!({"args":["/test/epoch_12/balanced/manifest.json","86400","/test/epoch_12/day/day.json","0,28800,86400",
            format!("{ROAD_SPEC};mm=/test/epoch_12/balanced/mm.json")],"observation_environment":expected_observations(&ep.join("day"),ROAD_SPEC).unwrap()});
        assert!(full_invocation(&valid, ep, ROAD_SPEC).is_ok());
        for (i, replacement) in [
            (0, "/wrong/manifest.json"),
            (1, "28800"),
            (2, "/wrong/day.json"),
            (3, ""),
        ] {
            let mut bad = valid.clone();
            bad["args"][i] = json!(replacement);
            assert!(full_invocation(&bad, ep, ROAD_SPEC).is_err());
        }
        let mut bad = valid.clone();
        bad["observation_environment"][1][1] = json!("0");
        assert!(full_invocation(&bad, ep, ROAD_SPEC).is_err());
        assert!(full_invocation(&valid, ep, GROWTH_SPEC).is_err());
    }
    #[test]
    fn actual_process_identity_and_resource_failures_are_not_replay_success() {
        let runner = Runner {
            bin: PathBuf::new(),
            hashes: BTreeMap::from([(ENGINE.to_owned(), "a".repeat(64))]),
        };
        let v = json!({"bin":ENGINE,"sha256":"a".repeat(64),"exit":0,"wall_s":1.,"peak_rss_bytes":1024,"child_pid":10,"started_unix_ns":100});
        let mut ids = BTreeSet::new();
        assert!(ids.insert(exec_validate(&v, &runner).unwrap()));
        assert!(!ids.insert(exec_validate(&v, &runner).unwrap()));
        for (key, value) in [
            ("exit", json!(1)),
            ("child_pid", json!(0)),
            ("started_unix_ns", Value::Null),
            ("wall_s", json!(7200.1)),
            ("peak_rss_bytes", json!(CAP + 1)),
            ("sha256", json!("b".repeat(64))),
        ] {
            let mut bad = v.clone();
            bad[key] = value;
            assert!(exec_validate(&bad, &runner).is_err(), "{key}");
        }
    }
}
