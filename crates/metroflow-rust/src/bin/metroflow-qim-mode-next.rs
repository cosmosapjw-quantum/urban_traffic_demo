//! Prepare one next-day, citywide mode-choice intervention on the same city and service.
//! Usage: MANIFEST MM ACCESS DAY TEMPERATURE_S NEW_DIRECTORY. Run next-day physics with the normal native CLI.
#[path = "qim_destination_choice/mod.rs"]
mod destination;
#[path = "qim_joint_choice/mod.rs"]
mod joint_choice;
#[path = "qim_time_choice/mod.rs"]
mod time_choice;
use _metroflow_rust::{qim_access_audit::count, qim_mm_prepare::verify_identity};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const H: f64 = 86_400.;
const MODES: [&str; 3] = ["car", "bus", "noncar"];
const ID: &str = "qim_lagged_city_mode_logit_v1";
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn read(p: &str) -> Result<(Value, String)> {
    let b = fs::read(p)?;
    Ok((serde_json::from_slice(&b)?, sha(&b)))
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    Ok(v[k]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {k}"))?)
}
fn n(v: &Value) -> Result<u64> {
    Ok(count(v.as_number().ok_or("missing count")?)?)
}
fn seal(v: &mut Value, k: &str) -> Result<String> {
    v[k] = json!("");
    let h = sha(&serde_json::to_vec(v)?);
    v[k] = json!(h);
    Ok(h)
}
#[derive(Copy, Clone, Default)]
struct Trips {
    requested: u64,
    completed: u64,
    cost_sum_s: f64,
}
impl Trips {
    fn read(a: &Value, day: &Value, mode: &str) -> Result<Self> {
        let rows = a["full"]["requests_by_release_hour"][mode]
            .as_array()
            .ok_or("missing hourly totals")?;
        if rows.len() != 24 {
            return Err("expected 24 hours".into());
        }
        let requested = rows.iter().try_fold(0u64, |x, r| -> Result<u64> {
            Ok(x.checked_add(n(r)?).ok_or("count overflow")?)
        })?;
        let stats = &a["realized"]["outward_by_mode"][mode];
        let daily = &day["multimodal_realized"]["outward_by_mode"][mode];
        let completed = n(&stats["persons"])?;
        let access_mean = stats
            .get("mean_door_to_door_s")
            .ok_or("missing access cost field")?;
        let daily_mean = daily
            .get("mean_door_to_door_s")
            .ok_or("missing day cost field")?;
        let same_cost = if completed == 0 {
            access_mean.is_null() && daily_mean.is_null()
        } else {
            access_mean
                .as_f64()
                .zip(daily_mean.as_f64())
                .is_some_and(|(x, y)| x == y)
        };
        if completed != n(&daily["persons"])? || !same_cost {
            return Err(format!(
                "realized outward {mode} costs or completions differ from day receipt"
            )
            .into());
        }
        // This declaration creates exactly one return row for every outward passenger
        // cohort. The multimodal day ledger counts both; car/internal integerization
        // already reports outward people only. Check the denominators used for cost.
        let request_match = match mode {
            "car" => requested == n(&day["integerization"]["car_persons_integer"])?,
            "intrazonal" => requested == n(&day["integerization"]["internal_persons_integer"])?,
            _ => {
                requested.checked_mul(2)
                    == Some(n(&day["multimodal"]["by_mode"][mode]["requested"])?)
            }
        };
        if !request_match {
            return Err(format!("requested outward {mode} people differ from day receipt").into());
        }
        let mean = access_mean.as_f64().unwrap_or(0.);
        if completed > requested || !(0.0..=H).contains(&mean) {
            return Err("invalid modal count/cost".into());
        }
        Ok(Self {
            requested,
            completed,
            cost_sum_s: mean * completed as f64,
        })
    }
    fn pool(self, b: Self) -> Result<Self> {
        Ok(Self {
            requested: self
                .requested
                .checked_add(b.requested)
                .ok_or("requested overflow")?,
            completed: self
                .completed
                .checked_add(b.completed)
                .ok_or("completed overflow")?,
            cost_sum_s: self.cost_sum_s + b.cost_sum_s,
        })
    }
    fn cost(self) -> Option<f64> {
        (self.requested > 0).then(|| {
            (self.cost_sum_s + (self.requested - self.completed) as f64 * H) / self.requested as f64
        })
    }
}
// Preserve unmeasured, physically available alternatives. Only half the measured
// mass adapts on each day. Even extreme costs cannot zero an eligible prior.
fn update(
    prior: [f64; 3],
    available: [bool; 3],
    costs: [Option<f64>; 3],
    theta: f64,
) -> Result<[f64; 3]> {
    if !(theta > 0. && theta.is_finite())
        || prior.iter().any(|q| !q.is_finite() || *q < 0.)
        || (prior.iter().sum::<f64>() - 1.).abs() > 1e-12
        || costs.iter().flatten().any(|x| !(0.0..=H).contains(x))
    {
        return Err("invalid temperature, shares or costs".into());
    }
    let mut p = prior;
    for j in 0..3 {
        if !available[j] {
            p[j] = 0.;
        }
    }
    let available_mass = p.iter().sum::<f64>();
    if available_mass <= 0. {
        return Err("no available positive-prior mode".into());
    }
    for x in &mut p {
        *x /= available_mass;
    }
    let eligible = |j: usize| p[j] > 0. && costs[j].is_some();
    let measured: Vec<usize> = (0..3).filter(|&j| eligible(j)).collect();
    if measured.is_empty() {
        return Ok(p);
    }
    let min = measured
        .iter()
        .map(|&j| costs[j].unwrap())
        .fold(f64::INFINITY, f64::min);
    let mut w = [0.; 3];
    let mut mass = 0.;
    let mut z = 0.;
    for &j in &measured {
        mass += p[j];
        w[j] = p[j] * (-(costs[j].unwrap() - min) / theta).exp();
        z += w[j];
    }
    for j in measured {
        p[j] = 0.5 * p[j] + 0.5 * mass * (w[j] / z);
        if p[j] <= 0. {
            return Err("positive mode share underflows binary64".into());
        }
    }
    if (p.iter().sum::<f64>() - 1.).abs() > 1e-12 {
        return Err("mode mass residual".into());
    }
    Ok(p)
}
fn choices(cal: &Value) -> Result<([f64; 3], Vec<(usize, Value)>)> {
    let labels = cal["labels"].as_array().ok_or("calendar labels")?;
    let rows = cal["modes"].as_array().ok_or("calendar modes")?;
    let mut shares = [0.; 3];
    let mut result = Vec::new();
    for row in rows {
        let fields = row.as_array().ok_or("mode tuple")?;
        if fields.len() != 5 {
            return Err("invalid mode tuple".into());
        }
        let i = usize::try_from(row[0].as_u64().ok_or("mode label")?)?;
        let s = labels
            .get(i)
            .and_then(Value::as_str)
            .ok_or("missing mode label")?;
        let name: String = serde_json::from_str(s)?;
        let j = MODES
            .iter()
            .position(|&x| x == name)
            .ok_or("unrecognized calendar mode")?;
        let q = row[2].as_f64().ok_or("missing mode share")?;
        if shares[j] != 0. || !(q > 0. && q <= 1.) {
            return Err("duplicate or invalid mode share".into());
        }
        shares[j] = q;
        result.push((j, row.clone()));
    }
    Ok((shares, result))
}
fn revise_mode(
    cal: &mut Value,
    mm: &Value,
    groups: [Trips; 3],
    internal: Trips,
    theta: f64,
    strict: bool,
) -> Result<Value> {
    let (prior, rows) = choices(cal)?;
    if (0..3).any(|j| prior[j] == 0. && groups[j].requested != 0) {
        return Err("outward requests attributed to an absent calendar mode".into());
    }
    let costs = groups.map(Trips::cost);
    let available = [
        true,
        mm["service"]["runs"]
            .as_u64()
            .ok_or("missing service runs")?
            > 0,
        true,
    ];
    if strict && (0..3).any(|j| prior[j] > 0. && !available[j]) {
        return Err("joint update has unavailable positive declared mode".into());
    }
    let shares = update(prior, available, costs, theta)?;
    let mut revised = Vec::new();
    for (j, mut row) in rows {
        if shares[j] > 0. {
            row[2] = json!(shares[j]);
            revised.push(row);
        }
    }
    cal["modes"] = Value::Array(revised);
    Ok(
        json!({"model":ID,"theta_s":theta,"failure_cost_s":H,"relaxation":0.5,
        "mode_order":MODES,"previous_shares":prior,"next_shares":shares,"physically_available":available,
        "observed_cost_s":costs,"outward_requested":groups.map(|g|g.requested),
        "outward_completed":groups.map(|g|g.completed),"intrazonal_excluded":internal.requested}),
    )
}
fn annotate(policy: &mut Value, schedule: &str, mm: &str, access: &str) {
    policy["prior_schedule_identity"] = json!(schedule);
    policy["prior_mm_identity"] = json!(mm);
    policy["prior_access_sha256"] = json!(access);
}
fn run(args: &[String]) -> Result<()> {
    if let [cmd, old, new] = args {
        if cmd == "compare" {
            let (mut a, _) = read(old)?;
            let (mut b, _) = read(new)?;
            for m in [&mut a, &mut b] {
                let sid = text(&m["calendar"], "schedule_identity")?.to_owned();
                let st = text(&m["static"], "identity")?.to_owned();
                if seal(&mut m["calendar"], "schedule_identity")? != sid
                    || seal(&mut m["static"], "identity")? != st
                    || m["static"]["schedule_identity"] != sid
                    || m["static"]["city_identity"] != m["calendar"]["city_identity"]
                {
                    return Err("comparison input identity mismatch".into());
                }
            }
            println!("{}", joint_choice::compare(&a, &b)?);
            return Ok(());
        }
    }
    if let [cmd, root] = args {
        if cmd == "audit-mode" {
            return time_choice::mode_audit::run(Path::new(root));
        }
    }
    let (kind, args) = match args.first().map(String::as_str) {
        Some("time") => ("time", &args[1..]),
        Some("destination") => ("destination", &args[1..]),
        Some("joint") => ("joint", &args[1..]),
        _ => ("mode", args),
    };
    let time_choice = kind == "time";
    let [input, sidecar, access, report, temp, out] = args else {
        return Err(
            "usage: metroflow-qim-mode-next [time|destination|joint] MANIFEST MM ACCESS DAY TEMPERATURE_S NEW_DIRECTORY"
                .into(),
        );
    };
    let theta: f64 = temp.parse()?;
    let (mut m, mhash) = read(input)?;
    let (mut mm, _) = read(sidecar)?;
    let (a, ahash) = read(access)?;
    let (d, dhash) = read(report)?;
    let old_schedule = text(&m["calendar"], "schedule_identity")?.to_owned();
    let old_static = text(&m["static"], "identity")?.to_owned();
    let mm_id = verify_identity(&mm).map_err(|e| e.to_string())?;
    let binding = &a["binding"];
    let city = text(&m["calendar"], "city_identity")?.to_owned();
    let spec = text(binding, "run_spec")?;
    if m["schema"] != "metroflow_native_declaration_v1"
        || mm["city_identity"] != city
        || m["static"]["city_identity"] != city
        || binding["city_identity"] != city
        || binding["manifest_static_identity"] != old_static
        || mm["manifest_static_identity"] != old_static
        || m["static"]["schedule_identity"] != old_schedule
        || seal(&mut m["calendar"], "schedule_identity")? != old_schedule
        || seal(&mut m["static"], "identity")? != old_static
        || a["full"]["schema"] != "qim_access_full_v1"
        || [
            a["full"]["end_s"].as_f64(),
            binding["end_s"].as_f64(),
            d["time_s"].as_f64(),
        ] != [Some(H); 3]
        || d["manifest_sha256"] != mhash
        || d["multimodal"]["input_identity"] != mm_id
        || d["run_spec"] != spec
        || text(&d, "model_identity")? != text(binding, "model_identity")?
        || !spec
            .split(';')
            .filter_map(|x| x.strip_prefix("mm="))
            .eq(std::iter::once(mm_id.as_str()))
    {
        return Err("previous state, complete day, access or mode-service binding mismatch".into());
    }
    let car = Trips::read(&a, &d, "car")?;
    let transit = Trips::read(&a, &d, "transit")?;
    let active = Trips::read(&a, &d, "walk")?.pool(Trips::read(&a, &d, "bike")?)?;
    let internal = Trips::read(&a, &d, "intrazonal")?;
    let all = car.pool(transit)?.pool(active)?.pool(internal)?;
    let totals = &a["full"]["totals"];
    if all.requested != n(&totals["requested"])?
        || all.completed != n(&totals["completed"])?
        || n(&totals["unsupported"])? != 0
    {
        return Err(
            "modal ledger does not reconstruct complete outward requests and completions".into(),
        );
    }
    let mut policy = if kind == "joint" {
        let hours = &a["full"]["choice_by_purpose_hour"];
        let od = &a["full"]["choice_by_purpose_od"];
        if hours.is_null()
            || hours != &d["qim_choice_by_purpose_hour"]
            || od.is_null()
            || od != &d["qim_choice_by_purpose_od"]
        {
            return Err("joint observers missing or inconsistent with day receipt".into());
        }
        joint_choice::validate_fates(totals)?;
        let cross = joint_choice::validate_purposes(hours, od)?;
        let before = m.clone();
        let mut dest = destination::revise(
            &mut m["calendar"],
            od,
            &a["full"]["od"],
            theta,
            all.requested,
            all.completed,
            all.cost_sum_s,
        )?;
        let mut timing = time_choice::revise(
            &mut m["calendar"],
            hours,
            &a["full"]["requests_by_release_hour"],
            theta,
            all.requested,
            all.completed,
            all.cost_sum_s,
        )?;
        let mut mode = revise_mode(
            &mut m["calendar"],
            &mm,
            [car, transit, active],
            internal,
            theta,
            true,
        )?;
        for p in [&mut dest, &mut timing, &mut mode] {
            annotate(p, &old_schedule, &mm_id, &ahash);
        }
        let certificate = joint_choice::compare(&before, &m)?;
        json!({"model":"qim_common_day_factorized_choice_v1","theta_s":theta,"relaxation":0.5,"failure_cost_s":H,
            "destination":dest,"time":timing,"mode":mode,"cross_purpose":cross,"certificate":certificate})
    } else if kind == "destination" {
        let ledger = &a["full"]["choice_by_purpose_od"];
        if ledger.is_null() || ledger != &d["qim_choice_by_purpose_od"] {
            return Err("destination observer missing or inconsistent with day receipt".into());
        }
        let mut result = destination::revise(
            &mut m["calendar"],
            ledger,
            &a["full"]["od"],
            theta,
            all.requested,
            all.completed,
            all.cost_sum_s,
        )?;
        result["prior_schedule_identity"] = json!(old_schedule);
        result["prior_mm_identity"] = json!(mm_id);
        result["prior_access_sha256"] = json!(ahash);
        result
    } else if time_choice {
        let ledger = &a["full"]["choice_by_purpose_hour"];
        if ledger.is_null() || ledger != &d["qim_choice_by_purpose_hour"] {
            return Err("time observer is missing or does not match day receipt".into());
        }
        let mut result = time_choice::revise(
            &mut m["calendar"],
            ledger,
            &a["full"]["requests_by_release_hour"],
            theta,
            all.requested,
            all.completed,
            all.cost_sum_s,
        )?;
        result["prior_schedule_identity"] = json!(old_schedule);
        result["prior_mm_identity"] = json!(mm_id);
        result["prior_access_sha256"] = json!(ahash);
        result
    } else {
        revise_mode(
            &mut m["calendar"],
            &mm,
            [car, transit, active],
            internal,
            theta,
            false,
        )?
    };
    annotate(&mut policy, &old_schedule, &mm_id, &ahash);
    if kind == "joint" {
        mm["mode_choice"] = policy["mode"].clone();
        mm["time_choice"] = policy["time"].clone();
        mm["destination_choice"] = policy["destination"].clone();
    }
    let schedule = seal(&mut m["calendar"], "schedule_identity")?;
    m["static"]["schedule_identity"] = json!(schedule);
    let static_id = seal(&mut m["static"], "identity")?;
    mm["manifest_static_identity"] = json!(static_id);
    mm[match kind {
        "time" => "time_choice",
        "destination" => "destination_choice",
        "joint" => "joint_choice",
        _ => "mode_choice",
    }] = policy.clone();
    let new_mm = seal(&mut mm, "identity")?;
    verify_identity(&mm).map_err(|e| e.to_string())?;
    let output = Path::new(out);
    let records = [
        ("manifest.json", m),
        ("mm.json", mm),
        (
            "update.json",
            json!({"policy":policy,
        "prior_manifest_sha256":mhash,"prior_day_sha256":dhash,"next_schedule_identity":schedule,
        "next_static_identity":static_id,"next_mm_identity":new_mm}),
        ),
    ];
    fs::create_dir(output)?;
    for (k, v) in records {
        if let Err(e) = serde_json::to_vec(&v)
            .map_err(std::io::Error::other)
            .and_then(|b| fs::write(output.join(k), b))
        {
            for name in ["manifest.json", "mm.json", "update.json"] {
                let _ = fs::remove_file(output.join(name));
            }
            let _ = fs::remove_dir(output);
            return Err(e.into());
        }
    }
    println!("{}", policy);
    Ok(())
}
fn main() -> Result<()> {
    run(&std::env::args().skip(1).collect::<Vec<_>>())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bound_receipt_rejects_cost_and_denominator_substitution() {
        let stats = json!({"persons":1,"mean_door_to_door_s":500.});
        let mut hour = [0u64; 24];
        hour[8] = 2;
        let good = json!({"full":{"requests_by_release_hour":{"transit":hour}},
            "realized":{"outward_by_mode":{"transit":stats}}});
        let day = json!({"multimodal_realized":{"outward_by_mode":{"transit":stats}},
            "multimodal":{"by_mode":{"transit":{"requested":4}}}});
        assert_eq!(Trips::read(&good, &day, "transit").unwrap().requested, 2);
        let mut a = good.clone();
        a["realized"]["outward_by_mode"]["transit"]["mean_door_to_door_s"] = json!(501.);
        assert!(Trips::read(&a, &day, "transit").is_err());
        let mut a = good;
        a["full"]["requests_by_release_hour"]["transit"][8] = json!(3);
        assert!(Trips::read(&a, &day, "transit").is_err());
    }
    #[test]
    fn equal_costs_and_unknown_shares() {
        let q = [0.6, 0.25, 0.15];
        assert_eq!(
            update(q, [true; 3], [Some(5.), None, Some(5.)], 1000.).unwrap(),
            q
        );
        let out = update(q, [true; 3], [Some(0.), None, Some(H)], 1.).unwrap();
        assert_eq!(out[1], q[1]);
        assert!(out[0] > q[0] && out[2] >= q[2] / 2.);
        assert!((out.iter().sum::<f64>() - 1.).abs() < 1e-15);
    }
    #[test]
    fn mask_reliability_and_extreme_temperature() {
        let q = [0.5, 0.25, 0.25];
        let p = update(
            q,
            [true, false, true],
            [Some(1.), Some(0.), Some(H)],
            f64::MIN_POSITIVE,
        )
        .unwrap();
        assert_eq!(p[1], 0.);
        assert!(p[2] > 0. && (p.iter().sum::<f64>() - 1.).abs() < 1e-15);
        assert_eq!(
            Trips {
                requested: 2,
                completed: 0,
                cost_sum_s: 0.
            }
            .cost(),
            Some(H)
        );
        assert_eq!(Trips::default().cost(), None);
        assert!(update(q, [false; 3], [None; 3], 10.).is_err());
        assert!(update(q, [true; 3], [Some(-1.); 3], 10.).is_err());
    }
}
