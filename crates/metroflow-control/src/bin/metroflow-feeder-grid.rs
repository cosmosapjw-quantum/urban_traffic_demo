//! Compare the derived feeder network to its own 1.25 s S2 reference.
//! This is a separate dynamic experiment, never a replacement for the fixed PLAN.
use metroflow_control::{
    file_sha, qim_acceptance::refinement, qim_plan as plan, read_json, require, sha, Result,
};
use serde_json::{json, Value};
use std::path::Path;
const CASE: &str = "fabric_compact_river_s11";
const STEPS: [f64; 4] = [10., 5., 2.5, 1.25];
const BASE: &str = "08f61b8c1e5c702f66268a65d577d0fc8a9632d91afec96a438a8e8c8aa50239";
const CITY: &str = "44ca662be5d03a5dbeff0c5f2d017ec0e9153c00d40d4f5abf1223fd39c83b98";
const MATRIX: &str = "88e3e4b8f270f8d4955589057cb16398ea3f2d3b18c02042cf7175ee7713dc2a";
const MM: &str = "d078bf4b41481263125387f31e6fd384075eb9bcebb89f1f66aa805bacc7fd69";
const SPEC: &str = "kinematic-wave;admit=offer;routing=dynamic;enroute=on;mm=";

fn hash(v: &Value) -> Result<String> {
    Ok(sha(&serde_json::to_vec(v).map_err(|e| e.to_string())?))
}
fn hex(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|x| x.len() == 64 && x.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn n(v: &Value) -> Result<u64> {
    let f = v.as_f64().ok_or("missing count")?;
    require(
        (0. ..=9_007_199_254_740_991.).contains(&f) && f.fract() == 0.,
        "invalid count",
    )?;
    Ok(f as u64)
}
fn seal(v: &mut Value, key: &str) -> Result<()> {
    require(hex(&v[key]), "input seal missing")?;
    let expected = v[key].take();
    v[key] = json!("");
    require(expected == hash(v)?, "invalid input seal")?;
    v[key] = expected;
    Ok(())
}
fn fingerprint(mut man: Value, mut mm: Value) -> Result<String> {
    let st = man["static"].as_object_mut().ok_or("static missing")?;
    st.remove("step_s");
    st.remove("identity");
    let m = mm.as_object_mut().ok_or("sidecar missing")?;
    m.remove("identity");
    m.remove("manifest_static_identity");
    hash(&Value::Array(vec![man, mm]))
}
fn states(r: &Value, times: &[u64]) -> Result<Vec<String>> {
    let a = r["state_digests"].as_array().ok_or("missing states")?;
    require(a.len() == times.len(), "checkpoint coverage")?;
    a.iter()
        .zip(times)
        .map(|(x, t)| {
            require(
                n(&x["time_s"])? == *t && hex(&x["sha256"]),
                "checkpoint time or digest",
            )?;
            Ok(x["sha256"].as_str().unwrap().to_owned())
        })
        .collect()
}
// Stranded is a subset of unfinished. Implied return legs of unreachable
// outbound trips belong to the unreachable count, never to unfinished.
fn balance(t: &Value, c: &Value) -> Result<()> {
    let u = &t["unfinished_by_state"];
    let s = &t["stranded_by_reason"];
    require(
        n(&t["requested"])? == 30020
            && n(&t["completed"])? + n(&t["unreachable"])? + n(&t["unfinished"])? == 30020
            && n(&t["unfinished"])?
                == n(&t["returns_not_created_outward_unfinished"])?
                    + n(&t["not_released_yet"])?
                    + n(&t["in_transit"])?
                    + n(&t["waiting"])?
                    + n(&t["stranded"])?
            && n(&t["stranded"])? == n(&s["no_itinerary_left"])? + n(&s["replan_limit"])?
            && n(&t["in_transit"])? == n(&u["on_board"])? + n(&u["walking"])?
            && n(&c["boardings"])? == n(&c["alightings"])? + n(&u["on_board"])?,
        "transit balance",
    )
}
fn transit(r: &Value) -> Result<Value> {
    let m = &r["multimodal"];
    let t = &m["by_mode"]["transit"];
    let c = &m["counters"];
    balance(t, c)?;
    let lines = m["lines"].as_array().ok_or("service lines")?;
    let (mut started, mut finished) = (0, 0);
    require(lines.len() == 10, "line count")?;
    for line in lines {
        let a = n(&line["runs_started"])?;
        let b = n(&line["runs_completed"])?;
        require(
            n(&line["runs"])? == 216 && b <= a && a <= 216,
            "line ledger",
        )?;
        started += a;
        finished += b;
    }
    require(
        started == n(&c["runs_started"])?
            && n(&m["bus_road_legs_offered"])? == n(&r["vehicles"]["offered"][2])?
            && n(&m["bus_road_legs_completed"])? == n(&r["vehicles"]["completed"][2])?
            && n(&t["persons_denied_at_least_once"])? <= n(&c["denied_boardings"])?
            && n(&t["door_to_door_s"]["n"])? == n(&t["completed"])?,
        "bus service ledger",
    )?;
    Ok(
        json!({"requested":t["requested"],"completed":t["completed"],"unfinished":t["unfinished"],"stranded":t["stranded"],"unreachable":t["unreachable"],
    "stranded_by_reason":t["stranded_by_reason"],"waiting":t["waiting"],"on_board":t["unfinished_by_state"]["on_board"],
    "persons_denied_at_least_once":t["persons_denied_at_least_once"],"denied_boardings":c["denied_boardings"],
    "boardings":c["boardings"],"alightings":c["alightings"],"completed_door_to_door_s":t["door_to_door_s"],
    "wait_incl_unfinished_s":t["wait_incl_unfinished_s"],"scheduled_runs":2160,"runs_started":started,"runs_completed":finished,
    "bus_road_legs_offered":m["bus_road_legs_offered"],"bus_road_legs_completed":m["bus_road_legs_completed"]}),
    )
}
fn vehicles(r: &Value, hours: usize) -> Result<u64> {
    let v = &r["vehicles"];
    require(
        v["modes"] == json!(["car", "freight", "bus"])
            && v["offered"].as_array().is_some_and(|a| a.len() == 3)
            && v["completed"].as_array().is_some_and(|a| a.len() == 3),
        "vehicle classes",
    )?;
    let mut offered = 0;
    let mut exited = 0;
    for i in 0..3 {
        let row = &r["road_ledger_by_class"][i];
        let a = n(&row[0])?;
        let b = n(&row[1])?;
        require(
            a == n(&v["offered"][i])? && a >= b && b >= n(&v["completed"][i])?,
            "vehicle ledger",
        )?;
        offered += a;
        exited += b;
    }
    let bins = r["hourly"].as_array().ok_or("hourly bins")?;
    require(bins.len() == hours, "hourly coverage")?;
    let mut sinks = 0;
    for (i, row) in bins.iter().enumerate() {
        require(row["hour"] == i, "hour index")?;
        sinks += n(&row["sinks"])?;
    }
    require(
        offered == n(&r["road_totals"][0])?
            && exited == n(&r["road_totals"][1])?
            && exited == sinks
            && offered == exited + n(&v["on_road"])? + n(&v["pending_entry"])?,
        "road accounting",
    )?;
    let m = &r["car_travel_time_s"];
    let k = n(&v["completed"][0])?;
    require(
        k == n(&m["road_offer_to_exit"]["count"])?
            && k == n(&m["outward_release_to_completion"]["count"])?
                + n(&m["return_release_to_completion"]["count"])?,
        "car cohorts",
    )?;
    Ok(offered)
}

fn execution(cell: &Path, label: &str, bin: &str, inputs: &Value) -> Result<Value> {
    let path = cell.join(format!("{label}.execution.json"));
    let mut e = read_json(&path)?;
    let rss = n(&e["rusage_user_system_maxrss_kib"][2])?;
    let wall = e["wall_s"].as_f64().ok_or("process wall")?;
    require(
        e["bin"] == bin
            && hex(&e["sha256"])
            && e["sha256"] == inputs["bins"][bin]
            && e["exit_code"] == 0
            && e["threads"] == 1
            && e["launch_error"].is_null()
            && e["address_space_bytes"] == plan::BYTES
            && rss > 0
            && rss <= plan::BYTES / 1024
            && wall > 0.
            && wall <= plan::WALL_S as f64,
        "process launch, identity or resource limit",
    )?;
    e["peak_rss_bytes"] = json!(rss * 1024);
    e["execution_sha256"] = json!(file_sha(&path)?);
    Ok(e)
}

struct Decl {
    manifest: String,
    mm: String,
    identity: String,
    common: String,
}
fn inputs(cell: &Path, dt: f64, meta: &Value, old: &Value) -> Result<Decl> {
    let step = dt.to_string();
    let mut m = read_json(&cell.join("prepared/manifest.json"))?;
    let mut mm = read_json(&cell.join("mm.json"))?;
    let prep = read_json(&cell.join("prepared/receipt.json"))?;
    let svc = read_json(&cell.join("sidecar.stdout"))?;
    let a = execution(cell, "prepare", "metroflow-native-city", meta)?;
    let b = execution(cell, "sidecar", "metroflow-qim-mm-prepare", meta)?;
    let man_hash = file_sha(&cell.join("prepared/manifest.json"))?;
    let mm_hash = file_sha(&cell.join("mm.json"))?;
    require(
        prep["city_sha256"] == CITY
            && prep["matrix_sha256"] == MATRIX
            && prep["manifest_sha256"] == man_hash
            && prep["executable_sha256"] == a["sha256"]
            && a["args"][4] == step
            && a["args"][2] == "morph_weekday_a"
            && b["args"][4] == "arterial-feeder"
            && b["args"][6] == "bridge_urban"
            && svc["matrix_sha256"] == MATRIX
            && svc["identity"] == mm["identity"]
            && svc["runs"] == 2160
            && svc["lines"] == 10
            && svc["stops"] == 36
            && svc["doors"] == 642,
        "preparation receipt or service mismatch",
    )?;
    seal(&mut m["calendar"], "schedule_identity")?;
    seal(&mut m["static"], "identity")?;
    seal(&mut mm, "identity")?;
    require(
        m["static"]["step_s"].as_f64() == Some(dt)
            && m["static"]["schedule_identity"] == m["calendar"]["schedule_identity"]
            && m["static"]["city_identity"] == prep["city_identity"]
            && m["calendar"]["city_identity"] == prep["city_identity"]
            && mm["manifest_static_identity"] == m["static"]["identity"]
            && mm["city_identity"] == prep["city_identity"]
            && mm["service"]["id"] == "arterial-feeder"
            && mm["case"] == "morph_weekday_a",
        "manifest and multimodal binding",
    )?;
    if dt == 1.25 {
        require(
            old["manifest_sha256"] == man_hash
                && mm_hash == MM
                && mm["identity"] == old["multimodal"]["input_identity"],
            "S2 anchor input mismatch",
        )?;
    }
    Ok(Decl {
        manifest: man_hash,
        mm: mm_hash,
        identity: mm["identity"].as_str().ok_or("mm identity")?.to_owned(),
        common: fingerprint(m, mm)?,
    })
}
fn run(
    cell: &Path,
    dt: f64,
    end: u64,
    meta: &Value,
    p: &Decl,
    old: &Value,
) -> Result<(Value, Value, u64)> {
    let file = cell.join(format!("{end}.json"));
    let r = read_json(&file)?;
    let e = execution(cell, &end.to_string(), "metroflow-qim-run", meta)?;
    let a = e["args"].as_array().ok_or("solver invocation")?;
    let rel = Path::new(CASE).join(dt.to_string());
    let checks = if end == 86400 {
        "28800,43200,86400"
    } else {
        "28800"
    };
    require(
        a.len() == 6
            && a[0] == "--threads=1"
            && a[2] == end.to_string()
            && a[4] == checks
            && Path::new(a[1].as_str().ok_or("manifest arg")?)
                .ends_with(rel.join("prepared/manifest.json"))
            && Path::new(a[3].as_str().ok_or("output arg")?)
                .ends_with(rel.join(format!("{end}.json")))
            && Path::new(
                a[5].as_str()
                    .and_then(|s| s.strip_prefix(SPEC))
                    .ok_or("dynamic arguments")?,
            )
            .ends_with(rel.join("mm.json")),
        "solver arguments",
    )?;
    let spec = old["run_spec"]
        .as_str()
        .and_then(|s| s.split_once(";mm="))
        .ok_or("reference law")?
        .0;
    let model = old["model_identity"]
        .as_str()
        .and_then(|s| s.rsplit_once('-'))
        .ok_or("reference model")?
        .0;
    require(
        r["schema"] == "metroflow_qim_receipt_v1"
            && r.get("mode").is_none()
            && r["python_runtime_dependency"] == "none"
            && r["step_s"].as_f64() == Some(dt)
            && n(&r["time_s"])? == end
            && r["steps"].as_f64() == Some(end as f64 / dt)
            && r["threads"] == 1
            && r["executable_sha256"] == e["sha256"]
            && r["manifest_sha256"] == p.manifest
            && r["run_spec"] == format!("{spec};mm={}", p.identity)
            && r["model_identity"] == format!("{model}-{}", &p.identity[..12])
            && r["route_choice"]["active"] == true
            && r["multimodal"]["input_identity"] == p.identity
            && r["multimodal"]["service"] == "arterial-feeder"
            && r["integerization"] == old["integerization"]
            && r["calendar_legs"] == old["calendar_legs"]
            && r["calendar_totals_fluid"] == old["calendar_totals_fluid"],
        "native law, input or demand changed",
    )?;
    let peak = n(&r["peak_rss_bytes"])?;
    let wall = r["wall_s"].as_f64().ok_or("wall")?;
    require(
        peak > 0 && peak <= plan::BYTES && wall > 0. && wall <= plan::WALL_S as f64,
        "solver budget",
    )?;
    let times: &[u64] = if end == 86400 {
        &[28800, 43200, 86400]
    } else {
        &[28800]
    };
    let digests = states(&r, times)?;
    let demand = vehicles(&r, (end / 3600) as usize)?;
    let t = transit(&r)?;
    let out = json!({"step_s":dt,"horizon_s":end,"receipt_sha256":file_sha(&file)?,"manifest_sha256":p.manifest,"mm_sha256":p.mm,
      "execution_sha256":e["execution_sha256"],"wall_s":e["wall_s"],"peak_rss_bytes":e["peak_rss_bytes"],"solver_wall_s":wall,"solver_peak_rss_bytes":peak,
      "state_times_s":times,"state_sha256":digests,"transit":t,"vehicles":r["vehicles"],"car_travel_time_s":r["car_travel_time_s"],
      "route_counters":r["route_choice"]["counters"]});
    Ok((r, out, demand))
}
fn window(rows: &[Value], demand: u64, hours: usize) -> Result<Value> {
    let mut pairs = vec![];
    require(rows.len() == 4, "incomplete grid")?;
    for (i, pair) in rows.windows(2).enumerate() {
        let mut summary = refinement(&pair[0], &pair[1], demand as f64, hours)?;
        summary["step_s"] = json!([STEPS[i], STEPS[i + 1]]);
        pairs.push(summary);
    }
    Ok(
        json!({"horizon_s":hours*3600,"passed":pairs.iter().all(|v|v["passed"]==true),"pairs":pairs}),
    )
}

fn evaluate(root: &Path, ref_path: &Path) -> Result<Value> {
    require(
        file_sha(ref_path)? == BASE,
        "expected published S2 single-thread receipt",
    )?;
    let old = read_json(ref_path)?;
    let inp = root.join("inputs.json");
    let meta = read_json(&inp)?;
    require(
        meta["city"] == CITY
            && meta["steps_s"] == json!(["10", "5", "2.5", "1.25"])
            && meta["cases"] == json!([CASE])
            && meta["feeder"] == true
            && meta["plan"] == "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c"
            && read_json(&root.join("failures.json"))? == json!([]),
        "campaign metadata",
    )?;
    let dir = root.join(CASE);
    let mut common = None;
    let mut runs = Vec::new();
    let mut short = Vec::new();
    let mut days = Vec::new();
    let mut demand = 0;
    for dt in STEPS {
        let c = dir.join(dt.to_string());
        let p = inputs(&c, dt, &meta, &old).map_err(|e| format!("{dt}: {e}"))?;
        require(
            common.get_or_insert_with(|| p.common.clone()) == &p.common,
            "physical inputs differ across steps",
        )?;
        let (s, si, _) =
            run(&c, dt, 28800, &meta, &p, &old).map_err(|e| format!("{dt}/28800: {e}"))?;
        let (day, di, offers) =
            run(&c, dt, 86400, &meta, &p, &old).map_err(|e| format!("{dt}/86400: {e}"))?;
        require(
            si["state_sha256"][0] == di["state_sha256"][0]
                && (0..8).all(|h| s["hourly"][h]["sinks"] == day["hourly"][h]["sinks"]),
            "8h independent state or sinks differ",
        )?;
        if dt == 5. {
            demand = offers;
        }
        short.push(s);
        days.push(day);
        runs.extend([si, di]);
    }
    let fine = &days[3];
    let prev = states(&old, &[43200, 86400])?;
    let now = states(fine, &[28800, 43200, 86400])?;
    let checkpoint_match = prev[..] == now[1..];
    let observed = [
        "persons",
        "vehicles",
        "multimodal",
        "car_travel_time_s",
        "cargo_kg",
        "road_ledger_by_class",
        "road_totals",
        "route_choice",
    ];
    let different: Vec<_> = observed
        .iter()
        .filter(|&&k| old[k].is_null() || fine[k] != old[k])
        .collect();
    let windows = [window(&short, demand, 8)?, window(&days, demand, 24)?];
    let numeric = windows.iter().all(|v| v["passed"] == true);
    let served = runs
        .iter()
        .filter(|v| v["horizon_s"] == 86400)
        .all(|v| v["transit"]["completed"] == 30020 && v["transit"]["runs_started"] == 2160);
    Ok(
        json!({"schema":"metroflow_q08_feeder_grid_v1","case":CASE,"inputs_sha256":file_sha(&inp)?,"inputs":meta,"common_input_sha256":common,
        "scope":"Derived bridge network, arterial-feeder, dynamic routing and S2 clocks. Separate from fixed PLAN controls. Car-mean and road-exit tolerances only; no release inference.",
        "s2_reference":{"receipt_sha256":BASE,"step_s":1.25,"solver_sha256":old["executable_sha256"],"same_executable":fine["executable_sha256"]==old["executable_sha256"],
        "run_spec":old["run_spec"],"times_s":[43200,86400],"state_sha256":prev,"digest_match":checkpoint_match,"different_fields":different,"equal_observables":different.is_empty()},
        "verified_prefixes":4,"demand_full_day_dt5_vehicles":demand,"all_days_transit_completed":served,"numerical_pass":numeric,
        "windows":windows,"runs":runs}),
    )
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().collect();
    require(
        a.len() == 3,
        "usage: metroflow-feeder-grid FEEDER_DIR S2_REFERENCE_T1_JSON",
    )?;
    let report = evaluate(Path::new(&a[1]), Path::new(&a[2]))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_incomplete_or_inconsistent_transit() {
        let mut t = json!({"requested":30020,"completed":30017,"unreachable":0,"unfinished":3,
      "returns_not_created_outward_unfinished":0,"in_transit":1,"waiting":1,"stranded":1,"not_released_yet":0,
      "unfinished_by_state":{"on_board":1,"walking":0},"stranded_by_reason":{"no_itinerary_left":1,"replan_limit":0}});
        let mut c = json!({"boardings":30200,"alightings":30199});
        assert!(balance(&t, &c).is_ok());
        c["alightings"] = json!(30200);
        assert!(balance(&t, &c).is_err());
        c["alightings"] = json!(30199);
        t["unfinished"] = json!(2);
        assert!(balance(&t, &c).is_err());
        t["unfinished"] = json!(3);
        t["completed"] = json!(30018);
        assert!(balance(&t, &c).is_err());
    }
    #[test]
    fn require_checkpoint_times_and_digests() {
        let mut r = json!({"state_digests":[{"time_s":28800.0,"sha256":"a".repeat(64)}]});
        assert!(states(&r, &[28800]).is_ok());
        assert!(states(&r, &[43200]).is_err());
        assert!(states(&r, &[28800, 43200]).is_err());
        r["state_digests"][0]["sha256"] = json!("");
        assert!(states(&r, &[28800]).is_err());
    }
    #[test]
    fn distinguish_wrong_service_from_regridding() {
        let mut manifest = json!({"static":{"step_s":1.25,"identity":"one"},"calendar":{"x":7}});
        let mut mm = json!({"identity":"b","manifest_static_identity":"one","service":"feeder"});
        let reference = fingerprint(manifest.clone(), mm.clone()).unwrap();
        manifest["static"] = json!({"step_s":5.,"identity":"two"});
        mm["manifest_static_identity"] = json!("two");
        mm["identity"] = json!("c");
        assert_eq!(
            reference,
            fingerprint(manifest.clone(), mm.clone()).unwrap()
        );
        mm["service"] = json!("high");
        assert_ne!(reference, fingerprint(manifest, mm).unwrap());
    }
}
