//! Native audit of the actual prior/candidate day pair; no Python analysis runtime.
use super::{field, parse, seal, sha, verify_identity, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};
const CASES: [&str; 3] = [
    "valley_weekday_s7",
    "river_weekday_s17",
    "coastal_weekend_s41",
];
fn read(p: &Path) -> Result<(Value, String)> {
    let b = fs::read(p)?;
    Ok((serde_json::from_slice(&b)?, sha(&b)))
}
fn n(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or("invalid nonnegative number".into())
}
fn remove(v: &Value, keys: &[&str]) -> Result<Value> {
    let mut out = v.clone();
    let obj = out.as_object_mut().ok_or("expected JSON object")?;
    for key in keys {
        obj.remove(*key);
    }
    Ok(out)
}
fn fates(v: &Value) -> Result<()> {
    let t = &v["full"]["totals"];
    let count = |k: &str| -> Result<f64> {
        let x = n(&t[k])?;
        if x.fract() != 0. || x > 9_007_199_254_740_992. {
            return Err("invalid integral fate count".into());
        }
        Ok(x)
    };
    if count("requested")?
        != count("completed")?
            + count("unreachable")?
            + count("unfinished")?
            + count("unsupported")?
        || count("stranded")? > count("unfinished")?
        || count("unsupported")? != 0.
    {
        return Err("incomplete/unsupported fate ledger".into());
    }
    Ok(())
}
fn bind(
    m: &Value,
    mhash: &str,
    mm: &Value,
    day: &Value,
    acc: &Value,
    engine: &str,
    case: &str,
) -> Result<String> {
    let mut cal = m["calendar"].clone();
    let mut st = m["static"].clone();
    let schedule = field(&cal, "schedule_identity")?.to_owned();
    let static_id = field(&st, "identity")?.to_owned();
    let city = field(&cal, "city_identity")?.to_owned();
    let mm_id = verify_identity(mm).map_err(|e| e.to_string())?;
    let (spec, suffix) = field(day, "run_spec")?
        .rsplit_once(";mm=")
        .ok_or("missing run sidecar binding")?;
    if m["schema"] != "metroflow_native_declaration_v1"
        || st["city_identity"] != city
        || st["schedule_identity"] != schedule
        || seal(&mut cal, "schedule_identity")? != schedule
        || seal(&mut st, "identity")? != static_id
        || mm["manifest_static_identity"] != static_id
        || mm["city_identity"] != city
        || mm["case"] != case
        || day["manifest_sha256"] != mhash
        || day["executable_sha256"] != engine
        || day["multimodal"]["input_identity"] != mm_id
        || suffix != mm_id
        || acc["binding"]["city_identity"] != city
        || acc["binding"]["manifest_static_identity"] != static_id
        || acc["binding"]["run_spec"] != day["run_spec"]
        || acc["binding"]["model_identity"] != day["model_identity"]
        || n(&acc["binding"]["end_s"])? != 86400.
        || n(&acc["full"]["end_s"])? != 86400.
        || n(&day["time_s"])? != 86400.
        || n(&day["threads"])? != 1.
        || n(&day["step_s"])? != 5.
        || day["python_runtime_dependency"] != "none"
    {
        return Err(format!("receipt identity or runtime scope mismatch: {case}").into());
    }
    fates(acc)?;
    Ok(spec.to_owned())
}
fn work_choices(v: &Value) -> Result<Vec<super::Choice>> {
    let p = parse(&v["calendar"])?;
    let g = p.targets[p.work].0;
    Ok(p.choices.into_iter().filter(|r| r.1 != g).collect())
}
fn digest(day: &Value) -> Result<&str> {
    let last = day["state_digests"]
        .as_array()
        .and_then(|a| a.last())
        .ok_or("missing digest")?;
    field(last, "sha256")
}
fn pair(dir: &Path, engine: &str, case: &str) -> Result<Value> {
    let (m0, mh0) = read(&dir.join("input/manifest.json"))?;
    let (m1, mh1) = read(&dir.join("balanced/manifest.json"))?;
    let (mm0, _) = read(&dir.join("input/mm.json"))?;
    let (mm1, mmh1) = read(&dir.join("balanced/mm.json"))?;
    let (d0, dh0) = read(&dir.join("next-day.json"))?;
    let (d1, dh1) = read(&dir.join("candidate-day.json"))?;
    let (a0, ah0) = read(&dir.join("next-access.json"))?;
    let (a1, ah1) = read(&dir.join("candidate-access.json"))?;
    if bind(&m0, &mh0, &mm0, &d0, &a0, engine, case)?
        != bind(&m1, &mh1, &mm1, &d1, &a1, engine, case)?
        || remove(
            &m0["calendar"],
            &["schedule_identity", "destination_choice"],
        )? != remove(
            &m1["calendar"],
            &["schedule_identity", "destination_choice"],
        )?
        || remove(&m0["static"], &["identity", "schedule_identity"])?
            != remove(&m1["static"], &["identity", "schedule_identity"])?
        || remove(&mm0, &["identity", "manifest_static_identity"])?
            != remove(
                &mm1,
                &[
                    "identity",
                    "manifest_static_identity",
                    "work_capacity_choice",
                ],
            )?
        || work_choices(&m0)? != work_choices(&m1)?
        || d0["calendar_legs"] != d1["calendar_legs"]
        || a0["full"]["total_opportunities"] != a1["full"]["total_opportunities"]
    {
        return Err(format!("non-work declaration or physical scope changed: {case}").into());
    }
    for i in 0..3 {
        let x = n(&d0["calendar_totals_fluid"][i])?;
        let y = n(&d1["calendar_totals_fluid"][i])?;
        if (x - y).abs() > 1e-9f64.max(x.abs() * 1e-12) {
            return Err("fluid totals differ".into());
        }
    }
    let resources = fs::read_to_string(dir.join("candidate.resources"))?;
    let r: Vec<f64> = resources
        .split_whitespace()
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()?;
    if r.len() != 4
        || r.iter().any(|x| !x.is_finite() || *x < 0.)
        || r[0] > 7200.
        || r[3] * 1024. > 8589934592.
    {
        return Err("resource envelope failed".into());
    }
    Ok(json!({
      "time_s":d1["time_s"],"wall_s":r[0],"user_s":r[1],"system_s":r[2],"rss_kib":r[3],
      "fluid_before":d0["calendar_totals_fluid"],"fluid_after":d1["calendar_totals_fluid"],"legs":d1["calendar_legs"],
      "access_before":a0["full"]["totals"],"access_after":a1["full"]["totals"],
      "state_digest_before":digest(&d0)?,"state_digest_after":digest(&d1)?,
      "prior_day_sha256":dh0,"candidate_day_sha256":dh1,"prior_access_sha256":ah0,"candidate_access_sha256":ah1,
      "engine_sha256":engine,"prior_engine_sha256":d0["executable_sha256"],"candidate_engine_sha256":d1["executable_sha256"],
      "candidate_manifest_sha256":mh1,"candidate_mm_sha256":mmh1
    }))
}
pub(super) fn audit_root(root: &Path) -> Result<Value> {
    let engine = sha(&fs::read(root.join("bin/metroflow-qim-run"))?);
    let mut out = serde_json::Map::new();
    for case in CASES {
        out.insert(case.to_owned(), pair(&root.join(case), &engine, case)?);
    }
    Ok(Value::Object(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fate_ledger_rejects_nonintegral_and_unclosed() {
        let x = json!({"full":{"totals":{"requested":10,"completed":8,"unreachable":1,"unfinished":1,"stranded":1,"unsupported":0}}});
        assert!(fates(&x).is_ok());
        let mut bad = x.clone();
        bad["full"]["totals"]["completed"] = json!(8.5);
        assert!(fates(&bad).is_err());
        bad = x.clone();
        bad["full"]["totals"]["requested"] = json!(11);
        assert!(fates(&bad).is_err());
        bad = x;
        bad["full"]["totals"]["stranded"] = json!(2);
        assert!(fates(&bad).is_err());
    }
}
