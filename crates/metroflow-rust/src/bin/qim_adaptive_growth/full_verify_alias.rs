//! Exact reuse of a completed physical verification for one identical H0 input.
//! Child of full_verify. No physical launch, source mutation, or recursive alias.
use super::*;

pub(super) const SCHEMA: &str = "metroflow-full-q04-physical-alias-v1";
const LEAF: &str = "metroflow-full-q04-physical-verification-v1";
const CASE: &str = "valley_weekday_s7";
const REFERENCE_ARM: &str = "witness_h0a0";
const TARGET_ARM: &str = "witness_h0a1";

fn leaf_epoch(v: &Value) -> R<&str> {
    require(
        v["schema"] == LEAF
            && v["contract_sha256"] == CONTRACT_SHA
            && v["passed"] == true
            && v["case"] == CASE
            && v["epoch_binding"]["job_id"] == REFERENCE_ARM
            && integer(&v["epoch_binding"]["update_index"])? == 12,
        "alias reference must be a positive leaf H0A0 final physical receipt",
    )?;
    string(&v["epoch_binding"]["epoch_dir"])
}

// Arguments are canonical paths in production. Keep this domain predicate pure
// so fixtures exercise the same consumer, including the restricted direction.
fn pair_domain(
    reference_dir: &Path,
    target_dir: &Path,
    reference: &BoundEpoch,
    target: &BoundEpoch,
) -> R<PathBuf> {
    let reference_job = reference_dir.parent().ok_or("reference job path")?;
    let target_job = target_dir.parent().ok_or("target job path")?;
    let campaign = reference_job.parent().ok_or("reference campaign path")?;
    require(
        reference_dir.is_absolute()
            && target_dir.is_absolute()
            && reference_dir.file_name().and_then(|x| x.to_str()) == Some("epoch_12")
            && target_dir.file_name().and_then(|x| x.to_str()) == Some("epoch_12")
            && reference_job.file_name().and_then(|x| x.to_str()) == Some(REFERENCE_ARM)
            && target_job.file_name().and_then(|x| x.to_str()) == Some(TARGET_ARM)
            && target_job.parent() == Some(campaign)
            && reference.cp["job_id"] == REFERENCE_ARM
            && target.cp["job_id"] == TARGET_ARM
            && integer(&reference.cp["update_index"])? == 12
            && integer(&target.cp["update_index"])? == 12
            && reference.envelope["job"]["id"] == REFERENCE_ARM
            && target.envelope["job"]["id"] == TARGET_ARM
            && reference.envelope["job"]["kind"] == "witness"
            && target.envelope["job"]["kind"] == "witness"
            && reference.envelope["job"]["crossing"] == false
            && target.envelope["job"]["crossing"] == false
            && reference.envelope["job"]["adaptive_rate"] == false
            && target.envelope["job"]["adaptive_rate"] == true
            && reference.envelope["job"]["common_reference_epoch"].is_null(),
        "alias is restricted to same-campaign H0A0 to H0A1 final12",
    )?;
    science_equal(
        &strip_fields(&reference.envelope, &["job"])?,
        &strip_fields(&target.envelope, &["job"])?,
        "/alias_envelope",
    )?;
    science_equal(
        &strip_fields(
            &reference.envelope["job"],
            &["id", "adaptive_rate", "common_reference_epoch"],
        )?,
        &strip_fields(
            &target.envelope["job"],
            &["id", "adaptive_rate", "common_reference_epoch"],
        )?,
        "/alias_job",
    )?;
    Ok(campaign.to_owned())
}

// Actual file bytes are checked separately below. These comparisons also ensure
// that a same-hash fixture or already-loaded Value cannot bypass scientific
// fields, full state, or the unchanged latent-bit condition.
fn same_input_values(
    reference: &Source,
    rb: &BoundEpoch,
    target: &Source,
    tb: &BoundEpoch,
    reference_trips: &str,
    target_trips: &str,
) -> R<Value> {
    for key in ["manifest_sha256", "mm_sha256", "access_sha256"] {
        let a = string(&reference.hash[key])?;
        let b = string(&target.hash[key])?;
        require(
            hash_syntax(a) && a == b,
            "alias input/access byte identities",
        )?;
    }
    for key in ["state_sha256", "snapshot_sha256"] {
        let a = string(&rb.cp[key])?;
        let b = string(&tb.cp[key])?;
        require(
            hash_syntax(a) && a == b,
            "alias complete native state bytes",
        )?;
    }
    require(
        hash_syntax(reference_trips)
            && reference_trips == target_trips
            && rb.cp["trips_sha256"] == reference_trips
            && tb.cp["trips_sha256"] == target_trips,
        "alias complete trip-table bytes",
    )?;
    let params: full_response::Params = serde_json::from_value(rb.cp["params"].clone())?;
    params.validate().map_err(|e| e.to_string())?;
    let rr = num(&rb.cp["latent_rate"])?;
    let tr = num(&tb.cp["latent_rate"])?;
    require(
        rr > 0.
            && rr.to_bits() == tr.to_bits()
            && rr.to_bits() == params.r0.to_bits()
            && params.r0.to_bits() == 0.15_f64.to_bits(),
        "alias exact positive frozen H0 rate bits",
    )?;
    science_equal(&rb.cp["params"], &tb.cp["params"], "/alias_params")?;
    science_equal(&rb.cp["reference"], &tb.cp["reference"], "/alias_reference")?;
    science_equal(&reference.m, &target.m, "/alias_manifest")?;
    science_equal(&reference.mm, &target.mm, "/alias_mm")?;
    let state_leaves = science_equal(&rb.state, &tb.state, "/alias_native_state")?;
    let snapshot_leaves = science_equal(&rb.snapshot, &tb.snapshot, "/alias_snapshot")?;
    let science_leaves = science_equal(&reference.day, &target.day, "")?;
    let access_leaves = science_equal(&reference.access, &target.access, "/access")?;
    let mut digests = Vec::new();
    for t in [28800, 86400] {
        let a = snapshot_at(&reference.day, t)?;
        require(
            a == snapshot_at(&target.day, t)?,
            "alias canonical physical state",
        )?;
        digests.push(a);
    }
    Ok(json!({
        "science_leaves":science_leaves,"access_leaves":access_leaves,
        "native_state_leaves":state_leaves,"snapshot_leaves":snapshot_leaves,
        "canonical_state_digests":digests,"replay_exclusions":replay_exclusions()
    }))
}

fn exact_file_pair(a: &Path, b: &Path, inventory: &mut Inventory) -> R<Value> {
    let ah = pin_file(a, inventory)?;
    require(
        pin_file(b, inventory)? == ah,
        "alias file byte digest differs",
    )?;
    let size = fs::metadata(a)?.len();
    require(fs::metadata(b)?.len() == size, "alias file size differs")?;
    let mut left = File::open(a)?;
    let mut right = File::open(b)?;
    let mut x = [0u8; 65536];
    let mut y = [0u8; 65536];
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(x.len() as u64) as usize;
        left.read_exact(&mut x[..n])?;
        right.read_exact(&mut y[..n])?;
        require(x[..n] == y[..n], "alias actual file bytes differ")?;
        remaining -= n as u64;
    }
    require(
        pin_file(a, inventory)? == ah && pin_file(b, inventory)? == ah,
        "alias file changed during byte comparison",
    )?;
    Ok(json!({"reference_path":a,"target_path":b,"sha256":ah,"bytes":size}))
}

fn shared_processes(leaf: &Value, runner: &Runner) -> R<Value> {
    let reps = rows(
        &leaf["three_independent_processes"],
        "reference process evidence",
    )?;
    require(
        reps.len() == 3,
        "alias requires three actual reference processes",
    )?;
    let mut ids = BTreeSet::new();
    let mut result = Vec::new();
    for (i, row) in reps.iter().enumerate() {
        let e = if i == 0 {
            require(
                row["kind"] == "original_actual_process",
                "reference original process role",
            )?;
            &row["binding"]["execution"]
        } else {
            require(
                row["kind"] == "new_independent_process",
                "reference repeat process role",
            )?;
            &row["execution"]
        };
        let (pid, ns) = exec_validate(e, runner)?;
        require(
            ids.insert((pid, ns)),
            "alias duplicated a reference process",
        )?;
        result.push(json!({
            "reference_repeat_index":i,"child_pid":pid,"started_unix_ns":ns,
            "execution":e,"shared_evidence":true,"new_process":false
        }));
    }
    Ok(json!(result))
}

fn same_transformed_inputs(
    reference: (&Value, &Value),
    target: (&Value, &Value),
    saved: (&Value, &Value),
) -> R<()> {
    science_equal(reference.0, target.0, "/alias_refinement_manifest")?;
    science_equal(reference.1, target.1, "/alias_refinement_mm")?;
    science_equal(reference.0, saved.0, "/alias_saved_refinement_manifest")?;
    science_equal(reference.1, saved.1, "/alias_saved_refinement_mm")?;
    Ok(())
}

fn bind_refinement_inputs(
    reference: &Source,
    target: &Source,
    leaf: &Value,
    out: &Path,
    inventory: &mut Inventory,
) -> R<Value> {
    let evidence = rows(
        &leaf["refinement"]["execution"],
        "reference refinement executions",
    )?;
    require(
        evidence.len() == 3
            && leaf["refinement"]["passed"] == true
            && integer(&leaf["refinement"]["horizon_s"])? == 28800
            && integer(&leaf["refinement"]["denominator_full_dt5"])? == offered(&target.day)?
            && leaf["refinement"]["denominator_source"] == reference.hash
            && offered(&reference.day)? == offered(&target.day)?,
        "alias unchanged refinement domain and full-day denominator",
    )?;
    require(
        read_pinned(&out.join("refinement.json"), inventory)? == leaf["refinement"],
        "alias reference refinement receipt changed",
    )?;
    let mut result = Vec::new();
    for (i, dt) in [10., 5., 2.5].into_iter().enumerate() {
        let (rm, rx) = grid_inputs(reference, dt)?;
        let (tm, tx) = grid_inputs(target, dt)?;
        let dir = out.join(format!("dt{dt}"));
        let mp = dir.join("manifest.json");
        let xp = dir.join("mm.json");
        let dm = read_pinned(&mp, inventory)?;
        let dx = read_pinned(&xp, inventory)?;
        same_transformed_inputs((&rm, &rx), (&tm, &tx), (&dm, &dx))?;
        let mh = pin_file(&mp, inventory)?;
        let xh = pin_file(&xp, inventory)?;
        require(
            evidence[i]["manifest_sha256"] == mh
                && evidence[i]["mm_sha256"] == xh
                && evidence[i]["day_sha256"] == pin_file(&dir.join("run/day.json"), inventory)?
                && evidence[i]["execution"]
                    == read_pinned(&dir.join("run/run.execution.json"), inventory)?
                && evidence[i]["source"] == reference.hash
                && num(&evidence[i]["step_s"])? == dt
                && integer(&evidence[i]["horizon_s"])? == 28800,
            "alias actual transformed refinement consumer binding",
        )?;
        result.push(json!({
            "step_s":dt,"horizon_s":28800,"manifest_path":mp,"mm_path":xp,
            "manifest_sha256":mh,"mm_sha256":xh,
            "canonical_manifest_sha256":object_hash(&tm)?,
            "canonical_mm_sha256":object_hash(&tx)?,
            "target_transform_identical":true
        }));
    }
    Ok(json!(result))
}

fn bind_reference_raw(leaf: &Value, out: &Path, inventory: &mut Inventory) -> R<()> {
    for (p, h) in leaf["consumed_files"]
        .as_object()
        .ok_or("reference consumed-file inventory")?
    {
        let expected = string(h)?;
        require(
            hash_syntax(expected) && pin_file(Path::new(p), inventory)? == expected,
            "alias reference inventory changed",
        )?;
    }
    let rest = &leaf["restart"];
    require(rest["passed"] == true, "alias reference physical restart")?;
    let dir = out.join("restart");
    for (filename, key) in [
        ("state.qim", "checkpoint_sha256"),
        ("save.json", "save_sha256"),
        ("resume.json", "resume_sha256"),
    ] {
        require(
            pin_file(&dir.join(filename), inventory)? == string(&rest[key])?,
            "alias reference restart bytes changed",
        )?;
    }
    for (filename, key) in [
        ("save.execution.json", "save_execution"),
        ("resume.execution.json", "resume_execution"),
    ] {
        require(
            read_pinned(&dir.join(filename), inventory)? == rest[key],
            "alias reference restart process evidence changed",
        )?;
    }
    Ok(())
}

/// Recomputes an identity alias without launching any process or writing files.
/// The parent writes the returned receipt, and its audit dispatch calls exactly
/// this consumer again. The reference is schema-checked before raw revalidation.
pub(super) fn evaluate(
    bins: &Path,
    target_epoch: &Path,
    reference_verification: &Path,
) -> R<Value> {
    let runner = Runner::new(bins)?;
    let target_epoch = target_epoch.canonicalize()?;
    let reference_verification = reference_verification.canonicalize()?;
    let mut inventory = Inventory::new();
    let leaf = read_pinned(&reference_verification, &mut inventory)?;
    let reference_epoch = PathBuf::from(leaf_epoch(&leaf)?).canonicalize()?;
    let reference_out = reference_verification
        .parent()
        .ok_or("reference verification parent")?;

    // Bind both final subjects independently; never overwrite the reference's
    // source or job identifier with the target's.
    let reference = Source::read_spec(&reference_epoch, &runner, CASE, ROAD_SPEC, 5.)?;
    let target = Source::read_spec(&target_epoch, &runner, CASE, ROAD_SPEC, 5.)?;
    for source in [&reference, &target] {
        report_shape(&source.day, 5., 86400, true)?;
        physical_fates(source)?;
    }
    let rb = bind_epoch(&reference, 12, ROAD_SPEC, &runner, &mut inventory)?;
    let tb = bind_epoch(&target, 12, ROAD_SPEC, &runner, &mut inventory)?;
    let campaign = pair_domain(&reference_epoch, &target_epoch, &rb, &tb)?;
    require(
        leaf["source"] == reference.hash
            && leaf["epoch_binding"] == rb.evidence
            && leaf["binaries"] == json!(runner.hashes),
        "alias leaf original source/epoch/binary binding",
    )?;
    for (name, h) in &runner.hashes {
        require(
            pin_file(&runner.bin.join(name), &mut inventory)? == *h,
            "alias original binary changed",
        )?;
    }
    require(
        pin_file(&runner.bin.join("metroflow-qim-luti"), &mut inventory)?
            == string(&rb.envelope["controller_sha256"])?,
        "alias original producer binary identity",
    )?;

    // The shared reference is an actual newly completed common H0 baseline.
    let common_dir = campaign
        .join(REFERENCE_ARM)
        .join("epoch_0")
        .canonicalize()?;
    for bound in [&rb, &tb] {
        require(
            Path::new(string(&bound.cp["reference"]["dir"])?).canonicalize()? == common_dir,
            "alias common reference path",
        )?;
    }
    require(
        declared_reference(&tb.envelope["job"], &common_dir)?.canonicalize()? == common_dir,
        "alias target declared common baseline",
    )?;
    let common = Source::read_spec(&common_dir, &runner, CASE, ROAD_SPEC, 5.)?;
    report_shape(&common.day, 5., 86400, true)?;
    physical_fates(&common)?;
    let cb = bind_epoch(&common, 0, ROAD_SPEC, &runner, &mut inventory)?;
    require(
        cb.cp["job_id"] == REFERENCE_ARM
            && cb.envelope == rb.envelope
            && rb.cp["reference"]["source"] == common.hash,
        "alias original common H0 baseline source",
    )?;
    let service = full_response::purpose_cost(&common.access, "service")?
        .ok_or("alias missing common service anchor")?;
    let work = full_response::purpose_cost(&common.access, "work")?
        .ok_or("alias missing common work anchor")?;
    let params = full_response::fit_params(0.15, service, work, 0.5)?;
    require(
        num(&rb.cp["reference"]["service_cost_s"])?.to_bits() == service.to_bits()
            && num(&rb.cp["reference"]["work_cost_s"])?.to_bits() == work.to_bits()
            && rb.cp["params"] == serde_json::to_value(&params)?,
        "alias actual common baseline calibration",
    )?;
    let common_actual = actual_execution(&common, &runner, ROAD_SPEC, &mut inventory)?;
    let reference_actual = actual_execution(&reference, &runner, ROAD_SPEC, &mut inventory)?;
    let target_actual = actual_execution(&target, &runner, ROAD_SPEC, &mut inventory)?;
    require(
        leaf["three_independent_processes"][0]["binding"] == reference_actual,
        "alias original physical process chain",
    )?;
    crossing_uses(&reference, false)?;
    crossing_uses(&target, false)?;
    let rt = pin_file(&reference_epoch.join("day/trips.csv"), &mut inventory)?;
    let tt = pin_file(&target_epoch.join("day/trips.csv"), &mut inventory)?;
    let equality = same_input_values(&reference, &rb, &target, &tb, &rt, &tt)?;
    let mut byte_pairs = Vec::new();
    for relative in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "state.json",
        "snapshot.json",
        "day/access_0.json",
        "day/trips.csv",
    ] {
        byte_pairs.push(exact_file_pair(
            &reference_epoch.join(relative),
            &target_epoch.join(relative),
            &mut inventory,
        )?);
    }

    // Only a leaf reaches this call. The parent's execute=false path consumes
    // every original raw physical predicate, rather than trusting its passed flag.
    let validation = validate_receipt(&runner.bin, &reference_verification)?;
    require(
        validation["verified_schema"] == LEAF
            && validation["source"] == reference.hash
            && validation["epoch_binding"] == rb.evidence
            && validation["verification_sha256"]
                == pin_file(&reference_verification, &mut inventory)?,
        "alias original raw verification consumer",
    )?;
    let shared = shared_processes(&leaf, &runner)?;
    let transforms =
        bind_refinement_inputs(&reference, &target, &leaf, reference_out, &mut inventory)?;
    bind_reference_raw(&leaf, reference_out, &mut inventory)?;

    let key = json!({
        "manifest_sha256":target.hash["manifest_sha256"],
        "mm_sha256":target.hash["mm_sha256"],
        "native_state_file_sha256":tb.cp["state_sha256"],
        "snapshot_file_sha256":tb.cp["snapshot_sha256"],
        "params":tb.cp["params"],"latent_rate":tb.cp["latent_rate"],
        "reference":tb.cp["reference"],"law":ROAD_SPEC,"step_s":5,
        "horizon_s":86400,"threads":1,"engine_sha256":runner.hashes[ENGINE],
        "observations":{"full_access":true,"choice":true,"destination":true,
            "state_digest_times_s":[0,28800,86400],"trip_table":true,"trip_cells":[1586]}
    });
    for source in [&reference, &target, &common] {
        source.unchanged()?;
    }
    inventory_unchanged(&inventory)?;
    Ok(json!({
        "schema":SCHEMA,"contract_sha256":CONTRACT_SHA,"passed":true,
        "case":CASE,"campaign_dir":campaign,"source":target.hash,"epoch_binding":tb.evidence,
        "reference_source":reference.hash,"reference_epoch_binding":rb.evidence,
        "reference_verification":{"path":reference_verification,
            "sha256":validation["verification_sha256"],"schema":LEAF},
        "reference_raw_validation":validation,"binaries":runner.hashes,
        "physical_input_key":key,"physical_input_key_sha256":object_hash(&key)?,
        "equality":equality,"exact_file_pairs":byte_pairs,
        "common_baseline_binding":cb.evidence,"common_baseline_actual_process":common_actual,
        "reference_actual_process":reference_actual,"target_actual_process":target_actual,
        "shared_actual_processes":shared,"independent_process_count":3,"new_physical_processes":0,
        "shared_refinement_inputs":transforms,
        "shared_obligations":{"full_day_s":86400,"repeat_step_s":5,
            "full_day_repetitions":3,"refinement_grids_s":[10,5,2.5],"refinement_horizon_s":28800,
            "physical_restart_s":28800,"fresh_resume_to_s":86400},
        "consumed_files":inventory,"full_q04_completion":false,
        "scope":"H0A1 final12 physical predicates share revalidated actual H0A0 evidence for identical input; no new process, slow transition, or induced-effect evidence is claimed"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_null_common_reference_uses_only_the_frozen_same_campaign_default() {
        let common=Path::new("/campaign/witness_h0a0/epoch_0");
        assert_eq!(declared_reference(&json!({"common_reference_epoch":null}),common).unwrap(),common);
        assert_eq!(declared_reference(&json!({"common_reference_epoch":common}),common).unwrap(),common);
        assert_ne!(declared_reference(&json!({"common_reference_epoch":"/foreign/witness_h0a0/epoch_0"}),common).unwrap(),common);
        for value in [json!({}),json!({"common_reference_epoch":7}),json!({"common_reference_epoch":""})] {
            assert!(declared_reference(&value,common).is_err());
        }
    }

    fn hash(c: char) -> String {
        c.to_string().repeat(64)
    }
    fn fixture(arm: &str) -> (Source, BoundEpoch) {
        let adaptive = arm == TARGET_ARM;
        let source_hash = json!({
            "manifest_sha256":hash('a'),"mm_sha256":hash('b'),"access_sha256":hash('c'),
            "day_sha256":if adaptive {hash('d')} else {hash('e')}
        });
        let params = full_response::fit_params(0.15, 43200., 43200., 0.5).unwrap();
        let day = json!({
            "wall_s":1.,"peak_rss_bytes":1024,"timing_s":{
                "original_registry_build":1.,"qim_integerize":1.,"simulation":1.,"final_check_encode":1.},
            "hourly":[{"wall_s":1.,"sinks":12}],
            "route_choice":{"active":true,"counters":{"departure_switches":3}},
            "vehicles":{"offered":[10,0,0]},
            "state_digests":[
                {"time_s":28800,"state_bytes":100,"sha256":hash('f')},
                {"time_s":86400,"state_bytes":101,"sha256":hash('0')}]
        });
        let source = Source {
            dir: PathBuf::from(format!("/campaign/{arm}/epoch_12")),
            m: json!({"calendar":{"config":[103000],"quota":15450}}),
            mm: json!({"bus_supply":[1,2],"response_origin":"common"}),
            day,
            access: json!({"full":{"requested":10}}),
            hash: source_hash.clone(),
        };
        let bound = BoundEpoch {
            cp: json!({
                "job_id":arm,"update_index":12,"latent_rate":0.15,
                "params":params,"state_sha256":hash('1'),"snapshot_sha256":hash('2'),
                "trips_sha256":hash('3'),
                "reference":{"dir":"/campaign/witness_h0a0/epoch_0",
                    "source":{"anchor":"actual-common"},"service_cost_s":43200.,"work_cost_s":43200.},
                "service_observation_mask":vec![adaptive;12]
            }),
            state: json!({"stocks":[{"residents":103000}],"pending":0,"reserve":7}),
            snapshot: json!({"identity":"same-city","roads":[1,2]}),
            envelope: json!({
                "controller_sha256":hash('4'),"source_head":"same-frozen-head",
                "job":{"id":arm,"kind":"witness","crossing":false,"adaptive_rate":adaptive,
                    "updates":12,"alpha":0.5,"common_reference_epoch":if adaptive {
                        json!("/campaign/witness_h0a0/epoch_0")} else {Value::Null}}
            }),
            evidence: json!({"job_id":arm,"update_index":12}),
        };
        (source, bound)
    }
    fn runner() -> Runner {
        Runner {
            bin: PathBuf::new(),
            hashes: BTreeMap::from([(ENGINE.to_owned(), hash('a'))]),
        }
    }
    fn execution(pid: u64) -> Value {
        json!({"bin":ENGINE,"sha256":hash('a'),"exit":0,"wall_s":1.,
            "peak_rss_bytes":1024,"child_pid":pid,"started_unix_ns":1000+pid})
    }

    #[test]
    fn alias_domain_requires_direction_final_index_and_same_campaign() {
        let (r, rb) = fixture(REFERENCE_ARM);
        let (t, tb) = fixture(TARGET_ARM);
        assert_eq!(
            pair_domain(&r.dir, &t.dir, &rb, &tb).unwrap(),
            PathBuf::from("/campaign")
        );
        assert!(pair_domain(&t.dir, &r.dir, &tb, &rb).is_err());
        assert!(pair_domain(&r.dir, Path::new("/other/witness_h0a1/epoch_12"), &rb, &tb).is_err());
        assert!(pair_domain(
            &r.dir,
            Path::new("/campaign/witness_h0a1/epoch_11"),
            &rb,
            &tb
        )
        .is_err());
        for (p, v) in [
            ("/job_id", json!("witness_h1a1")),
            ("/update_index", json!(11)),
        ] {
            let (_, mut b) = fixture(TARGET_ARM);
            *b.cp.pointer_mut(p).unwrap() = v;
            assert!(pair_domain(&r.dir, &t.dir, &rb, &b).is_err());
        }
        for (p, v) in [
            ("/job/crossing", json!(true)),
            ("/job/adaptive_rate", json!(false)),
            ("/controller_sha256", json!(hash('5'))),
            ("/job/alpha", json!(0.75)),
        ] {
            let (_, mut b) = fixture(TARGET_ARM);
            *b.envelope.pointer_mut(p).unwrap() = v;
            assert!(pair_domain(&r.dir, &t.dir, &rb, &b).is_err());
        }
    }

    #[test]
    fn aliases_and_other_receipts_cannot_be_reference_leaves() {
        let v = json!({"schema":LEAF,"contract_sha256":CONTRACT_SHA,"passed":true,"case":CASE,
            "epoch_binding":{"epoch_dir":"/campaign/witness_h0a0/epoch_12",
                "job_id":REFERENCE_ARM,"update_index":12}});
        assert!(leaf_epoch(&v).is_ok());
        for (p, x) in [
            ("/schema", json!(SCHEMA)),
            ("/schema", json!("metroflow-full-q04-induced-effect-v1")),
            ("/contract_sha256", json!(hash('0'))),
            ("/passed", json!(false)),
            ("/epoch_binding/job_id", json!(TARGET_ARM)),
            ("/epoch_binding/update_index", json!(11)),
        ] {
            let mut bad = v.clone();
            *bad.pointer_mut(p).unwrap() = x;
            assert!(leaf_epoch(&bad).is_err());
        }
    }

    #[test]
    fn full_input_consumer_rejects_changed_latent_state_params_and_reference() {
        let (r, rb) = fixture(REFERENCE_ARM);
        let (t, tb) = fixture(TARGET_ARM);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_ok());
        // Same rounded quota and all same physical JSON do not excuse changed rate bits.
        for (p, x) in [
            (
                "/latent_rate",
                json!(f64::from_bits(0.15_f64.to_bits() + 1)),
            ),
            ("/params/theta_s", json!(7000.)),
            ("/reference/source/anchor", json!("another-source")),
            ("/state_sha256", json!(hash('8'))),
            ("/snapshot_sha256", json!(hash('9'))),
        ] {
            let (_, mut b) = fixture(TARGET_ARM);
            *b.cp.pointer_mut(p).unwrap() = x;
            assert!(
                same_input_values(&r, &rb, &t, &b, &hash('3'), &hash('3')).is_err(),
                "{p}"
            );
        }
        let (_, mut b) = fixture(TARGET_ARM);
        b.state["reserve"] = json!(8);
        assert!(same_input_values(&r, &rb, &t, &b, &hash('3'), &hash('3')).is_err());
        let (_, mut b) = fixture(TARGET_ARM);
        b.snapshot["roads"][0] = json!(99);
        assert!(same_input_values(&r, &rb, &t, &b, &hash('3'), &hash('3')).is_err());
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('4')).is_err());
    }

    #[test]
    fn same_consumer_allows_only_declared_timing_and_keeps_trip_access_route_science() {
        let (r, rb) = fixture(REFERENCE_ARM);
        let (mut t, tb) = fixture(TARGET_ARM);
        t.day["wall_s"] = json!(2.);
        t.day["peak_rss_bytes"] = json!(2048);
        t.day["timing_s"]["simulation"] = json!(3.);
        t.day["hourly"][0]["wall_s"] = json!(4.);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_ok());
        t.day["route_choice"]["counters"]["departure_switches"] = json!(4);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_err());
        let (mut t, tb) = fixture(TARGET_ARM);
        t.access["full"]["requested"] = json!(11);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_err());
        let (mut t, tb) = fixture(TARGET_ARM);
        t.m["calendar"]["quota"] = json!(15451);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_err());
        let (mut t, tb) = fixture(TARGET_ARM);
        t.mm["bus_supply"][0] = json!(2);
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_err());
        let (mut t, tb) = fixture(TARGET_ARM);
        t.day["state_digests"][1]["sha256"] = json!(hash('7'));
        assert!(same_input_values(&r, &rb, &t, &tb, &hash('3'), &hash('3')).is_err());
    }

    #[test]
    fn sharing_never_creates_three_processes_from_duplicate_or_invalid_evidence() {
        let v = json!({"three_independent_processes":[
            {"kind":"original_actual_process","binding":{"execution":execution(1)}},
            {"kind":"new_independent_process","execution":execution(2)},
            {"kind":"new_independent_process","execution":execution(3)}]});
        assert_eq!(
            shared_processes(&v, &runner())
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            3
        );
        let mut b = v.clone();
        b["three_independent_processes"][2]["execution"] = execution(2);
        assert!(shared_processes(&b, &runner()).is_err());
        for (key, x) in [
            ("exit", json!(1)),
            ("child_pid", json!(0)),
            ("wall_s", json!(7200.1)),
            ("sha256", json!(hash('b'))),
            ("peak_rss_bytes", json!(CAP + 1)),
        ] {
            let mut b = v.clone();
            b["three_independent_processes"][1]["execution"][key] = x;
            assert!(shared_processes(&b, &runner()).is_err());
        }
        let mut b = v.clone();
        b["three_independent_processes"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(shared_processes(&b, &runner()).is_err());
    }

    #[test]
    fn actual_saved_refinement_inputs_must_equal_both_reconstructed_transforms() {
        let m = json!({"static":{"step_s":2.5,"identity":"m"},"calendar":{"quota":15450}});
        let x = json!({"identity":"x","manifest_static_identity":"m","service":15450});
        assert!(same_transformed_inputs((&m, &x), (&m, &x), (&m, &x)).is_ok());
        let mut altered = m.clone();
        altered["static"]["step_s"] = json!(5.);
        assert!(same_transformed_inputs((&m, &x), (&m, &x), (&altered, &x)).is_err());
        let mut altered = x.clone();
        altered["service"] = json!(15451);
        assert!(same_transformed_inputs((&m, &x), (&m, &altered), (&m, &x)).is_err());
    }
}
