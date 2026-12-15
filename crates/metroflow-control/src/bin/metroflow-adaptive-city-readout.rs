//! Assemble the registered city measurements using the same native link and population
//! conservation checks as the QIM review projector. Input omissions remain visible.
use metroflow_control::{file_sha, qim_review, read_json, require, Result};
use serde_json::{json, Map, Value};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

fn write_json(path: &Path, value: &Value) -> Result<()> {
    let f = File::create_new(path).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(f, value).map_err(|e| e.to_string())
}
fn check_activity(v: &Value, t: f64) -> Result<()> {
    let active = v["active_count"].as_u64().ok_or("active count")?;
    let seen = v["observed_count"].as_u64().ok_or("observed count")?;
    let bins = v["activity_histogram"]
        .as_array()
        .ok_or("missing activity histogram")?;
    let total = bins.iter().try_fold(0_u64, |acc, x| {
        acc.checked_add(x.as_u64().ok_or("histogram count")?)
            .ok_or("histogram sum overflow")
    })?;
    require(
        bins.len() == 10 && total == seen && seen <= active,
        "activity coverage/histogram mismatch",
    )?;
    let [lo, mean, hi] = ["activity_min", "activity_mean", "activity_max"].map(|k| v[k].as_f64());
    if seen == 0 {
        require(
            lo.is_none() && mean.is_none() && hi.is_none(),
            "empty conditional activity must be null",
        )?;
    } else {
        let (lo, mean, hi) = (
            lo.ok_or("missing min")?,
            mean.ok_or("missing mean")?,
            hi.ok_or("missing max")?,
        );
        require(
            lo >= 0. && hi <= 1. && lo <= hi && lo - 1e-12 <= mean && mean <= hi + 1e-12,
            "conditional activity bounds",
        )?;
    }
    if let Some(time) = v["source_time_s"].as_f64() {
        require(time <= t, "future released observation")?;
    }
    let eval = v["enroute_evaluations"].as_u64().ok_or("evaluations")?;
    let switch = v["enroute_switches"].as_u64().ok_or("switches")?;
    require(switch <= eval, "more switches than evaluations")
}
fn check_probes(probes: &Value) -> Result<Value> {
    let records = probes["records"]
        .as_array()
        .ok_or("recorded route probes")?;
    require(
        probes["selection_is_population_sample"] == false
            && probes["coverage"]["record_count"].as_u64() == Some(records.len() as u64),
        "probe coverage",
    )?;
    let mut observed = 0;
    let mut sum = 0.;
    let mut l1 = 0.;
    for r in records {
        let t = r["decision_time_s"].as_f64().ok_or("probe time")?;
        if let Some(source) = r["information_time_s"].as_f64() {
            require(source <= t, "future information in route probe")?;
        }
        let paid = &r["ex_post"];
        if paid["road_exit_observed"] == true {
            let exit = paid["road_exit_s"]
                .as_f64()
                .ok_or("observed exit missing")?;
            let pred = r["selected_known_cost_s"].as_f64().ok_or("selected cost")?;
            let residual = paid["road_prediction_error_s"]
                .as_f64()
                .ok_or("prediction residual missing")?;
            require(
                exit >= t && pred >= 0. && (exit - t - pred - residual).abs() <= 1e-7,
                "probe residual must use remaining road duration",
            )?;
            observed += 1;
            sum += residual;
            l1 += residual.abs();
        } else {
            require(
                paid["road_prediction_error_s"].is_null(),
                "censored residual",
            )?;
        }
    }
    Ok(
        json!({"recorded":records.len(),"observed":observed,"censored":records.len()-observed,
        "mean_residual_s":(observed>0).then(||sum/observed as f64),"mean_absolute_residual_s":(observed>0).then(||l1/observed as f64),
        "scope":"selected diagnostic decisions only; later switches can alter realized remaining durations"}),
    )
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().collect();
    require(
        a.len() == 4,
        "usage: metroflow-adaptive-city-readout REPO CAMPAIGN_ROOT NEW_OUTPUT",
    )?;
    let root = Path::new(&a[1]);
    let run = Path::new(&a[2]);
    let dest = Path::new(&a[3]);
    require(!dest.exists(), "output must be new")?;
    let plan_path = root.join("docs/adaptive_routing/PLAN.proposed.json");
    let plan = read_json(&plan_path)?;
    let exp = &plan["experiments"]["A11"];
    let input_city = run.join("inputs/base_city.json");
    let mut manifest = Map::new();
    let mut summary = Map::new();
    let mut probes = Map::new();
    let mut feedback = Map::new();
    let results = dest.with_extension(format!("partial.{}", std::process::id()));
    fs::create_dir(&results).map_err(|e| e.to_string())?;
    let mut ts = BufWriter::new(
        File::create_new(results.join("timeseries.jsonl")).map_err(|e| e.to_string())?,
    );
    let mut projected = 0;
    let mut continuations = 0;
    for group in ["same_od_cells", "slow_feedback", "continuations"] {
        for row in exp[group].as_array().ok_or("A11 registry")? {
            let id = row["id"].as_str().ok_or("missing id")?;
            let dir = run.join("city").join(id);
            if row["kind"] == "policy_internal_seed" && !dir.exists() {
                let topology = row["topology"].as_str().ok_or("seed cell topology")?;
                let parent = format!("A11_M_{topology}_B2_PS7_DT5");
                let parent_dir = run.join("city").join(&parent);
                let mut skipped = json!({"status":"CONDITIONAL_UNRUN","reason":"awaiting matched primary seed-consumption record"});
                if parent_dir.join("verified.json").is_file() {
                    let pd = read_json(&parent_dir.join("day.json"))?;
                    let pv = read_json(&parent_dir.join("verified.json"))?;
                    require(
                        pv["pass_scoped"] == true
                            && pv["day_sha256"] == file_sha(&parent_dir.join("day.json"))?,
                        "seed closure requires a verified primary",
                    )?;
                    if pd["route_choice"]["adaptive"]["seed_consumed"] == false {
                        skipped = json!({"status":"NOT_APPLICABLE","reason":"registered deterministic policy consumes no draw",
                            "primary_evidence":parent,"primary_day_sha256":pv["day_sha256"],"binary_sha256":pd["executable_sha256"]});
                    }
                }
                manifest.insert(id.into(), skipped);
                continue;
            }
            if !dir.join("process.json").is_file() {
                manifest.insert(
                    id.into(),
                    json!({"status":if dir.exists(){"NO_PROCESS_RECEIPT"}else{"NOT_RUN"}}),
                );
                continue;
            }
            let process = read_json(&dir.join("process.json"))?;
            let launch = read_json(&dir.join("launch.json"))?;
            require(process["id"] == id && launch["id"] == id, "cell receipt ID")?;
            let mut cell = json!({"process":process,"launch":launch});
            if process["exit_code"] != 0 || !dir.join("verified.json").is_file() {
                cell["status"] = json!("FAILED_OR_UNVERIFIED");
                manifest.insert(id.into(), cell);
                continue;
            }
            let verification = read_json(&dir.join("verified.json"))?;
            require(verification["id"] == id, "verification ID")?;
            if verification["pass_scoped"] != true || process["within_caps"] != true {
                cell["status"] = json!("FAILED_VERIFICATION");
                manifest.insert(id.into(), cell);
                continue;
            }
            let day_path = dir.join("day.json");
            let dh = file_sha(&day_path)?;
            let day = read_json(&day_path)?;
            require(
                verification["day_sha256"] == dh
                    && day["executable_sha256"] == process["binary_sha256"]
                    && process["inputs_unchanged"] == true
                    && process["binary_unchanged"] == true,
                "source day/binary/caps binding",
            )?;
            cell["day_sha256"] = json!(dh);
            cell["status"] = json!("EXECUTED");
            if group == "continuations" {
                let p = row["source_cell_id"]
                    .as_str()
                    .ok_or("continuation parent ID")?;
                let pd = read_json(&run.join("city").join(p).join("verified.json"))?;
                require(
                    pd["pass_scoped"] == true && verification["state_sha256"] == pd["state_sha256"],
                    "fresh process final state differs",
                )?;
                cell["matched_source_cell"] = json!(p);
                cell["canonical_state_sha256"] = verification["state_sha256"].clone();
                manifest.insert(id.into(), cell);
                continuations += 1;
                continue;
            }
            let inputs = launch["inputs"].as_object().ok_or("launch inputs")?;
            let mut candidates = inputs
                .iter()
                .filter(|(p, s)| p.ends_with("/manifest.json") && **s == day["manifest_sha256"]);
            let (mp, ms) = candidates.next().ok_or("missing native manifest")?;
            require(candidates.next().is_none(), "ambiguous native manifest")?;
            let stream = dir.join("stdout");
            let projection = results.join(format!(".projection-{id}"));
            let path = |p: &Path| p.to_string_lossy().into_owned();
            let m = PathBuf::from(mp);
            let args = [
                path(&input_city),
                file_sha(&input_city)?,
                path(&m),
                ms.as_str().ok_or("manifest hash")?.into(),
                path(&day_path),
                dh,
                path(&stream),
                file_sha(&stream)?,
                path(&projection),
                id.into(),
            ];
            let seal = qim_review::command(&args)?;
            let out = read_json(&projection.join("summary.json"))?;
            let probe = read_json(&projection.join("route_probe.json"))?;
            require(
                out["resource_limits_met"] == true
                    && probe["schema"] == "metroflow_adaptive_route_probes_v1",
                "resource or adaptive probe binding",
            )?;
            for line in BufReader::new(
                File::open(projection.join("timeseries.jsonl")).map_err(|e| e.to_string())?,
            )
            .lines()
            {
                let frame: Value = serde_json::from_str(&line.map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
                require(
                    frame["adaptive"].is_object(),
                    "missing native activity and work telemetry",
                )?;
                check_activity(
                    &frame["adaptive"],
                    frame["time_s"].as_f64().ok_or("observed time")?,
                )?;
                // Row encoding and immutable link-ID hash suffice to reconstruct every sampled directed link.
                let t = json!({"cell":id,"t_s":frame["time_s"],"interval_start_s":frame["interval_start_s"],
                    "manifest_sha256":out["inputs"]["manifest"]["sha256"],"link_registry_reference":"ordered manifest static.link_ids, bound by manifest SHA256",
                    "row_fields":["atoms_on_road","pending_atoms","entered_atoms","exited_atoms"],"encoding":frame["encoding"],"rows":frame["rows"],
                    "total_atoms":frame["total_atoms"],"total_pending":frame["total_pending"],"link_balance_max_abs_atoms":frame["max_abs_link_interval_residual_atoms"],
                    "adaptive":frame["adaptive"]});
                serde_json::to_writer(&mut ts, &t).map_err(|e| e.to_string())?;
                writeln!(&mut ts).map_err(|e| e.to_string())?;
            }
            let diag = check_probes(&probe)?;
            let item = json!({"stats":out["stats"],"vehicles":out["vehicles"],"persons":out["persons"],"cargo_kg":out["cargo_kg"],"car_travel_time_s":out["car_travel_time_s"],
                "selected_probe_forecast":diag,"travel_scope":"completed trips only; unfinished persons and vehicles explicitly reported","route_choice":out["route_choice"],
                "wall_s":process["wall_s"],"peak_rss_bytes":process["peak_rss_bytes"],"final_state_sha256":out["final_state_sha256"],
                "calendar_content_sha256":out["calendar_content_sha256"],"step_s":out["step_s"],"horizon_s":out["horizon_s"],"link_frames_validated":seal["link_frame_checks"],
                "max_link_balance_residual_atoms":out["max_abs_link_balance_residual_atoms"],"terminal_vehicle_balance_residual_atoms":out["terminal_vehicle_balance_residual_atoms"]});
            summary.insert(id.into(), item);
            probes.insert(id.into(), probe);
            if group == "slow_feedback" {
                let f = read_json(&run.join("slow").join(id).join("inputs/feedback.json"))?;
                require(
                    f["source_cell"] == row["epoch0_source_cell_id"]
                        && f["epoch1_manifest_sha256"] == day["manifest_sha256"]
                        && f["native_run_spec"] == day["run_spec"],
                    "epoch1 source/law changed",
                )?;
                let growth = read_json(&run.join("slow").join(id).join("inputs/growth.json"))?;
                let judgement = growth["judgements"]
                    .as_array()
                    .ok_or("missing actual slow receiver judgements")?;
                require(
                    judgement.len() as u64
                        == f["accessibility_block_count"]
                            .as_u64()
                            .ok_or("block receiver count")?
                        && growth["access_record_sha256"] == f["growth_access_canonical_sha256"],
                    "slow judgements/source binding",
                )?;
                let parent = row["epoch0_source_cell_id"].as_str().ok_or("parent")?;
                let baseline = summary.get(parent).ok_or("epoch zero output unavailable")?;
                let replayed = baseline["final_state_sha256"] == out["final_state_sha256"];
                feedback.insert(id.into(),json!({"source":f,"same_physical_final_state_as_epoch0":replayed,"epoch0_final_state_sha256":baseline["final_state_sha256"],"actual_block_judgements":judgement,"judgement_fields":["block","eligible","no_observation","cost_s","score","se"],"final_state_sha256":out["final_state_sha256"],"epoch1_day_sha256":cell["day_sha256"]}));
            }
            manifest.insert(id.into(), cell);
            projected += 1;
            fs::remove_dir_all(&projection).map_err(|e| e.to_string())?;
        }
    }
    ts.flush().map_err(|e| e.to_string())?;
    let mut contrasts = Map::new();
    for h in ["H0", "H1"] {
        let mut available = Vec::new();
        for ctrl in ["B0", "B1", "B3"] {
            let treatment = format!("A11_M_{h}_B2_PS7_DT5");
            let control = format!("A11_M_{h}_{ctrl}_PS7_DT5");
            let (Some(t), Some(c)) = (summary.get(&treatment), summary.get(&control)) else {
                continue;
            };
            require(
                t["calendar_content_sha256"] == c["calendar_content_sha256"],
                "unmatched city arms",
            )?;
            let diff = |f: &str| -> Option<f64> {
                Some(t["stats"][f].as_f64()? - c["stats"][f].as_f64()?)
            };
            available.push(json!({"treatment":treatment,"control":control,"delta_mean_outward_s":diff("outward_mean_s"),
                "delta_p95_outward_s":diff("outward_p95_s"),"delta_person_unfinished":diff("person_unfinished_total")}));
        }
        contrasts.insert(h.into(), json!(available));
    }
    let mut refinement = Vec::new();
    let mut topology = Vec::new();
    let diff_pair = |first: &Value, base: &Value| -> Result<Value> {
        require(
            first["calendar_content_sha256"] == base["calendar_content_sha256"],
            "comparison calendar differs",
        )?;
        let delta = |field: &str| -> Option<f64> {
            Some(first["stats"][field].as_f64()? - base["stats"][field].as_f64()?)
        };
        Ok(
            json!({"mean_outward_s":delta("outward_mean_s"),"p95_outward_s":delta("outward_p95_s"),"person_unfinished":delta("person_unfinished_total")}),
        )
    };
    for h in ["H0", "H1"] {
        for (fine, coarse) in [("2p5", "5"), ("1p25", "2p5")] {
            let f = format!("A11_M_{h}_B2_PS7_DT{fine}");
            let c = format!("A11_M_{h}_B2_PS7_DT{coarse}");
            if let (Some(x), Some(y)) = (summary.get(&f), summary.get(&c)) {
                refinement.push(json!({"fine":f,"coarse":c,"fine_minus_coarse":diff_pair(x,y)?}));
            }
        }
    }
    for arm in ["B0", "B1", "B2", "B3"] {
        let h1 = format!("A11_M_H1_{arm}_PS7_DT5");
        let h0 = format!("A11_M_H0_{arm}_PS7_DT5");
        if let (Some(x), Some(y)) = (summary.get(&h1), summary.get(&h0)) {
            topology.push(json!({"arm":arm,"H1_minus_H0":diff_pair(x,y)?}));
        }
    }
    let mut wall_sum = 0.;
    let mut wall_max = 0.;
    let mut rss_max = 0_u64;
    let mut wall_id = None;
    let mut rss_id = None;
    for (id, row) in &manifest {
        if !row["process"].is_object() {
            continue;
        }
        let wall = row["process"]["wall_s"]
            .as_f64()
            .ok_or("observed process wall")?;
        let rss = row["process"]["peak_rss_bytes"]
            .as_u64()
            .ok_or("observed process RSS")?;
        wall_sum += wall;
        if wall > wall_max {
            wall_max = wall;
            wall_id = Some(id);
        }
        if rss > rss_max {
            rss_max = rss;
            rss_id = Some(id);
        }
    }
    let resources = json!({"summed_process_wall_s":wall_sum,"peak_individual_wall_s":wall_max,"peak_wall_cell":wall_id,
        "maximum_process_rss_bytes":rss_max,"peak_rss_cell":rss_id,"single_process_wall_cap_s":7200,"single_process_rss_cap_bytes":8589934592_u64,
        "wall_sum_scope":"sum over physical invocations; simultaneous processes make this different from elapsed campaign wall time"});
    write_json(
        &results.join("summary.json"),
        &json!({"projected_day_count":projected,"verified_continuations":continuations,"resources":resources,"cells":summary,"B2_minus_control":contrasts,"topology":topology,"B2_step_refinement":refinement,
        "effects":"Within-topology matched finite-memory routing, instantaneous and frozen-memory contrasts. No benefit threshold. Activity affects routing only in this city model."}),
    )?;
    write_json(
        &results.join("run_manifest.json"),
        &json!({"plan_sha256":file_sha(&plan_path)?,"cells":manifest}),
    )?;
    write_json(
        &results.join("route_probe.json"),
        &json!({"population_inference":false,"observed_cells":probes}),
    )?;
    let mut transitions = Value::Null;
    if let (Some(c), Some(t)) = (
        feedback.get("A11_L_H0_B0_E1"),
        feedback.get("A11_L_H0_B2_E1"),
    ) {
        let cs = c["actual_block_judgements"]
            .as_array()
            .ok_or("control receiver rows")?;
        let ts = t["actual_block_judgements"]
            .as_array()
            .ok_or("treatment receiver rows")?;
        require(cs.len() == ts.len(), "receiver population differs")?;
        let mut counts = [[0_u64; 2]; 2];
        for (old, new) in cs.iter().zip(ts) {
            require(old[0] == new[0], "receiver block order differs")?;
            counts[old[1].as_bool().ok_or("control eligibility")? as usize]
                [new[1].as_bool().ok_or("treatment eligibility")? as usize] += 1;
        }
        transitions = json!({"source":"H0 epoch0 B0 versus B2; same stock blocks",
            "criterion":"finite full-request-denominator block median door-to-door seconds <= 1800; uncompleted ranked last",
            "neither":counts[0][0],"gained_in_B2":counts[0][1],"lost_in_B2":counts[1][0],"both":counts[1][1]});
    }
    write_json(
        &results.join("slow_feedback.json"),
        &json!({"verified_connections":feedback.len(),"paired_eligibility":transitions,"cells":feedback}),
    )?;
    fs::rename(results, dest).map_err(|e| e.to_string())?;
    Ok(())
}
