//! Read-only C09 scientific conjunction. Publication/backup are deliberately later.
//! Every scientific component is recomputed by its native raw-data consumer.
//! Original producer bytes are pinned independently of this later validator.
use super::*;
use crate::adaptive_growth::sha;
use crate::adaptive_growth::{full_allocation, full_entry, full_q04, full_verify};
use crate::adaptive_growth::{Runner, Source, BALANCE, CAP, ENGINE, UPDATE};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::{fs::File, path::PathBuf};

#[path = "../qim_joint_choice/mod.rs"]
mod joint_certificate;
type Result<T> = R<T>;
const H: f64 = 86400.;
fn n(v: &Value) -> Result<u64> {
    Ok(_metroflow_rust::qim_access_audit::count(
        v.as_number().ok_or("count number")?,
    )?)
}

const CONTRACT_REL: &str = "artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json";
const CONTRACT_SHA: &str = "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556";
const V1_REL: &str = "artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json";
const V1_SHA: &str = "8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a";
const LOCK_REL: &str = "artifacts/qim_q04_entry_closure_20261204/C05/binary_lock.json";
const LOCK_SHA: &str = "dd3a6e66874d75ae2063b70f9cfd4236ae29dfcbfecb7713eafa5992277a316e";
const PRODUCER_SHA: &str = "7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9";
const ENGINE_SHA_EXACT: &str = "4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad";
const C03_ENGINE: &str = "83a83a69fc0efa5e79924f692a58af510054952804f0408ccb167f24ff273c0a";
const C03_CONTROLLER: &str = "69979cdda759df78f717d1d997090f7ceb75137673c5988632bda2bbd9694ac4";
const RAW: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204";
const ENTRY_RAW: &str = "/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204";
const SELECTED: &str =
    "/home/cosmosapjw/metroflow_q04_gridrank_raw_20261204/checkpoint/exchange_j50";
const PHYSICAL_SCHEMA: &str = "metroflow-full-q04-physical-verification-v1";
const ALIAS_SCHEMA: &str = "metroflow-full-q04-physical-alias-v1";
const FINAL_ARMS: [(&str, u64, &str); 7] = [
    ("long_valley", 26, "valley_weekday_s7"),
    ("long_river", 26, "river_weekday_s17"),
    ("long_coastal", 26, "coastal_weekend_s41"),
    ("witness_h0a0", 12, "valley_weekday_s7"),
    ("witness_h0a1", 12, "valley_weekday_s7"),
    ("witness_h1a0", 12, "valley_weekday_s7"),
    ("witness_h1a1", 12, "valley_weekday_s7"),
];
type Pins = BTreeMap<String, String>;

fn count(v: &Value) -> R<u64> {
    v.as_u64()
        .ok_or_else(|| format!("exact unsigned integer required: {v}").into())
}
fn array<'a>(v: &'a Value, name: &str) -> R<&'a Vec<Value>> {
    v.as_array()
        .ok_or_else(|| format!("missing array: {name}").into())
}
fn typed_equal(a: &Value, b: &Value, label: &str) -> R<()> {
    require(serde_json::to_vec(a)? == serde_json::to_vec(b)?, label)
}
fn sha_stream(p: &Path) -> R<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut b = [0u8; 65536];
    loop {
        let k = f.read(&mut b)?;
        if k == 0 {
            break;
        }
        h.update(&b[..k]);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn pin(p: &Path, pins: &mut Pins) -> R<String> {
    let p = p
        .canonicalize()
        .map_err(|e| format!("required completion input {}: {e}", p.display()))?;
    let h = sha_stream(&p)?;
    if let Some(old) = pins.insert(path(&p)?, h.clone()) {
        require(
            old == h,
            &format!("completion input changed: {}", p.display()),
        )?;
    }
    Ok(h)
}
fn read_pin(p: &Path, pins: &mut Pins) -> R<Value> {
    let before = pin(p, pins)?;
    let v = read(p)?;
    require(pin(p, pins)? == before, "input changed while reading")?;
    Ok(v)
}
fn pinned_sha(p: &Path, expected: &str, pins: &mut Pins) -> R<()> {
    require(
        pin(p, pins)? == expected,
        &format!("frozen identity mismatch: {}", p.display()),
    )
}
fn same_path(v: &Value, expected: &Path, label: &str) -> R<()> {
    require(
        Path::new(string(v)?).canonicalize()? == expected.canonicalize()?,
        label,
    )
}
fn fields(v: &Value, required: &[&str], label: &str) -> R<()> {
    let o = v
        .as_object()
        .ok_or_else(|| format!("{label}: object required"))?;
    require(
        o.len() == required.len() && required.iter().all(|k| o.contains_key(*k)),
        label,
    )
}
fn merge_inventory(v: &Value, pins: &mut Pins) -> R<()> {
    if let Some(o) = v.as_object() {
        for (p, h) in o {
            pinned_sha(Path::new(p), string(h)?, pins)?;
        }
    } else if let Some(a) = v.as_array() {
        for r in a {
            pinned_sha(Path::new(string(&r["path"])?), string(&r["sha256"])?, pins)?;
        }
    } else {
        return Err("component consumed-file inventory absent".into());
    }
    Ok(())
}
// Only this module may adopt hashes without an immediate file reread. Its sole
// production entry obtains the inventory directly from the native consumer,
// after full_entry::run has completed inv.verify(). External saved inventories
// continue through merge_inventory; both callers retain unchanged(&pins).
mod fresh_entry {
    use super::*;

    fn adopt_inventory(v: &Value, pins: &mut Pins) -> R<()> {
        for r in array(v, "fresh native entry inventory")? {
            let p = Path::new(string(&r["path"])?).canonicalize()?;
            let h = string(&r["sha256"])?;
            require(
                h.len() == 64
                    && h.bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "fresh native entry inventory hash syntax",
            )?;
            let key = path(&p)?;
            if let Some(old) = pins.get(&key) {
                require(
                    old.as_str() == h,
                    &format!("conflicting freshly verified input: {}", p.display()),
                )?;
            } else {
                pins.insert(key, h.to_owned());
            }
        }
        Ok(())
    }

    pub(super) fn run(
        contract: &Path,
        raw: &Path,
        out: &Path,
        pins: &mut Pins,
    ) -> R<Value> {
        let entry = full_entry::run(contract, raw, out)?;
        adopt_inventory(&entry["consumed_files"], pins)?;
        Ok(entry)
    }

    #[cfg(test)]
    pub(super) fn adopt_for_test(v: &Value, pins: &mut Pins) -> R<()> {
        adopt_inventory(v, pins)
    }
}
fn unchanged(pins: &Pins) -> R<()> {
    for (p, h) in pins {
        require(
            sha_stream(Path::new(p))? == *h,
            &format!("consumed input changed before final gate: {p}"),
        )?;
    }
    Ok(())
}
fn walk(p: &Path, files: &mut Vec<PathBuf>) -> R<()> {
    for ent in fs::read_dir(p)? {
        let ent = ent?;
        let kind = ent.file_type()?;
        // A symlink cannot create another apparent attempt or escape the census.
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(&ent.path(), files)?;
        } else if kind.is_file() {
            files.push(ent.path());
        }
    }
    Ok(())
}
fn pin_tree(p: &Path, pins: &mut Pins) -> R<()> {
    let mut files = Vec::new();
    walk(p, &mut files)?;
    files.sort();
    for f in files {
        if f.extension().is_some_and(|x| x == "json" || x == "csv") {
            pin(&f, pins)?;
        }
    }
    Ok(())
}
fn producer(root: &Path, bins: &Path, pins: &mut Pins) -> R<(Runner, Value)> {
    pinned_sha(&root.join(CONTRACT_REL), CONTRACT_SHA, pins)?;
    pinned_sha(&root.join(V1_REL), V1_SHA, pins)?;
    pinned_sha(&root.join(LOCK_REL), LOCK_SHA, pins)?;
    let lock = read_pin(&root.join(LOCK_REL), pins)?;
    require(
        lock["schema"] == "metroflow-full-q04-producer-lock-v1"
            && lock["contract_sha256"] == CONTRACT_SHA
            && lock["physical_outcomes_before_freeze"] == 0
            && lock["binaries"]["metroflow-qim-luti"] == PRODUCER_SHA
            && lock["binaries"][ENGINE] == ENGINE_SHA_EXACT,
        "prospective C05 producer lock",
    )?;
    same_path(
        &lock["original_bins"],
        bins,
        "original C05 binary directory",
    )?;
    pinned_sha(
        Path::new(string(&lock["source_inventory_path"])?),
        string(&lock["source_inventory_sha256"])?,
        pins,
    )?;
    let r = Runner::new(bins)?;
    for (b, h) in lock["binaries"]
        .as_object()
        .ok_or("frozen binary inventory")?
    {
        pinned_sha(&bins.join(b), string(h)?, pins)?;
    }
    for (b, h) in &r.hashes {
        require(
            lock["binaries"][b] == *h,
            "original physical/preparation binary mismatch",
        )?;
    }
    pinned_sha(&bins.join("metroflow-qim-luti"), PRODUCER_SHA, pins)?;
    Ok((r, lock))
}
fn measured_preparation(p: &Path, r: &Runner, bin: &str, args: Vec<String>) -> R<Value> {
    let v = read(p)?;
    require(
        v["bin"] == bin
            && v["sha256"] == r.hashes[bin]
            && v["args"] == json!(args)
            && v["exit"].as_i64() == Some(0)
            && num(&v["wall_s"])? <= 7200.
            && count(&v["peak_rss_bytes"])? <= CAP
            && count(&v["child_pid"])? > 0
            && count(&v["started_unix_ns"])? > 0
            && v["observation_environment"] == json!([]),
        "frontier actual preparation invocation/resources",
    )?;
    Ok(v)
}
fn frontier_joint(src: &Source, dir: &Path, r: &Runner) -> R<Value> {
    measured_preparation(
        &dir.join("joint.execution.json"),
        r,
        UPDATE,
        vec![
            "joint".into(),
            path(&src.dir.join("balanced/manifest.json"))?,
            path(&src.dir.join("balanced/mm.json"))?,
            path(&src.dir.join("day/access_0.json"))?,
            path(&src.dir.join("day/day.json"))?,
            "7200".into(),
            path(&dir.join("joint"))?,
        ],
    )?;
    let jm = read(&dir.join("joint/manifest.json"))?;
    let jmm = read(&dir.join("joint/mm.json"))?;
    let ju = read(&dir.join("joint/update.json"))?;
    identity(&jm, &jmm)?;
    let pol = &ju["policy"];
    require(
        pol["model"] == "qim_common_day_factorized_choice_v1"
            && num(&pol["theta_s"])? == 7200.
            && num(&pol["relaxation"])? == 0.5
            && num(&pol["failure_cost_s"])? == H,
        "frontier declared joint choice model",
    )?;
    joint_certificate::validate_fates(&src.access["full"]["totals"])?;
    let cross = joint_certificate::validate_purposes(
        &src.access["full"]["choice_by_purpose_hour"],
        &src.access["full"]["choice_by_purpose_od"],
    )?;
    let cert = joint_certificate::compare(&src.m, &jm)?;
    typed_equal(
        &pol["certificate"],
        &cert,
        "frontier actual joint calendar certificate",
    )?;
    typed_equal(
        &pol["cross_purpose"],
        &cross,
        "frontier actual joint cross-purpose observations",
    )?;
    for p in [pol, &pol["mode"], &pol["time"], &pol["destination"]] {
        require(
            p["prior_schedule_identity"] == src.m["calendar"]["schedule_identity"]
                && p["prior_mm_identity"] == src.mm["identity"]
                && p["prior_access_sha256"] == src.hash["access_sha256"],
            "frontier joint own-prior source",
        )?;
    }
    let expected = json!({"policy":pol,"prior_manifest_sha256":src.hash["manifest_sha256"],
        "prior_day_sha256":src.hash["day_sha256"],"next_schedule_identity":jm["calendar"]["schedule_identity"],
        "next_static_identity":jm["static"]["identity"],"next_mm_identity":jmm["identity"]});
    typed_equal(&ju, &expected, "frontier complete joint update")?;
    let mut mm = src.mm.clone();
    mm["mode_choice"] = pol["mode"].clone();
    mm["time_choice"] = pol["time"].clone();
    mm["destination_choice"] = pol["destination"].clone();
    mm["joint_choice"] = pol.clone();
    mm["manifest_static_identity"] = jm["static"]["identity"].clone();
    seal(&mut mm, "identity")?;
    typed_equal(&mm, &jmm, "frontier joint sidecar derivation")?;
    Ok(jm)
}

fn frontier_raw(
    root: &Path,
    dir: &Path,
    r: &Runner,
    fresh_entry: &Value,
    pins: &mut Pins,
) -> R<Value> {
    let cp = Path::new(SELECTED).canonicalize()?;
    let selected = checkpoint_inventory(&cp)?;
    entry_prerequisite(fresh_entry, &selected)?;
    same_path(
        &fresh_entry["selected_source"]["checkpoint_dir"],
        &cp,
        "fresh entry selected checkpoint",
    )?;
    pin_tree(&cp, pins)?;
    pin_tree(dir, pins)?;
    let config = read(&dir.join("config.json"))?;
    let entry_p = dir.join("ENTRY_GATE.json");
    let entry = read(&entry_p)?;
    let entry_sha = pin(&entry_p, pins)?;
    entry_prerequisite(&entry, &selected)?;
    same_path(
        &entry["selected_source"]["checkpoint_dir"],
        &cp,
        "frontier retained entry selected checkpoint",
    )?;
    let donor = Path::new(ORIGIN_CHECKPOINT).canonicalize()?;
    let origin_p = donor.join("reserve_origin.json");
    let base_p = donor.join("baseline_manifest.json");
    let origin_sha = pin(&origin_p, pins)?;
    let base_sha = pin(&base_p, pins)?;
    let lock: Value = serde_json::from_str(ORIGIN_LOCK)?;
    require(
        lock["files"]["reserve_origin.json"] == origin_sha
            && lock["files"]["baseline_manifest.json"] == base_sha,
        "frontier original reserve/atlas provenance",
    )?;
    pinned_sha(&dir.join("reserve_origin.json"), &origin_sha, pins)?;
    pinned_sha(&dir.join("baseline_manifest.json"), &base_sha, pins)?;
    let origin = read(&origin_p)?;
    let base = read(&base_p)?;
    let matrix_p = root.join("scenarios/v1/release_matrix.json");
    pinned_sha(&matrix_p, FRONTIER_MATRIX_SHA, pins)?;
    let (matrix, _) = Matrix::load(&matrix_p)?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == FRONTIER_CASE)
        .ok_or("frontier case")?;
    let expected_config = json!({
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
        "selected_source":selected, "binary_sha256":r.hashes,
        "python_scientific_runtime":"none", "engine_workers":1,
        "scope":"selected economic frontier continuation, not a new winner selection"
    });
    typed_equal(&config, &expected_config, "frontier frozen configuration")?;
    let old = archived_source(&cp, &selected)?;
    let snap0 = read(&cp.join("snapshot.json"))?;
    let econ0 = read(&cp.join("economic.json"))?;
    let state0: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let previous = read(&cp.join("allocation.json"))?;
    let old_receipt = read(&cp.join("receipt.json"))?;
    economic_binding(&econ0, &old, &snap0)?;
    require(
        state0.epoch == 15
            && state0.time_s == 15. * 604800.
            && state0.city_identity == string(&snap0["identity"])?
            && state0.run_city_identity == string(&old.mm["city_identity"])?
            && state0.manifest_static_identity == string(&old.m["static"]["identity"])?
            && state0.mm_identity == string(&old.mm["identity"])?
            && state0.run_spec == spec_without_mm(string(&old.day["run_spec"])?)
            && state0.stocks.iter().map(|s| s.residents()).sum::<u64>() == 106000
            && num(&econ0["epoch"])? == 15.
            && num(&econ0["job_stock"])? == 49000.
            && num(&econ0["service_stock"])? == 46000.
            && num(&econ0["freight_declared_kg"])? == 21000.
            && econ0["policy"] == "exchange_j50"
            && previous["policy"] == "exchange_j50"
            && old_receipt["epoch"] == 15
            && old_receipt["policy"] == "exchange_j50"
            && old_receipt["next"] == old.hash
            && econ0["reserve_sha256"] == selected["allocation_sha256"]
            && old_receipt["allocation_sha256"] == selected["allocation_sha256"]
            && old_receipt["economic_sha256"] == selected["economic_sha256"]
            && old.mm["q04_land_choice"]["economic_sha256"] == selected["economic_sha256"]
            && old.mm["q04_land_choice"]["reserve_sha256"] == selected["allocation_sha256"]
            && econ0["reserve_origin_sha256"] == origin_sha
            && old_receipt["reserve_origin_sha256"] == origin_sha
            && old.mm["q04_land_choice"]["reserve_origin_sha256"] == origin_sha,
        "frontier original epoch15 scientific/source closure",
    )?;
    let old_sites = persistent_sites(&old, &snap0, &econ0, &origin)?;
    let before = reserve_ledger(&old_sites, &origin, &previous)?;
    require(
        i(&before["original"])? == 30787
            && i(&before["remaining"])? == 24787
            && i(&before["consumed"])? == 6000,
        "frontier original cumulative reserve",
    )?;
    let rate_before = num(&old_receipt["rate_after"])?;
    let anchor = num(&old_receipt["reference_cost_s"])?;
    require(
        (0.075..=0.225).contains(&rate_before)
            && anchor > 0.
            && anchor <= H
            && num(&old.mm["q04_land_choice"]["reference_cost_s"])? == anchor,
        "frontier retained latent rate and its own historical anchor",
    )?;

    let baseline = dir.join("baseline_15");
    for f in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "snapshot.json",
        "economic.json",
        "allocation.json",
    ] {
        require(
            pin(&baseline.join(f), pins)? == pin(&cp.join(f), pins)?,
            "frontier rebase changed selected input",
        )?;
    }
    let src = Source::read_spec(&baseline, r, FRONTIER_CASE, FRONTIER_SPEC, 5.)?;
    economic_binding(&econ0, &src, &snap0)?;
    let mut state = state0.clone();
    src.bind_state(&mut state)?;
    typed_equal(
        &read(&baseline.join("state.json"))?,
        &serde_json::to_value(&state)?,
        "frontier fresh rebase state",
    )?;
    let sites = persistent_sites(&src, &snap0, &econ0, &origin)?;
    typed_equal(
        &reserve_ledger(&sites, &origin, &previous)?,
        &before,
        "frontier rebase reserve",
    )?;
    let baseline_execution = read(&baseline.join("day/run.execution.json"))?;
    expected_day(&baseline, r, FRONTIER_SPEC, &baseline_execution)?;
    let expected_baseline = json!({
        "schema":"q04_full_frontier_rebase_v1", "passed":true, "epoch":15,
        "historical_selected_source":selected, "historical_observation":old.hash,
        "next":src.hash, "entry_gate_sha256":entry_sha,
        "preserved":{"slow_stocks":true,"snapshot":true,"choices":true,
            "latent_rate":true,"origin_and_cumulative_reserve":true},
        "rate_after":rate_before, "reference_cost_s":anchor,
        "reserve_origin_sha256":origin_sha, "reserve":before,
        "economic_sha256":pin(&baseline.join("economic.json"), pins)?,
        "allocation_sha256":pin(&baseline.join("allocation.json"), pins)?,
        "historical_metrics":full_metrics(&old)?,
        "metrics":full_metrics(&src)?, "purpose_observations":purpose_observations(&src)?,
        "previous_law":old.day["run_spec"], "new_law":src.day["run_spec"],
        "execution":baseline_execution,
        "scope":"actual current-executable anchored day; no slow epoch advanced"
    });
    typed_equal(
        &read(&baseline.join("receipt.json"))?,
        &expected_baseline,
        "frontier baseline actual observables",
    )?;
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
    let (j, s) = consume(&src, &econ0, &snap0, &origin, &allocation)?;
    let expected_candidates = json!({
        "schema":"q04_full_frontier_allocation_v1", "prior":src.hash,
        "origin_sha256":origin_sha, "sites":sites, "tau":times,
        "reference":reference, "directions":direction, "selected":allocation,
        "scope":"retained selected rule, no new outcome ranking"
    });
    typed_equal(
        &read(&dir.join("candidates.json"))?,
        &expected_candidates,
        "frontier actual OD-derived certified allocation",
    )?;
    let epoch = dir.join("epoch_16");
    typed_equal(
        &read(&epoch.join("allocation.json"))?,
        &allocation,
        "frontier realized selected allocation",
    )?;
    let allocation_sha = pin(&epoch.join("allocation.json"), pins)?;
    let jm = frontier_joint(&src, dir, r)?;
    let joint_sha = pin(&dir.join("joint/manifest.json"), pins)?;
    let prior_cost = transfer::service_cost(&src.access)?.ok_or("frontier service observations")?;
    // This economic-frontier law is intentionally its original transfer::rate,
    // not the separate calibrated long-campaign response law.
    let rate_after = transfer::rate(rate_before, 0.15, Some(prior_cost), anchor);
    require(
        rate_after.is_finite() && (0.075..=0.225).contains(&rate_after),
        "frontier rate domain",
    )?;
    let mut snap = snap0.clone();
    for b in snap["blocks"]
        .as_array_mut()
        .ok_or("frontier snapshot blocks")?
    {
        if let Some(v) = j.get(string(&b["id"])?) {
            require(v.fract() == 0., "frontier integer jobs")?;
            b["jobs"] = json!(*v as u64);
        }
    }
    seal(&mut snap, "identity")?;
    typed_equal(
        &read(&epoch.join("snapshot.json"))?,
        &snap,
        "frontier actual next job snapshot",
    )?;
    let h = map(&econ0, "freight_attraction_index_by_block")?;
    freight_observation(&src.day)?;
    let (f, freight_response) = freight_step(
        num(&econ0["freight_declared_kg"])?,
        num(&src.day["cargo_kg"]["requested"])?,
        num(&src.day["cargo_kg"]["delivered"])?,
        num(&src.day["freight"]["consignment_delivery_delay_s"]["mean"])?,
        true,
    )?;
    let (fresh, preparation) =
        prepare_snapshot(snap.clone(), case, &matrix, 5.).map_err(|e| e.to_string())?;
    let (mut m, report) = lift(&jm, &fresh, &j, &s, &h, f, rate_after)?;
    let mut next_state = state.clone();
    next_state.epoch = next_state
        .epoch
        .checked_add(1)
        .ok_or("frontier epoch overflow")?;
    next_state.time_s += 604800.;
    next_state.config.increment = 0;
    next_state.last_projects.clear();
    next_state.city_identity = string(&snap["identity"])?.into();
    next_state.services.push("arterial-high".into());
    let mut economic = json!({
        "schema":"q04_lexland_economic_v1", "identity":"", "epoch":next_state.epoch,
        "policy":"exchange_j50", "physical_job_snapshot":snap["identity"],
        "population":106000, "jobs_by_block":j, "service_opportunities_by_block":s,
        "freight_attraction_index_by_block":h, "freight_declared_kg_by_block":report["cargo_by_block"],
        "job_stock":sum(&j), "service_stock":sum(&s), "freight_index":sum(&h),
        "freight_declared_kg":f, "freight_response":freight_response,
        "parent_economic_identity":econ0["identity"], "prior":src.hash,
        "reserve_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "entry_gate_sha256":entry_sha, "historical_selected_source":selected,
        "scope":"persistent original atlas reserve; own completed-day observations; no housing increase"
    });
    seal(&mut economic, "identity")?;
    typed_equal(
        &read(&epoch.join("economic.json"))?,
        &economic,
        "frontier complete native economic derivation",
    )?;
    let economic_sha = pin(&epoch.join("economic.json"), pins)?;
    let stocks = stock_transition(&econ0, &economic, &allocation)?;
    let growth = json!({
        "status":"APPLIED", "growth_model":"q04_full_frontier_v1", "epoch":next_state.epoch,
        "city_identity":state.city_identity, "next_city_identity":next_state.city_identity,
        "decided_at_s":next_state.time_s, "observed_day":[state.time_s,state.time_s+H],
        "population_after":106000, "increment":0, "pending":next_state.pending,
        "economic_identity":economic["identity"], "prior":src.hash,
        "allocation_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "entry_gate_sha256":entry_sha, "freight_response":freight_response,
        "stock_transition":stocks, "preparation":preparation
    });
    typed_equal(
        &read(&epoch.join("growth.json"))?,
        &growth,
        "frontier actual slow transition",
    )?;
    next_state.chain.push(growth.clone());
    let mut mm = prepare_lineage(
        root,
        &matrix,
        case,
        &fresh,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":next_state.chain}), &base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&src.mm, &mm)?;
    mm["q04_land_choice"] = json!({
        "schema":"q04_land_choice_v1", "prior":src.hash,
        "economic_identity":economic["identity"], "economic_sha256":economic_sha,
        "reserve_sha256":allocation_sha, "reserve_origin_sha256":origin_sha,
        "joint_manifest_sha256":joint_sha, "reference_cost_s":anchor,
        "prior_cost_s":prior_cost, "transfer":report
    });
    mm["q04_full_frontier"] = json!({
        "schema":"q04_full_frontier_transition_v1", "entry_gate_sha256":entry_sha,
        "historical_selected_source":selected, "prior":src.hash,
        "initial_epoch":15, "epoch":16, "law":FRONTIER_SPEC, "step_s":5.,
        "freight_response":freight_response, "stock_transition":stocks
    });
    reseal(&mut m, &mut mm)?;
    identity(&m, &mm)?;
    typed_equal(
        &read(&epoch.join("proposal/manifest.json"))?,
        &m,
        "frontier native proposal manifest",
    )?;
    typed_equal(
        &read(&epoch.join("proposal/mm.json"))?,
        &mm,
        "frontier native proposal multimodal supply",
    )?;
    measured_preparation(
        &epoch.join("balance.execution.json"),
        r,
        BALANCE,
        vec![
            "balance".into(),
            path(&epoch.join("proposal/manifest.json"))?,
            path(&epoch.join("proposal/mm.json"))?,
            path(&epoch.join("balanced"))?,
        ],
    )?;
    let final_source = Source::read_spec(&epoch, r, FRONTIER_CASE, FRONTIER_SPEC, 5.)?;
    let bm = &final_source.m;
    let bmm = &final_source.mm;
    capacity_only(&m, bm)?;
    let cert = read(&epoch.join("balanced/update.json"))?;
    let pol = &cert["policy"];
    let tol = num(&pol["absolute_tolerance_persons"])?;
    let moved = num(&report["T_new"])?;
    require(
        pol["prior_manifest_sha256"] == pin(&epoch.join("proposal/manifest.json"), pins)?
            && pol["prior_sidecar_sha256"] == pin(&epoch.join("proposal/mm.json"), pins)?
            && cert["next_mm_identity"] == bmm["identity"]
            && pol == &bmm["work_capacity_choice"]
            && bmm["q04_land_choice"] == mm["q04_land_choice"]
            && bmm["q04_full_frontier"] == mm["q04_full_frontier"]
            && tol == 1e-10 * num(&report["work"])?
            && (num(&pol["minimum_moved_persons"])? - moved).abs() <= tol
            && (num(&pol["measured_l1_persons"])? - 2. * moved).abs() <= tol
            && transfer::excess(bm)? <= tol,
        "frontier native work capacity certificate",
    )?;
    let actual_capacity = full_q04::audit_capacity(
        &m,
        &mm,
        bm,
        bmm,
        &cert,
        pol,
        &report,
        &pin(&epoch.join("proposal/manifest.json"), pins)?,
        &pin(&epoch.join("proposal/mm.json"), pins)?,
    )?;
    economic_binding(&economic, &final_source, &snap)?;
    let execution = read(&epoch.join("day/run.execution.json"))?;
    expected_day(&epoch, r, FRONTIER_SPEC, &execution)?;
    final_source.bind_state(&mut next_state)?;
    typed_equal(
        &read(&epoch.join("state.json"))?,
        &serde_json::to_value(&next_state)?,
        "frontier full actual retained state",
    )?;
    require(
        next_state.epoch == 16
            && next_state.time_s == state.time_s + 604800.
            && next_state.chain.len() == state.chain.len() + 1
            && serde_json::to_value(&next_state.stocks)? == serde_json::to_value(&state.stocks)?
            && next_state.pending == state.pending
            && next_state.requested_inmigrants == state.requested_inmigrants,
        "frontier actual epoch and fixed housing/migration memory",
    )?;
    let post = persistent_sites(&final_source, &snap, &economic, &origin)?;
    let after = reserve_ledger(&post, &origin, &allocation)?;
    let used = i(&allocation["total"])?;
    require(
        i(&before["remaining"])?.checked_sub(used) == Some(i(&after["remaining"])?)
            && i(&before["consumed"])?.checked_add(used) == Some(i(&after["consumed"])?)
            && i(&before["cumulative_area_units"])?
                .checked_add(area_units(&sites, &from_record(&sites, &allocation)?)?)
                == Some(i(&after["cumulative_area_units"])?),
        "frontier cumulative reserve/area recurrence",
    )?;
    let expected_receipt = json!({
        "schema":"q04_full_frontier_epoch_v1", "passed":true, "epoch":16,
        "policy":"exchange_j50", "prior":src.hash, "next":final_source.hash,
        "allocation_sha256":allocation_sha, "economic_sha256":economic_sha,
        "reserve_origin_sha256":origin_sha, "entry_gate_sha256":entry_sha,
        "rate_after":rate_after, "reference_cost_s":anchor, "prior_cost_s":prior_cost,
        "stock_transition":stocks, "freight_response":freight_response, "reserve":after,
        "metrics":full_metrics(&final_source)?, "purpose_observations":purpose_observations(&final_source)?,
        "report":report, "capacity":pol, "execution":execution,
        "scope":"one actual seven-day slow epoch represented by one completed 86400s day"
    });
    typed_equal(
        &read(&epoch.join("receipt.json"))?,
        &expected_receipt,
        "frontier recomputed epoch receipt",
    )?;
    let gate = read(&dir.join("FRONTIER_GATE.json"))?;
    let expected_gate = json!({
        "schema":"metroflow-full-q04-frontier-v1", "complete_frontier_pass":true,
        "selected_policy":"exchange_j50", "initial_epoch":15, "final_epoch":16,
        "new_actual_epochs":1, "actual_full_days":2,
        "entry_gate_path":gate["entry_gate_path"], "entry_gate_sha256":entry_sha,
        "config_sha256":pin(&dir.join("config.json"), pins)?,
        "initial_source":selected, "baseline_source":completed_inventory(&baseline, &src.hash)?,
        "final_source":completed_inventory(&epoch, &final_source.hash)?,
        "origin_source":path(&origin_p)?, "baseline_manifest_source":path(&base_p)?,
        "reserve":{"origin_sha256":origin_sha,"original":before["original"],
            "before":before["remaining"],"after":after["remaining"],
            "consumed_before":before["consumed"],"consumed_after":after["consumed"],
            "cumulative_area_before_units":before["cumulative_area_units"],
            "cumulative_area_after_units":after["cumulative_area_units"],"area_scale":AREA_SCALE},
        "stock_transition":stocks, "freight_response":freight_response,
        "rate":{"before":rate_before,"after":rate_after,"fixed_reference_cost_s":anchor,"own_prior_cost_s":prior_cost},
        "baseline_metrics":expected_baseline["metrics"], "final_metrics":expected_receipt["metrics"],
        "allocation_sha256":allocation_sha, "law":FRONTIER_SPEC, "canonical_law":next_state.run_spec,
        "step_s":5., "binary_sha256":r.hashes,
        "gates":{"native_selected_entry":true,"fresh_actual_baseline":true,"retained_selected_allocation_rule":true,
            "certified_feasible_allocation":true,"persistent_original_reserve":true,"own_lagged_joint_choice":true,
            "own_freight_response":true,"fixed_housing":true,"actual_new_epoch":true,
            "full_day_source_and_fate_closure":true,"historical_inputs_preserved":true},
        "elapsed_s":gate["elapsed_s"],
        "scope":"selected frontier continuation only; full Q04 completion requires all other contract conjuncts"
    });
    num(&gate["elapsed_s"])?;
    pinned_sha(
        Path::new(string(&gate["entry_gate_path"])?),
        &entry_sha,
        pins,
    )?;
    typed_equal(
        &gate,
        &expected_gate,
        "frontier gate differs from complete raw recomputation",
    )?;
    old.unchanged()?;
    src.unchanged()?;
    final_source.unchanged()?;
    require(
        checkpoint_inventory(&cp)? == selected,
        "frontier selected input changed",
    )?;
    Ok(
        json!({"schema":"metroflow-full-q04-frontier-audit-v1","passed":true,
        "frontier_dir":dir,"gate_sha256":pin(&dir.join("FRONTIER_GATE.json"), pins)?,
        "selected_source":selected,"initial_source":src.hash,"final_source":final_source.hash,
        "initial_epoch":15,"final_epoch":16,"new_actual_epochs":1,"actual_full_days":2,
        "reserve_before":before,"reserve_after":after,"stock_transition":stocks,
        "rate_model":"existing transfer::rate, retained frontier anchor","rate_before":rate_before,
        "rate_after":rate_after,"allocation_recomputed_from_actual_own_prior":true,
        "proposal_and_full_slow_state_recomputed":true,"actual_continuous_capacity":actual_capacity,
        "full_q04_completion":false}),
    )
}

fn expected_day(ep: &Path, r: &Runner, spec: &str, v: &Value) -> R<()> {
    require(
        v["bin"] == ENGINE
            && v["sha256"] == r.hashes[ENGINE]
            && v["args"]
                == json!([
                    path(&ep.join("balanced/manifest.json"))?,
                    "86400",
                    path(&ep.join("day/day.json"))?,
                    "0,28800,86400",
                    format!("{spec};mm={}", path(&ep.join("balanced/mm.json"))?)
                ])
            && v["exit"].as_i64() == Some(0)
            && num(&v["wall_s"])? <= 7200.
            && count(&v["peak_rss_bytes"])? <= CAP
            && count(&v["child_pid"])? > 0
            && count(&v["started_unix_ns"])? > 0
            && v["observation_environment"] == json!([]),
        "frontier fresh actual full-day invocation",
    )
}

#[derive(Clone, Debug)]
struct Interval {
    start: u64,
    end: u64,
    slot: Option<u64>,
    id: String,
}
fn interval(v: &Value) -> R<Interval> {
    let start = count(&v["started_unix_ns"])?;
    let pid = count(&v["child_pid"])?;
    let wall = num(&v["wall_s"])?;
    require(
        start > 0 && pid > 0 && wall > 0. && wall <= 7200.,
        "physical process time domain",
    )?;
    let ns = (wall * 1e9).ceil();
    require(
        ns.is_finite() && ns <= u64::MAX as f64,
        "physical interval overflow",
    )?;
    Ok(Interval {
        start,
        end: start
            .checked_add(ns as u64)
            .ok_or("physical interval overflow")?,
        slot: v["physical_slot"]["index"].as_u64(),
        id: format!("{start}:{pid}"),
    })
}
fn overlap_bound(intervals: &[Interval]) -> R<u64> {
    let mut events = Vec::new();
    let mut ids = BTreeSet::new();
    let mut by_slot: BTreeMap<u64, Vec<&Interval>> = BTreeMap::new();
    for v in intervals {
        require(
            v.end > v.start && ids.insert(v.id.clone()),
            "duplicate/inverted physical process interval",
        )?;
        events.push((v.start, 1i64));
        events.push((v.end, -1i64));
        if let Some(s) = v.slot {
            require(s < 2, "physical slot outside two-slot domain")?;
            by_slot.entry(s).or_default().push(v);
        }
    }
    events.sort(); // End (-1) precedes start (+1) at an exact tie.
    let (mut active, mut max) = (0i64, 0i64);
    for (_, delta) in events {
        active += delta;
        require(
            (0..=2).contains(&active),
            "more than two owned physical process intervals overlap",
        )?;
        max = max.max(active);
    }
    require(active == 0, "unclosed physical interval")?;
    for (_, mut runs) in by_slot {
        runs.sort_by_key(|x| x.start);
        for p in runs.windows(2) {
            require(
                p[0].end <= p[1].start,
                "same physical slot used by overlapping processes",
            )?;
        }
    }
    Ok(max as u64)
}
fn usage(p: &Path, pins: &mut Pins) -> R<(f64, f64, u64, String)> {
    pin(p, pins)?;
    let text = fs::read_to_string(p)?;
    let line = text
        .lines()
        .last()
        .ok_or("empty unfinished resource record")?;
    let a: Vec<&str> = line.split_whitespace().collect();
    require(
        a.len() == 3,
        "resource record must end with GNU time user/system/maxRSS",
    )?;
    let u: f64 = a[0].parse()?;
    let s: f64 = a[1].parse()?;
    let rss = a[2]
        .parse::<u64>()?
        .checked_mul(1024)
        .ok_or("RSS overflow")?;
    require(
        u.is_finite() && u >= 0. && s.is_finite() && s >= 0. && rss > 0 && rss <= CAP,
        "resource record finite CPU/RSS limit",
    )?;
    Ok((u, s, rss, text))
}
fn limited(v: &Value, measured_rss: u64) -> R<()> {
    require(
        num(&v["wall_s"])? <= 7200.
            && count(&v["peak_rss_bytes"])? == measured_rss
            && measured_rss <= CAP,
        "actual child wall/RSS cap",
    )?;
    require(
        v.as_object().is_some_and(|o| o.contains_key("exit"))
            && (v["exit"].is_i64() || v["exit"].is_null()),
        "child exit status domain",
    )
}

fn failed_child_evidence(exit: &Value, stderr: &[u8], usage: &str) -> R<()> {
    require(
        exit.as_i64() != Some(0) && (exit.is_i64() || exit.is_null()),
        "a successful process cannot use failed-child evidence",
    )?;
    let observed_termination = usage.lines().any(|line| {
        [
            "Command terminated by signal ",
            "Command exited with non-zero status ",
        ]
        .iter()
        .any(|prefix| {
            line.strip_prefix(prefix)
                .and_then(|tail| tail.trim().parse::<u64>().ok())
                .is_some_and(|code| code > 0)
        })
    });
    require(
        !stderr.is_empty() || observed_termination,
        "failed physical attempt lacks stderr or authenticated GNU-time termination evidence",
    )
}
fn physical_paths(v: &Value) -> R<(PathBuf, PathBuf)> {
    let a = array(&v["args"], "physical argv")?;
    let (m, out) = if a.first().is_some_and(|x| x == "--save" || x == "--resume") {
        require(a.len() == 6, "restart process argv")?;
        (&a[1], &a[5])
    } else {
        require(a.len() == 5, "physical day argv")?;
        (&a[0], &a[2])
    };
    Ok((PathBuf::from(string(m)?), PathBuf::from(string(out)?)))
}
fn slot_domain(v: &Value, raw: &Path) -> R<()> {
    let s = &v["physical_slot"];
    let ix = count(&s["index"])?;
    require(
        s["schema"] == "metroflow-physical-slot-v1"
            && ix < 2
            && s["limit"] == 2
            && s["mechanism"] == "linux-flock-exclusive-inherited-stdin"
            && s["queue_wait_s"] == v["queue_wait_s"],
        "physical lease admission evidence",
    )?;
    num(&v["queue_wait_s"])?;
    same_path(
        &s["file"],
        &raw.join(format!("physical_slots/slot_{ix}.lock")),
        "shared physical lock namespace",
    )?;
    Ok(())
}
fn proc_status_u64(text: &str, key: &str) -> R<u64> {
    let row = text
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}:")))
        .ok_or("missing kernel process telemetry")?;
    Ok(row
        .split_whitespace()
        .next()
        .ok_or("empty kernel process telemetry")?
        .parse()?)
}
fn legacy_and_negative(root: &Path, raw: &Path, pins: &mut Pins) -> R<(Value, Vec<Value>, u64)> {
    let interruption = raw.join("v1_interruption.json");
    pinned_sha(
        &interruption,
        "5d077b8aed426c412215485aa8fcf0ed1f5f491febfccfe351227aa010ba1a6b",
        pins,
    )?;
    pinned_sha(
        &raw.join("controller_pauses.jsonl"),
        "352ee7ae34b414b3b86ac4026ec2f9b10339ac56e68efb5c52121ea9905d8603",
        pins,
    )?;
    let v = read(&interruption)?;
    require(
        v["schema"] == "metroflow-preserved-interrupted-attempt-v1"
            && v["controller_pid"] == 2866042
            && v["physical_pids"] == json!([2935501])
            && v["utc"] == "2026-12-04T11:19:05.102075+00:00"
            && v["science_pass"] == false
            && v["source_and_outputs_deleted"] == false,
        "preserved v1 interruption identity",
    )?;
    // Exact conversion of the pinned UTC timestamp, not an inferred child start.
    let signal_ns = 1796383145102075000u64;
    let procs = array(
        &v["owned_processes"],
        "preserved interrupted process family",
    )?;
    let controller = procs
        .iter()
        .find(|x| x["pid"] == 2866042)
        .ok_or("v1 controller telemetry")?;
    let engine = procs
        .iter()
        .find(|x| x["pid"] == 2935501)
        .ok_or("v1 interrupted engine telemetry")?;
    let timer = procs
        .iter()
        .find(|x| x["pid"] == 2935499)
        .ok_or("v1 actual timeout/prlimit chain")?;
    let controller_wall = num(&controller["conservative_wall_upper_s_at_signal"])?;
    let river_wall = num(&engine["conservative_wall_upper_s_at_signal"])?;
    require(
        controller_wall < 7200.
            && river_wall < controller_wall
            && controller["state"] == "T"
            && engine["parent"] == 2935500
            && timer["parent"] == controller["pid"],
        "v1 conservative family/lifetime bounds",
    )?;
    let c03 = root.join("artifacts/qim_q04_entry_closure_20261204/C03");
    pinned_sha(
        &c03.join("C03_binary_receipt.json"),
        "1a3f46a384bbb5cbb60978ea8cf28d1c944cc54886554f71a99ec22fecf39a21",
        pins,
    )?;
    pinned_sha(
        &c03.join("scheduler_test_receipt.json"),
        "61982d64a9270bfd8972b3175d816533d68eab27682ae66e77f231493c57308a",
        pins,
    )?;
    let binary = read(&c03.join("C03_binary_receipt.json"))?;
    let scheduler = read(&c03.join("scheduler_test_receipt.json"))?;
    require(
        binary["binaries"][ENGINE] == C03_ENGINE
            && binary["binaries"]["metroflow-qim-luti"] == C03_CONTROLLER
            && binary["controller_source"] == scheduler["source_sha256"]
            && scheduler["build_exit"] == 0
            && scheduler["run_exit"] == 0,
        "v1 two-worker producer/test provenance",
    )?;
    pinned_sha(
        Path::new(string(&scheduler["harness"])?),
        string(&scheduler["harness_sha256"])?,
        pins,
    )?;
    pinned_sha(
        &raw.join("bin_c03/metroflow-qim-luti"),
        C03_CONTROLLER,
        pins,
    )?;
    pinned_sha(&raw.join("bin_c03/metroflow-qim-run"), C03_ENGINE, pins)?;
    let ca = array(&controller["argv"], "v1 controller argv")?;
    require(
        ca.len() == 9
            && ca[0] == path(&raw.join("bin_c03/metroflow-qim-luti"))?
            && ca[1] == "full-q04"
            && ca[2] == "suite"
            && ca[8] == path(&raw.join("campaign_v1"))?,
        "v1 source-bound bounded scheduler",
    )?;
    require(
        fs::read_to_string(raw.join("campaign_v1.log.exit"))?.trim() == "143",
        "v1 signal termination preserved",
    )?;
    pin(&raw.join("campaign_v1.log"), pins)?;
    pin(&raw.join("campaign_v1.log.exit"), pins)?;

    let mut attempts = Vec::new();
    let valley = raw.join("campaign_v1/long_valley/epoch_1");
    let vr = Runner::new(&raw.join("bin_c03"))?;
    let src = Source::read_spec(&valley, &vr, "valley_weekday_s7", FRONTIER_SPEC, 5.)?;
    let (vu, vs, vrss, _) = usage(&valley.join("day/run.rusage"), pins)?;
    pinned_sha(
        &valley.join("day/run.rusage"),
        "11722628557b15c965f6fc0b09972c02b6f2f9638f903f813cbae1a09e23edf1",
        pins,
    )?;
    require(
        !valley.join("day/run.execution.json").exists()
            && num(&src.day["wall_s"])? <= controller_wall
            && count(&src.day["peak_rss_bytes"])? <= vrss
            && num(&src.day["threads"])? == 1.,
        "completed v1 Valley bound from own day, rusage and controller lifetime",
    )?;
    let env = read_pin(&raw.join("campaign_v1/long_valley/job.json"), pins)?;
    require(
        env["controller_sha256"] == C03_CONTROLLER
            && env["executables"][ENGINE] == C03_ENGINE
            && env["contract_sha256"] == V1_SHA,
        "Valley interrupted-parent source binding",
    )?;
    for f in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "day/day.json",
        "day/access_0.json",
    ] {
        pin(&valley.join(f), pins)?;
    }
    attempts.push(json!({"kind":"completed_physical_child_parent_paused_before_receipt",
        "epoch_dir":valley,"source":src.hash,"child_pid":Value::Null,"started_unix_ns":Value::Null,
        "actual_day_wall_s":src.day["wall_s"],"wall_upper_s":controller_wall,
        "wall_upper_basis":"entire observed original parent lifetime; child identity from own manifest/MM/day/access and rusage",
        "peak_rss_bytes":vrss,"engine_threads":1,"user_cpu_s":vu,"system_cpu_s":vs,
        "external_exit":Value::Null,"scientific_day_completed":true,
        "independent_process_count":1,"exact_start_or_pid_invented":false}));
    let river = raw.join("campaign_v1/long_river/epoch_1");
    let expected_engine = vec![
        path(&raw.join("bin_c03/metroflow-qim-run"))?,
        path(&river.join("balanced/manifest.json"))?,
        "86400".into(),
        path(&river.join("day/day.json"))?,
        "0,28800,86400".into(),
        format!(
            "{FRONTIER_SPEC};mm={}",
            path(&river.join("balanced/mm.json"))?
        ),
    ];
    require(
        engine["argv"] == json!(expected_engine),
        "interrupted River actual input argv",
    )?;
    let mut expected_timer: Vec<String> = vec![
        "/usr/bin/time".into(),
        "-f".into(),
        "%U %S %M".into(),
        "-o".into(),
        path(&river.join("day/run.rusage"))?,
        "/usr/bin/timeout".into(),
        "--kill-after=10s".into(),
        "7200".into(),
        "/usr/bin/prlimit".into(),
        format!("--as={CAP}"),
        "--".into(),
    ];
    expected_timer.extend(expected_engine);
    require(
        timer["argv"] == json!(expected_timer),
        "interrupted actual enforced wall/address-space chain",
    )?;
    let (ru, rs, rrss, rt) = usage(&river.join("day/run.rusage"), pins)?;
    pinned_sha(
        &river.join("day/run.rusage"),
        "9f676581269a9edf76faa3d6248202bdf3f8ff7a83dbd139f47154ae214886f1",
        pins,
    )?;
    let status = string(&engine["status"])?;
    let hwm = proc_status_u64(status, "VmHWM")?
        .checked_mul(1024)
        .ok_or("kernel HWM overflow")?;
    let vm = proc_status_u64(status, "VmPeak")?
        .checked_mul(1024)
        .ok_or("kernel address-space overflow")?;
    require(
        rt.starts_with("Command terminated by signal 15\n")
            && hwm == rrss
            && rrss <= CAP
            && vm <= CAP
            && proc_status_u64(status, "Threads")? == 1
            && !river.join("day/day.json").exists()
            && !river.join("day/run.execution.json").exists(),
        "preserved interrupted River signal15 and actual resource bounds",
    )?;
    pin(&river.join("balanced/manifest.json"), pins)?;
    pin(&river.join("balanced/mm.json"), pins)?;
    attempts.push(
        json!({"kind":"interrupted_physical_child","epoch_dir":river,"signal":15,
        "child_pid":engine["pid"],"started_unix_ns":Value::Null,
        "wall_upper_s":river_wall,"wall_upper_basis":v["wall_bound_note"],
        "peak_rss_bytes":rrss,"address_space_peak_bytes":vm,"engine_threads":1,
        "user_cpu_s":ru,"system_cpu_s":rs,"independent_process_count":1,
        "scientific_day_completed":false,"interruption_record_sha256":pin(&interruption,pins)?,
        "exact_start_invented":false,"actual_enforced_argv":timer["argv"]}),
    );
    let redp = raw.join("C01_RED/receipt.json");
    pinned_sha(
        &redp,
        "f99f5bf6591b5cb790444bfa5c4ebb612696442de2f5df48f6a123e4e51726b9",
        pins,
    )?;
    let red = read(&redp)?;
    require(
        red["schema"] == "q04-C01-actual-red-v1"
            && red["exit"] == 1
            && string(&red["stderr"])?
                .contains("requires source=causal, admit=offer, fixed routing")
            && num(&red["wall_s"])? <= 7200.
            && !raw.join("C01_RED/day.json").exists(),
        "preserved actual unsupported-law rejection before simulation",
    )?;
    let ra = array(&red["args"], "C01 RED argv")?;
    require(ra.len() == 6, "C01 RED exact native argv")?;
    pinned_sha(
        Path::new(string(&ra[0])?),
        string(&red["engine_sha256"])?,
        pins,
    )?;
    pinned_sha(
        Path::new(string(&ra[1])?),
        string(&red["manifest_sha256"])?,
        pins,
    )?;
    let mm = string(&ra[5])?.rsplit_once(";mm=").ok_or("C01 MM argv")?.1;
    pinned_sha(Path::new(mm), string(&red["mm_sha256"])?, pins)?;
    pin(&raw.join("C01_RED/stderr"), pins)?;
    pin(&raw.join("C01_RED/stdout"), pins)?;
    attempts.push(json!({"kind":"native_configuration_rejection_before_physical_simulation",
        "receipt_path":redp,"receipt_sha256":pin(&redp,pins)?,"exit":1,"wall_s":red["wall_s"],
        "peak_rss_bytes":Value::Null,"started_unix_ns":Value::Null,"child_pid":Value::Null,
        "physical_simulation_started":false,"physical_process_count":0,"native_attempt_count":1,
        "resource_evidence_scope":"measured process wall only; no RSS/thread measurement fabricated for the pre-simulation parser rejection",
        "rejection":red["stderr"],"failure_preserved":true}));
    let contract = read(&root.join(CONTRACT_REL))?;
    let negative_path =
        root.join("artifacts/qim_q04_entry_closure_20261204/C05/V1_NEGATIVE_WITNESS.json");
    let negative = read_pin(&negative_path, pins)?;
    typed_equal(
        &negative,
        &contract["research_revision"]["v1_negative"],
        "prospective v2 keeps the original v1 negative",
    )?;
    pinned_sha(
        &raw.join("witness_deadzone_analysis/result.json"),
        string(&negative["native_check_sha256"])?,
        pins,
    )?;
    pinned_sha(
        &raw.join("witness_deadzone_analysis/DEADZONE_PROOF.md"),
        string(&negative["proof_sha256"])?,
        pins,
    )?;
    let check = read(&raw.join("witness_deadzone_analysis/result.json"))?;
    require(
        check["schema"] == "metroflow-full-q04-v1-native-deadzone-check-v1"
            && check["physical_days_launched"] == 0
            && check["full_q04_completion"] == false
            && negative["complete_q04_pass"] == false
            && negative["observed_witness_updates"] == 0
            && negative["service_request_factorial_interaction_exact"] == 0
            && negative["road_offer_factorial_interaction_exact"] == 0,
        "negative witness retains exact original scope",
    )?;
    for arm in array(&check["arms"], "v1 native dead-zone arithmetic")? {
        require(
            array(&arm["first12"], "v1 synthetic rate iterations")?.len() == 12
                && arm["endpoint_rounded"] == json!([15450., 15450.]),
            "v1 quantized interval endpoints",
        )?;
        for row in array(&arm["first12"], "v1 synthetic rate iterations")? {
            require(
                row["manifest_exactly_unchanged"] == true
                    && num(&row["integer_requested"])? == 15450.,
                "v1 actual deterministic fixed manifest checks",
            )?;
        }
    }
    Ok((
        json!({"negative_witness":negative,"negative_file_sha256":pin(&negative_path,pins)?,
        "interruption_record_sha256":pin(&interruption,pins)?,"controller_pause_sha256":pin(&raw.join("controller_pauses.jsonl"),pins)?,
        "legacy_scheduler_upper_bound":2,"legacy_scheduler_producer_sha256":C03_CONTROLLER,
        "legacy_scheduler_test_sha256":pin(&c03.join("scheduler_test_receipt.json"),pins)?,
        "historical_incomplete_process_evidence_classified":true,
        "no_unexecuted_v1_day_counted":true}),
        attempts,
        signal_ns,
    ))
}

fn active_owned_physics(raw: &Path) -> R<Vec<Value>> {
    let mut active = Vec::new();
    for e in fs::read_dir("/proc")? {
        let e = e?;
        if !e
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|c| c.is_ascii_digit())
        {
            continue;
        }
        let Ok(bytes) = fs::read(e.path().join("cmdline")) else {
            continue;
        };
        let argv: Vec<String> = bytes
            .split(|b| *b == 0)
            .filter(|x| !x.is_empty())
            .map(|x| String::from_utf8_lossy(x).into_owned())
            .collect();
        if argv
            .first()
            .is_some_and(|x| Path::new(x).file_name().is_some_and(|x| x == ENGINE))
            && argv
                .iter()
                .any(|x| x.starts_with(&format!("{}/", raw.display())))
        {
            active.push(json!({"pid":e.file_name().to_string_lossy(),"argv":argv}));
        }
    }
    Ok(active)
}

fn resource_walk(p: &Path, files: &mut Vec<PathBuf>) -> R<()> {
    for entry in fs::read_dir(p)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            let file = entry.path();
            let name = entry.file_name();
            let known_executable = name.to_str().is_some_and(|n| {
                [ENGINE, UPDATE, BALANCE, "metroflow-qim-luti", "metroflow"].contains(&n)
            });
            let target = fs::metadata(&file)?;
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                target.permissions().mode() & 0o111 != 0
            };
            #[cfg(not(unix))]
            let executable = false;
            require(
                known_executable && target.is_file() && executable,
                &format!(
                    "symlink can hide uncounted physical evidence: {}",
                    file.display()
                ),
            )?;
            continue;
        }
        if kind.is_dir() {
            resource_walk(&entry.path(), files)?;
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
    Ok(())
}
fn execution_files(raw: &Path) -> R<Vec<PathBuf>> {
    let mut files = Vec::new();
    resource_walk(raw, &mut files)?;
    files.retain(|p| {
        p.file_name().is_some_and(|n| {
            let n = n.to_string_lossy();
            n.ends_with(".execution.json") || n.ends_with(".rusage")
        })
    });
    files.sort();
    Ok(files)
}
fn resource_census(root: &Path, raw: &Path, pins: &mut Pins) -> R<Value> {
    require(
        active_owned_physics(raw)?.is_empty(),
        "completion attempted while an owned physical child is active",
    )?;
    let (negative, historical, signal_ns) = legacy_and_negative(root, raw, pins)?;
    let files = execution_files(raw)?;
    let mut processes: BTreeMap<String, Value> = BTreeMap::new();
    let mut process_file_sha: BTreeMap<String, String> = BTreeMap::new();
    let mut physical_execution_files: BTreeMap<String, Value> = BTreeMap::new();
    let mut physical = Vec::new();
    let mut preparation = Vec::new();
    let mut legacy_intervals = Vec::new();
    let mut modern_intervals = Vec::new();
    let v1dir = raw.join("campaign_v1");
    let mut accounted_usage = BTreeSet::new();
    for p in &files {
        if !p
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with(".execution.json"))
        {
            continue;
        }
        let rec = read_pin(p, pins)?;
        let bin = string(&rec["bin"])?;
        require(
            [ENGINE, UPDATE, BALANCE, "metroflow-qim-luti"].contains(&bin),
            "uncatalogued native execution type",
        )?;
        let execution_sha = pin(p, pins)?;
        let original_file = if bin == ENGINE {
            let original = inferred_execution_path(&rec)?.canonicalize()?;
            require(
                original.starts_with(raw),
                "original physical execution escapes canonical RAW",
            )?;
            pinned_sha(&original, &execution_sha, pins)?;
            typed_equal(
                &read_pin(&original, pins)?,
                &rec,
                "copied execution record differs from original",
            )?;
            original
        } else {
            p.canonicalize()?
        };
        let base = path(&original_file)?
            .strip_suffix(".execution.json")
            .ok_or("execution suffix")?
            .to_owned();
        let usage_p = PathBuf::from(format!("{base}.rusage"));
        let (cpu_user, cpu_system, rss, usage_text) = usage(&usage_p, pins)?;
        accounted_usage.insert(usage_p.canonicalize()?);
        limited(&rec, rss)?;
        let int = interval(&rec)?;
        if bin == ENGINE {
            let canonical = p.canonicalize()?;
            require(
                canonical.starts_with(raw),
                "physical execution evidence escapes RAW census",
            )?;
            physical_execution_files.insert(
                path(&canonical)?,
                json!({
                    "sha256":execution_sha,"process_identity":int.id
                }),
            );
        }
        if let Some(old) = processes.get(&int.id) {
            require(
                process_file_sha.get(&int.id) == Some(&execution_sha),
                "duplicate physical/native process records must retain identical file bytes",
            )?;
            typed_equal(
                old,
                &rec,
                "same PID/start identity has inconsistent duplicate execution records",
            )?;
            continue;
        }
        process_file_sha.insert(int.id.clone(), execution_sha);
        processes.insert(int.id.clone(), rec.clone());
        if bin != ENGINE {
            preparation.push(json!({"execution":p,"sha256":pin(p,pins)?,"bin":bin,
                "process_identity":int.id,"exit":rec["exit"],"wall_s":rec["wall_s"],
                "peak_rss_bytes":rss,"user_cpu_s":cpu_user,"system_cpu_s":cpu_system}));
            continue;
        }
        let is_old = original_file.starts_with(&v1dir);
        let parity = original_file == raw.join("optimizer_parity_valley/day/run.execution.json");
        require(
            rec["sha256"] == if is_old { C03_ENGINE } else { ENGINE_SHA_EXACT },
            "physical attempt must bind its actual frozen executable",
        )?;
        if is_old {
            require(
                int.end <= signal_ns,
                "completed v1 child extends beyond preserved interruption",
            )?;
            legacy_intervals.push(int.clone());
        } else {
            require(
                int.start > signal_ns,
                "modern physical attempt overlaps incompletely timed v1 family",
            )?;
            if !parity {
                slot_domain(&rec, raw)?;
            }
            modern_intervals.push(int.clone());
        }
        let (manifest, output) = physical_paths(&rec)?;
        require(
            output.starts_with(raw),
            "physical output outside owned RAW census",
        )?;
        let manifest_sha = pin(&manifest, pins)?;
        let mut output_hash = Value::Null;
        let mut threads = json!({"value":1,"basis":"frozen single-worker native physical engine"});
        if output.exists() {
            let day = read_pin(&output, pins)?;
            require(
                day["manifest_sha256"] == manifest_sha
                    && day["executable_sha256"] == rec["sha256"]
                    && num(&day["wall_s"])? <= num(&rec["wall_s"])?
                    && count(&day["peak_rss_bytes"])? <= rss,
                "physical output actual identity/resource binding",
            )?;
            if day["schema"] == "metroflow_qim_receipt_v1" {
                require(num(&day["threads"])? == 1., "physical engine thread limit")?;
                threads = json!({"value":1,"basis":"actual day report and frozen engine"});
            } else {
                require(
                    day["schema"] == "metroflow_qim_restart_receipt_v1",
                    "unknown physical receipt type",
                )?;
            }
            output_hash = json!(pin(&output, pins)?);
        } else {
            require(
                rec["exit"].as_i64() != Some(0),
                "successful physical child missing its output",
            )?;
            let stderr = PathBuf::from(format!("{base}.stderr"));
            pin(&stderr, pins)?;
            failed_child_evidence(&rec["exit"], &fs::read(&stderr)?, &usage_text)?;
        }
        physical.push(json!({"execution":original_file,"execution_sha256":pin(&original_file,pins)?,
            "process_identity":int.id,"child_pid":rec["child_pid"],"started_unix_ns":rec["started_unix_ns"],
            "bin_sha256":rec["sha256"],"args":rec["args"],"exit":rec["exit"],
            "wall_s":rec["wall_s"],"peak_rss_bytes":rss,"threads":threads,
            "user_cpu_s":cpu_user,"system_cpu_s":cpu_system,"output_sha256":output_hash,
            "physical_slot":rec["physical_slot"],"queue_wait_s":rec["queue_wait_s"],
            "bound_kind":"measured child envelope and GNU time RSS",
            "historical_v1":is_old,"independent_process_count":1}));
    }
    // Two historical missing external receipts are supported by pinned process
    // telemetry and actual output/rusage. No other absent receipt is waived.
    for p in &files {
        if p.extension().is_none_or(|x| x != "rusage") {
            continue;
        }
        if accounted_usage.contains(&p.canonicalize()?) {
            continue;
        }
        let execution = p.with_extension("execution.json");
        if execution.exists() {
            let canonical = execution.canonicalize()?;
            if let Some(file) = physical_execution_files.get(&path(&canonical)?) {
                let id = string(&file["process_identity"])?;
                let record = processes.get(id).ok_or("copied rusage process")?;
                let original_execution = inferred_execution_path(record)?.canonicalize()?;
                let original_usage = PathBuf::from(format!(
                    "{}.rusage",
                    path(&original_execution)?
                        .strip_suffix(".execution.json")
                        .ok_or("original usage suffix")?
                ));
                pinned_sha(p, &pin(&original_usage, pins)?, pins)?;
                let (_, _, rss, _) = usage(p, pins)?;
                limited(record, rss)?;
                continue;
            }
        }
        let relative = p.strip_prefix(raw)?;
        require(
            relative == Path::new("campaign_v1/long_valley/epoch_1/day/run.rusage")
                || relative == Path::new("campaign_v1/long_river/epoch_1/day/run.rusage")
                || relative == Path::new("entry_native.rusage"),
            &format!("unaccounted or unfinished native attempt: {}", p.display()),
        )?;
        if relative == Path::new("entry_native.rusage") {
            let (u, s, rss, _) = usage(p, pins)?;
            preparation.push(json!({"kind":"historical_read_only_entry_audit","rusage":p,
                "user_cpu_s":u,"system_cpu_s":s,"peak_rss_bytes":rss,"physical_process_count":0}));
        }
    }
    let observed_old_max = overlap_bound(&legacy_intervals)?;
    let modern_max = overlap_bound(&modern_intervals)?;
    require(
        observed_old_max <= 2 && modern_max <= 2,
        "owned physical concurrency bound",
    )?;
    // Live telemetry is independent corroboration of real fd0 lease inheritance.
    let telemetry = raw.join("v2_live_process_samples.jsonl");
    let mut telemetry_rows = 0usize;
    if telemetry.exists() {
        pin(&telemetry, pins)?;
        for line in fs::read_to_string(&telemetry)?.lines() {
            let v: Value = serde_json::from_str(line)?;
            let a = array(
                &v["active_physical_processes"],
                "live physical process sample",
            )?;
            require(a.len() <= 2, "observed more than two physical children")?;
            let mut slots = BTreeSet::new();
            for p in a {
                require(p["Threads"] == "1", "actual sampled engine thread count")?;
                let rss = string(&p["VmHWM"])?
                    .split_whitespace()
                    .next()
                    .ok_or("HWM")?
                    .parse::<u64>()?
                    .checked_mul(1024)
                    .ok_or("HWM overflow")?;
                require(rss <= CAP, "actual sampled engine RSS")?;
                let slot = string(&p["stdin"])?;
                require(
                    (slot == path(&raw.join("physical_slots/slot_0.lock"))?
                        || slot == path(&raw.join("physical_slots/slot_1.lock"))?)
                        && slots.insert(slot),
                    "actual sampled inherited stdin lease",
                )?;
            }
            telemetry_rows += 1;
        }
    }
    require(
        active_owned_physics(raw)?.is_empty() && execution_files(raw)? == files,
        "physical attempt census changed or remains active",
    )?;
    let completed = physical.iter().filter(|p| p["exit"] == 0).count() + 1; // measured Valley completed day
    let failed = physical.iter().filter(|p| p["exit"] != 0).count() + 1; // preserved River SIG15
    let wall_measured: f64 = physical.iter().map(|p| p["wall_s"].as_f64().unwrap()).sum();
    let mut peak = physical
        .iter()
        .map(|p| p["peak_rss_bytes"].as_u64().unwrap())
        .max()
        .unwrap_or(0);
    for p in &historical {
        if let Some(rss) = p["peak_rss_bytes"].as_u64() {
            peak = peak.max(rss);
        }
    }
    let historical_upper: f64 = historical
        .iter()
        .filter_map(|x| x["wall_upper_s"].as_f64())
        .sum();
    Ok(
        json!({"schema":"metroflow-full-q04-resource-census-v1","passed":true,
        "scope":"all recorded owned physical attempts in closure RAW, including rejected/interrupted v1; historical nodewait resources separately recomputed in the prerequisite",
        "max_concurrent_physical_children":2,"legacy_observed_interval_max":observed_old_max,
        "legacy_certified_scheduler_upper":2,"modern_measured_interval_max":modern_max,
        "modern_two_slot_enforcement":"Linux exclusive flock inherited via child stdin; frozen Runner and actual fd0 samples",
        "actual_live_telemetry_rows":telemetry_rows,"active_physical_children_at_close":0,
        "physical_attempts":physical.len()+2,"completed_physical_attempts":completed,
        "failed_or_interrupted_physical_attempts":failed,"pre_simulation_native_rejections":1,
        "native_attempts_including_preparation":physical.len()+3+preparation.len(),
        "child_wall_limit_s":7200,"child_address_space_bytes":CAP,"child_rss_limit_bytes":CAP,
        "engine_threads":1,"peak_measured_physical_rss_bytes":peak,
        "sum_measured_physical_wall_s":wall_measured,
        "additional_historical_physical_wall_upper_s":historical_upper,
        "sum_physical_wall_conservative_upper_s":wall_measured+historical_upper,
        "queue_time_is_separate":true,"actual_attempts":physical,
        "physical_execution_files":physical_execution_files,
        "historical_missing_receipt_evidence":historical,"nonphysical_native_children":preparation,
        "historical_failure_preservation":negative,"no_missing_pid_or_time_invented":true,
        "failed_attempts_erased":false,"resource_scope_does_not_imply_scientific_pass_of_failed_days":true}),
    )
}

fn complete_campaign_domain(audit: &Value, campaign: &Path) -> R<BTreeMap<String, Value>> {
    require(audit["schema"] == "full_q04_native_all_epoch_audit_v1"
        && audit["contract_sha256"] == CONTRACT_SHA && audit["passed"] == true
        && audit["coverage"] == 13 && audit["native_allocation_recomputed"] == true
        && audit["declared_original_controller_sha256"] == PRODUCER_SHA
        && audit["original_controller_sha256"] == PRODUCER_SHA
        && audit["physical_binaries"][ENGINE] == ENGINE_SHA_EXACT,
        "complete original-producer all-epoch audit required; a prefix/prerequisite is insufficient")?;
    same_path(
        &audit["campaign"],
        campaign,
        "all-epoch audit campaign identity",
    )?;
    let mut result = BTreeMap::new();
    for row in array(&audit["jobs"], "complete campaign jobs")? {
        let id = string(&row["job"]["id"])?;
        let (updates, kind) = if id.starts_with("long_") {
            require(
                ["long_valley", "long_river", "long_coastal"].contains(&id),
                "unknown long campaign",
            )?;
            (26u64, "long")
        } else if id.starts_with("sensitivity_") {
            let i: u64 = id
                .strip_prefix("sensitivity_")
                .ok_or("sensitivity id")?
                .parse()?;
            require((1..=6).contains(&i), "sensitivity census")?;
            (3, "sensitivity")
        } else {
            require(
                [
                    "witness_h0a0",
                    "witness_h0a1",
                    "witness_h1a0",
                    "witness_h1a1",
                ]
                .contains(&id),
                "unknown witness arm",
            )?;
            (12, "witness")
        };
        require(
            row["job"]["kind"] == kind
                && count(&row["job"]["updates"])? == updates
                && row["job"]["contract_sha256"] == CONTRACT_SHA
                && row["passed"] == true,
            "complete required job configuration",
        )?;
        let rows = array(&row["rows"], "actual reconstructed epoch rows")?;
        require(
            rows.len() == updates as usize + 1,
            "missing required actual slow epochs",
        )?;
        for (n, row) in rows.iter().enumerate() {
            require(
                count(&row["n"])? == n as u64,
                "duplicate/reordered slow epoch",
            )?;
        }
        let end = campaign.join(id).join(format!("epoch_{updates}"));
        same_path(&row["final_epoch_dir"], &end, "actual required final epoch")?;
        typed_equal(
            &row["final_source"],
            &rows.last().ok_or("empty slow path")?["source"],
            "all-epoch final source",
        )?;
        if kind == "long" {
            require(
                count(&row["memory"]["n_eff"])? == 26
                    && num(&row["memory"]["initial_weight_upper"])? < 1e-3,
                "26 actual service observations and retained-memory premise",
            )?;
        }
        require(
            result.insert(id.to_owned(), row.clone()).is_none(),
            "duplicate campaign job",
        )?;
    }
    require(
        result.len() == 13,
        "three long, six sensitivity, four witness coverage",
    )?;
    Ok(result)
}
fn final_binding(
    receipt: &Value,
    job: &str,
    index: u64,
    case: &str,
    expected_source: &Value,
) -> R<()> {
    require(
        receipt["contract_sha256"] == CONTRACT_SHA
            && receipt["passed"] == true
            && receipt["case"] == case
            && receipt["epoch_binding"]["job_id"] == job
            && count(&receipt["epoch_binding"]["update_index"])? == index,
        "physical verification bound to wrong city/arm/final epoch",
    )?;
    typed_equal(
        &receipt["source"],
        expected_source,
        "physical final source differs from complete slow trajectory",
    )?;
    require(
        receipt["schema"] == PHYSICAL_SCHEMA
            || (job == "witness_h0a1" && receipt["schema"] == ALIAS_SCHEMA),
        "unsupported final-arm physical proof or alias direction",
    )
}
fn repetition_ids(receipt: &Value) -> R<Vec<String>> {
    let alias = receipt["schema"] == ALIAS_SCHEMA;
    let a = if alias {
        array(
            &receipt["shared_actual_processes"],
            "alias shared process identities",
        )?
    } else {
        array(
            &receipt["three_independent_processes"],
            "three actual complete physical processes",
        )?
    };
    require(
        a.len() == 3,
        "three actual per-input independent processes required",
    )?;
    if alias {
        require(
            receipt["independent_process_count"] == 3 && receipt["new_physical_processes"] == 0,
            "alias cannot claim new physical processes",
        )?;
    }
    let mut ids = BTreeSet::new();
    for (i, row) in a.iter().enumerate() {
        let e = if alias {
            require(
                row["shared_evidence"] == true && row["new_process"] == false,
                "alias process accounting semantics",
            )?;
            &row["execution"]
        } else if i == 0 {
            &row["binding"]["execution"]
        } else {
            &row["execution"]
        };
        require(
            e["bin"] == ENGINE && e["sha256"] == ENGINE_SHA_EXACT && e["exit"].as_i64() == Some(0),
            "actual successful original-engine repeat",
        )?;
        let k = interval(e)?.id;
        require(
            ids.insert(k),
            "same process counted twice inside one three-process obligation",
        )?;
    }
    Ok(ids.into_iter().collect())
}
fn physical_components(
    bins: &Path,
    campaign: &Path,
    paths: &Value,
    jobs: &BTreeMap<String, Value>,
    pins: &mut Pins,
) -> R<Value> {
    let names: Vec<&str> = FINAL_ARMS.iter().map(|(j, _, _)| *j).collect();
    fields(
        paths,
        &names,
        "exact seven final physical verification subjects",
    )?;
    let mut result = serde_json::Map::new();
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut alias_used = false;
    for (job, index, case) in FINAL_ARMS {
        let p = Path::new(string(&paths[job])?).canonicalize()?;
        let rec = read_pin(&p, pins)?;
        let expected = jobs.get(job).ok_or("required final job absent")?;
        final_binding(&rec, job, index, case, &expected["final_source"])?;
        same_path(
            &rec["epoch_binding"]["epoch_dir"],
            &campaign.join(job).join(format!("epoch_{index}")),
            "physical final-arm path binding",
        )?;
        if rec["schema"] == ALIAS_SCHEMA {
            alias_used = true;
            same_path(&rec["campaign_dir"], campaign, "alias target campaign")?;
            same_path(
                &rec["reference_epoch_binding"]["epoch_dir"],
                &campaign.join("witness_h0a0/epoch_12"),
                "alias original reference path",
            )?;
            same_path(
                &rec["reference_verification"]["path"],
                Path::new(string(&paths["witness_h0a0"])?),
                "alias must use this aggregate's independently validated H0A0 leaf",
            )?;
            require(
                rec["reference_verification"]["schema"] == PHYSICAL_SCHEMA,
                "recursive physical aliases are forbidden",
            )?;
            typed_equal(
                &rec["reference_source"],
                &jobs["witness_h0a0"]["final_source"],
                "alias original slow source",
            )?;
        }
        let audit = full_verify::validate_receipt(bins, &p)
            .map_err(|e| format!("final physical subject {job}: {e}"))?;
        typed_equal(
            &audit["source"],
            &expected["final_source"],
            "fresh physical consumer subject",
        )?;
        merge_inventory(&rec["consumed_files"], pins)?;
        let ids = repetition_ids(&rec)?;
        for id in &ids {
            owners.entry(id.clone()).or_default().push(job.into());
        }
        result.insert(
            job.into(),
            json!({"audit":audit,"original_receipt":p,"process_identities":ids,
            "physical_input_alias":rec["schema"] == ALIAS_SCHEMA}),
        );
    }
    for labels in owners.values() {
        if labels.len() > 1 {
            let s: BTreeSet<&str> = labels.iter().map(String::as_str).collect();
            require(alias_used && s == BTreeSet::from(["witness_h0a0","witness_h0a1"]) && labels.len() == 2,
                "physical process shared across distinct final inputs without the validated exact alias")?;
        }
    }
    Ok(
        json!({"schema":"metroflow-full-q04-final-input-coverage-v1","passed":true,
        "final_subject_count":7,"independent_process_obligations_per_input":3,
        "unique_full_day_processes":owners.len(),"actual_process_subjects":owners,
        "subjects":result,"exact_input_alias_used":alias_used,
        "shared_processes_counted_once":true}),
    )
}

type ModernProofs = BTreeMap<String, Value>;
fn inferred_execution_path(record: &Value) -> R<PathBuf> {
    let (_, output) = physical_paths(record)?;
    let args = array(&record["args"], "consumed physical argv")?;
    Ok(if args[0] == "--save" || args[0] == "--resume" {
        output.with_extension("execution.json")
    } else {
        output
            .parent()
            .ok_or("physical day output parent")?
            .join("run.execution.json")
    })
}
fn consume_engine_file(
    file: &Path,
    inline: Option<&Value>,
    raw: &Path,
    pins: &mut Pins,
    needed: &mut ModernProofs,
) -> R<()> {
    let file = file.canonicalize()?;
    require(
        file.starts_with(raw),
        "consumed physical execution file is outside canonical owned RAW",
    )?;
    let h = pin(&file, pins)?;
    let record = read_pin(&file, pins)?;
    require(
        record["bin"] == ENGINE
            && record["sha256"] == ENGINE_SHA_EXACT
            && record["exit"].as_i64() == Some(0),
        "consumed modern science requires its actual successful frozen-engine process",
    )?;
    let (_, output) = physical_paths(&record)?;
    require(
        output.canonicalize()?.starts_with(raw),
        "consumed physical output escapes canonical owned RAW",
    )?;
    let original = inferred_execution_path(&record)?.canonicalize()?;
    require(
        original.starts_with(raw),
        "consumed original execution escapes canonical RAW",
    )?;
    if original != file {
        pinned_sha(&original, &h, pins)?;
        consume_engine_file(&original, Some(&record), raw, pins, needed)?;
    }
    if let Some(expected) = inline {
        typed_equal(
            expected,
            &record,
            "consumed inline physical execution differs from its actual file",
        )?;
    }
    let proof = json!({"sha256":h,"process_identity":interval(&record)?.id,"record":record});
    let key = path(&file)?;
    if let Some(old) = needed.insert(key, proof.clone()) {
        typed_equal(
            &old,
            &proof,
            "consumed physical execution changed during aggregate",
        )?;
    }
    Ok(())
}
fn consume_engine_values(
    value: &Value,
    raw: &Path,
    pins: &mut Pins,
    needed: &mut ModernProofs,
) -> R<()> {
    match value {
        Value::Object(object) => {
            if value["bin"] == ENGINE {
                consume_engine_file(
                    &inferred_execution_path(value)?,
                    Some(value),
                    raw,
                    pins,
                    needed,
                )?;
                return Ok(());
            }
            // Native execution references carry an additional explicit path/hash.
            // Validate that path as well as the invocation-derived original path.
            if value["execution"]["bin"] == ENGINE {
                for (p, h) in [("execution_path", "execution_sha256"), ("path", "sha256")] {
                    if !value[p].is_null() {
                        let file = Path::new(string(&value[p])?);
                        consume_engine_file(file, Some(&value["execution"]), raw, pins, needed)?;
                        if !value[h].is_null() {
                            pinned_sha(file, string(&value[h])?, pins)?;
                        }
                    }
                }
            }
            for child in object.values() {
                consume_engine_values(child, raw, pins, needed)?;
            }
        }
        Value::Array(array) => {
            for child in array {
                consume_engine_values(child, raw, pins, needed)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn modern_consumed_executions(
    raw: &Path,
    campaign: &Path,
    frontier: &Path,
    jobs: &BTreeMap<String, Value>,
    physical_paths: &Value,
    effects: &Value,
    slow: &Value,
    pins: &mut Pins,
) -> R<ModernProofs> {
    let mut needed = ModernProofs::new();
    // All-epoch audit rows deliberately omit their original execution records.
    // Enumerate each actually validated epoch, including authenticated reuse.
    for (id, row) in jobs {
        for n in 0..=count(&row["job"]["updates"])? {
            let ep = campaign
                .join(id)
                .join(format!("epoch_{n}"))
                .canonicalize()?;
            require(
                ep.starts_with(raw),
                "validated slow epoch escapes canonical owned RAW",
            )?;
            let direct = ep.join("day/run.execution.json");
            if direct.exists() {
                consume_engine_file(&direct, None, raw, pins, &mut needed)?;
            } else {
                let reuse = read_pin(&ep.join("reuse.json"), pins)?;
                consume_engine_values(&reuse, raw, pins, &mut needed)?;
            }
        }
    }
    for ep in ["baseline_15", "epoch_16"] {
        consume_engine_file(
            &frontier.join(ep).join("day/run.execution.json"),
            None,
            raw,
            pins,
            &mut needed,
        )?;
    }
    for (job, _, _) in FINAL_ARMS {
        let v = read_pin(Path::new(string(&physical_paths[job])?), pins)?;
        consume_engine_values(&v, raw, pins, &mut needed)?;
    }
    consume_engine_values(effects, raw, pins, &mut needed)?;
    consume_engine_values(slow, raw, pins, &mut needed)?;
    // Alias refinement references can contain only file paths/hashes. All its
    // authenticated consumed files were merged by the physical leaf consumer.
    // Old nodewait/original frontier executables are a different identity and
    // keep their independent historical resource closure.
    let execution_files: Vec<String> = pins
        .keys()
        .filter(|p| p.ends_with(".execution.json"))
        .cloned()
        .collect();
    for file in execution_files {
        let v = read(Path::new(&file))?;
        if v["bin"] == ENGINE && v["sha256"] == ENGINE_SHA_EXACT {
            consume_engine_file(Path::new(&file), Some(&v), raw, pins, &mut needed)?;
        }
    }
    require(
        !needed.is_empty(),
        "no consumed modern physical process evidence",
    )?;
    Ok(needed)
}
fn join_consumed_executions(
    needed: &ModernProofs,
    resource: &Value,
    raw: &Path,
    pins: &mut Pins,
) -> R<Value> {
    let files = resource["physical_execution_files"]
        .as_object()
        .ok_or("physical execution-file census")?;
    let ids: BTreeSet<&str> = array(
        &resource["actual_attempts"],
        "deduplicated actual physical attempts",
    )?
    .iter()
    .map(|x| string(&x["process_identity"]))
    .collect::<R<_>>()?;
    let mut unique = BTreeSet::new();
    let mut joined = BTreeMap::new();
    for (p, proof) in needed {
        let canonical = Path::new(p).canonicalize()?;
        require(
            canonical.starts_with(raw) && path(&canonical)? == *p,
            "consumed physical process path changed or escapes census",
        )?;
        let item = files
            .get(p)
            .ok_or_else(|| format!("consumed physical process absent from global census: {p}"))?;
        require(item["sha256"] == proof["sha256"] && item["process_identity"] == proof["process_identity"]
            && ids.contains(string(&proof["process_identity"])?),
            "consumed physical process must join census path, file hash and actual process identity")?;
        let actual = read_pin(&canonical, pins)?;
        pinned_sha(&canonical, string(&proof["sha256"])?, pins)?;
        typed_equal(
            &actual,
            &proof["record"],
            "consumed physical process raw record differs from counted process",
        )?;
        require(
            interval(&actual)?.id == string(&proof["process_identity"])?,
            "consumed physical process PID/start mismatch",
        )?;
        unique.insert(string(&proof["process_identity"])?.to_owned());
        joined.insert(
            p.clone(),
            json!({"sha256":proof["sha256"],"process_identity":proof["process_identity"]}),
        );
    }
    Ok(
        json!({"schema":"metroflow-full-q04-consumed-execution-join-v1","passed":true,
        "consumed_execution_file_count":joined.len(),"unique_consumed_physical_processes":unique.len(),
        "canonical_files":joined,"same_process_copies_do_not_inflate_count":true,
        "covers":"all complete slow epochs, frontier, all physical repetitions/refinements/save/resume, effects fine inputs and full slow restart",
        "historical_nodewait_resources":"independently recomputed by the original prerequisite consumer"}),
    )
}

fn actual_process_coverage(physical: &Value, resource: &Value) -> R<()> {
    let census: BTreeSet<&str> = array(&resource["actual_attempts"], "physical resource attempts")?
        .iter()
        .filter_map(|p| p["process_identity"].as_str())
        .collect();
    for id in physical["actual_process_subjects"]
        .as_object()
        .ok_or("physical process subject map")?
        .keys()
    {
        require(
            census.contains(id.as_str()),
            "scientific repetition missing from the owned process/resource census",
        )?;
    }
    Ok(())
}
fn evaluate(root: &Path, bins: &Path, inputs_path: &Path, out: &Path) -> R<Value> {
    let mut pins = Pins::new();
    let (runner, lock) = producer(root, bins, &mut pins)?;
    let inputs = read_pin(inputs_path, &mut pins)?;
    fields(
        &inputs,
        &[
            "schema",
            "campaign_dir",
            "frontier_dir",
            "physical_receipts",
            "effects_receipt",
            "slow_restart_receipt",
        ],
        "strict full-Q04 completion input schema",
    )?;
    require(
        inputs["schema"] == "metroflow-full-q04-completion-inputs-v1",
        "completion input schema",
    )?;
    let campaign = Path::new(string(&inputs["campaign_dir"])?).canonicalize()?;
    let frontier = Path::new(string(&inputs["frontier_dir"])?).canonicalize()?;
    let raw = Path::new(RAW).canonicalize()?;
    require(
        campaign.starts_with(&raw) && frontier.starts_with(&raw) && campaign != frontier,
        "complete campaign and frontier must be distinct owned RAW subjects",
    )?;
    require(
        !out.starts_with(&campaign)
            && !out.starts_with(&frontier)
            && !out.starts_with(Path::new(ENTRY_RAW))
            && !out.starts_with(Path::new(SELECTED)),
        "completion output may not alter historical or scientific component directories",
    )?;
    pin_tree(&campaign, &mut pins)?;
    let entry = fresh_entry::run(
        &root.join(V1_REL),
        Path::new(ENTRY_RAW),
        &out.join("entry_native"),
        &mut pins,
    )
    .map_err(|e| format!("original nodewait prerequisite: {e}"))?;
    entry_prerequisite(&entry, &checkpoint_inventory(Path::new(SELECTED))?)?;
    require(
        entry["full_q04_completion"] == false && entry["new_physical_runs"] == 0,
        "entry prerequisite must not claim full Q04",
    )?;
    let allocation = full_allocation::validate()
        .map_err(|e| format!("native allocation/calibration fixtures: {e}"))?;
    require(
        allocation["passed"] == true && allocation["physical_days_launched"] == 0,
        "native allocation computation",
    )?;
    let original_sources = read(Path::new(string(&lock["source_inventory_path"])?))?;
    require(
        allocation["compiled_allocator_source_sha256"]
            == original_sources["crates/metroflow-rust/src/qim_luti.rs"]
            && allocation["compiled_response_source_sha256"]
                == original_sources
                    ["crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs"],
        "allocation/calibration consumer must use the frozen production scientific algorithms",
    )?;
    write(&out.join("allocation_audit.json"), &allocation)?;
    let all = full_q04::audit_value(&campaign, bins, PRODUCER_SHA)
        .map_err(|e| format!("complete all-epoch trajectory audit: {e}"))?;
    let jobs = complete_campaign_domain(&all, &campaign)?;
    for id in jobs.keys() {
        let envelope = read_pin(&campaign.join(id).join("job.json"), &mut pins)?;
        merge_inventory(&envelope["initial_files"], &mut pins)?;
        pinned_sha(
            Path::new(string(&envelope["matrix"])?),
            string(&envelope["matrix_sha256"])?,
            &mut pins,
        )?;
        pinned_sha(
            Path::new(string(&envelope["baseline_manifest"])?),
            string(&envelope["baseline_manifest_sha256"])?,
            &mut pins,
        )?;
    }
    write(&out.join("all_epoch_audit.json"), &all)?;
    let frontier_audit = frontier_raw(root, &frontier, &runner, &entry, &mut pins)
        .map_err(|e| format!("actual selected frontier15 to16 audit: {e}"))?;
    write(&out.join("frontier_audit.json"), &frontier_audit)?;
    let physical = physical_components(
        bins,
        &campaign,
        &inputs["physical_receipts"],
        &jobs,
        &mut pins,
    )?;
    write(&out.join("physical_audits.json"), &physical)?;
    let effects_p = Path::new(string(&inputs["effects_receipt"])?).canonicalize()?;
    let effects = read_pin(&effects_p, &mut pins)?;
    require(
        effects["schema"] == "metroflow-full-q04-induced-effect-v1"
            && effects["contract_sha256"] == CONTRACT_SHA,
        "saved induced-effect proof required",
    )?;
    same_path(
        &effects["campaign_dir"],
        &campaign,
        "induced effects must use this actual slow campaign",
    )?;
    let effects_audit = full_verify::validate_receipt(bins, &effects_p)
        .map_err(|e| format!("actual saved-input induced effects at both grids: {e}"))?;
    merge_inventory(&effects["consumed_files"], &mut pins)?;
    write(&out.join("effects_audit.json"), &effects_audit)?;
    let slow_p = Path::new(string(&inputs["slow_restart_receipt"])?).canonicalize()?;
    let slow = read_pin(&slow_p, &mut pins)?;
    require(
        slow["schema"] == "metroflow-full-q04-slow-restart-v1"
            && slow["contract_sha256"] == CONTRACT_SHA
            && slow["saved_update_index"] == 10
            && slow["saved_native_epoch"] == 13
            && slow["next_update_index"] == 11
            && slow["next_native_epoch"] == 14,
        "actual predeclared native13 to14 slow restart",
    )?;
    same_path(
        &slow["saved_epoch"],
        &campaign.join("long_valley/epoch_10"),
        "slow restart saved input",
    )?;
    same_path(
        &slow["uninterrupted_epoch"],
        &campaign.join("long_valley/epoch_11"),
        "slow restart uninterrupted comparison",
    )?;
    let slow_audit = full_verify::validate_receipt(bins, &slow_p)
        .map_err(|e| format!("full retained slow-state restart: {e}"))?;
    merge_inventory(&slow["consumed_files"], &mut pins)?;
    write(&out.join("slow_restart_audit.json"), &slow_audit)?;
    let consumed = modern_consumed_executions(
        &raw,
        &campaign,
        &frontier,
        &jobs,
        &inputs["physical_receipts"],
        &effects,
        &slow,
        &mut pins,
    )?;
    let mut resources = resource_census(root, &raw, &mut pins)?;
    actual_process_coverage(&physical, &resources)?;
    let joined = join_consumed_executions(&consumed, &resources, &raw, &mut pins)?;
    resources["modern_consumed_execution_join"] = joined;
    write(&out.join("resource_audit.json"), &resources)?;
    unchanged(&pins)?;
    let mut outputs = BTreeMap::new();
    for f in [
        "entry_native/ENTRY_GATE.json",
        "allocation_audit.json",
        "all_epoch_audit.json",
        "frontier_audit.json",
        "physical_audits.json",
        "effects_audit.json",
        "slow_restart_audit.json",
        "resource_audit.json",
    ] {
        outputs.insert(f, sha_stream(&out.join(f))?);
    }
    Ok(
        json!({"schema":"metroflow-full-q04-scientific-gate-v1","contract_sha256":CONTRACT_SHA,
        "scientific_q04_pass":true,"publication_and_backup_pending":true,"full_q04_completion":false,
        "producer_lock_sha256":LOCK_SHA,"original_producer_sha256":PRODUCER_SHA,"original_bins":bins,
        "physical_binaries":runner.hashes,"completion_inputs_sha256":pin(inputs_path,&mut pins)?,
        "campaign_dir":campaign,"frontier_dir":frontier,
        "gates":{"original_nodewait_native_prerequisite":true,"native_calibrated_allocation_fixtures":true,
            "all_three_actual_26_update_trajectories":true,"all_six_actual_sensitivity_paths":true,
            "all_four_actual_12_update_witness_paths":true,"actual_selected_frontier_epoch15_to16":true,
            "all_seven_final_physical_input_obligations":true,"same_saved_inputs_effects_on_both_grids":true,
            "full_slow_state_restart_native13_to14":true,"all_owned_attempt_resources":true,
            "original_v1_failure_preserved":true,"consumed_inputs_unchanged":true,
            "all_consumed_modern_engine_processes_censused":true},
        "final_subject_count":7,"all_epoch_job_count":13,"actual_frontier_epochs":1,
        "unique_full_day_repetition_processes":physical["unique_full_day_processes"],
        "physical_attempts_counted":resources["physical_attempts"],
        "failed_or_interrupted_physical_attempts":resources["failed_or_interrupted_physical_attempts"],
        "pre_simulation_native_rejections":resources["pre_simulation_native_rejections"],
        "component_reports":outputs,"consumed_files":pins,
        "validator_sha256":file_sha(&std::env::current_exe()?)?,
        "compiled_completion_module_sha256":sha(include_bytes!("full_completion.rs")),
        "native_scientific_consumer":true,"new_physical_processes":0,
        "publication_boundary":"C10 must separately bind this file SHA to the staged push/remote equality and restore-verified backup/cleanup receipts; no circular self-approval",
        "scope":"prospectively frozen v2 finite-grid synthetic Q04 science only; original v1 remains negative, empirical prediction and later Q05/main release are not claimed"}),
    )
}
fn frontier_diagnostic(root: &str, bins: &str, frontier: &str, output: &str) -> R<()> {
    let root = Path::new(root).canonicalize()?;
    let bins = Path::new(bins).canonicalize()?;
    let frontier = Path::new(frontier).canonicalize()?;
    let requested = Path::new(output);
    require(!requested.exists(), "frontier audit output must be new")?;
    let out = requested
        .parent()
        .ok_or("frontier audit parent")?
        .canonicalize()?
        .join(requested.file_name().ok_or("frontier audit output name")?);
    require(
        !out.starts_with(&frontier)
            && !out.starts_with(Path::new(SELECTED))
            && !out.starts_with(Path::new(ENTRY_RAW)),
        "frontier audit cannot modify its scientific sources",
    )?;
    fs::create_dir(&out)?;
    let result = (|| -> R<Value> {
        let mut pins = Pins::new();
        let (runner, _) = producer(&root, &bins, &mut pins)?;
        let entry = fresh_entry::run(
            &root.join(V1_REL),
            Path::new(ENTRY_RAW),
            &out.join("entry_native"),
            &mut pins,
        )?;
        let mut audit = frontier_raw(&root, &frontier, &runner, &entry, &mut pins)?;
        unchanged(&pins)?;
        audit["contract_sha256"] = json!(CONTRACT_SHA);
        audit["producer_lock_sha256"] = json!(LOCK_SHA);
        audit["consumed_files"] = json!(pins);
        audit["scientific_q04_pass"] = json!(false);
        audit["component_only"] = json!(true);
        audit["new_physical_processes"] = json!(0);
        Ok(audit)
    })();
    match result {
        Ok(v) => {
            write(&out.join("FRONTIER_AUDIT.json"), &v)?;
            println!("{v}");
            Ok(())
        }
        Err(e) => {
            let message = e.to_string();
            write(
                &out.join("FRONTIER_AUDIT_FAILURE.json"),
                &json!({
                    "passed":false,"error":message,"full_q04_completion":false,
                    "scientific_q04_pass":false,"component_only":true,"new_physical_processes":0
                }),
            )?;
            Err(message.into())
        }
    }
}
pub(super) fn run(a: &[String]) -> R<()> {
    if let [command, root, bins, frontier, out] = a {
        if command == "frontier" {
            return frontier_diagnostic(root, bins, frontier, out);
        }
    }
    let [root, bins, inputs, out] = a else {
        return Err("full-q04-completion ROOT ORIGINAL_BIN_DIR INPUTS_JSON NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let bins = Path::new(bins).canonicalize()?;
    let inputs = Path::new(inputs).canonicalize()?;
    let out_p = Path::new(out);
    require(!out_p.exists(), "completion output must be a new directory")?;
    let parent = out_p
        .parent()
        .ok_or("completion output parent")?
        .canonicalize()?;
    let out = parent.join(out_p.file_name().ok_or("completion output name")?);
    // No component directory can be an output. Input interpretation is checked
    // before this one authorized fresh directory is created.
    let v = read(&inputs)?;
    for p in ["campaign_dir", "frontier_dir"] {
        require(
            !out.starts_with(Path::new(string(&v[p])?).canonicalize()?),
            "completion cannot write within a component",
        )?;
    }
    require(
        !out.starts_with(Path::new(ENTRY_RAW)) && !out.starts_with(Path::new(SELECTED)),
        "completion cannot write within historical prerequisites",
    )?;
    fs::create_dir(&out)?;
    match evaluate(&root, &bins, &inputs, &out) {
        Ok(gate) => {
            write(&out.join("SCIENTIFIC_GATE.json"), &gate)?;
            println!("{gate}");
            Ok(())
        }
        Err(e) => {
            let message = e.to_string();
            write(
                &out.join("COMPLETION_FAILURE.json"),
                &json!({
                    "schema":"metroflow-full-q04-scientific-failure-v1","contract_sha256":CONTRACT_SHA,
                    "scientific_q04_pass":false,"full_q04_completion":false,
                    "publication_and_backup_pending":true,"error":message,
                    "historical_inputs_mutated":false,"new_physical_processes":0
                }),
            )?;
            Err(message.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "metroflow-completion-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn proc(pid: u64, start: u64, wall: f64) -> Value {
        json!({"bin":ENGINE,"sha256":ENGINE_SHA_EXACT,"exit":0,"child_pid":pid,
            "started_unix_ns":start,"wall_s":wall,"peak_rss_bytes":1024})
    }
    fn campaign_fixture(p: &Path) -> Value {
        let mut specs: Vec<(String, u64, &str)> = vec![
            ("long_valley".into(), 26, "long"),
            ("long_river".into(), 26, "long"),
            ("long_coastal".into(), 26, "long"),
        ];
        for n in 1..=6 {
            specs.push((format!("sensitivity_{n}"), 3, "sensitivity"));
        }
        for a in [
            "witness_h0a0",
            "witness_h0a1",
            "witness_h1a0",
            "witness_h1a1",
        ] {
            specs.push((a.into(), 12, "witness"));
        }
        let jobs: Vec<Value> = specs
            .into_iter()
            .map(|(id, n, kind)| {
                let end = p.join(&id).join(format!("epoch_{n}"));
                fs::create_dir_all(&end).unwrap();
                let source = json!({"manifest_sha256":id,"day_sha256":n});
                let rows: Vec<Value> = (0..=n).map(|n| json!({"n":n,"source":source})).collect();
                json!({"job":{"id":id,"kind":kind,"updates":n,"contract_sha256":CONTRACT_SHA},
                "passed":true,"final_epoch_dir":end,"final_source":source,"rows":rows,
                "memory":{"n_eff":26,"initial_weight_upper":0.0001}})
            })
            .collect();
        json!({"schema":"full_q04_native_all_epoch_audit_v1","contract_sha256":CONTRACT_SHA,
            "passed":true,"coverage":13,"native_allocation_recomputed":true,
            "declared_original_controller_sha256":PRODUCER_SHA,"original_controller_sha256":PRODUCER_SHA,
            "physical_binaries":{ENGINE:ENGINE_SHA_EXACT},"campaign":p,"jobs":jobs})
    }
    #[test]
    fn complete_coverage_rejects_prefix_missing_epoch_and_changed_producer() {
        let temp = Temp::new();
        let base = campaign_fixture(&temp.0);
        assert_eq!(complete_campaign_domain(&base, &temp.0).unwrap().len(), 13);
        let mut bad = base.clone();
        bad["schema"] = json!("full_q04_native_prefix_audit_v1");
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
        let mut bad = base.clone();
        bad["jobs"][0]["rows"].as_array_mut().unwrap().pop();
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
        let mut bad = base.clone();
        bad["jobs"][3]["job"]["id"] = json!("sensitivity_7");
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
        let mut bad = base.clone();
        bad["original_controller_sha256"] = json!("later-validator");
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
        let mut bad = base.clone();
        bad["jobs"][0]["memory"]["n_eff"] = json!(25);
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
        let mut bad = base;
        bad["jobs"][0]["rows"][1]["n"] = json!(0);
        assert!(complete_campaign_domain(&bad, &temp.0).is_err());
    }
    #[test]
    fn final_binding_rejects_another_arm_grid_subject_and_entry_only_pass() {
        let source =
            json!({"manifest_sha256":"actual-M","mm_sha256":"actual-MM","day_sha256":"actual-day"});
        let base = json!({"schema":PHYSICAL_SCHEMA,"contract_sha256":CONTRACT_SHA,"passed":true,
            "case":"valley_weekday_s7","source":source,"epoch_binding":{"job_id":"witness_h0a1","update_index":12}});
        final_binding(&base, "witness_h0a1", 12, "valley_weekday_s7", &source).unwrap();
        let mut bad = base.clone();
        bad["epoch_binding"]["job_id"] = json!("witness_h0a0");
        assert!(final_binding(&bad, "witness_h0a1", 12, "valley_weekday_s7", &source).is_err());
        let mut bad = base.clone();
        bad["source"]["manifest_sha256"] = json!("other-grid");
        assert!(final_binding(&bad, "witness_h0a1", 12, "valley_weekday_s7", &source).is_err());
        let mut bad = base.clone();
        bad["schema"] = json!("metroflow-nodewait-native-prerequisite-v1");
        assert!(final_binding(&bad, "witness_h0a1", 12, "valley_weekday_s7", &source).is_err());
        let mut alias = base;
        alias["schema"] = json!(ALIAS_SCHEMA);
        final_binding(&alias, "witness_h0a1", 12, "valley_weekday_s7", &source).unwrap();
        alias["epoch_binding"]["job_id"] = json!("witness_h1a1");
        assert!(final_binding(&alias, "witness_h1a1", 12, "valley_weekday_s7", &source).is_err());
    }
    #[test]
    fn physical_process_sweep_rejects_three_overlaps_and_same_slot_overlap() {
        let mut a = interval(&proc(1, 1_000_000_000, 2.)).unwrap();
        let mut b = interval(&proc(2, 2_000_000_000, 2.)).unwrap();
        let c = interval(&proc(3, 2_500_000_000, 2.)).unwrap();
        assert_eq!(overlap_bound(&[a.clone(), b.clone()]).unwrap(), 2);
        assert!(overlap_bound(&[a.clone(), b.clone(), c]).is_err());
        a.slot = Some(0);
        b.slot = Some(0);
        assert!(overlap_bound(&[a.clone(), b.clone()]).is_err());
        b.start = a.end;
        b.end = b.start + 1;
        assert_eq!(overlap_bound(&[a, b]).unwrap(), 1);
    }
    #[test]
    fn repeated_process_cannot_fill_independent_repeat_obligations() {
        let a = proc(1, 1_000_000_000, 1.);
        let b = proc(2, 2_000_000_000, 1.);
        let c = proc(3, 3_000_000_000, 1.);
        let base = json!({"schema":PHYSICAL_SCHEMA,"three_independent_processes":[
            {"binding":{"execution":a}},{"execution":b},{"execution":c}]});
        assert_eq!(repetition_ids(&base).unwrap().len(), 3);
        let mut bad = base.clone();
        bad["three_independent_processes"][2]["execution"] =
            bad["three_independent_processes"][1]["execution"].clone();
        assert!(repetition_ids(&bad).is_err());
        let mut bad = base;
        bad["three_independent_processes"][2]["execution"]["exit"] = json!(1);
        assert!(repetition_ids(&bad).is_err());
    }
    #[test]
    fn alias_processes_remain_shared_and_counted_in_resource_census() {
        let rows: Vec<Value> = (1..=3)
            .map(|i| {
                json!({"execution":proc(i,i*1_000_000_000,1.),
            "shared_evidence":true,"new_process":false})
            })
            .collect();
        let base = json!({"schema":ALIAS_SCHEMA,"independent_process_count":3,"new_physical_processes":0,
            "shared_actual_processes":rows});
        let ids = repetition_ids(&base).unwrap();
        let mut bad = base.clone();
        bad["new_physical_processes"] = json!(3);
        assert!(repetition_ids(&bad).is_err());
        let mut bad = base;
        bad["shared_actual_processes"][0]["new_process"] = json!(true);
        assert!(repetition_ids(&bad).is_err());
        let owners: BTreeMap<String, Value> = ids
            .iter()
            .map(|i| (i.clone(), json!(["witness_h0a0", "witness_h0a1"])))
            .collect();
        let physical = json!({"actual_process_subjects":owners});
        let mut resource = json!({"actual_attempts":ids.iter().map(|i|json!({"process_identity":i})).collect::<Vec<_>>()});
        actual_process_coverage(&physical, &resource).unwrap();
        resource["actual_attempts"].as_array_mut().unwrap().pop();
        assert!(actual_process_coverage(&physical, &resource).is_err());
    }
    #[test]
    fn resource_consumer_rejects_cap_breach_but_does_not_charge_queue_as_child_wall() {
        let mut base = proc(1, 1_000_000_000, 7200.);
        base["queue_wait_s"] = json!(100000.);
        limited(&base, 1024).unwrap();
        interval(&base).unwrap();
        let mut bad = base.clone();
        bad["wall_s"] = json!(7200.000001);
        assert!(limited(&bad, 1024).is_err());
        let mut bad = base.clone();
        bad["peak_rss_bytes"] = json!(CAP + 1);
        assert!(limited(&bad, CAP + 1).is_err());
        let mut bad = base;
        bad["peak_rss_bytes"] = json!(2048);
        assert!(limited(&bad, 1024).is_err());
    }
    #[test]
    fn input_schema_and_typed_science_reject_silent_substitution() {
        let base = json!({"schema":"x","campaign_dir":"a","frontier_dir":"b",
            "physical_receipts":{},"effects_receipt":"c","slow_restart_receipt":"d"});
        let required = [
            "schema",
            "campaign_dir",
            "frontier_dir",
            "physical_receipts",
            "effects_receipt",
            "slow_restart_receipt",
        ];
        fields(&base, &required, "fixture").unwrap();
        let mut bad = base;
        bad["waive_missing_effects"] = json!(true);
        assert!(fields(&bad, &required, "fixture").is_err());
        assert!(typed_equal(&json!(-0.0), &json!(0.0), "signed zero").is_err());
        assert!(typed_equal(&json!(5), &json!(5.0), "typed number").is_err());
    }

    fn engine_fixture(base: &Path, pid: u64) -> (PathBuf, Value) {
        fs::create_dir_all(base).unwrap();
        let output = base.join("day.json");
        fs::write(&output, b"{}").unwrap();
        let mut record = proc(pid, 1_000_000_000 + pid, 1.);
        record["args"] = json!([
            base.join("manifest.json"),
            "86400",
            output,
            "0,28800,86400",
            "kinematic-wave;source=causal;clock=anchors"
        ]);
        let file = base.join("run.execution.json");
        fs::write(&file, serde_json::to_vec(&record).unwrap()).unwrap();
        (file, record)
    }
    fn file_census(needed: &ModernProofs) -> Value {
        let mut files = serde_json::Map::new();
        let mut ids = BTreeSet::new();
        for (p, proof) in needed {
            files.insert(
                p.clone(),
                json!({"sha256":proof["sha256"],"process_identity":proof["process_identity"]}),
            );
            ids.insert(string(&proof["process_identity"]).unwrap().to_owned());
        }
        json!({"physical_execution_files":files,"actual_attempts":
            ids.into_iter().map(|id|json!({"process_identity":id})).collect::<Vec<_>>()})
    }
    #[test]
    fn all_consumed_engine_join_rejects_external_fine_run_missing_file_and_record_swap() {
        let raw = Temp::new();
        let outside = Temp::new();
        let (_, fine) = engine_fixture(&raw.0.join("fine"), 101);
        let (_, external) = engine_fixture(&outside.0.join("fine"), 102);
        // Both records satisfy local per-child resource/process tests.
        limited(&fine, 1024).unwrap();
        interval(&fine).unwrap();
        limited(&external, 1024).unwrap();
        interval(&external).unwrap();
        let mut pins = Pins::new();
        let mut needed = ModernProofs::new();
        let effects = json!({"fine_executions":[{"execution":fine}]});
        consume_engine_values(&effects, &raw.0, &mut pins, &mut needed).unwrap();
        let census = file_census(&needed);
        assert_eq!(
            join_consumed_executions(&needed, &census, &raw.0, &mut pins).unwrap()
                ["unique_consumed_physical_processes"],
            1
        );
        let external_effects = json!({"fine_executions":[{"execution":external}]});
        assert!(consume_engine_values(&external_effects, &raw.0, &mut pins, &mut needed).is_err());
        let mut missing = census.clone();
        missing["physical_execution_files"]
            .as_object_mut()
            .unwrap()
            .clear();
        assert!(join_consumed_executions(&needed, &missing, &raw.0, &mut pins).is_err());
        let mut wrong_record = needed.clone();
        wrong_record.values_mut().next().unwrap()["record"]["wall_s"] = json!(0.5);
        assert!(join_consumed_executions(&wrong_record, &census, &raw.0, &mut pins).is_err());
        let mut wrong_hash = census;
        wrong_hash["physical_execution_files"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap()["sha256"] = json!("other-bytes");
        assert!(join_consumed_executions(&needed, &wrong_hash, &raw.0, &mut pins).is_err());
    }
    #[test]
    fn consumed_identical_execution_copies_keep_two_files_and_one_actual_process() {
        let raw = Temp::new();
        let (original, record) = engine_fixture(&raw.0.join("original"), 201);
        let copy_dir = raw.0.join("copied_evidence");
        fs::create_dir(&copy_dir).unwrap();
        let copy = copy_dir.join("run.execution.json");
        fs::copy(&original, &copy).unwrap();
        let mut pins = Pins::new();
        let mut needed = ModernProofs::new();
        consume_engine_file(&copy, Some(&record), &raw.0, &mut pins, &mut needed).unwrap();
        assert_eq!(needed.len(), 2);
        let census = file_census(&needed);
        let joined = join_consumed_executions(&needed, &census, &raw.0, &mut pins).unwrap();
        assert_eq!(joined["consumed_execution_file_count"], 2);
        assert_eq!(joined["unique_consumed_physical_processes"], 1);
    }
    #[cfg(unix)]
    #[test]
    fn resource_discovery_rejects_hidden_failed_evidence_but_allows_launcher_symlinks() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let raw = Temp::new();
        let outside = Temp::new();
        let executable = outside.0.join("original-engine");
        fs::write(&executable, b"#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        symlink(&executable, raw.0.join(ENGINE)).unwrap();
        assert!(execution_files(&raw.0).unwrap().is_empty());
        let (external, mut failed) = engine_fixture(&outside.0.join("failed"), 301);
        failed["exit"] = json!(1);
        fs::write(&external, serde_json::to_vec(&failed).unwrap()).unwrap();
        symlink(&external, raw.0.join("failed.execution.json")).unwrap();
        assert!(execution_files(&raw.0).is_err());
        fs::remove_file(raw.0.join("failed.execution.json")).unwrap();
        symlink(
            external.parent().unwrap(),
            raw.0.join("hidden_failed_directory"),
        )
        .unwrap();
        assert!(execution_files(&raw.0).is_err());
        let mut pins = Pins::new();
        let mut needed = ModernProofs::new();
        assert!(consume_engine_file(
            &raw.0.join("hidden_failed_directory/run.execution.json"),
            None,
            &raw.0,
            &mut pins,
            &mut needed
        )
        .is_err());
    }

    #[test]
    fn bounded_signal_failure_keeps_empty_stderr_without_erasing_failed_attempt() {
        failed_child_evidence(
            &json!(143),
            b"",
            "Command terminated by signal 15\n376.26 2.80 3309120\n",
        )
        .unwrap();
        failed_child_evidence(
            &json!(1),
            b"",
            "Command exited with non-zero status 1\n0.02 0.01 2048\n",
        )
        .unwrap();
        failed_child_evidence(&Value::Null, b"Error: interrupted\n", "0.02 0.01 2048\n").unwrap();
        assert!(failed_child_evidence(
            &json!(0),
            b"",
            "Command terminated by signal 15\n0 0 2048\n"
        )
        .is_err());
        assert!(failed_child_evidence(&json!(143), b"", "0.02 0.01 2048\n").is_err());
    }

    #[test]
    fn fresh_entry_inventory_matches_strict_merge_and_rejects_canonical_conflict() {
        let temp = Temp::new();
        let p = temp.0.join("actual.json");
        fs::write(&p, b"{\"value\":1}").unwrap();
        let inventory = json!([{"path":p,"sha256":sha_stream(&p).unwrap()}]);
        let mut strict = Pins::new();
        merge_inventory(&inventory, &mut strict).unwrap();
        let mut adopted = Pins::new();
        fresh_entry::adopt_for_test(&inventory, &mut adopted).unwrap();
        assert_eq!(adopted, strict);
        unchanged(&adopted).unwrap();
        let mut conflicting = inventory;
        conflicting[0]["path"] = json!(temp.0.join(".").join("actual.json"));
        conflicting[0]["sha256"] = json!(sha(b"different native version"));
        assert!(fresh_entry::adopt_for_test(&conflicting, &mut adopted).is_err());
        assert_eq!(adopted, strict);
    }

    #[test]
    fn fresh_entry_inventory_retains_final_rejection_of_post_verification_mutation() {
        let temp = Temp::new();
        let p = temp.0.join("actual.json");
        fs::write(&p, b"{\"value\":1}").unwrap();
        let verified = json!([{"path":p,"sha256":sha_stream(&p).unwrap()}]);
        let mut pins = Pins::new();
        fresh_entry::adopt_for_test(&verified, &mut pins).unwrap();
        unchanged(&pins).unwrap();
        fs::write(&p, b"{\"value\":2}").unwrap();
        assert!(unchanged(&pins).is_err());
        // A change before adoption is also rejected by the retained final sweep.
        // Adoption itself deliberately performs no content reread.
        let mut changed_before_adoption = Pins::new();
        fresh_entry::adopt_for_test(&verified, &mut changed_before_adoption).unwrap();
        assert!(unchanged(&changed_before_adoption).is_err());
    }

    #[test]
    fn external_inventory_keeps_strict_immediate_hash_verification() {
        let temp = Temp::new();
        let p = temp.0.join("saved-receipt-input.json");
        fs::write(&p, b"{\"actual\":true}").unwrap();
        let untrusted = json!([{"path":p,"sha256":sha(b"invented saved digest")}]);
        assert!(merge_inventory(&untrusted, &mut Pins::new()).is_err());
    }

    #[test]
    fn pinned_file_mutation_is_rejected_by_same_final_consumer() {
        let temp = Temp::new();
        let p = temp.0.join("actual.json");
        fs::write(&p, b"{\"value\":1}").unwrap();
        let mut pins = Pins::new();
        pin(&p, &mut pins).unwrap();
        unchanged(&pins).unwrap();
        fs::write(&p, b"{\"value\":2}").unwrap();
        assert!(unchanged(&pins).is_err());
        assert!(pin(&p, &mut pins).is_err());
    }
}
