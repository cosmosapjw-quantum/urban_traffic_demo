//! Q08 fixed-demand, four-step experiment. Adjacent finite differences test
//! the registered tolerances only; no continuum order or model fit is inferred.
use crate::{
    file_sha,
    qim_acceptance::{count, equal_inputs, number, refinement, validate_supplied_values, Prepared},
    qim_plan as plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::path::Path;

const FABRIC: &str = "fabric_compact_river_s11";
const GRID: [f64; 4] = [10., 5., 2.5, 1.25];
const DAY: u64 = 86_400;
const MEANS: [&str; 3] = [
    "outward_release_to_completion",
    "return_release_to_completion",
    "road_offer_to_exit",
];

// Canonical dt=5 s declarations from the original Q08 four-grid experiment.
// Lock the city, calendar, geometry and service even if *all* levels are swapped.
fn reference(case: &str) -> Result<(&'static str, &'static str)> {
    match case {
        "river_weekday_s17" => Ok((
            "62724c183fa2d6f78ca62e70ff02124b1bd4fb544697a82b0869170c76134410",
            "98f96a36afa915c39d2f877af4f31c7ac3aaed506454d12067dd7c0354bbad80",
        )),
        plan::COASTAL_CASE => Ok((
            "bff95759cb9160b9d1bf669242d028d1af2525e780d2c1415038731f4229319b",
            "d2aa75a5e32ed4a519f5d3db3cca7e29f3ced4122f41aa9531ac9e42a740ba3b",
        )),
        "valley_weekday_s7" => Ok((
            "aeff65f650c1031eb152ff122e16f00536dd9c6d991ace4741d3a2bae2298848",
            "2672a9744bb3105e34babeb2eaea82fc1fab06ac1419b87e09dd22bf258bbe6e",
        )),
        FABRIC => Ok((
            "51ecf2141ed3a7318b8173ba09274384dd293bebfd00234f399750e3696aa28c",
            "30d8a748d7dbb97d3ff3f03da0cbbe3024302bdd2d2a56d4710a495f2506a621",
        )),
        _ => Err("unknown Q08 city".to_string()),
    }
}

pub(crate) fn inputs(cell: &Path, case: &str, dt: f64) -> Result<Prepared> {
    let (rel, label) = if case == FABRIC {
        ("prepared/manifest.json", "morph_weekday_a")
    } else {
        ("manifest.json", case)
    };
    let manifest = cell.join(rel);
    let mm = cell.join("mm.json");
    let p = Prepared {
        dt,
        manifest_sha: file_sha(&manifest)?,
        mm_sha: file_sha(&mm)?,
        manifest_value: read_json(&manifest)?,
        mm_value: read_json(&mm)?,
        manifest,
        mm,
    };
    validate_supplied_values(&p.manifest_value, &p.mm_value, label)?;
    require(
        p.manifest_value["static"]["step_s"].as_f64() == Some(dt),
        "manifest step differs from requested grid",
    )?;
    if dt == 5. {
        require(
            (p.manifest_sha.as_str(), p.mm_sha.as_str()) == reference(case)?,
            "full-day denominator inputs differ from the registered Q08 baseline",
        )?;
    }
    Ok(p)
}

// The sink counts are physical road exits. Person completions and the vehicle
// completion event (after unloading or egress) are different observations.
pub(crate) fn validate_observables(r: &Value, hours: usize) -> Result<u64> {
    let v = &r["vehicles"];
    require(
        v["modes"] == json!(["car", "freight", "bus"]),
        "vehicle modes",
    )?;
    let mut offered = 0;
    for i in 0..3 {
        let n = count(&v["offered"][i], "vehicles offered")?;
        require(
            count(&v["completed"][i], "vehicles completed")? <= n,
            "negative unfinished count",
        )?;
        offered += n;
    }
    require(
        offered == count(&r["road_totals"][0], "road offers")?,
        "road offer total",
    )?;
    let rows = r["hourly"].as_array().ok_or("hourly data missing")?;
    require(rows.len() == hours, "hourly coverage")?;
    let mut exits = 0;
    for (i, row) in rows.iter().enumerate() {
        require(row["hour"].as_u64() == Some(i as u64), "hourly order")?;
        exits += count(&row["sinks"], "hourly road exits")?;
    }
    require(
        exits == count(&r["road_totals"][1], "road exits")?,
        "hourly sink total differs from road ledger",
    )?;
    let mut completed = 0;
    for (i, key) in MEANS.iter().enumerate() {
        let metric = &r["car_travel_time_s"][key];
        let n = count(&metric["count"], key)?;
        if n == 0 {
            require(metric["mean"].is_null(), "mean supplied for empty cohort")?;
        } else {
            number(&metric["mean"], key)?;
        }
        if i < 2 {
            completed += n;
        } else {
            require(n == completed, "road cohort counts")?;
        }
    }
    require(
        completed == count(&v["completed"][0], "completed cars")?,
        "completed car cohort",
    )?;
    Ok(offered)
}

fn same_prefix(short: &Value, full: &Value, end: u64) -> Result<()> {
    let prefix = full["state_digests"]
        .as_array()
        .ok_or("full-day checkpoint list")?
        .iter()
        .find(|d| d["time_s"].as_f64() == Some(end as f64))
        .ok_or("full-day prefix checkpoint absent")?;
    require(
        prefix["sha256"].is_string() && prefix["sha256"] == short["state_digests"][0]["sha256"],
        "prefix state differs from full day",
    )?;
    for h in 0..(end / 3600) as usize {
        require(
            short["hourly"][h]["sinks"] == full["hourly"][h]["sinks"],
            "prefix hourly sinks differ",
        )?;
    }
    Ok(())
}

fn window(rows: &[Value], demand: f64, end: u64) -> Result<Value> {
    require(rows.len() == GRID.len(), "incomplete four-step window")?;
    let mut pairs = vec![];
    for (i, pair) in rows.windows(2).enumerate() {
        let mut result = refinement(&pair[0], &pair[1], demand, (end / 3600) as usize)?;
        result["step_s"] = json!([GRID[i], GRID[i + 1]]);
        pairs.push(result);
    }
    Ok(json!({"horizon_s":end, "passed":pairs.iter().all(|x| x["passed"] == true), "pairs": pairs}))
}
fn process_info(e: &Value, bin: &str, expected: &str, path: &Path) -> Result<Value> {
    let rss = count(&e["rusage_user_system_maxrss_kib"][2], "process RSS in KiB")?;
    let wall = number(&e["wall_s"], "process wall time")?;
    require(
        e["bin"] == bin
            && e["sha256"] == expected
            && expected.len() == 64
            && expected.bytes().all(|b| b.is_ascii_hexdigit())
            && e["exit_code"] == 0
            && e["threads"] == 1
            && e["launch_error"].is_null()
            && e["address_space_bytes"] == plan::BYTES
            && rss > 0
            && rss <= plan::BYTES / 1024
            && wall > 0.
            && wall <= plan::WALL_S as f64,
        &format!("invalid execution at {}", path.display()),
    )?;
    Ok(json!({"sha256":file_sha(path)?, "wall_s":wall, "peak_rss_bytes":rss*1024}))
}

fn campaign_info(root: &Path, exe: &str) -> Result<Value> {
    let path = root.join("inputs.json");
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(Value::Null);
    }
    let info = read_json(&path)?;
    let cases = [FABRIC, plan::CASES[0], plan::COASTAL_CASE, plan::CASES[2]];
    require(
        info["feeder"] == false
            && info["cases"] == json!(cases)
            && info["steps_s"] == json!(GRID.map(|x| x.to_string()))
            && info["bins"]["metroflow-qim-run"] == exe
            && info["plan"] == "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c"
            && info["city"] == "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3",
        "campaign inputs, program, step sequence or plan differ",
    )?;
    let mut prep = vec![];
    for case in cases {
        let (label, city_bin) = if case == FABRIC {
            ("morph_weekday_a", "metroflow-native-city")
        } else {
            (case, "metroflow-frozen-prepare")
        };
        for dt in GRID {
            let rel = Path::new(case).join(dt.to_string());
            for (stage, bin) in [
                ("prepare", city_bin),
                ("sidecar", "metroflow-qim-mm-prepare"),
            ] {
                let file = root.join(&rel).join(format!("{stage}.execution.json"));
                let e = read_json(&file)?;
                let expected = info["bins"][bin]
                    .as_str()
                    .ok_or("missing executable hash")?;
                let stats = process_info(&e, bin, expected, &file)?;
                let args = &e["args"];
                require(
                    args[2] == label
                        && args[5]
                            .as_str()
                            .and_then(|s| Path::new(s).parent())
                            .is_some_and(|p| p.ends_with(&rel))
                        && (if stage == "prepare" {
                            args[4] == dt.to_string()
                        } else {
                            args[4] == "arterial-high"
                        }),
                    "input preparation case, grid or service mismatch",
                )?;
                prep.push(json!({"case":case,"step_s":dt,"stage":stage,"execution":stats}));
            }
        }
    }
    Ok(json!({"inputs_sha256":file_sha(&path)?,"inputs":info,"preparation":prep}))
}

// Older raw cells only recorded the terminal digest. They can still falsify
// the numerical criterion, but cannot verify a new bounded campaign.
fn execution(cell: &Path, end: u64, exe: &str, p: &Prepared) -> Result<Value> {
    let path = cell.join(format!("{end}.execution.json"));
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(Value::Null);
    }
    let e = read_json(&path)?;
    let stats = process_info(&e, "metroflow-qim-run", exe, &path)?;
    let args = e["args"].as_array().ok_or("solver args")?;
    let args = if args.first().is_some_and(|v| v == "--threads=1") {
        &args[1..]
    } else {
        &args[..]
    };
    let name = format!("{end}.json");
    let rel = cell
        .strip_prefix(
            cell.parent()
                .and_then(Path::parent)
                .ok_or("missing case/grid")?,
        )
        .map_err(|e| e.to_string())?;
    let man = if p.manifest.ends_with("prepared/manifest.json") {
        "prepared/manifest.json"
    } else {
        "manifest.json"
    };
    // Compare case/grid-relative names so restored evidence can be relocated.
    require(
        args.len() == 5
            && args[1] == end.to_string()
            && args[0]
                .as_str()
                .is_some_and(|s| Path::new(s).ends_with(rel.join(man)))
            && args[2]
                .as_str()
                .is_some_and(|s| Path::new(s).ends_with(rel.join(name)))
            && (if end == DAY {
                args[3] == "28800,43200,86400"
            } else {
                args[3] == end.to_string() || args[3] == ""
            })
            && args[4]
                .as_str()
                .and_then(|s| s.strip_prefix(&format!("{};mm=", plan::CANDIDATE_SPEC)))
                .is_some_and(|s| Path::new(s).ends_with(rel.join("mm.json"))),
        "invocation arguments differ from case/step/horizon",
    )?;
    Ok(stats)
}

fn run(cell: &Path, p: &Prepared, end: u64, exe: &str) -> Result<(Value, Value, u64)> {
    let path = cell.join(format!("{end}.json"));
    let r = read_json(&path)?;
    let exec = execution(cell, end, exe, p)?;
    let legacy =
        exec.is_null() && end == DAY && r["state_digests"].as_array().is_some_and(|d| d.len() == 1);
    require(
        r["schema"] == "metroflow_qim_receipt_v1"
            && r.get("mode").is_none()
            && r["step_s"].as_f64() == Some(p.dt)
            && r["steps"].as_f64() == Some(end as f64 / p.dt)
            && r["threads"] == 1
            && r["python_runtime_dependency"] == "none"
            && r["route_choice"]["active"] == false
            && r["integerization"].is_object()
            && r.get("ablation_flags").is_none(),
        "receipt type, grid, integerization, routing or native boundary",
    )?;
    // check_receipt uses the single-digest layout for restarted runs as well.
    // Legacy single-digest records do not count towards prefix verification.
    p.check_receipt(&r, exe, end, legacy)?;
    let offers = validate_observables(&r, (end / 3600) as usize)?;
    let info = json!({
        "step_s":p.dt,"horizon_s":end,"manifest_sha256":p.manifest_sha,"mm_sha256":p.mm_sha,
        "receipt_sha256":file_sha(&path)?,"solver_wall_s":r["wall_s"],"solver_peak_rss_bytes":r["peak_rss_bytes"],
        "execution":exec, "offered":r["vehicles"]["offered"],"completed":r["vehicles"]["completed"],
        "on_road":r["vehicles"]["on_road"],"pending_entry":r["vehicles"]["pending_entry"],
        "final_state_sha256":r["state_digests"].as_array().and_then(|x|x.last()).map(|x|&x["sha256"])
    });
    Ok((r, info, offers))
}

fn evaluate_case(root: &Path, case: &str, exe: &str) -> Result<Value> {
    let dir = root.join(case);
    let end = plan::refinement_horizon("1.4.0", case);
    let baseline = inputs(&dir.join("5"), case, 5.)?;
    let mut runs = Vec::new();
    let mut short = Vec::new();
    let mut days = Vec::new();
    let mut demand = 0;
    let mut prefixes = 0;
    for dt in GRID {
        let cell = dir.join(dt.to_string());
        let p = inputs(&cell, case, dt)?;
        equal_inputs(&baseline, &p)?;
        let (r, info, _) = run(&cell, &p, end, exe).map_err(|s| format!("{dt}/{end}: {s}"))?;
        runs.push(info);
        if dt == 5. || case == plan::COASTAL_CASE {
            let (full, info, offers) =
                run(&cell, &p, DAY, exe).map_err(|s| format!("{dt}/86400: {s}"))?;
            if full["state_digests"]
                .as_array()
                .is_some_and(|a| a.len() > 1)
            {
                same_prefix(&r, &full, end)?;
                prefixes += 1;
            }
            if dt == 5. {
                demand = offers;
            }
            runs.push(info);
            days.push(full);
        }
        short.push(r);
    }
    require(
        short.iter().chain(&days).all(|r| {
            r["integerization"] == short[0]["integerization"]
                && r["calendar_totals_fluid"] == short[0]["calendar_totals_fluid"]
                && r["calendar_legs"] == short[0]["calendar_legs"]
        }),
        "demand or integerization changed",
    )?;
    let mut windows = vec![window(&short, demand as f64, end)?];
    if case == plan::COASTAL_CASE {
        windows.push(window(&days, demand as f64, DAY)?);
    }
    let numerical = windows.iter().all(|w| w["passed"] == true);
    let verified = prefixes == days.len() && runs.iter().all(|r| !r["execution"].is_null());
    Ok(
        json!({"case":case,"city_identity":baseline.mm_value["city_identity"],"demand_full_day_dt5_vehicles":demand,
        "verified_prefixes":prefixes, "expected_prefixes":days.len(),"prefix_and_resources_verified":verified,
        "numerical_pass":numerical, "pass":numerical && verified, "windows":windows,"runs":runs}),
    )
}

/// Verify a complete experiment directory, failing with Err on invalid data.
/// A well-formed negative numerical result is returned as JSON with pass=false.
pub fn evaluate(root: &Path) -> Result<Value> {
    let fail = root.join("failures.json");
    require(
        read_json(&fail)? == json!([]),
        "missing closure or campaign reported execution failures",
    )?;
    let first = read_json(&root.join(plan::CASES[0]).join("5/86400.json"))?;
    let exe = first["executable_sha256"].as_str().ok_or("solver hash")?;
    require(
        exe.len() == 64 && exe.bytes().all(|b| b.is_ascii_hexdigit()),
        "malformed solver hash",
    )?;
    let campaign = campaign_info(root, exe)?;
    let mut cases = vec![];
    for case in plan::CASES.into_iter().chain([FABRIC]) {
        cases.push(evaluate_case(root, case, exe).map_err(|e| format!("{case}: {e}"))?);
    }
    let numerical = cases.iter().all(|c| c["numerical_pass"] == true);
    let verified = !campaign.is_null()
        && cases
            .iter()
            .all(|c| c["prefix_and_resources_verified"] == true);
    let mut pairs = 0;
    let mut passed = 0;
    let mut max_wall = 0f64;
    let mut max_rss = 0u64;
    let mut processes = 0usize;
    let mut verified_prefixes = 0;
    let mut max_fraction = 0f64;
    let mut max_difference = 0f64;
    for c in &cases {
        verified_prefixes += count(&c["verified_prefixes"], "prefixes")?;
        for r in c["runs"].as_array().ok_or("runs")? {
            if !r["execution"].is_null() {
                max_wall = max_wall.max(number(&r["execution"]["wall_s"], "wall")?);
                max_rss = max_rss.max(count(&r["execution"]["peak_rss_bytes"], "rss")?);
                processes += 1;
            }
        }
        for w in c["windows"].as_array().ok_or("windows")? {
            for pair in w["pairs"].as_array().ok_or("pairs")? {
                pairs += 1;
                if pair["passed"] == true {
                    passed += 1;
                }
                max_fraction =
                    max_fraction.max(number(&pair["curve"]["max_absolute_fraction"], "curve")?);
                for key in MEANS {
                    if let Some(x) = pair["means"][key]["difference_s"].as_f64() {
                        max_difference = max_difference.max(x);
                    }
                }
            }
        }
    }
    let summary = json!({"pairs":pairs,"passed_pairs":passed,"verified_prefixes":verified_prefixes,
        "bounded_solvers":processes,"max_solver_process_wall_s":(processes>0).then_some(max_wall),
        "max_solver_process_rss_bytes":(processes>0).then_some(max_rss),
        "max_curve_fraction":max_fraction,"max_defined_mean_difference_s":max_difference});
    Ok(
        json!({"schema":"metroflow_q08_grid_v1","pass":numerical && verified,"numerical_pass":numerical,
        "prefix_and_resources_verified":verified, "solver_sha256":exe, "step_s":GRID,
        "scope":"PLAN 1.4.0 tolerances, adjacent steps, fixed calendar and service within city. Original fabric snapshot. Coastal 12 h and 24 h. Finite sensitivity only, no inferred order or release approval.",
        "cases":cases,"summary":summary,"campaign":campaign}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(mean: f64) -> Value {
        json!({"vehicles":{"modes":["car","freight","bus"],"offered":[100,0,0],"completed":[90,0,0]},
        "road_totals":[100,90],"hourly":[{"hour":0,"sinks":90}],
        "car_travel_time_s":{
            "outward_release_to_completion":{"count":90,"mean":mean},
            "return_release_to_completion":{"count":0},
            "road_offer_to_exit":{"count":90,"mean":mean}
        }})
    }

    #[test]
    fn no_silent_loss_of_coarse_pair_or_empty_cohort() {
        let rows = [obs(103.), obs(100.), obs(100.), obs(100.)];
        let v = window(&rows, 100., 3600).unwrap();
        assert_eq!(v["passed"], false);
        assert_eq!(v["pairs"][0]["means"][MEANS[0]]["difference_s"], 3.);
        assert_eq!(
            v["pairs"][0]["means"][MEANS[1]]["status"],
            "NA_NO_COMPLETION_IN_BOTH"
        );
        assert_eq!(v["pairs"][2]["passed"], true);
        assert!(window(&rows[..3], 100., 3600).is_err());
        let eq = [102., 100., 100., 100.].map(obs);
        assert_eq!(window(&eq, 100., 3600).unwrap()["passed"], true);
    }

    #[test]
    fn malformed_sinks_cohort_and_ledger_cannot_pass() {
        assert_eq!(validate_observables(&obs(50.), 1).unwrap(), 100);
        for (k, v) in [
            ("/hourly/0/sinks", json!(89)),
            ("/hourly/0/hour", json!(1)),
            ("/vehicles/offered/0", json!(101)),
            ("/vehicles/completed/0", json!(88)),
        ] {
            let mut r = obs(50.);
            *r.pointer_mut(k).unwrap() = v;
            assert!(validate_observables(&r, 1).is_err());
        }
    }

    #[test]
    fn prefix_requires_both_digest_and_hourly_equality() {
        let mut short = obs(100.);
        short["state_digests"] = json!([{"time_s":3600.,"sha256":"abc"}]);
        let mut full = short.clone();
        same_prefix(&short, &full, 3600).unwrap();
        full["hourly"][0]["sinks"] = json!(89);
        assert!(same_prefix(&short, &full, 3600).is_err());
        full = short.clone();
        full["state_digests"][0]["sha256"] = json!("changed");
        assert!(same_prefix(&short, &full, 3600).is_err());
        assert!(same_prefix(&short, &full, 7200).is_err());
    }

    #[test]
    #[ignore = "set METROFLOW_Q08_GRID to a complete four-grid raw directory"]
    fn evaluate_external_grid() {
        let path = std::env::var_os("METROFLOW_Q08_GRID").expect("set METROFLOW_Q08_GRID");
        let report = evaluate(Path::new(&path)).unwrap();
        assert_eq!(report["cases"].as_array().unwrap().len(), 4);
        for case in report["cases"].as_array().unwrap() {
            for win in case["windows"].as_array().unwrap() {
                for pair in win["pairs"].as_array().unwrap() {
                    println!(
                        "{} {}s {} passed={} absolute differences (s) {:?} cumulative fraction {}",
                        case["case"],
                        win["horizon_s"],
                        pair["step_s"],
                        pair["passed"],
                        MEANS.map(|key| pair["means"][key]["difference_s"].as_f64()),
                        pair["curve"]["max_absolute_fraction"]
                    );
                }
            }
        }
        println!("summary={}", report["summary"]);
        println!(
            "numerical_pass={} prefix_and_resources_verified={}",
            report["numerical_pass"], report["prefix_and_resources_verified"]
        );
    }
}
