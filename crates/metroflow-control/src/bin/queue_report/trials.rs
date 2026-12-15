//! Continuous runs from t=0. Only effective storage (m) changes on one link.
//! All controls and variants run at both time steps, two processes maximum.
use super::{check, n, real, rows};
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, refinement, reseal, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{fs, path::Path};
fn run(
    h: &Harness,
    old: &Path,
    root: &Path,
    grid: &str,
    change: Option<(usize, &str)>,
) -> Result<(Value, Value)> {
    let (stem, step) = if grid == "fine" {
        ("fine-standard", 0.625)
    } else {
        ("connected", 1.25)
    };
    let dir = root.join(grid);
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let src = old.join(stem);
    let base = src.join("static.json");
    let reference = read_json(&base)?;
    let inv = read_json(Path::new(
        "results/q08_release_candidate_20261209/s3/inventory.json",
    ))?;
    require(
        inv["executions"][format!("{stem}/static.execution.json")]["receipt_sha256"]
            == file_sha(&base)?,
        "wrong baseline",
    )?;
    let src_m = src.join("closure0.manifest.sparse.json");
    let src_s = src.join("closure0.mm.json");
    let mut m = read_json(&src_m)?;
    let mut side = read_json(&src_s)?;
    require(
        file_sha(&src_m)? == reference["manifest_sha256"]
            && side["identity"] == reference["multimodal"]["input_identity"]
            && side["manifest_static_identity"] == m["static"]["identity"]
            && m["static"]["step_s"] == step,
        "input mismatch",
    )?;
    let mut info = json!(null);
    let (man, mm) = if let Some((j, key)) = change {
        require(m["static"]["link_ids"][j] == key, "wrong target")?;
        let s = &mut m["static"]["groups"][j][4];
        let before = s.as_f64().ok_or("missing storage")?;
        *s = json!(before + 1.);
        info = json!({"cell":j,"link":key,"before_m":before,"after_m":s});
        side["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
        reseal(&mut side, "identity")?;
        let file = dir.join("manifest.json");
        let aux = dir.join("mm.json");
        write(&file, &m)?;
        write(&aux, &side)?;
        (file, aux)
    } else {
        (src_m, src_s)
    };
    let mm_digest = file_sha(&mm)?;
    let digest = file_sha(&man)?;
    let cert = dir.join("day.locks.json");
    let file = dir.join("day.json");
    let a = vec![
        "--threads=1".to_owned(),
        path(&man)?,
        "86400".to_owned(),
        path(&file)?,
        "28800,43200,64800,86400".to_owned(),
        format!("{};mm={}", qim_plan::CANDIDATE_SPEC, path(&mm)?),
    ];
    let wall = h.launch_recorded(
        "metroflow-qim-run",
        &a,
        &dir.join("day"),
        None,
        false,
        &[("METROFLOW_QIM_QUEUE_CERT", path(&cert)?)],
    )?;
    let day = read_json(&file)?;
    let l = read_json(&cert)?;
    let exec = read_json(&dir.join("day.execution.json"))?;
    let spec = reference["run_spec"].as_str().ok_or("spec")?.replace(
        reference["multimodal"]["input_identity"]
            .as_str()
            .ok_or("mm")?,
        side["identity"].as_str().ok_or("mm")?,
    );
    require(
        exec["observed_file_sha256"]["METROFLOW_QIM_QUEUE_CERT"] == file_sha(&cert)?
            && exec["sha256"] == day["executable_sha256"]
            && exec["exit_code"] == 0
            && day["run_spec"] == spec
            && day["step_s"] == step
            && day["time_s"] == 86400.
            && day["threads"] == 1
            && day["manifest_sha256"] == digest
            && file_sha(&man)? == digest
            && file_sha(&mm)? == mm_digest
            && day["integerization"] == reference["integerization"]
            && day["multimodal"]["input_identity"] == side["identity"]
            && l["binding"]["manifest_static_identity"] == m["static"]["identity"]
            && l["binding"]["run_spec"] == spec,
        "invalid trial receipt",
    )?;
    let states = rows(&day, "state_digests")?;
    require(
        states.len() == 4 && rows(&l, "digests")?.len() == 4,
        "trial checkpoints",
    )?;
    for (i, t) in [28800., 43200., 64800., 86400.].iter().enumerate() {
        require(
            real(&states[i], "time_s")? == *t
                && states[i]["sha256"] == l["digests"][i]
                && (change.is_some()
                    || states[i]["sha256"] == reference["state_digests"][i]["sha256"]),
            "historical control or observation mismatch",
        )?;
    }
    let v = &day["vehicles"];
    let stock = n(v, "on_road")?;
    let wait = n(v, "pending_entry")?;
    let done = rows(v, "completed")?.iter().try_fold(0u64, |s, a| {
        s.checked_add(a.as_u64().ok_or("count")?).ok_or("overflow")
    })?;
    require(
        stock.checked_add(wait).and_then(|a| a.checked_add(done)) == Some(n(v, "trips_created")?),
        "stock balance",
    )?;
    let missed = 28613u64
        .checked_sub(n(
            &day["car_travel_time_s"]["outward_release_to_completion"],
            "count",
        )?)
        .ok_or("outward excess")?;
    let mut result = check(&l, stock)?;
    for (i, c) in rows(&l, "cycles")?.iter().enumerate() {
        result["cycles"][i]["links"] = json!(rows(c, "edges")?
            .iter()
            .map(|e| m["static"]["link_ids"][e["from"].as_u64().unwrap() as usize].clone())
            .collect::<Vec<_>>());
    }
    result["intervention"] = info;
    result["step_s"] = json!(step);
    result["pending_entry"] = json!(wait);
    result["outward_unfinished"] = json!(missed);
    result["wall_s"] = json!(wall);
    result["state_hashes"] = l["digests"].clone();
    result["control_match"] = json!(change.is_none().then_some(true));
    result["manifest_sha256"] = json!(digest);
    result["mm_sha256"] = json!(mm_digest);
    result["locks_sha256"] = json!(file_sha(&cert)?);
    result["day_sha256"] = json!(file_sha(&file)?);
    result["binary_sha256"] = exec["sha256"].clone();
    write(&dir.join("summary.json"), &result)?;
    eprintln!(
        "{} {grid} wall={wall:.3} stock={stock} unfinished={missed}",
        root.display()
    );
    Ok((day, result))
}
pub(super) fn evaluate(a: &[String]) -> Result<()> {
    require(
        a.len() == 5,
        "usage: metroflow-queue-report --trials BINS OLD NEW",
    )?;
    let current = std::env::current_dir().map_err(|e| e.to_string())?;
    let h = Harness::with_extra(
        current,
        fs::canonicalize(&a[2]).map_err(|e| e.to_string())?,
        &[],
    )?;
    h.unchanged()?;
    let old = fs::canonicalize(&a[3]).map_err(|e| e.to_string())?;
    fs::create_dir(&a[4]).map_err(|e| e.to_string())?;
    let out = fs::canonicalize(&a[4]).map_err(|e| e.to_string())?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let mut all = json!({});
    for (name, change) in [
        ("control", None),
        ("cell1233", Some((1233, "s301-2149|1"))),
        ("cell1281", Some((1281, "s310-2320|1"))),
    ] {
        let arm = out.join(name);
        fs::create_dir(&arm).map_err(|e| e.to_string())?;
        let job = |g: &str| run(&h, &old, &arm, g, change);
        let (c, f) = pool.install(|| rayon::join(|| job("coarse"), || job("fine")));
        h.unchanged()?;
        let (c, x) = c?;
        let (f, y) = f?;
        all[name] = json!({"coarse":x,"fine":y,"refinement":refinement(&c,&f,63884.,24)?});
        write(&arm.join("result.json"), &all[name])?;
    }
    write(&out.join("storage_trials.json"), &all)
}
