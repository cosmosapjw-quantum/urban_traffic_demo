//! Physical timestep selection for the unit-footprint kinematic-wave experiment.
//! The user requests an upper bound; the output always names the actual step.
use super::*;
use crate::{
    qim_acceptance::{refinement, reseal, verify_seal},
    read_json,
};
use serde_json::Value;
fn numeric(x: &Value) -> Result<f64> {
    x.as_f64()
        .filter(|v| v.is_finite() && *v >= 0.)
        .ok_or("invalid geometry or class speed".into())
}
pub fn select(s: &Value, cap: f64) -> Result<Value> {
    require(cap.is_finite() && cap > 0., "invalid requested step")?;
    let groups = s["groups"].as_array().ok_or("missing road groups")?;
    let classes = s["classes"].as_array().ok_or("missing classes")?;
    require(
        !groups.is_empty() && !classes.is_empty(),
        "empty roads or classes",
    )?;
    let mut length = f64::INFINITY;
    let mut speed = 5f64;
    for g in groups {
        length = length.min(numeric(&g[0])?);
    }
    for c in classes {
        speed = speed.max(numeric(&c[0])?).max(numeric(&c[11])?);
    }
    require(length > 0., "nonpositive length")?;
    let mut dt = cap;
    let mut n = 0u32;
    while dt * speed >= length {
        require(n < 30, "extreme scale disparity")?;
        n += 1;
        dt *= 0.5;
    }
    require(dt > 0. && (length / speed).is_finite(), "invalid scale")?;
    Ok(
        json!({"min_length_m":length,"upper_speed_m_s":speed,"wave_speed_m_s":5.,"strict_upper_bound_s":length/speed,"requested_cap_s":cap,"halvings":n,"physical_step_s":dt,"travel_fraction_bound":speed*dt/length}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(l: f64, v: f64) -> Value {
        json!({"groups":[[l],[500.]],"classes":[[10,1,2,3,4,5,6,7,8,9,10,v]]})
    }
    #[test]
    fn strict_bound() {
        assert_eq!(
            select(&sample(100., 0.), 10.).unwrap()["physical_step_s"],
            5.
        );
        assert_eq!(
            select(&sample(101., 0.), 10.).unwrap()["physical_step_s"],
            10.
        );
        assert_eq!(
            select(&sample(13.97, 0.), 10.).unwrap()["physical_step_s"],
            1.25
        );
    }
    #[test]
    fn source_speed_and_wave() {
        assert_eq!(
            select(&sample(13., 20.), 10.).unwrap()["physical_step_s"],
            0.625
        );
        let mut v = sample(25., 0.);
        v["classes"][0][0] = json!(3);
        assert_eq!(select(&v, 10.).unwrap()["physical_step_s"], 2.5);
    }
    #[test]
    fn reject_invalid() {
        assert!(select(&sample(0., 0.), 10.).is_err());
        assert!(select(&sample(2., 0.), f64::NAN).is_err());
        assert!(select(&json!({"groups":[[4]],"classes":[[]]}), 10.).is_err());
    }
}

fn day(h: &Harness, source: &Path, out: &Path, feeder: bool, fine: bool) -> Result<Value> {
    let src = source.join(FAB).join("5");
    let dir = out
        .join(if feeder { "feeder" } else { "baseline" })
        .join(if fine { "half" } else { "selected" });
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let m0 = src.join("prepared/manifest.json");
    let s0 = src.join("mm.json");
    let hashes = if feeder {
        (
            "b8cf0cb2740f7764cf2c8f16a60e2d0fc013c62334f62dec005c28fd1ee2d7bf",
            "1f9acab707d2e76112d54cf6fa63936dc89f5dd184e297a681e1d9c4163c72d4",
        )
    } else {
        (
            "51ecf2141ed3a7318b8173ba09274384dd293bebfd00234f399750e3696aa28c",
            "30d8a748d7dbb97d3ff3f03da0cbbe3024302bdd2d2a56d4710a495f2506a621",
        )
    };
    require(
        file_sha(&m0)? == hashes.0 && file_sha(&s0)? == hashes.1,
        "unregistered input",
    )?;
    let mut m = read_json(&m0)?;
    let mut s = read_json(&s0)?;
    verify_seal(&m["static"], "identity")?;
    verify_seal(&s, "identity")?;
    let policy = select(&m["static"], 10.)?;
    let dt = numeric(&policy["physical_step_s"])? / if fine { 2. } else { 1. };
    m["static"]["step_s"] = json!(dt);
    s["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    reseal(&mut s, "identity")?;
    let man = dir.join("manifest.json");
    let mm = dir.join("mm.json");
    write(&man, &m)?;
    write(&mm, &s)?;
    let spec = if feeder {
        "kinematic-wave;admit=offer;routing=dynamic;enroute=on"
    } else {
        p::CANDIDATE_SPEC
    };
    let dest = dir.join("day.json");
    let obs = dir.join("physics.json");
    let args = vec![
        "--threads=1".into(),
        path(&man)?,
        "86400".into(),
        path(&dest)?,
        "28800,43200,86400".into(),
        format!("{spec};mm={}", path(&mm)?),
    ];
    write(&dir.join("policy.json"), &policy)?;
    h.launch_recorded(
        "metroflow-qim-run",
        &args,
        &dir.join("day"),
        None,
        false,
        &[("METROFLOW_QIM_PHYSICS", path(&obs)?)],
    )?;
    let r = read_json(&dest)?;
    let b = read_json(&obs)?;
    require(
        r["manifest_sha256"] == file_sha(&man)?
            && r["multimodal"]["input_identity"] == s["identity"]
            && r["step_s"] == dt
            && r["time_s"] == 86400.
            && r["executable_sha256"] == h.hashes["metroflow-qim-run"]
            && r["route_choice"]["active"] == feeder,
        "incorrect native run",
    )?;
    let dig = &r["state_digests"];
    require(
        dig.as_array().is_some_and(|a| a.len() == 3)
            && !dig[2]["sha256"].is_null()
            && dig[2]["sha256"] == b["state_digests"][2]["sha256"],
        "physics state",
    )?;
    let reference = source.join(FAB).join(dt.to_string());
    let old = if reference.join("86400.json").exists() {
        Some(read_json(&reference.join("86400.json"))?)
    } else if reference.join("28800.json").exists() {
        Some(read_json(&reference.join("28800.json"))?)
    } else {
        None
    };
    let parity = if let Some(prev) = old {
        let hist = prev["state_digests"].as_array().ok_or("prior states")?;
        require(
            !hist.is_empty()
                && hist.iter().all(|d| {
                    dig.as_array()
                        .unwrap()
                        .iter()
                        .any(|a| a["time_s"] == d["time_s"] && a["sha256"] == d["sha256"])
                }),
            "prior digest mismatch",
        )?;
        hist.len()
    } else {
        0
    };
    let stats = read_json(&dir.join("day.execution.json"))?;
    let t = &r["multimodal"]["by_mode"]["transit"];
    eprintln!("feeder={feeder} dt={dt} wall={}s", stats["wall_s"]);
    let report = json!({"policy":policy,"step_s":dt,"half":fine,"baseline_digests_reproduced":parity,"wall_s":stats["wall_s"],"max_rss_kib":stats["rusage_user_system_maxrss_kib"][2],"transit":[t["requested"].clone(),t["completed"].clone(),t["stranded"].clone()],"travel":r["car_travel_time_s"],"manifest_sha256":r["manifest_sha256"],"receipt_sha256":file_sha(&dest)?,"physics_sha256":file_sha(&obs)?,"terminal":dig[2]["sha256"],"fifo_checks":b["fifo_checks"],"fifo_violations":b["fifo_violations"],"negative":b["negative_occupancy_cells"],"conservation_errors":b["conservation_violations"],"early_ready":b["ready_before_end"]["count"],"solver":r["executable_sha256"]});
    write(&dir.join("summary.json"), &report)?;
    Ok(report)
}

pub fn paired(bins: &Path, grid: &Path, feeder: &Path, out: &Path) -> Result<()> {
    let h = Harness::with_extra(
        std::env::current_dir().map_err(|e| e.to_string())?,
        bins.canonicalize().map_err(|e| e.to_string())?,
        &["metroflow-native-city"],
    )?;
    h.unchanged()?;
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let jobs = [
        (grid, false, false),
        (grid, false, true),
        (feeder, true, false),
        (feeder, true, true),
    ];
    let results = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?
        .install(|| {
            jobs.par_iter()
                .map(|&(src, f, half)| day(&h, src, &out, f, half))
                .collect::<Vec<_>>()
        });
    let records = results.into_iter().collect::<Result<Vec<_>>>()?;
    let mut pairs = vec![];
    for (i, (name, src)) in [("baseline", grid), ("feeder", feeder)]
        .into_iter()
        .enumerate()
    {
        let dir = out.join(name);
        let selected = read_json(&dir.join("selected/day.json"))?;
        let half = read_json(&dir.join("half/day.json"))?;
        let prior = read_json(&src.join(FAB).join("5/86400.json"))?;
        require(
            prior["manifest_sha256"] == file_sha(&src.join(FAB).join("5/prepared/manifest.json"))?
                && prior["step_s"] == 5.
                && prior["time_s"] == 86400.,
            "day denominator",
        )?;
        let denominator = crate::qim_grid::validate_observables(&prior, 24)? as f64;
        let check = refinement(&selected, &half, denominator, 24)?;
        let runs = &records[2 * i..2 * i + 2];
        let valid = runs.iter().all(|r| {
            r["fifo_violations"] == 0
                && r["conservation_errors"] == 0
                && r["negative"] == 0
                && r["early_ready"] == 0
        });
        pairs.push(json!({"network":name,"runs":runs,"refinement":check,"pass":valid&&check["passed"]==true}));
    }
    h.unchanged()?;
    let report = json!({"schema":"metroflow_geometry_bound_v1","pairs":pairs,"scope":"Fresh full-day numerical comparison. Step selection uses lengths and speeds only. This does not change the original four-step result."});
    write(&out.join("resolved.json"), &report)?;
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}
