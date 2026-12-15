//! Fixed-six-input causal-source experiment. All three grids use the new engine.
//! Physical inputs stay fixed; the event-clock law requires an explicit candidate spec.
use super::gridrank::{CandidateSpec, LEVELS, NAMES};
use super::*;

fn run_one(
    source: &Path,
    old_runner: &Runner,
    runner: &Runner,
    out: &Path,
    step_s: f64,
    candidate: &CandidateSpec,
) -> R<Value> {
    let old = Source::read(source, old_runner, "valley_weekday_s7")?;
    CandidateSpec::from_source(string(&old.day["run_spec"])?, Some(candidate.launch()))?;
    fs::create_dir(out)?;
    let balanced = out.join("balanced");
    fs::create_dir(&balanced)?;
    let mut manifest = old.m.clone();
    let mut mm = old.mm.clone();
    manifest["static"]["step_s"] = json!(step_s);
    mm["manifest_static_identity"] = json!(seal(&mut manifest["static"], "identity")?);
    seal(&mut mm, "identity")?;
    identity(&manifest, &mm)?;
    let mp = balanced.join("manifest.json");
    let xp = balanced.join("mm.json");
    write(&mp, &manifest)?;
    write(&xp, &mm)?;

    let day = out.join("day");
    fs::create_dir(&day)?;
    let access = day.join("access_0.json");
    runner.launch(
        ENGINE,
        &[
            path(&mp)?,
            "86400".into(),
            path(&day.join("day.json"))?,
            "0,28800,86400".into(),
            format!("{};mm={}", candidate.launch(), path(&xp)?),
        ],
        &day.join("run"),
        Some(&access),
    )?;
    let (mut row, day) = gridrank::load_candidate_grid(out, runner, step_s, &old, candidate)?;
    row["execution_finished"] = json!(execution_finished(Some(&row["execution"]), Some(&day)));
    row["observed_time_s"] = day["time_s"].clone();
    row["policy"] = json!(source
        .file_name()
        .and_then(|x| x.to_str())
        .ok_or("policy path")?);
    row["source"] = old.hash.clone();
    old.unchanged()?;
    write(&out.join("metrics.json"), &row)?;
    Ok(row)
}

fn execution_finished(execution: Option<&Value>, day: Option<&Value>) -> Option<bool> {
    let execution = execution?;
    if execution["exit"].as_i64() != Some(0) {
        return Some(false);
    }
    day?["time_s"].as_f64().map(|time| time == 86400.)
}

fn failed_row(policy: &str, step_s: f64, out: &Path, error: String) -> Value {
    // Process completion and scientific admission are different observations.
    // Missing receipts/horizons remain unknown; an exit-zero full day can still
    // fail the strict input, fate, mass, identity or resource admission checks.
    let execution = read(&out.join("day/run.execution.json")).ok();
    let day = read(&out.join("day/day.json")).ok();
    let finished = execution_finished(execution.as_ref(), day.as_ref());
    let time = day.as_ref().map(|value| &value["time_s"]);
    json!({
        "passed": false, "policy": policy, "step_s": step_s,
        "error": error, "execution": execution,
        "execution_finished": finished, "observed_time_s": time
    })
}

/// Every write uses a fresh name, matching the parent's create_new contract.
/// The complete level and final campaign progress retain their conventional names.
fn checkpoint_progress(out: &Path, level_index: usize, rows: &[Value], elapsed_s: f64) -> R<()> {
    require(
        level_index < LEVELS.len()
            && [2, 4, 6].contains(&rows.len())
            && elapsed_s.is_finite()
            && elapsed_s >= 0.,
        "bounded nodewait progress snapshot",
    )?;
    let label = LEVELS[level_index].0;
    let total_rows = level_index * NAMES.len() + rows.len();
    let level_file = if rows.len() == NAMES.len() {
        "level.json".to_owned()
    } else {
        format!("level-{:02}.json", rows.len())
    };
    write(&out.join(label).join(level_file), &json!(rows))?;
    write(
        &out.join(format!("progress-{total_rows:02}.json")),
        &json!({
            "status": "RUNNING", "completed_levels": level_index,
            "current_level": label, "current_rows": rows.len(),
            "rows_recorded": total_rows, "elapsed_s": elapsed_s
        }),
    )
}

fn refinements(out: &Path, levels: &[Vec<Value>]) -> Vec<Value> {
    NAMES
        .iter()
        .enumerate()
        .map(|(idx, policy)| {
            let result = (|| -> R<Value> {
                let days = LEVELS
                    .iter()
                    .map(|(label, _)| read(&out.join(label).join(policy).join("day/day.json")))
                    .collect::<R<Vec<_>>>()?;
                let mut pairs = Vec::new();
                for (lo, hi) in [(0, 1), (1, 2)] {
                    let demand = num(&levels[hi][idx]["offered"])?;
                    let mut pair = verify::refinement(&days[lo], &days[hi], demand, 24)?;
                    pair["levels"] = json!([lo, hi]);
                    pairs.push(pair);
                }
                Ok(json!({"policy": policy, "pairs": pairs}))
            })();
            result.unwrap_or_else(
                |error| json!({"policy": policy, "passed": false, "error": error.to_string()}),
            )
        })
        .collect()
}

/// R01's fixed finite-grid predicates. Incomplete evidence never supplies a pass.
fn evaluate(levels: &[Vec<Value>], refinements: &[Value]) -> R<Value> {
    require(
        levels.len() == LEVELS.len() && levels.iter().all(|rows| rows.len() == NAMES.len()),
        "nodewait requires all eighteen grid rows",
    )?;
    let complete = levels.iter().flatten().all(|row| row["passed"] == true);
    if !complete {
        return Ok(json!({
            "city_grid_pass": false,
            "gates": {
                "all_18_days_admitted": false,
                "all_12_original_mean_curve_pairs": null,
                "all_5_gain_magnitudes": null,
                "same_qualified_fine_winner": null
            },
            "analysis": null,
            "fine_selected_index": null,
            "fine_selected_policy": null,
            "failure_reasons": ["INCOMPLETE_OR_UNADMITTED_GRID_MATRIX"]
        }));
    }

    let analysis = gridrank::summarize(levels)?;
    let gains = analysis["candidate_gains"]
        .as_array()
        .ok_or("candidate gains")?;
    require(gains.len() == NAMES.len(), "complete gain census")?;
    let gain_pass = gains
        .iter()
        .skip(1)
        .all(|row| row["magnitude_consistent"] == true);
    let winners = analysis["grid_best_indices"]
        .as_array()
        .ok_or("grid winners")?;
    require(winners.len() == LEVELS.len(), "complete winner census")?;
    let i2 = winners[1].as_u64().ok_or("fine winner")? as usize;
    let i3 = winners[2].as_u64().ok_or("finest winner")? as usize;
    require(i2 < NAMES.len() && i3 < NAMES.len(), "winner domain")?;
    let winner_pass = i2 == i3;
    let mean_curve_pass = refinements.len() == NAMES.len()
        && refinements.iter().enumerate().all(|(i, row)| {
            row["policy"] == NAMES[i]
                && row["pairs"].as_array().is_some_and(|pairs| {
                    pairs.len() == 2
                        && pairs.iter().enumerate().all(|(j, pair)| {
                            pair["passed"] == true && pair["levels"] == json!([j, j + 1])
                        })
                })
        });
    let mut failures = Vec::new();
    if !mean_curve_pass {
        failures.push("ORIGINAL_MEAN_OR_CURVE_REFINEMENT_FAILED");
    }
    if !gain_pass {
        failures.push("GAIN_MAGNITUDE_CONVERGENCE_FAILED");
    }
    if !winner_pass {
        failures.push("QUALIFIED_FINE_WINNERS_DISAGREE");
    }
    Ok(json!({
        "city_grid_pass": mean_curve_pass && gain_pass && winner_pass,
        "gates": {
            "all_18_days_admitted": true,
            "all_12_original_mean_curve_pairs": mean_curve_pass,
            "all_5_gain_magnitudes": gain_pass,
            "same_qualified_fine_winner": winner_pass
        },
        "analysis": analysis,
        "fine_selected_index": winner_pass.then_some(i2),
        "fine_selected_policy": winner_pass.then_some(NAMES[i2]),
        "failure_reasons": failures
    }))
}

fn verify_preserved(cp: &Path, lock: &Value, old: &Runner, new: &Runner) -> R<()> {
    gridrank::verify_locked_files(cp, lock)?;
    for runner in [old, new] {
        for (name, expected) in &runner.hashes {
            require(
                file_sha(&runner.bin.join(name))? == *expected,
                "pinned campaign binary changed",
            )?;
        }
    }
    Ok(())
}

pub(super) fn run(a: &[String]) -> R<()> {
    let (cp, old_bins, new_bins, out, requested) = match a {
        [cp, old_bins, new_bins, out] => (cp, old_bins, new_bins, out, None),
        [cp, old_bins, new_bins, out, spec] => (cp, old_bins, new_bins, out, Some(spec.as_str())),
        _ => {
            return Err(
                "adaptive-nodewait OLD_CHECKPOINT OLD_BIN_DIR NEW_BIN_DIR OUT [CANDIDATE_SPEC]"
                    .into(),
            )
        }
    };
    let start = Instant::now();
    let cp = Path::new(cp).canonicalize()?;
    let old_runner = Runner::new(Path::new(old_bins))?;
    let runner = Runner::new(Path::new(new_bins))?;
    let (lock, coarse) = gridrank::locked_coarse(&cp, &old_runner)?;
    require(
        runner.hashes[ENGINE] != old_runner.hashes[ENGINE],
        "candidate engine must have a new executable identity",
    )?;
    let mut source_hashes = Vec::new();
    let mut candidate = None;
    for policy in NAMES {
        let old = Source::read(&cp.join(policy), &old_runner, "valley_weekday_s7")?;
        let spec = CandidateSpec::from_source(string(&old.day["run_spec"])?, requested)?;
        source_hashes.push(json!({
            "policy": policy, "source": old.hash,
            "legacy_run_spec": old.day["run_spec"],
            "legacy_model_identity": old.day["model_identity"]
        }));
        candidate = Some(spec);
    }
    let candidate = candidate.ok_or("no frozen source")?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let contract = json!({
        "schema": "q04_nodewait_contract_v1",
        "source_checkpoint": path(&cp)?,
        "source_lock": lock,
        "source_lock_content_sha256": sha(&serde_json::to_vec(&lock)?),
        "sources": source_hashes,
        "old_bin_dir": path(&old_runner.bin)?,
        "new_bin_dir": path(&runner.bin)?,
        "old_binaries": old_runner.hashes,
        "new_binaries": runner.hashes,
        "candidate_launch_spec": candidate.launch(),
        "candidate_canonical_without_mm": candidate.canonical(),
        "required_model_identity_token": "+source-causal-v1",
        "required_model_identity_tokens": candidate.required_model_identity_tokens(),
        "candidate_clock": candidate.clock_name(),
        "policies": NAMES,
        "steps_s": [5.0, 2.5, 1.25],
        "horizon_s": 86400,
        "planned_new_full_days": 18,
        "maximum_concurrent_children": 2,
        "engine_threads": 1,
        "child_wall_cap_s": 7200,
        "child_address_and_rss_cap_bytes": CAP,
        "objective": "sum(class ledger[2] + ledger[3]) vehicle-s; hold[4] separate",
        "gain_absolute_tolerance_vehicle_s": 3600,
        "gain_relative_tolerance": 0.05,
        "minimum_qualified_improvement_vehicle_s": 3600,
        "feasibility": "F <= F0 and F*N0 <= F0*N by exact integer counts",
        "mean_tolerance": "max(1 second, 0.02*finer mean)",
        "curve_fraction_tolerance": 0.02,
        "scope": "fixed six epoch15 inputs; only time-grid reseal and explicitly selected causal-source/clock law"
    });
    // This pre-execution checkpoint binds the expensive work to frozen inputs,
    // binaries, law and thresholds; old 5 s observations are historical controls.
    write(&out.join("contract.json"), &contract)?;
    write(&out.join("historical_coarse.json"), &json!(coarse))?;

    let mut levels: Vec<Vec<Value>> = Vec::new();
    for (label, step_s) in LEVELS {
        let dest = out.join(label);
        fs::create_dir(&dest)?;
        let mut rows = Vec::new();
        for lo in [0usize, 2, 4] {
            let pair = std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for policy in &NAMES[lo..lo + 2] {
                    let source = cp.join(policy);
                    let target = dest.join(policy);
                    let old_runner = &old_runner;
                    let runner = &runner;
                    let candidate = &candidate;
                    handles.push(scope.spawn(move || {
                        run_one(&source, old_runner, runner, &target, step_s, candidate)
                            .map_err(|error| error.to_string())
                    }));
                }
                handles.into_iter().map(|h| h.join()).collect::<Vec<_>>()
            });
            for (offset, outcome) in pair.into_iter().enumerate() {
                let policy = NAMES[lo + offset];
                let target = dest.join(policy);
                let row = match outcome {
                    Ok(Ok(row)) => row,
                    Ok(Err(error)) => failed_row(policy, step_s, &target, error),
                    Err(_) => failed_row(policy, step_s, &target, "grid worker panic".into()),
                };
                write(&dest.join(format!("{policy}.result.json")), &row)?;
                println!(
                    "{}",
                    json!({
                        "policy": policy, "step_s": step_s, "passed": row["passed"],
                        "wait_vehicle_s": row["wait_vehicle_s"], "error": row["error"]
                    })
                );
                rows.push(row);
            }
            checkpoint_progress(&out, levels.len(), &rows, start.elapsed().as_secs_f64())?;
        }
        levels.push(rows);
    }

    let admitted_complete = levels.iter().flatten().all(|row| row["passed"] == true);
    let execution_complete = levels
        .iter()
        .flatten()
        .all(|row| row["execution_finished"] == true);
    let refinements = if admitted_complete {
        refinements(&out, &levels)
    } else {
        Vec::new()
    };
    let mut decision = evaluate(&levels, &refinements).unwrap_or_else(|error| {
        json!({
            "city_grid_pass": false, "analysis": null, "gates": {},
            "fine_selected_index": null, "fine_selected_policy": null,
            "failure_reasons": ["NATIVE_GATE_EVALUATION_ERROR"],
            "error": error.to_string()
        })
    });
    let preservation =
        verify_preserved(&cp, &lock, &old_runner, &runner).map_err(|error| error.to_string());
    decision["gates"]["sources_and_binaries_unchanged"] = json!(preservation.is_ok());
    if preservation.is_err() {
        decision["city_grid_pass"] = json!(false);
        decision["failure_reasons"]
            .as_array_mut()
            .ok_or("failure reasons")?
            .push(json!("SOURCE_OR_BINARY_IDENTITY_CHANGED"));
    }
    let admitted_days = levels
        .iter()
        .flatten()
        .filter(|row| row["passed"] == true)
        .count();
    let completed_days = levels
        .iter()
        .flatten()
        .filter(|row| row["execution_finished"] == true)
        .count();
    let executions = levels
        .iter()
        .flatten()
        .filter_map(|row| row["execution"].as_object().map(|_| &row["execution"]))
        .collect::<Vec<_>>();
    let child_wall_sum = executions
        .iter()
        .filter_map(|row| row["wall_s"].as_f64())
        .sum::<f64>();
    let peak_child_rss = executions
        .iter()
        .filter_map(|row| row["peak_rss_bytes"].as_u64())
        .max();
    let passed = decision["city_grid_pass"] == true;
    let result = json!({
        "schema": "q04_nodewait_v1",
        "passed": passed,
        "execution_complete": execution_complete,
        "admitted_complete": admitted_complete,
        "local_entry_pass": null,
        "city_grid_pass": passed,
        "city_blocker_pass": null,
        "release_status": "NOT_REQUESTED_Q04_Q05_PLANNED",
        "remaining_admission_evidence": [
            "local entry is assessed by the separate implementation receipt",
            "deterministic finest-grid replay",
            "source-correct 28800 s checkpoint and fresh-process resume to 86400 s"
        ],
        "contract_sha256": file_sha(&out.join("contract.json"))?,
        "levels": levels,
        "analysis": decision["analysis"],
        "gates": decision["gates"],
        "failure_reasons": decision["failure_reasons"],
        "gate_evaluation_error": decision["error"],
        "fine_selected_index": decision["fine_selected_index"],
        "fine_selected_policy": decision["fine_selected_policy"],
        "full_day_refinements": refinements,
        "source_preservation_error": preservation.err(),
        "planned_new_full_days": 18,
        "rows_recorded": 18,
        "completed_new_full_days": completed_days,
        "admitted_new_full_days": admitted_days,
        "recorded_child_executions": executions.len(),
        "child_wall_s_sum": child_wall_sum,
        "peak_child_rss_bytes": peak_child_rss,
        "elapsed_s": start.elapsed().as_secs_f64(),
        "scope": "empirical fixed-input finite-grid correction experiment; no continuum or full Q04 acceptance"
    });
    write(&out.join("campaign.json"), &result)?;
    write(
        &out.join("progress.json"),
        &json!({
            "status": "FINISHED", "rows_recorded": 18, "city_grid_pass": passed,
            "elapsed_s": start.elapsed().as_secs_f64()
        }),
    )?;
    println!(
        "{}",
        json!({
            "campaign": path(&out.join("campaign.json"))?,
            "execution_complete": execution_complete, "admitted_complete": admitted_complete,
            "city_grid_pass": passed,
            "completed_new_full_days": completed_days,
        "admitted_new_full_days": admitted_days,
            "failure_reasons": result["failure_reasons"]
        })
    );
    require(passed, "nodewait city grid gates failed; see campaign.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "metroflow-nodewait-test-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn progress_snapshots_survive_three_successive_pairs() {
        let temp = TempDir::new();
        fs::create_dir(temp.0.join("dt5")).unwrap();
        let contract = temp.0.join("contract.json");
        write(&contract, &json!({"frozen": true})).unwrap();
        let contract_hash = file_sha(&contract).unwrap();
        let mut snapshots = Vec::new();
        for count in [2usize, 4, 6] {
            let rows = (0..count)
                .map(|i| json!({"policy": NAMES[i]}))
                .collect::<Vec<_>>();
            checkpoint_progress(&temp.0, 0, &rows, count as f64).unwrap();
            let progress = temp.0.join(format!("progress-{count:02}.json"));
            let level = temp.0.join("dt5").join(if count == 6 {
                "level.json".into()
            } else {
                format!("level-{count:02}.json")
            });
            assert_eq!(read(&progress).unwrap()["rows_recorded"], count);
            assert_eq!(read(&level).unwrap().as_array().unwrap().len(), count);
            snapshots.push((progress.clone(), file_sha(&progress).unwrap()));
            snapshots.push((level.clone(), file_sha(&level).unwrap()));
        }
        write(
            &temp.0.join("progress.json"),
            &json!({"status": "FINISHED"}),
        )
        .unwrap();
        assert_eq!(file_sha(&contract).unwrap(), contract_hash);
        for (file, expected) in snapshots {
            assert_eq!(file_sha(&file).unwrap(), expected);
        }
        // Reusing an immutable snapshot still fails instead of overwriting it.
        let rows = vec![Value::Null; 6];
        assert!(checkpoint_progress(&temp.0, 0, &rows, 7.).is_err());
        assert!(write(&contract, &json!({"frozen": false})).is_err());
    }

    #[test]
    fn failed_admission_can_preserve_completed_execution() {
        let temp = TempDir::new();
        fs::create_dir(temp.0.join("day")).unwrap();
        write(&temp.0.join("day/run.execution.json"), &json!({"exit": 0})).unwrap();
        write(&temp.0.join("day/day.json"), &json!({"time_s": 86400})).unwrap();
        let row = failed_row(NAMES[0], 5., &temp.0, "mass admission failed".into());
        assert_eq!(row["passed"], false);
        assert_eq!(row["execution_finished"], true);
        assert_eq!(row["observed_time_s"], 86400);
        let absent = failed_row(NAMES[0], 5., &temp.0.join("absent"), "not launched".into());
        assert!(absent["execution_finished"].is_null());
        assert_eq!(
            execution_finished(Some(&json!({"exit": 124})), None),
            Some(false)
        );
        assert_eq!(
            execution_finished(Some(&json!({"exit": 0})), Some(&json!({"time_s": 28800}))),
            Some(false)
        );
    }

    fn matrix() -> Vec<Vec<Value>> {
        (0..3)
            .map(|_| {
                (0..6).map(|i| json!({
                "passed": true, "requested": 100, "failures": 2,
                "wait_vehicle_s": if i == 0 { 100000. } else if i == 1 { 90000. } else { 110000. },
                "execution": {"wall_s": 1.}
            })).collect()
            })
            .collect()
    }
    fn good_refinements() -> Vec<Value> {
        NAMES
            .iter()
            .map(|policy| {
                json!({
                    "policy": policy,
                    "pairs": [
                        {"levels": [0, 1], "passed": true},
                        {"levels": [1, 2], "passed": true}
                    ]
                })
            })
            .collect()
    }

    #[test]
    fn consistent_qualified_candidate_is_admitted() {
        let result = evaluate(&matrix(), &good_refinements()).unwrap();
        assert_eq!(result["city_grid_pass"], true);
        assert_eq!(result["fine_selected_index"], 1);
    }

    #[test]
    fn both_baseline_winners_are_allowed() {
        let mut levels = matrix();
        for rows in &mut levels {
            rows[1]["wait_vehicle_s"] = json!(100000.);
        }
        let result = evaluate(&levels, &good_refinements()).unwrap();
        assert_eq!(result["city_grid_pass"], true);
        assert_eq!(result["fine_selected_index"], 0);
    }

    #[test]
    fn gain_gate_covers_losing_candidates_too() {
        let mut levels = matrix();
        levels[2][5]["wait_vehicle_s"] = json!(120000.);
        let result = evaluate(&levels, &good_refinements()).unwrap();
        assert_eq!(result["gates"]["same_qualified_fine_winner"], true);
        assert_eq!(result["gates"]["all_5_gain_magnitudes"], false);
        assert_eq!(result["city_grid_pass"], false);
    }

    #[test]
    fn common_feasible_candidate_does_not_replace_same_winner_gate() {
        let mut levels = matrix();
        for rows in &mut levels {
            rows[2]["wait_vehicle_s"] = json!(89000.);
        }
        levels[2][1]["wait_vehicle_s"] = json!(88000.);
        let result = evaluate(&levels, &good_refinements()).unwrap();
        assert_eq!(result["gates"]["all_5_gain_magnitudes"], true);
        assert_eq!(result["gates"]["same_qualified_fine_winner"], false);
        assert_eq!(result["city_grid_pass"], false);
    }

    #[test]
    fn exact_failure_rate_feasibility_is_preserved() {
        let mut levels = matrix();
        for rows in &mut levels {
            rows[1]["requested"] = json!(99);
        }
        let result = evaluate(&levels, &good_refinements()).unwrap();
        assert_eq!(result["fine_selected_index"], 0);
        assert_eq!(
            result["analysis"]["candidate_gains"][1]["qualified_on_two_fine"],
            false
        );
    }

    #[test]
    fn missing_or_failed_rows_never_supply_pass() {
        let mut levels = matrix();
        levels[2][4] = json!({"passed": false, "error": "failed child"});
        let result = evaluate(&levels, &good_refinements()).unwrap();
        assert_eq!(result["city_grid_pass"], false);
        assert!(result["analysis"].is_null());
        levels.pop();
        assert!(evaluate(&levels, &good_refinements()).is_err());
    }

    #[test]
    fn every_original_refinement_remains_required() {
        let mut pairs = good_refinements();
        pairs[5]["pairs"][0]["passed"] = json!(false);
        assert_eq!(
            evaluate(&matrix(), &pairs).unwrap()["city_grid_pass"],
            false
        );
        pairs.pop();
        assert_eq!(
            evaluate(&matrix(), &pairs).unwrap()["city_grid_pass"],
            false
        );
    }
}
