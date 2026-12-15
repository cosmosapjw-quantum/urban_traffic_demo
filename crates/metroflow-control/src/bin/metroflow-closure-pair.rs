//! Matched outward trips for the frozen bridge closure and the connected control. The paired oracle
//! compares two *realized worlds*. It does not solve a shortest-path problem.
#[path = "common/closure_policy.rs"]
mod closure_policy;
use metroflow_control::{file_sha, qim_plan, read_json, require, Result};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

const H: f64 = 86400.;
const MANIFEST: &str = "22ce4f7d543307e3cdf06d14699450124a3bdf29cf56ce84b955684b2f78da4a";
const MM: &str = "e9dd1793e7d391b5061f246cf18bf81154554912feac5567864f78940138605f";
const BASE:&str="kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;wait_clock=offer;transfers=live";
const HEADER:&str="id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered";

#[derive(Debug)]
struct Trip {
    id: usize,
    leg: usize,
    tag: usize,
    first: usize,
    last: usize,
    release: f64,
    offer: f64,
    complete: f64,
    orig: usize,
    final_mask: usize,
    free: f64,
    switched: bool,
}

impl Trip {
    fn censored(&self) -> bool {
        self.complete.is_nan() || self.complete > H
    }
    fn cost(&self) -> f64 {
        (if self.censored() { H } else { self.complete }) - self.release
    }
}

fn parse_trip(line: &str, id: usize, dynamic: bool) -> Result<Trip> {
    let p: Vec<_> = line.split(',').collect();
    require(p.len() == 18, "trip columns")?;
    let int = |i: usize| {
        p[i].parse::<usize>()
            .map_err(|_| format!("invalid trip integer at column {i}"))
    };
    let sec = |i: usize| {
        p[i].parse::<f64>()
            .map_err(|_| format!("invalid trip seconds at column {i}"))
    };
    require(int(0)? == id && int(1)? == 0, "outward car ID/mode")?;
    let (tag, new_tag, dep, enroute) = (int(3)?, int(4)?, int(7)?, int(8)?);
    let (release, offer, exit, complete) = (sec(9)?, sec(10)?, sec(11)?, sec(12)?);
    let entered = sec(17)?;
    let (orig, final_mask, free, new_free) = (int(13)?, int(14)?, sec(15)?, sec(16)?);
    require(
        dep <= 1
            && enroute <= 2
            && orig < 4
            && final_mask < 4
            && free.is_finite()
            && free >= 0.
            && new_free.is_finite()
            && new_free >= 0.,
        "route metadata",
    )?;
    let switched = dep + enroute > 0;
    require(
        (dynamic && switched)
            || (!switched && tag == new_tag && orig == final_mask && free == new_free),
        "inconsistent switch/path",
    )?;
    require(
        (0.0..=H).contains(&release)
            && (offer.is_nan() || (offer.is_finite() && offer >= release))
            && (entered.is_nan() || (entered.is_finite() && entered >= offer && entered <= H))
            && (exit.is_nan() || (exit.is_finite() && exit >= entered && exit <= H))
            && (complete.is_nan() || (complete.is_finite() && complete >= exit)),
        "invalid travel chronology",
    )?;
    Ok(Trip {
        id,
        leg: int(2)?,
        tag,
        first: int(5)?,
        last: int(6)?,
        release,
        offer,
        complete,
        orig,
        final_mask,
        free,
        switched,
    })
}

#[derive(Default)]
struct Group {
    n: usize,
    ca: usize,
    cb: usize,
    gain: usize,
    lost: usize,
    switched: usize,
    avoided: usize,
    sum_a: f64,
    sum_b: f64,
    loss_a: f64,
    loss_b: f64,
}
impl Group {
    fn observe(&mut self, a: &Trip, b: &Trip) -> Result<()> {
        require(
            (a.id, a.leg, a.tag, a.first, a.last, a.orig)
                == (b.id, b.leg, b.tag, b.first, b.last, b.orig)
                && a.release == b.release
                && a.offer.to_bits() == b.offer.to_bits()
                && a.free == b.free,
            &format!("unmatched outward car {}", a.id),
        )?;
        let (x, y) = (a.cost(), b.cost());
        self.n += 1;
        self.ca += a.censored() as usize;
        self.cb += b.censored() as usize;
        self.gain += (x > y) as usize;
        self.lost += (y > x) as usize;
        self.switched += b.switched as usize;
        self.avoided += (a.orig != 0 && b.final_mask == 0) as usize;
        self.sum_a += x;
        self.sum_b += y;
        self.loss_a += (x - y).max(0.);
        self.loss_b += (y - x).max(0.);
        Ok(())
    }
    fn report(&self) -> Value {
        if self.n == 0 {
            return Value::Null;
        }
        let n = self.n as f64;
        json!({"n":self.n,"static_censored":self.ca,"dynamic_censored":self.cb,
            "dynamic_faster":self.gain,"dynamic_slower":self.lost,"ties":self.n-self.gain-self.lost,
            "dynamic_changed_route":self.switched,"dynamic_avoided_original_site":self.avoided,
            "mean_cost_s":{"static":self.sum_a/n,"dynamic":self.sum_b/n},
            "pair_regret_s":{"static":self.loss_a/n,"dynamic":self.loss_b/n},
            "dynamic_minus_static_s":(self.loss_b-self.loss_a)/n,
            "dynamic_pair_regret_reduced":self.loss_b<self.loss_a})
    }
}

fn check_complete(trips: &[Trip], stats: &Value) -> Result<()> {
    let mut times: Vec<_> = trips
        .iter()
        .filter(|x| !x.censored())
        .map(Trip::cost)
        .collect();
    require(
        stats["count"].as_u64() == Some(times.len() as u64),
        "completion count mismatch",
    )?;
    if times.is_empty() {
        return require(stats.get("mean").is_none(), "mean without observations");
    }
    times.sort_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    require(
        stats["mean"].as_f64() == Some(mean) && stats["max"].as_f64() == times.last().copied(),
        "CSV completion times do not match receipt",
    )
}

struct Site {
    step: f64,
    variant: String,
    name: String,
    cells: [usize; 2],
    manifest: String,
    mm: String,
    static_id: String,
}
const BRIDGE_ID: &str = "575ed3d50219e4d1eb23d80b138a80e9c3b8d0305ae170160b680bf78faf433a";
impl Site {
    fn flags(&self) -> Result<&'static str> {
        Ok(closure_policy::settings(&self.variant)?.0)
    }
    fn bridge() -> Self {
        Self {
            variant: "standard".into(),
            step: 1.25,
            name: "b833-13394".into(),
            cells: [2, 3],
            manifest: MANIFEST.into(),
            mm: MM.into(),
            static_id: BRIDGE_ID.into(),
        }
    }
    fn connected(dir: &Path, inputs: &Value, source: &Path) -> Result<Self> {
        use metroflow_control::qim_acceptance::reseal;
        let files = [
            dir.join("closure0.manifest.sparse.json"),
            dir.join("closure0.mm.json"),
        ];
        let manifest = file_sha(&files[0])?;
        require(
            inputs["bridge_manifest"] == manifest && inputs["mm"] == file_sha(&files[1])?,
            "control input hashes",
        )?;
        let mut m = read_json(&files[0])?;
        let mut s = read_json(&files[1])?;
        let cells: [usize; 2] =
            serde_json::from_value(inputs["cells"].clone()).map_err(|e| e.to_string())?;
        let name = inputs["site"].as_str().ok_or("control site")?.to_string();
        let [a, b] = cells;
        let step = m["static"]["step_s"].as_f64().ok_or("step")?;
        require(
            inputs
                .get("step_s")
                .map_or(step == 1.25, |s| s.as_f64() == Some(step)),
            "declared step mismatch",
        )?;
        let id = m["static"]["identity"]
            .as_str()
            .ok_or("control static identity")?
            .to_owned();
        let mm = s["identity"]
            .as_str()
            .ok_or("control service identity")?
            .to_owned();
        require(
            a != b
                && a >= 4
                && b >= 4
                && m["static"]["windows"]
                    == json!([[a, 25200., 36000., 0.], [b, 25200., 36000., 0.]])
                && m["static"]["link_ids"][a] == format!("{name}|0")
                && m["static"]["link_ids"][b] == format!("{name}|1")
                && s["manifest_static_identity"] == id
                && reseal(&mut m["static"], "identity")? == id
                && reseal(&mut s, "identity")? == mm,
            "control selection or binding",
        )?;
        m["static"]["windows"] = json!([[2, 25200., 36000., 0.], [3, 25200., 36000., 0.]]);
        m["static"]["step_s"] = json!(1.25);
        s["manifest_static_identity"] = json!(BRIDGE_ID);
        // The original sparse declaration uses its historical serializer. Compare all values with the pinned source after rolling back only the closure IDs and their dependent seals.
        let orig = source.join("closure0.manifest.sparse.json");
        let orig_mm = source.join("closure0.mm.json");
        require(
            file_sha(&orig)? == MANIFEST
                && file_sha(&orig_mm)?
                    == "bf892a12fcfebd00c3e7df30314eb1ce87235b21ebdbcae909d4550d54f0b90f",
            "unregistered source",
        )?;
        m["static"]["identity"] = json!(BRIDGE_ID);
        s["identity"] = json!(MM);
        require(
            m == read_json(&orig)? && s == read_json(&orig_mm)?,
            "unexpected change beyond closure site",
        )?;
        Ok(Self {
            step,
            variant: inputs["policy_variant"]
                .as_str()
                .unwrap_or("standard")
                .to_owned(),
            name,
            cells,
            manifest,
            mm,
            static_id: id,
        })
    }
}
fn verify_launch(site: &Site, ep: &Value, name: &str, executable: &Value) -> Result<()> {
    let env = ep["observation_env"]
        .as_array()
        .ok_or("missing launch environment")?;
    let args = ep["args"].as_array().ok_or("missing launch argv")?;
    let manifest = Path::new(ep["args"][1].as_str().ok_or("manifest path")?);
    let network = manifest.parent().ok_or("manifest directory")?;
    let output = Path::new(ep["args"][3].as_str().ok_or("receipt path")?);
    let parent = output.parent().ok_or("receipt directory")?;
    let law = match name {
        "static" => qim_plan::CANDIDATE_SPEC.to_string(),
        "dynamic" => format!(
            "{};routing=dynamic{}",
            qim_plan::CANDIDATE_SPEC,
            site.flags()?
        ),
        _ => return Err("unknown policy".into()),
    };
    let spec = format!("{law};mm={}", network.join("closure0.mm.json").display());
    let file_match = |v: &Value, suffix: &str| {
        v.as_str()
            .is_some_and(|s| Path::new(s) == parent.join(format!("{name}.{suffix}")))
    };
    let usage = ep["rusage_user_system_maxrss_kib"]
        .as_array()
        .ok_or("missing process usage")?;
    require(
        ep["sha256"] == *executable
            && ep["exit_code"] == 0
            && ep["bin"] == "metroflow-qim-run"
            && ep["threads"] == 1
            && ep.get("launch_error").is_some_and(Value::is_null)
            && ep.get("access_out").is_some_and(Value::is_null)
            && ep["choice_observers"] == false
            && ep["address_space_bytes"] == qim_plan::BYTES
            && ep["wall_s"]
                .as_f64()
                .is_some_and(|x| x > 0. && x <= qim_plan::WALL_S as f64)
            && usage.len() == 3
            && usage
                .iter()
                .all(|value| value.as_f64().is_some_and(|x| x.is_finite() && x >= 0.))
            && usage[2]
                .as_f64()
                .is_some_and(|x| x.fract() == 0. && x > 0. && x * 1024. <= qim_plan::BYTES as f64)
            && args.len() == 6
            && args[0] == "--threads=1"
            && (if site.cells == [2, 3] {
                manifest.ends_with("fabric_compact_river_s11/closure0.manifest.sparse.json")
            } else {
                manifest == parent.join("closure0.manifest.sparse.json")
            })
            && args[2] == "86400"
            && args[4] == "28800,43200,64800,86400"
            && args[5] == spec
            && file_match(&ep["args"][3], "json")
            && env.len() == 3
            && env
                .iter()
                .all(|row| row.as_array().is_some_and(|v| v.len() == 2))
            && env
                .iter()
                .any(|v| v[0] == "METROFLOW_QIM_PHYSICS" && file_match(&v[1], "physics.json"))
            && env.iter().any(|v| {
                v[0] == "METROFLOW_QIM_TRIP_CELLS"
                    && v[1] == format!("{},{}", site.cells[0], site.cells[1])
            })
            && env
                .iter()
                .any(|v| v[0] == "METROFLOW_QIM_TRIP_TABLE" && file_match(&v[1], "csv")),
        "missing or inconsistent closure launch evidence",
    )
}

fn verify_physics(site: &Site, day: &Value, physics: &Value) -> Result<()> {
    let binding = &physics["binding"];
    require(
        physics["schema"] == "metroflow_qim_physics_v1"
            && binding["run_spec"] == day["run_spec"]
            && binding["model_identity"].is_string()
            && binding["model_identity"] == day["model_identity"]
            && binding["city_identity"]
                == "5950dcbac53046797da75ade26fb4aee37f7411567f2cb3181c8c909b7b3d542"
            && binding["manifest_static_identity"] == site.static_id
            && ["steps", "step_s", "time_s"]
                .iter()
                .all(|&k| day[k] == physics[k]),
        "inconsistent physics sidecar",
    )?;
    let points = day["state_digests"]
        .as_array()
        .ok_or("missing day checkpoints")?;
    let checks = physics["state_digests"]
        .as_array()
        .ok_or("missing physics checkpoints")?;
    let times = [28800., 43200., 64800., H];
    require(
        points.len() == times.len() && checks.len() == times.len(),
        "wrong closure checkpoint count",
    )?;
    for ((d, p), t) in points.iter().zip(checks).zip(times) {
        require(
            d["time_s"].as_f64() == Some(t)
                && p["time_s"].as_f64() == Some(t)
                && d["sha256"]
                    .as_str()
                    .is_some_and(|x| x.len() == 64 && x.bytes().all(|b| b.is_ascii_hexdigit()))
                && d["sha256"] == p["sha256"],
            "inconsistent closure checkpoint",
        )?;
    }
    Ok(())
}

fn arm(site: &Site, dir: &Path, dynamic: bool) -> Result<(Value, Vec<Trip>, Value)> {
    let name = if dynamic { "dynamic" } else { "static" };
    let path = dir.join(format!("{name}.json"));
    let csv = dir.join(format!("{name}.csv"));
    let execution = dir.join(format!("{name}.execution.json"));
    let physics = dir.join(format!("{name}.physics.json"));
    let hashes = || -> Result<_> {
        Ok([
            file_sha(&path)?,
            file_sha(&csv)?,
            file_sha(&execution)?,
            file_sha(&physics)?,
        ])
    };
    let before = hashes()?;
    if site.cells != [2, 3] {
        let seal = read_json(&dir.join(format!("{name}.seal.json")))?;
        require(
            ["json", "csv", "execution.json", "physics.json"]
                .iter()
                .zip(&before)
                .all(|(key, value)| seal[*key].as_str() == Some(value.as_str())),
            "post-run evidence changed",
        )?;
    }
    let day = read_json(&path)?;
    let launch = read_json(&execution)?;
    verify_launch(site, &launch, name, &day["executable_sha256"])?;
    let observation = read_json(&physics)?;
    verify_physics(site, &day, &observation)?;
    let spec = format!(
        "{BASE}{};mm={}",
        if dynamic {
            closure_policy::settings(&site.variant)?.1
        } else {
            String::new()
        },
        site.mm
    );
    require(
        day["schema"] == "metroflow_qim_receipt_v1"
            && day["manifest_sha256"] == site.manifest
            && day["multimodal"]["input_identity"] == site.mm
            && day["run_spec"] == spec
            && day["route_choice"]["active"] == dynamic
            && day.get("ablation_flags").is_none()
            && day["time_s"] == H
            && day["steps"].as_u64() == Some((H / site.step) as u64)
            && day["step_s"] == site.step
            && day["python_runtime_dependency"] == "none"
            && day["threads"] == 1
            && day["wall_s"]
                .as_f64()
                .is_some_and(|x| x > 0. && x <= qim_plan::WALL_S as f64)
            && day["peak_rss_bytes"]
                .as_u64()
                .is_some_and(|x| x > 0 && x <= qim_plan::BYTES)
            && day["vehicles"]["modes"] == json!(["car", "freight", "bus"])
            && day["executable_sha256"]
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())),
        &format!("incorrect {name} input, solver, clock or policy"),
    )?;
    let n = day["integerization"]["car_vehicles_integer"]
        .as_u64()
        .ok_or("car count")? as usize;
    require(n == 28613, "unexpected original outward car cohort")?;
    // The native integerizer creates all outward cars in calendar order,
    // before any dynamic returns, transit or freight dispatch. Returns are
    // endogenous and must never be matched by their creation IDs.
    let mut lines = BufReader::new(File::open(&csv).map_err(|e| e.to_string())?).lines();
    require(
        lines
            .next()
            .transpose()
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some(HEADER),
        "trip header",
    )?;
    let mut trips = Vec::with_capacity(n);
    let mut count = 0;
    let mut switched = 0;
    let mut created = [0u64; 3];
    for (i, line) in lines.enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        if i < n {
            trips.push(parse_trip(&line, i, dynamic)?);
        }
        let p: Vec<_> = line.split(',').collect();
        require(
            p.len() == 18 && p[0].parse::<usize>() == Ok(i),
            "trip sequence",
        )?;
        let m = p[1].parse::<usize>().map_err(|_| "trip mode")?;
        require(m < created.len(), "unknown trip mode")?;
        created[m] += 1;
        let changed = p[7] != "0" || p[8] != "0";
        require(
            matches!(p[7], "0" | "1")
                && matches!(p[8], "0" | "1" | "2")
                && (!changed || (dynamic && m == 0)),
            "invalid route switch metadata",
        )?;
        switched += usize::from(changed);
        count += 1;
    }
    require(
        n == trips.len()
            && day["vehicles"]["trips_created"].as_u64() == Some(count as u64)
            && day["route_choice"]["trips_switched"].as_u64() == Some(switched as u64),
        "truncated or inconsistent table",
    )?;
    for (i, &total) in created.iter().enumerate() {
        let offered = day["vehicles"]["offered"][i]
            .as_u64()
            .ok_or("mode offers")?;
        let completed = day["vehicles"]["completed"][i]
            .as_u64()
            .ok_or("mode completions")?;
        require(completed <= offered && offered <= total, "mode ledger")?;
    }
    require(
        day["route_choice"]["car_trips"].as_u64() == Some(created[0]),
        "mode count mismatch",
    )?;
    check_complete(
        &trips,
        &day["car_travel_time_s"]["outward_release_to_completion"],
    )?;
    require(
        before == hashes()?,
        "closure evidence changed during comparison",
    )?;
    if let Some(seal) = launch.get("observed_file_sha256") {
        require(
            seal["METROFLOW_QIM_TRIP_TABLE"] == before[1]
                && seal["METROFLOW_QIM_PHYSICS"] == before[3],
            "observer hashes",
        )?;
    }
    let tail = day["hourly"]
        .as_array()
        .ok_or("hourly output")?
        .iter()
        .rev()
        .take_while(|row| {
            ["admissions", "transfers", "sinks"]
                .iter()
                .all(|k| row[*k].as_f64() == Some(0.))
        })
        .count();
    let binding = json!({"outward_completed_only":day["car_travel_time_s"]["outward_release_to_completion"],"consecutive_zero_flow_hours_at_end":tail,"on_road":day["vehicles"]["on_road"],"pending":day["vehicles"]["pending_entry"],"transit_completed":day["multimodal"]["by_mode"]["transit"]["completed"],"execution_sha256":before[2],"receipt_sha256":before[0],"csv_sha256":before[1],"physics_sha256":before[3],
        "fifo_violations":observation["fifo_violations"],"fifo_checks":observation["fifo_checks"],"conservation_errors":observation["conservation_violations"],"negative_occupancy":observation["negative_occupancy_cells"],"area":observation["signed_area"],"created_by_mode":created,"process_wall_s":launch["wall_s"],"process_peak_rss_kib":launch["rusage_user_system_maxrss_kib"][2],
        "run_spec":day["run_spec"],"route_choice":day["route_choice"]});
    Ok((day, trips, binding))
}

fn pair(dir: &Path, source: Option<&Path>, reference: Option<&Path>) -> Result<Value> {
    let connected = source.is_some();
    let inputs = read_json(&dir.join("inputs.json"))?;
    let site = if connected {
        require(
            ((inputs["bridge_manifest"]
                == "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e"
                && inputs["mm"]
                    == "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff")
                || (inputs["bridge_manifest"]
                    == "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf"
                    && inputs["mm"]
                        == "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01"))
                && read_json(&dir.join("failures.json"))? == json!([]),
            "connected design mismatch",
        )?;
        Site::connected(dir, &inputs, source.ok_or("source")?)?
    } else {
        Site::bridge()
    };
    require(
        reference.is_some() == (site.variant != "standard"),
        "variant requires original static arm",
    )?;
    let (s, a, sa) = arm(&site, reference.unwrap_or(dir), false)?;
    require(
        inputs["bins"]["metroflow-qim-run"] == s["executable_sha256"]
            && inputs["bridge_manifest"] == site.manifest
            && (connected
                || inputs["mm"]
                    == "bf892a12fcfebd00c3e7df30314eb1ce87235b21ebdbcae909d4550d54f0b90f"),
        "unexpected experiment inputs",
    )?;
    let (d, b, db) = arm(&site, dir, true)?;
    for k in [
        "executable_sha256",
        "integerization",
        "calendar_totals_fluid",
        "original_identity",
    ] {
        require(
            !s[k].is_null() && s[k] == d[k],
            &format!("arm input mismatch {k}"),
        )?;
    }
    require(a.len() == b.len(), "arm lengths")?;
    let mut all = Group::default();
    let mut bridge = Group::default();
    let mut peak = Group::default();
    let mut other = Group::default();
    for (x, y) in a.iter().zip(&b) {
        all.observe(x, y)?;
        if x.orig != 0 {
            bridge.observe(x, y)?;
            if (25200.0..36000.0).contains(&x.release) {
                peak.observe(x, y)?;
            }
        } else {
            other.observe(x, y)?;
        }
    }
    require(peak.n > 0, "no exposed cars in window")?;
    Ok(json!({
       "schema":"metroflow_q08_closure_pair_v1",
       "manifest_sha256":site.manifest,"mm_identity":site.mm,"executable_sha256":s["executable_sha256"],
       "policy_variant":site.variant,"site":site.name,"connected_control":connected,"watch_cells":site.cells,"closure_half_open_s":[25200,36000],
       "step_s":site.step,"horizon_s":H,
       "population":"All outward cars. Scheduled return releases depend on outward outcomes and are excluded. Original site cohort defined before rerouting.",
       "cost":"min(door completion, horizon) - release in seconds. Missing completion is censored at horizon.",
       "reference":"For each matched car, subtract the smaller of two realized costs. The paired contrast equals the mean cost contrast. Not an optimal path or unilateral best response in a fixed traffic field.",
       "fifo_note":"route_choice.fifo_snapshot_violations measures decreasing predicted arrival across separate cost refreshes, independent of physical link discharge order.",
       "arms":{"static":sa,"dynamic":db},
       "all":all.report(),"original_site":bridge.report(),"other_original_routes":other.report(),
       "original_site_released_during_closure":peak.report(),
       "comparison_hash_scope":if connected {"Post-run hashes verified before and after analysis."} else {"Measured immediately before and after analysis. No launch-time seal of the CSV or physics sidecar is asserted."},
       "pair_regret_reduced_by_scope":{"all_outward":all.loss_b<all.loss_a,"original_site":bridge.loss_b<bridge.loss_a,"original_site_released_during_closure":peak.loss_b<peak.loss_a},
       "dynamic_vs_static_closure_regret_proxy_scope":"all_outward",
       "dynamic_vs_static_closure_regret_proxy_reduced":all.loss_b<all.loss_a
    }))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    let connected = (4..=5).contains(&args.len()) && args[2] == "--connected";
    require(
        args.len() == 2 || connected,
        "usage: metroflow-closure-pair RUN_DIR [--connected ORIGINAL_DIR [STATIC_RUN_DIR]]",
    )?;
    let result = pair(
        Path::new(&args[1]),
        args.get(3).map(Path::new),
        args.get(4).map(Path::new),
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    fn trip(id: usize, complete: &str) -> Trip {
        parse_trip(
            &format!("{id},0,99,5,5,3,71,0,0,25201,25208,25209,{complete},2,2,1.250,1.250,25208"),
            id,
            false,
        )
        .unwrap()
    }

    #[test]
    fn launch_binds_bridge_watch_cells() {
        let mut ep = json!({"sha256":"exec","exit_code":0,"bin":"metroflow-qim-run","threads":1,
            "launch_error":null,"access_out":null,"choice_observers":false,"address_space_bytes":qim_plan::BYTES,
            "wall_s":2.0,"rusage_user_system_maxrss_kib":[1.,0.,1000.],
            "args":["--threads=1","fabric_compact_river_s11/closure0.manifest.sparse.json","86400","static.json","28800,43200,64800,86400",format!("{};mm=fabric_compact_river_s11/closure0.mm.json",qim_plan::CANDIDATE_SPEC)],"observation_env":[
            ["METROFLOW_QIM_TRIP_TABLE","static.csv"],["METROFLOW_QIM_TRIP_CELLS","2,3"],
            ["METROFLOW_QIM_PHYSICS","static.physics.json"]]});
        assert!(verify_launch(&Site::bridge(), &ep, "static", &json!("exec")).is_ok());
        for index in 0..6 {
            let mut bad = ep.clone();
            bad["args"][index] = json!("wrong");
            assert!(verify_launch(&Site::bridge(), &bad, "static", &json!("exec")).is_err());
        }
        for key in [
            "wall_s",
            "address_space_bytes",
            "launch_error",
            "rusage_user_system_maxrss_kib",
        ] {
            let mut bad = ep.clone();
            bad[key] = json!(0);
            assert!(verify_launch(&Site::bridge(), &bad, "static", &json!("exec")).is_err());
        }
        ep["observation_env"][1][1] = json!("0,1");
        assert!(verify_launch(&Site::bridge(), &ep, "static", &json!("exec")).is_err());
        assert!(verify_launch(&Site::bridge(), &ep, "dynamic", &json!("exec")).is_err());
    }

    #[test]
    fn incomplete_and_post_horizon_costs_are_capped() {
        assert_eq!(trip(0, "NaN").cost(), H - 25201.);
        assert_eq!(trip(0, "87543").cost(), H - 25201.);
        assert_eq!(trip(0, "25210").cost(), 9.);
    }

    #[test]
    fn paired_loss_is_asymmetric_and_never_drops_unfinished() {
        let mut g = Group::default();
        g.observe(&trip(0, "25210"), &trip(0, "25213")).unwrap();
        g.observe(&trip(1, "NaN"), &trip(1, "86395")).unwrap();
        let r = g.report();
        assert_eq!(r["n"], 2);
        assert_eq!(r["dynamic_minus_static_s"], -1.);
        assert_eq!(r["pair_regret_s"]["static"], 2.5);
        assert_eq!(r["pair_regret_s"]["dynamic"], 1.5);
        assert_eq!(r["static_censored"], 1);
        assert_eq!(r["dynamic_censored"], 0);
        assert_eq!(Group::default().report(), Value::Null);
    }

    #[test]
    fn rejects_wrong_od_changed_release_and_missing_ids() {
        let a = trip(0, "25210");
        let mut b = trip(0, "25213");
        b.first += 1;
        assert!(Group::default().observe(&a, &b).is_err());
        b.first -= 1;
        b.release += 0.5;
        assert!(Group::default().observe(&a, &b).is_err());
        assert!(Group::default().observe(&a, &trip(1, "25210")).is_err());
    }

    #[test]
    fn rejects_illegal_static_switch_bad_time_and_wrong_ledger() {
        for line in [
            "0,0,99,5,6,3,71,0,0,25201,25208,25209,25213,2,2,1.250,1.250,25208",
            "0,0,99,5,5,3,71,0,0,25201,25208,25209,25201,2,2,1.250,1.250,25208",
            "0,0,99,5,5,3,71,0,0,25201,25208,25209,inf,2,2,1.250,1.250,25208",
            "0,1,99,5,5,3,71,0,0,25201,25208,25209,25213,2,2,1.250,1.250,25208",
        ] {
            assert!(parse_trip(line, 0, false).is_err());
        }
    }
}
