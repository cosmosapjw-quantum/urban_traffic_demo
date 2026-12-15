//! Paired, bounded closure replays. The default runs two grids concurrently,
//! one policy at a time. A failure leaves every receipt in its original directory.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{fs, path::Path};
const OBS: &str = "METROFLOW_QIM_QUEUE_CERT";
const SOLVER: &str = "metroflow-qim-run";
const INVENTORY: &str = "results/q08_release_candidate_20261209/s3/inventory.json";

fn suffix(group: &str) -> Result<&'static str> {
    match group {
        "base" => Ok(""),
        "causal" => Ok(";source=causal"),
        "events" => Ok(";source=causal;clock=events"),
        "anchors" => Ok(";source=causal;clock=anchors"),
        "gain300" => Ok(";routing=dynamic;route_update=10;route_abs=300"),
        _ => Err(format!("unknown group {group}")),
    }
}

fn fast_selector(group: &str, raw: Option<&std::ffi::OsStr>) -> Result<bool> {
    suffix(group)?;
    match raw {
        None => Ok(false),
        Some(v) if v == std::ffi::OsStr::new("1") && group == "anchors" => Ok(true),
        Some(v) if v == std::ffi::OsStr::new("1") => {
            Err(format!("METROFLOW_QIM_EVENT_FAST is invalid for group {group}"))
        }
        Some(_) => Err("invalid METROFLOW_QIM_EVENT_FAST selector".into()),
    }
}

fn canonical(group: &str, old: &str) -> Result<String> {
    suffix(group)?;
    require(!old.contains(";clock="), "reference spec already has clock")?;
    let mut s = old.to_owned();
    if matches!(group, "causal" | "events" | "anchors") {
        require(
            s.contains(";source=event;"),
            "reference spec missing source=event",
        )?;
        s = s.replace(";source=event;", ";source=causal;");
    }
    if matches!(group, "events" | "anchors") {
        require(
            s.contains(";transfers=live;"),
            "reference spec missing transfers=live",
        )?;
        s = s.replace(
            ";transfers=live;",
            &format!(";transfers=live;clock={group};"),
        );
    }
    Ok(s)
}
fn states(r: &Value) -> Result<Vec<String>> {
    let a = r["state_digests"].as_array().ok_or("state digests")?;
    require(a.len() == 4, "checkpoint count")?;
    a.iter()
        .zip([28800., 43200., 64800., 86400.])
        .map(|(s, t)| {
            let h = s["sha256"].as_str().ok_or("state sha")?;
            require(
                s["time_s"].as_f64() == Some(t)
                    && h.len() == 64
                    && h.bytes().all(|x| x.is_ascii_hexdigit()),
                "invalid checkpoint",
            )?;
            Ok(h.to_owned())
        })
        .collect()
}
fn run(h: &Harness, old: &Path, dir: &Path, inv: &Value, group: &str, fine: bool) -> Result<()> {
    let dynamic = group == "gain300";
    let cell = match (dynamic, fine) {
        (false, false) => "connected",
        (false, true) => "fine-standard",
        (true, false) => "gain300",
        (true, true) => "fine-gain300",
    };
    let stem = if dynamic { "dynamic" } else { "static" };
    let grid = if fine { "fine" } else { "coarse" };
    let dest = dir.join(grid);
    fs::create_dir(&dest).map_err(|e| e.to_string())?;
    let src = old.join(cell);
    let manifest = src.join("closure0.manifest.sparse.json");
    let mm = src.join("closure0.mm.json");
    let prev = src.join(format!("{stem}.json"));
    let expected = &inv["executions"][format!("{cell}/{stem}.execution.json")];
    let mm_hash = if fine {
        "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01"
    } else {
        "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff"
    };
    let baseline = read_json(&prev)?;
    let check = || -> Result<()> {
        require(
            expected["receipt_sha256"] == file_sha(&prev)?
                && baseline["manifest_sha256"] == file_sha(&manifest)?
                && mm_hash == file_sha(&mm)?,
            "closure inputs or reference changed",
        )
    };
    check()?;
    let baseline_hashes = states(&baseline)?;
    let step = if fine { 0.625 } else { 1.25 };
    let output = dest.join("day.json");
    let locks = dest.join("day.locks.json");
    let spec = format!(
        "{}{};mm={}",
        qim_plan::CANDIDATE_SPEC,
        suffix(group)?,
        path(&mm)?
    );
    let args = vec![
        "--threads=1".to_owned(),
        path(&manifest)?,
        "86400".into(),
        path(&output)?,
        "28800,43200,64800,86400".into(),
        spec,
    ];
    write(
        &dest.join("inputs.json"),
        &json!({"group":group,"step_s":step,"argv":args,"manifest_sha256":baseline["manifest_sha256"],"mm_sha256":mm_hash,"reference":expected,"reference_states":baseline_hashes}),
    )?;
    let fast = fast_selector(group, std::env::var_os("METROFLOW_QIM_EVENT_FAST").as_deref())?;
    let mut extra = vec![(OBS, path(&locks)?)];
    if fast {
        extra.push(("METROFLOW_QIM_EVENT_FAST", "1".into()));
    }
    let wall = h.launch_recorded(SOLVER, &args, &dest.join("day"), None, false, &extra)?;
    check()?;
    let r = read_json(&output)?;
    let execution = dest.join("day.execution.json");
    let launch = read_json(&execution)?;
    let lock_sha = file_sha(&locks)?;
    require(
        r["event_work"].is_object() == fast,
        "unexpected event work path",
    )?;
    require(
        launch["observed_file_sha256"][OBS] == lock_sha
            && r["executable_sha256"] == launch["sha256"]
            && r["python_runtime_dependency"] == "none"
            && r["threads"] == 1
            && r["step_s"] == step
            && r["time_s"] == 86400.
            && r["manifest_sha256"] == baseline["manifest_sha256"]
            && r["run_spec"]
                == canonical(
                    group,
                    baseline["run_spec"].as_str().ok_or("reference run spec")?,
                )?
            && r["integerization"] == baseline["integerization"]
            && r["multimodal"]["input_identity"] == baseline["multimodal"]["input_identity"],
        "unexpected run or certificate identity",
    )?;
    let hashes = states(&r)?;
    let parity = matches!(group, "base" | "gain300").then(|| hashes == baseline_hashes);
    write(
        &dest.join("summary.json"),
        &json!({"group":group,"step_s":step,"reference_digest_match":parity,"state_sha256":hashes,"wall_s":wall,"launch_sha256":file_sha(&execution)?,"receipt_sha256":file_sha(&output)?,"locks_sha256":lock_sha}),
    )?;
    eprintln!("{group}/{grid} {wall:.3}s parity={parity:?}");
    require(parity != Some(false), "replay changed physical state")
}

fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    require(
        (3..=4).contains(&a.len()),
        "usage: metroflow-queue-run BINS OLD NEW [base|causal|events|anchors|gain300]",
    )?;
    let groups = if let Some(g) = a.get(3) {
        suffix(g)?;
        vec![g.as_str()]
    } else {
        vec!["base", "causal", "anchors"]
    };
    let fast_env = std::env::var_os("METROFLOW_QIM_EVENT_FAST");
    for g in &groups {
        fast_selector(g, fast_env.as_deref())?;
    }
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let bins = fs::canonicalize(&a[0]).map_err(|e| e.to_string())?;
    let old = fs::canonicalize(&a[1]).map_err(|e| e.to_string())?;
    let inv = read_json(Path::new(INVENTORY))?;
    let h = Harness::with_extra(root, bins, &[])?;
    h.unchanged()?;
    fs::create_dir(&a[2]).map_err(|e| e.to_string())?;
    let out = fs::canonicalize(&a[2]).map_err(|e| e.to_string())?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let mut failures = vec![];
    for g in groups {
        let dir = out.join(g);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let job = |f| run(&h, &old, &dir, &inv, g, f);
        let (a, b) = pool.install(|| rayon::join(|| job(false), || job(true)));
        for (grid, answer) in [("coarse", a), ("fine", b)] {
            if let Err(error) = answer {
                eprintln!("{g}/{grid} {error}");
                failures.push(json!({"group":g,"grid":grid,"error":error}));
            }
        }
        h.unchanged()?;
    }
    write(&out.join("failures.json"), &json!(failures))?;
    require(failures.is_empty(), "one or more paired jobs failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    #[test]
    fn clocks_have_distinct_specs() {
        let old = "kw;source=event;transfers=live;mm=x";
        assert_eq!(
            canonical("anchors", old).unwrap(),
            "kw;source=causal;transfers=live;clock=anchors;mm=x"
        );
        assert_eq!(
            canonical("events", old).unwrap(),
            "kw;source=causal;transfers=live;clock=events;mm=x"
        );
        assert_eq!(
            canonical("causal", old).unwrap(),
            "kw;source=causal;transfers=live;mm=x"
        );
        assert_eq!(canonical("base", old).unwrap(), old);
        assert_eq!(suffix("events").unwrap(), ";source=causal;clock=events");
        assert!(suffix("other").is_err());
        assert!(suffix("slab").is_err());
        assert!(canonical("events", "kw;source=event;transfers=live;clock=events;mm=x").is_err());
        assert!(canonical("events", "kw;transfers=live;mm=x").is_err());
    }
    #[test]
    fn fast_selector_rejects_invalid_group_or_value() {
        assert!(!fast_selector("anchors", None).unwrap());
        assert!(!fast_selector("events", None).unwrap());
        assert!(!fast_selector("causal", None).unwrap());
        assert!(fast_selector("anchors", Some(OsStr::new("1"))).unwrap());
        for (group, val) in [
            ("events", "1"),
            ("causal", "1"),
            ("base", "1"),
            ("gain300", "1"),
            ("anchors", "0"),
            ("anchors", ""),
            ("anchors", "true"),
            ("events", "0"),
        ] {
            assert!(
                fast_selector(group, Some(OsStr::new(val))).is_err(),
                "accepted {group} with METROFLOW_QIM_EVENT_FAST={val:?}"
            );
        }
    }
    #[test]
    fn reject_incomplete_digests() {
        let v: Vec<_> = [28800., 43200., 64800., 86400.]
            .iter()
            .map(|&t| json!({"time_s":t,"sha256":"a".repeat(64)}))
            .collect();
        let mut r = json!({"state_digests":v});
        assert_eq!(states(&r).unwrap().len(), 4);
        r["state_digests"][2]["time_s"] = json!(72000.);
        assert!(states(&r).is_err());
    }
}
