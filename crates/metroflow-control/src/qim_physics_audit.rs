//! Reconcile the committed observer with the simulator and the frozen four-grid run.
//! Transport FIFO is distinct from route-cost snapshot consistency.
use crate::{
    file_sha,
    qim_acceptance::{count, equal_inputs, number, refinement},
    qim_grid, qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::path::Path;
const FAB: &str = "fabric_compact_river_s11";
const BRIDGE: &str = "22ce4f7d543307e3cdf06d14699450124a3bdf29cf56ce84b955684b2f78da4a";
const BRIDGE_MM: &str = "bf892a12fcfebd00c3e7df30314eb1ce87235b21ebdbcae909d4550d54f0b90f";
const BRIDGE_ID: &str = "e9dd1793e7d391b5061f246cf18bf81154554912feac5567864f78940138605f";
pub(crate) const BASE:&str="kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;wait_clock=offer;transfers=live";
const DYNAMIC:&str=";routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on";
const DT: [f64; 6] = [10., 5., 2.5, 1.25, 0.625, 0.3125];

fn hash(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("invalid state or input hash".into())
}

// Integral N dP computed by trapezoids, including the closing chord. Different
// summation from the observer's cross products; bound cancellation by total variation.
fn loop_area(points: &[(f64, f64)]) -> Result<(f64, f64)> {
    require(points.len() >= 3, "incomplete polygon")?;
    let mut area = 0.;
    let mut scale = 0.;
    for (&(a, p), &(b, q)) in points.iter().zip(points.iter().cycle().skip(1)) {
        area += 0.5 * (a + b) * (q - p);
        scale += 0.5 * (a + b) * (p + q);
    }
    require(area.is_finite() && scale.is_finite(), "nonfinite area")?;
    Ok((
        area,
        8. * (points.len() + 1) as f64 * f64::EPSILON * scale.max(1.),
    ))
}

fn windows(r: &Value, o: &Value, hours: usize) -> Result<(f64, f64, u64)> {
    let rows = o["intervals"].as_array().ok_or("missing windows")?;
    let minutes = r["series_per_minute"]
        .as_array()
        .ok_or("missing minute stocks")?;
    require(
        rows.len() == hours * 12 && minutes.len() == hours * 60,
        "window coverage",
    )?;
    let mut points = vec![];
    let mut exits = 0u64;
    let mut entries = 0u64;
    let mut stock = 0u64;
    for (h, chunk) in rows.chunks_exact(12).enumerate() {
        let hr = &r["hourly"][h];
        let moves = count(&hr["transfers"], "transfers")?;
        let admits = count(&hr["admissions"], "admissions")?;
        let sinks = count(&hr["sinks"], "sinks")?;
        entries += moves + admits;
        let mut observed = 0;
        for (i, row) in chunk.iter().enumerate() {
            let j = h * 12 + i;
            let t = (j * 300) as f64;
            let minute = &minutes[5 * j + 4];
            require(
                row["start_s"] == t
                    && row["end_s"] == t + 300.
                    && minute[0] == t + 300.
                    && count(&row["stock_end_veh"], "window stock")?
                        == count(&minute[1], "minute stock")?,
                "window chronology or terminal stock",
            )?;
            points.push((
                number(&row["accumulation_veh"], "accumulation")?,
                number(&row["production_veh_m_s"], "production")?,
            ));
            observed += count(&row["exits"], "link exits")?;
        }
        stock = (stock + admits)
            .checked_sub(sinks)
            .ok_or("negative road stock")?;
        require(
            observed == moves + sinks && chunk[11]["stock_end_veh"] == stock,
            "hourly crossing and storage reconciliation",
        )?;
        exits += observed;
    }
    let gap = &o["ready_before_end"];
    let k = count(&gap["count"], "readiness count")?;
    let big = count(&gap["count_gt_2s"], "long gaps")?;
    let max = number(&gap["max_gap_s"], "maximum gap")?;
    let sum = number(&gap["sum_gap_s"], "gap sum")?;
    require(
        exits > 0
            && exits == count(&o["fifo_checks"], "FIFO observations")?
            && count(&r["vehicles"]["on_road"], "terminal road stock")? == stock
            && entries == count(&gap["total_new"], "entries")?
            && k <= entries
            && big <= k
            && (big > 0) == (max > 2.)
            && (k > 0) == (max > 0.)
            && max <= number(&r["step_s"], "dt")?
            && sum >= max
            && sum <= max * k as f64 * (1. + 1e-9),
        "crossings, gaps or coverage",
    )?;
    let (area, tol) = loop_area(&points)?;
    let stated = o["signed_area"].as_f64().ok_or("missing area")?;
    require(
        (area - stated).abs() <= tol
            && (stated < 0.) == (area < 0.)
            && o["clockwise"] == (area < 0.),
        "MFD area or orientation mismatch",
    )?;
    Ok((area, tol, exits))
}

fn identity(r: &Value, o: &Value, dt: f64, end: u64, cells: u64, city: &Value) -> Result<()> {
    let b = &o["binding"];
    let steps = (end as f64 / dt) as u64;
    require(
        o["schema"] == "metroflow_qim_physics_v1"
            && r["schema"] == "metroflow_qim_receipt_v1"
            && o["step_s"] == dt
            && r["step_s"] == dt
            && o["time_s"] == end as f64
            && r["time_s"] == end as f64
            && count(&r["steps"], "steps")? == steps
            && r["steps"] == o["steps"]
            && o["committed_segments"] == steps
            && o["cells"] == cells
            && o["cell_checks"] == cells * steps
            && b["city_identity"] == *city
            && b["run_spec"] == r["run_spec"]
            && b["model_identity"] == r["model_identity"]
            && r["original_identity"]
                .as_str()
                .and_then(|s| s.split(':').nth(1))
                == Some(hash(&b["manifest_static_identity"])?)
            && r["threads"] == 1
            && r["python_runtime_dependency"] == "none"
            && r.get("ablation_flags").is_none(),
        "observer and simulation binding",
    )?;
    let times: &[u64] = if end == 86400 {
        &[28800, 43200, 64800, 86400]
    } else {
        &[28800]
    };
    for s in [o, r] {
        let states = s["state_digests"].as_array().ok_or("missing digests")?;
        require(states.len() == times.len(), "checkpoint count")?;
        for (i, &t) in times.iter().enumerate() {
            require(
                states[i]["time_s"] == t as f64
                    && hash(&states[i]["sha256"])? == hash(&r["state_digests"][i]["sha256"])?,
                "checkpoint mismatch",
            )?;
        }
    }
    Ok(())
}

pub(crate) fn observe(
    dir: &Path,
    name: &str,
    dt: f64,
    end: u64,
    cells: u64,
    city: &Value,
    exe: &str,
) -> Result<(Value, Value)> {
    let report = dir.join(format!("{name}.json"));
    let obs = dir.join(format!("{name}.physics.json"));
    let exec = dir.join(format!("{name}.execution.json"));
    let r = read_json(&report)?;
    let o = read_json(&obs)?;
    let e = read_json(&exec)?;
    let wall = number(&e["wall_s"], "wall")?;
    let rss = count(&e["rusage_user_system_maxrss_kib"][2], "rss")? * 1024;
    require(
        e["sha256"] == exe
            && e["bin"] == "metroflow-qim-run"
            && e["exit_code"] == 0
            && e["threads"] == 1
            && e["address_space_bytes"] == qim_plan::BYTES
            && r["executable_sha256"] == exe
            && rss > 0
            && rss <= qim_plan::BYTES
            && wall > 0.
            && wall <= qim_plan::WALL_S as f64
            && e["args"][2] == end.to_string()
            && e["args"][3]
                .as_str()
                .is_some_and(|s| Path::new(s).ends_with(format!("{name}.json")))
            && e["observation_env"][0][0] == "METROFLOW_QIM_PHYSICS"
            && e["observation_env"][0][1]
                .as_str()
                .is_some_and(|s| Path::new(s).ends_with(format!("{name}.physics.json"))),
        "observer execution evidence",
    )?;
    identity(&r, &o, dt, end, cells, city)?;
    let hours = (end / 3600) as usize;
    qim_grid::validate_observables(&r, hours)?;
    let (area, tol, exits) = windows(&r, &o, hours)?;
    let clean = [
        "fifo_violations",
        "conservation_violations",
        "negative_occupancy_cells",
    ]
    .iter()
    .map(|&k| count(&o[k], k))
    .collect::<Result<Vec<_>>>()?
    .iter()
    .all(|&n| n == 0)
        && number(&o["max_abs_cell_residual_veh"], "stock residual")? == 0.;
    let passed = clean && (end != 86400 || area < -tol);
    let summary = json!({"passed":passed,"step_s":dt,"time_s":end,
 "receipt_sha256":file_sha(&report)?,"physics_sha256":file_sha(&obs)?,"execution_sha256":file_sha(&exec)?,
 "state_digests":o["state_digests"],"wall_s":wall,"peak_rss_bytes":rss,
 "fifo_checks":exits,"fifo_violations":o["fifo_violations"],"cell_checks":o["cell_checks"],
 "conservation_violations":o["conservation_violations"],"negative_occupancy_cells":o["negative_occupancy_cells"],
 "max_abs_cell_residual_veh":o["max_abs_cell_residual_veh"],"first_issue":o["first_issue"],
 "ready_before_end":o["ready_before_end"],"signed_area":area,"observer_area":o["signed_area"],
 "area_tolerance":tol,"clockwise":area<0.,"closure_day":end==86400,
 "car_travel_time_s":r["car_travel_time_s"]});
    Ok((r, summary))
}

pub fn command(args: &[String]) -> Result<Value> {
    let [g, p] = args else {
        return Err("usage: metroflow qim-converge physics-audit GRID PROBE".into());
    };
    let root = Path::new(g);
    let dir = Path::new(p);
    let inputs = read_json(&dir.join("inputs.json"))?;
    require(
        inputs["bridge_manifest"] == BRIDGE
            && inputs["mm"] == BRIDGE_MM
            && inputs["additional_steps_s"] == json!([0.625, 0.3125])
            && read_json(&dir.join("failures.json"))? == json!([]),
        "probe inputs or execution failure",
    )?;
    let exe = hash(&inputs["bins"]["metroflow-qim-run"])?;
    let grid = qim_grid::evaluate(root)?;
    require(
        grid["prefix_and_resources_verified"] == true
            && inputs["city"] == read_json(&root.join("inputs.json"))?["city"],
        "grid evidence incomplete or wrong city",
    )?;
    let reference = grid["cases"]
        .as_array()
        .ok_or("cases")?
        .iter()
        .find(|c| c["case"] == FAB)
        .ok_or("no fabric")?;
    let demand = number(&reference["demand_full_day_dt5_vehicles"], "denominator")?;
    let fabric = root.join(FAB);
    let base = qim_grid::inputs(&fabric.join("5"), FAB, 5.)?;
    let cells = base.manifest_value["static"]["groups"]
        .as_array()
        .ok_or("groups")?
        .len() as u64;
    let city = &reference["city_identity"];
    let mut observations = json!({});
    let mut extended = vec![];
    let mut last: Option<Value> = None;
    let mut passed = true;
    for (i, dt) in DT.into_iter().enumerate() {
        let name = format!("dt_{}", dt.to_string().replace('.', "_"));
        let source = if i < 4 { &fabric } else { dir };
        let c = source.join(dt.to_string());
        let current = qim_grid::inputs(&c, FAB, dt)?;
        equal_inputs(&base, &current)?;
        let (r, mut info) =
            observe(dir, &name, dt, 28800, cells, city, exe).map_err(|e| format!("{name}: {e}"))?;
        current.check_receipt(&r, exe, 28800, false)?;
        require(
            r["route_choice"]["active"] == false
                && r["run_spec"] == format!("{BASE};mm={}", hash(&current.mm_value["identity"])?),
            "non-baseline policy",
        )?;
        if let Some(ref prior) = last {
            require(
                r["integerization"] == prior["integerization"]
                    && r["calendar_legs"] == prior["calendar_legs"]
                    && r["calendar_totals_fluid"] == prior["calendar_totals_fluid"],
                "demand changed",
            )?;
            if i >= 4 {
                let mut result = refinement(prior, &r, demand, 8)?;
                result["step_s"] = json!([DT[i - 1], dt]);
                passed &= result["passed"] == true;
                extended.push(result);
            }
        }
        if i < 4 {
            let control = read_json(&c.join("28800.json"))?;
            for k in [
                "state_digests",
                "run_spec",
                "manifest_sha256",
                "vehicles",
                "road_totals",
                "car_travel_time_s",
                "integerization",
                "road_ledger_by_class",
            ] {
                require(
                    control[k] == r[k],
                    &format!("observer replay differs at {dt} s: {k}"),
                )?;
            }
            info["matched_grid_replay"] = json!(true);
        }
        passed &= info["passed"] == true;
        observations[&name] = info;
        last = Some(r);
    }
    for name in ["static", "dynamic"] {
        let (r, info) = observe(dir, name, 1.25, 86400, cells, city, exe)
            .map_err(|e| format!("{name}: {e}"))?;
        let route = if name == "static" { "" } else { DYNAMIC };
        require(
            r["manifest_sha256"] == BRIDGE
                && r["multimodal"]["input_identity"] == BRIDGE_ID
                && r["run_spec"] == format!("{BASE}{route};mm={BRIDGE_ID}")
                && r["route_choice"]["active"] == (name == "dynamic"),
            "wrong closure run",
        )?;
        passed &= info["passed"] == true;
        observations[name] = info;
    }
    Ok(
        json!({"schema":"metroflow_q08_physics_audit_v1","pass":passed&&grid["pass"]==true,"probe_pass":passed,
 "scope":"Fixed four-grid test plus two finer fabric comparisons and committed storage/FIFO observations. Clockwise criterion only for the two full closure days. Policy costs evaluated separately.",
 "accumulation":"Mean active in-road vehicle legs. Pending stock excluded.",
 "production":"Length-weighted exit proxy in vehicle metres per second.",
 "area":"Closed polygon integral N dP in vehicle squared metres per second. Clockwise negative. The 8-hour arcs are open before chord closure.",
 "readiness":"Positive part of interval end minus queue-adjusted target for new entries. Opportunity, not measured delay.",
 "fifo":"Actual directed-cell discharge order. The route-cost snapshot diagnostic measures a different quantity.",
 "probe_solver_sha256":exe,"probe_inputs_sha256":file_sha(&dir.join("inputs.json"))?,"grid":grid,"extended_pairs":extended,"observations":observations}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closure_chord_and_orientation() {
        let mut p = [(2., 4.), (5., 4.), (5., 6.)];
        assert_eq!(loop_area(&p).unwrap().0, 3.);
        p.reverse();
        assert_eq!(loop_area(&p).unwrap().0, -3.);
        assert!(loop_area(&p[..2]).is_err());
    }
    #[test]
    fn detect_false_area_missing_stock_and_hidden_crossing() {
        let minutes: Vec<_> = (1..=60).map(|i| json!([i as f64 * 60., 0.])).collect();
        let intervals: Vec<_> = (0..12)
            .map(|j| {
                json!({
                    "start_s":300.*j as f64,"end_s":300.*(j+1) as f64,"exits":u64::from(j==1),
                    "stock_end_veh":0,"accumulation_veh":if j==1{0.5}else{0.},
                    "production_veh_m_s":if j==1{1.}else{0.}
                })
            })
            .collect();
        let r = json!({"series_per_minute":minutes,"step_s":1.25,
            "vehicles":{"on_road":0},"hourly":[{"admissions":1,"transfers":0,"sinks":1}]});
        let o = json!({"intervals":intervals,"signed_area":0.,"clockwise":false,
            "fifo_checks":1,"ready_before_end":{"total_new":1,"count":0,
            "count_gt_2s":0,"max_gap_s":0.,"sum_gap_s":0.}});
        assert_eq!(windows(&r, &o, 1).unwrap().2, 1);
        for (path, bad) in [
            ("/signed_area", json!(-1.)),
            ("/clockwise", json!(true)),
            ("/fifo_checks", json!(0)),
            ("/ready_before_end/total_new", json!(2)),
            ("/intervals/1/exits", json!(0)),
            ("/intervals/1/stock_end_veh", json!(1)),
            ("/intervals/2/start_s", json!(500.)),
            ("/intervals/1/accumulation_veh", json!(-0.5)),
        ] {
            let mut changed = o.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(windows(&r, &changed, 1).is_err(), "{path}");
        }
    }
}
