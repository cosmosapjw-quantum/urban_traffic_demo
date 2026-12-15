//! Evaluate the separately executed positive-demand Coastal noon window against the same T04 criteria.
use metroflow_control::qim_acceptance::refinement;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{env, error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn read(p: &Path) -> Result<(Value, String)> {
    let b = fs::read(p)?;
    Ok((
        serde_json::from_slice(&b)?,
        format!("{:x}", Sha256::digest(&b)),
    ))
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: metroflow-qim-coastal-window COASTAL_CASE_DIR NOON_OUTPUT".into());
    }
    let case = Path::new(&args[0]);
    let extra = Path::new(&args[1]);
    let (record, original_case_sha) = read(&case.join("case_receipt.json"))?;
    let (full, full_sha) = read(&case.join("full_0/day.json"))?;
    if record["case"] != "coastal_weekend_s41"
        || record["full_runs"][0]["day_sha256"] != full_sha
        || record["refinement"]["passed"] != false
    {
        return Err("expected registered 08:00 case with measured full day".into());
    }
    let mut reports = Vec::new();
    let mut grids = Vec::new();
    for (name, dt, key) in [
        ("dt10", 10., "dt10"),
        ("dt5", 5., "dt5"),
        ("dt2_5", 2.5, "dt2_5"),
    ] {
        let d = extra.join(name);
        let (report, day_sha) = read(&d.join("day.json"))?;
        let (_, manifest_sha) = read(&case.join(name).join("manifest.json"))?;
        let (mm, mm_sha) = read(&case.join(name).join("mm.json"))?;
        let exe = &full["executable_sha256"];
        let expected_spec = full["run_spec"]
            .as_str()
            .ok_or("missing full-day spec")?
            .split(";mm=")
            .next()
            .ok_or("bad spec")?;
        let mmid = mm["identity"].as_str().ok_or("bad mm identity")?;
        let row = report["state_digests"]
            .as_array()
            .ok_or("missing digests")?;
        if report["step_s"].as_f64() != Some(dt)
            || report["time_s"].as_f64() != Some(43200.)
            || report["threads"] != 1
            || report["manifest_sha256"] != manifest_sha
            || record["inputs"][format!("manifest_{key}_sha256")] != manifest_sha
            || record["inputs"][format!("mm_{key}_sha256")] != mm_sha
            || report["multimodal"]["input_identity"] != mmid
            || report["run_spec"] != format!("{expected_spec};mm={mmid}")
            || report["executable_sha256"] != *exe
            || row.len() != 1
            || row[0]["time_s"].as_f64() != Some(43200.)
        {
            return Err(format!("wrong noon grid binding: {name}").into());
        }
        if dt == 5. && row[0]["sha256"] != record["full_runs"][0]["state_hashes"][1] {
            return Err("midday dt5 digest differs from all-day trial".into());
        }
        let measured = fs::read_to_string(d.join("rusage"))?;
        let r = measured
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if r.len() != 4
            || !r.iter().all(|x| x.is_finite() && *x >= 0.)
            || r[0] <= 0.
            || r[0] > 7200.
            || r[3] <= 0.
            || r[3] * 1024. > 8589934592.
        {
            return Err("noon measurement outside resource contract".into());
        }
        grids.push(json!({"dt_s":dt,"horizon_s":43200,"day_sha256":day_sha,"manifest_sha256":manifest_sha,"mm_sha256":mm_sha,
            "executable_sha256":exe,"state_sha256":row[0]["sha256"],"wall_user_sys_maxrssKiB":r,"address_space_bytes":8589934592u64}));
        reports.push(report);
    }
    let integerization = &reports[0]["integerization"];
    if !integerization.is_object()
        || reports[1..]
            .iter()
            .any(|r| r["integerization"] != *integerization)
    {
        return Err("noon refinement changed demand integerization".into());
    }
    let offered = full["vehicles"]["offered"]
        .as_array()
        .ok_or("missing full-day offered")?;
    let demand = offered
        .iter()
        .map(|x| x.as_u64().ok_or("bad vehicle count"))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .sum::<u64>();
    let pairs = [
        refinement(&reports[0], &reports[1], demand as f64, 12)?,
        refinement(&reports[1], &reports[2], demand as f64, 12)?,
    ];
    let result = json!({"schema":"qim_coastal_positive_exposure_refinement_v1","case":"coastal_weekend_s41","horizon_s":43200,
        "original_8h_case_receipt_sha256":original_case_sha,"denominator_full_day_vehicles":demand,"executable_sha256":full["executable_sha256"],
        "dt5_midday_prefix_is_full_run_checkpoint":true,"grids":grids,"pairs":pairs,"passed":pairs.iter().all(|p|p["passed"]==true)});
    serde_json::to_writer_pretty(std::io::stdout().lock(), &result)?;
    println!();
    Ok(())
}
