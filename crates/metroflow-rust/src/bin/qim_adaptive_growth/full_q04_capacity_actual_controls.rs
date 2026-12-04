//! One explicit C09 control over the actual retained Valley epoch 1.
//! Test-only child of full_q04_audit. No process launch or production mutation.
use super::*;
use std::io::Write;

const EPOCH: &str =
    "/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_1";
const PINNED: [(&str, &str); 6] = [
    (
        "proposal/manifest.json",
        "f70425bad12c6f9821d18f579cf75c1c1f6c506154e665936b2160356f8bddf1",
    ),
    (
        "proposal/mm.json",
        "045a109d3f1e16d9dcfbc3586c0d5f0b03e106f7b3eed4f3daa11f8fa45c5678",
    ),
    (
        "balanced/manifest.json",
        "1195d0c838de0f19c26c51b1cc97e7f70b66aabb4361379f4dbaa294d80a7e5b",
    ),
    (
        "balanced/mm.json",
        "9db016b97665482c8aa0476ded454a7c76a1833b51b96050af1d75631fc16b40",
    ),
    (
        "balanced/update.json",
        "5bd44c9ed193311079a2d388691c5a25344fd4d8fef38ecff117614bc1dd4c9d",
    ),
    (
        "receipt.json",
        "e8b07f09aaaaa310ff33a2c07b2cc6aef62fb2e43b8abd6e64adab49ac559fc1",
    ),
];

fn input_pins(epoch: &Path) -> R<BTreeMap<String, String>> {
    let mut hashes = BTreeMap::new();
    for (relative, expected) in PINNED {
        let p = epoch.join(relative);
        let actual = file_sha(&p)?;
        require(
            actual == expected,
            &format!("pinned actual Valley input {relative}"),
        )?;
        hashes.insert(p.to_string_lossy().into_owned(), actual);
    }
    Ok(hashes)
}

fn actual_control() -> R<Value> {
    let epoch = Path::new(EPOCH).canonicalize()?;
    let pins = input_pins(&epoch)?;
    // read() is the same strict native JSON reader as the production consumer.
    let proposal = read(&epoch.join("proposal/manifest.json"))?;
    let proposal_mm = read(&epoch.join("proposal/mm.json"))?;
    let balanced = read(&epoch.join("balanced/manifest.json"))?;
    let balanced_mm = read(&epoch.join("balanced/mm.json"))?;
    let certificate = read(&epoch.join("balanced/update.json"))?;
    let receipt = read(&epoch.join("receipt.json"))?;
    require(
        receipt["schema"] == "full_q04_epoch_v1"
            && receipt["job_id"] == "long_valley"
            && receipt["update_index"] == 1
            && receipt["native_epoch"] == 4,
        "actual Valley epoch identity",
    )?;
    let policy = &receipt["capacity"];
    let transfer_report = &receipt["transfer"];
    let valid = capacity_consumer(
        &proposal,
        &proposal_mm,
        &balanced,
        &balanced_mm,
        &certificate,
        policy,
        transfer_report,
        PINNED[0].1,
        PINNED[1].1,
    )?;
    let tolerance = num(&policy["absolute_tolerance_persons"])?;
    require(
        tolerance > 0.,
        "existing positive continuous capacity tolerance",
    )?;

    // Find the lexicographically first declared positive donor/receiver pair
    // in one actual work row. The receiver must already be saturated under
    // the production ledger; both weights must remain positive nondefault
    // overrides. Selection never probes the acceptance outcome.
    let work = work_input(&balanced)?;
    let mut saturated = BTreeSet::new();
    for column in records(&valid["columns"])? {
        if (num(&column[3])? - num(&column[1])?).abs() <= tolerance {
            saturated.insert(count(&column[0])?);
        }
    }
    let mut selected = None;
    'choose: for (home, weights) in &work.weights {
        let scale = work.demand * (work.homes[home] / work.population) / work.capacity;
        for (donor, donor_weight) in weights {
            let delta = 0.25 * donor_weight;
            let donor_after = donor_weight - delta;
            for (receiver, receiver_weight) in weights {
                let receiver_after = receiver_weight + delta;
                if donor != receiver
                    && saturated.contains(receiver)
                    && donor_after > 0.
                    && receiver_after.is_finite()
                    && donor_after != work.stocks[donor]
                    && receiver_after != work.stocks[receiver]
                    && scale * delta > 100. * tolerance
                {
                    selected = Some((
                        *home,
                        *donor,
                        *receiver,
                        *donor_weight,
                        *receiver_weight,
                        donor_after,
                        receiver_after,
                        delta,
                        scale * delta,
                    ));
                    break 'choose;
                }
            }
        }
    }
    let (
        home,
        donor,
        receiver,
        donor_before,
        receiver_before,
        donor_after,
        receiver_after,
        delta,
        person_delta,
    ) = selected.ok_or("no predeclared visible positive row-preserving mutation")?;

    let mut mutant_m = balanced.clone();
    let mut mutant_mm = balanced_mm.clone();
    let row = mutant_m["calendar"]["destination_choice"]
        .as_array_mut()
        .ok_or("serialized destination rows")?
        .iter_mut()
        .find(|r| r[0].as_u64() == Some(home) && r[1].as_u64() == Some(work.work))
        .ok_or("chosen serialized work row")?;
    let mut changed = 0;
    for cell in row[2]
        .as_array_mut()
        .ok_or("serialized destination weights")?
    {
        let id = count(&cell[0])?;
        if id == donor {
            cell[1] = json!(donor_after);
            changed += 1;
        } else if id == receiver {
            cell[1] = json!(receiver_after);
            changed += 1;
        }
    }
    require(changed == 2, "exactly two work weights changed")?;
    let changed_row = row.clone();

    // Use the real identity routine; no stale-hash rejection can count.
    reseal(&mut mutant_m, &mut mutant_mm)?;
    let mutant_manifest_bytes = serde_json::to_vec(&mutant_m)?;
    let mutant_sidecar_bytes = serde_json::to_vec(&mutant_mm)?;
    // The constructed Values have unique map keys. Roundtrip the exact JSON
    // bytes so the tested object is a serialized-input mutation.
    let mutant_m: Value = serde_json::from_slice(&mutant_manifest_bytes)?;
    let mutant_mm: Value = serde_json::from_slice(&mutant_sidecar_bytes)?;
    identity(&mutant_m, &mutant_mm)?;
    capacity_only(&proposal, &mutant_m)?;
    let mutant_certificate = json!({
        "policy":policy,
        "next_schedule_identity":mutant_m["calendar"]["schedule_identity"],
        "next_static_identity":mutant_m["static"]["identity"],
        "next_mm_identity":mutant_mm["identity"],
    });

    // This is the exact production serialized-ledger reconstruction, not a
    // second implementation of capacity or a new acceptance tolerance.
    let measured = work_movement(&proposal, &mutant_m)?;
    require(
        measured["next_overrides"] == valid["next_overrides"]
            && num(&measured["max_row_residual_persons"])? <= tolerance
            && num(&measured["column_total_residual_persons"])? <= tolerance,
        "mutation must preserve support, each row and total work",
    )?;
    let receiver_column = records(&measured["columns"])?
        .iter()
        .find(|c| c[0].as_u64() == Some(receiver))
        .ok_or("mutated receiver column")?;
    require(
        num(&receiver_column[3])? > num(&receiver_column[1])? + tolerance
            && num(&measured["after_excess_persons"])? > tolerance,
        "actual serialized mutation must violate continuous capacity",
    )?;

    let rejected = capacity_consumer(
        &proposal,
        &proposal_mm,
        &mutant_m,
        &mutant_mm,
        &mutant_certificate,
        policy,
        transfer_report,
        PINNED[0].1,
        PINNED[1].1,
    )
    .expect_err("actual capacity overload was accepted")
    .to_string();
    // The existing numerical excess-vs-ledger comparison precedes the later
    // final-feasibility check. Require that exact reached predicate, not any Err.
    require(
        rejected == "actual continuous ledger after_excess_persons",
        &format!("mutation rejected by the wrong predicate: {rejected}"),
    )?;
    require(
        input_pins(&epoch)? == pins,
        "actual inputs changed during control",
    )?;
    Ok(json!({
        "schema":"metroflow-c09-actual-capacity-control-v1",
        "fixture_epoch":epoch,"fixture_input_sha256":pins,
        "consumer":"full_q04::audit::capacity_consumer",
        "consumer_source_sha256":sha(include_bytes!("full_q04_audit.rs")),
        "control_source_sha256":sha(include_bytes!("full_q04_capacity_actual_controls.rs")),
        "test_executable_sha256":file_sha(&std::env::current_exe()?)?,
        "valid_control":{"accepted":true,"actual_continuous_capacity":valid},
        "mutant":{
            "operation":"shift positive serialized work weight within one row into an already saturated destination",
            "location":"balanced manifest calendar.destination_choice; corresponding MM identity resealed",
            "home":home,"donor":donor,"receiver":receiver,
            "donor_weight_before":donor_before,"donor_weight_after":donor_after,
            "receiver_weight_before":receiver_before,"receiver_weight_after":receiver_after,
            "weight_delta":delta,"continuous_work_person_delta":person_delta,
            "changed_serialized_row":changed_row,
            "serialized_manifest_sha256":sha(&mutant_manifest_bytes),
            "serialized_sidecar_sha256":sha(&mutant_sidecar_bytes),
            "legitimate_identities_passed":true,"unchanged_nonwork_physics_passed":true,
            "row_conservation_passed":true,"support_count_unchanged":true,
            "actual_continuous_capacity":measured,
            "accepted":false,"error":rejected,"numerical_excess_predicate_reached":true,
            "hash_only_rejection_used":false,
            "later_final_feasibility_predicate_claim":false
        },
        "unchanged_actual_files_rechecked":true,
        "new_physical_processes":0,"actual_execution_receipts_created":0,
        "mutated_scientific_inputs_persisted":false,
        "control_passed":true,"scientific_q04_pass":false,"full_q04_completion":false,
        "scope":"one actual-data valid control and one native numerical rejection; continuous work capacity only"
    }))
}

#[test]
#[ignore = "explicit C09 retained-data control; requires output path, launches no physics"]
fn actual_valley_n1_capacity_valid_and_resealed_overload() {
    let output = PathBuf::from(
        std::env::var_os("METROFLOW_Q04_CAPACITY_CONTROL_OUT")
            .expect("set METROFLOW_Q04_CAPACITY_CONTROL_OUT to a new ordinary JSON report"),
    );
    assert!(
        output.file_name().and_then(|x| x.to_str()) == Some("capacity_actual_control.json"),
        "use capacity_actual_control.json, never an execution/rusage filename"
    );
    assert!(!output.exists(), "control output already exists");
    let report = actual_control().expect("actual retained-data capacity control failed");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)
        .expect("create new control receipt");
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.write_all(b"\n").unwrap();
    println!("actual Valley epoch 1: original accepted; row-preserving overloaded input rejected by numerical excess predicate");
}
