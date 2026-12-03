use super::{num, read, require, seal, write, Runner, Source, R};
use serde_json::{json, Value};
use std::{fs, path::Path};
fn curve(v: &Value, h: usize) -> R<Vec<f64>> {
    let rows = v["hourly"].as_array().ok_or("missing hourly rows")?;
    require(rows.len() == h, "incomplete hourly bins")?;
    let mut acc = 0.;
    rows.iter()
        .enumerate()
        .map(|(i, x)| {
            require(x["hour"].as_u64() == Some(i as u64), "hour sequence")?;
            acc += num(&x["sinks"])?;
            Ok(acc)
        })
        .collect()
}
pub(super) fn refinement(a: &Value, b: &Value, dem: f64, h: usize) -> R<Value> {
    require(dem > 0. && dem.is_finite(), "vehicle demand")?;
    let mut result = serde_json::Map::new();
    let mut passed = true;
    for k in [
        "outward_release_to_completion",
        "return_release_to_completion",
        "road_offer_to_exit",
    ] {
        let x = &a["car_travel_time_s"][k];
        let y = &b["car_travel_time_s"][k];
        let nx = num(&x["count"])?;
        let ny = num(&y["count"])?;
        require(nx.fract() == 0. && ny.fract() == 0., "completion count")?;
        let v = if nx == 0. && ny == 0. && k != "outward_release_to_completion" {
            json!({"passed":true,"status":"NA_NO_COMPLETION_IN_BOTH"})
        } else if nx == 0. || ny == 0. {
            json!({"passed":false,"status":"UNDEFINED_REQUIRED_MEAN"})
        } else {
            let x = num(&x["mean"])?;
            let y = num(&y["mean"])?;
            let d = (x - y).abs();
            let t = (0.02 * y).max(1.);
            json!({"means_s":[x,y],"difference_s":d,"tolerance_s":t,"passed":d<=t})
        };
        passed &= v["passed"] == true;
        result.insert(k.into(), v);
    }
    let x = curve(a, h)?;
    let y = curve(b, h)?;
    let f = x
        .iter()
        .zip(&y)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max)
        / dem;
    Ok(
        json!({"passed":passed&&f<=0.02,"means":result,"curve_fraction":f,"curve_tolerance":0.02,"denominator_full_day_vehicles":dem}),
    )
}
pub fn run(a: &[String]) -> R<()> {
    let [bins, case, epoch, out] = a else {
        return Err("adaptive-verify BIN_DIR CASE FINAL_EPOCH NEW_DIR".into());
    };
    let r = Runner::new(Path::new(bins))?;
    let ep = Path::new(epoch).canonicalize()?;
    let old = Source::read(&ep, &r, case)?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    fs::create_dir(out.join("balanced"))?;
    for f in ["manifest.json", "mm.json"] {
        super::copy_new(&ep.join("balanced").join(f), &out.join("balanced").join(f))?;
    }
    let e = r.day(
        &out.join("balanced/manifest.json"),
        &out.join("balanced/mm.json"),
        &out.join("day"),
        86400,
        true,
    )?;
    let replay = Source::read(&out, &r, case)?;
    for k in [
        "model_identity",
        "run_spec",
        "persons",
        "vehicles",
        "cargo_kg",
        "freight",
        "product",
        "multimodal",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
        "state_digests",
        "qim_choice_by_purpose_od",
        "qim_choice_by_purpose_hour",
    ] {
        require(
            !old.day[k].is_null() && old.day[k] == replay.day[k],
            &format!("physical replay: {k}"),
        )?;
    }
    require(
        old.hash["access_sha256"] == replay.hash["access_sha256"],
        "access replay differs",
    )?;
    let horizon = if case.starts_with("coastal") {
        43200
    } else {
        28800
    };
    let mut days = vec![];
    let mut execs = vec![];
    for dt in [10., 5., 2.5] {
        let grid = out.join(format!("dt{dt}"));
        fs::create_dir(&grid)?;
        let mut m = old.m.clone();
        let mut mm = old.mm.clone();
        let mp = grid.join("manifest.json");
        let xp = grid.join("mm.json");
        if dt == 5. {
            super::copy_new(&ep.join("balanced/manifest.json"), &mp)?;
            super::copy_new(&ep.join("balanced/mm.json"), &xp)?;
        } else {
            m["static"]["step_s"] = json!(dt);
            mm["manifest_static_identity"] = json!(seal(&mut m["static"], "identity")?);
            seal(&mut mm, "identity")?;
            write(&mp, &m)?;
            write(&xp, &mm)?;
        }
        let exec = r.day(&mp, &xp, &grid.join("run"), horizon, false)?;
        let d = read(&grid.join("run/day.json"))?;
        require(
            d["manifest_sha256"] == super::file_sha(&mp)?
                && d["multimodal"]["input_identity"] == mm["identity"]
                && d["executable_sha256"] == r.hashes[super::ENGINE]
                && num(&d["time_s"])? == horizon as f64
                && num(&d["step_s"])? == dt
                && num(&d["threads"])? == 1.,
            "grid provenance",
        )?;
        days.push(d);
        execs.push(exec);
    }
    let demand = old.day["vehicles"]["offered"]
        .as_array()
        .ok_or("offered vehicles")?
        .iter()
        .map(num)
        .collect::<R<Vec<_>>>()?
        .iter()
        .sum::<f64>();
    let rows = vec![
        refinement(&days[0], &days[1], demand, (horizon / 3600) as usize)?,
        refinement(&days[1], &days[2], demand, (horizon / 3600) as usize)?,
    ];
    let passed = rows.iter().all(|x| x["passed"] == true);
    let rec = json!({"case":case,"scope":"Q04 supplied growth candidate; no Q03 credit","source":old.hash,"replay":true,"replay_execution":e,"grid_execution":execs,"refinement_horizon_s":horizon,"pairs":rows,"passed":passed});
    write(&out.join("verification.json"), &rec)?;
    println!("{rec}");
    require(passed, "Q04 refinement failed")
}

/// Transport-clock restart is separate from the factorial's slow-state restart.
pub fn restart(a: &[String]) -> R<()> {
    use super::{file_sha, path, string, ENGINE, SPEC};
    let [bins, case, epoch, out] = a else {
        return Err("adaptive-fast-restart BIN_DIR CASE FINAL_EPOCH NEW_DIR".into());
    };
    let r = Runner::new(Path::new(bins))?;
    let ep = Path::new(epoch).canonicalize()?;
    let old = Source::read(&ep, &r, case)?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let mp = ep.join("balanced/manifest.json");
    let mm = ep.join("balanced/mm.json");
    let spec = format!("{SPEC};mm={}", path(&mm)?);
    let chk = out.join("state.qim");
    let save = out.join("save.json");
    let resume = out.join("resume.json");
    let es = r.launch(
        ENGINE,
        &[
            "--save".into(),
            path(&mp)?,
            "28800".into(),
            spec.clone(),
            path(&chk)?,
            path(&save)?,
        ],
        &out.join("save"),
        None,
    )?;
    let s = read(&save)?;
    let sha = file_sha(&chk)?;
    let digest_at = |v: &Value, t: f64| -> R<String> {
        let rows = v["state_digests"].as_array().ok_or("state digests")?;
        let mut it = rows.iter().filter(|x| x["time_s"].as_f64() == Some(t));
        let v = it.next().ok_or("checkpoint time missing")?;
        require(it.next().is_none(), "duplicate checkpoint")?;
        Ok(string(&v["sha256"])?.to_owned())
    };
    require(
        s["mode"] == "--save"
            && s["sha256"] == sha
            && num(&s["state_bytes"])? == fs::metadata(&chk)?.len() as f64
            && digest_at(&old.day, 28800.)? == sha
            && num(&s["time_s"])? == 28800.,
        "saved state does not equal full-day checkpoint",
    )?;
    let er = r.launch(
        ENGINE,
        &[
            "--resume".into(),
            path(&mp)?,
            path(&chk)?,
            "86400".into(),
            spec,
            path(&resume)?,
        ],
        &out.join("resume"),
        None,
    )?;
    let d = read(&resume)?;
    for v in [&s, &d] {
        require(
            v["schema"] == "metroflow_qim_restart_receipt_v1"
                && v["manifest_sha256"] == old.hash["manifest_sha256"]
                && v["executable_sha256"] == r.hashes[ENGINE]
                && v["run_spec"] == old.day["run_spec"]
                && v["model_identity"] == old.day["model_identity"]
                && num(&v["wall_s"])? <= 7200.
                && num(&v["peak_rss_bytes"])? <= super::CAP as f64,
            "restart provenance or resource bound",
        )?;
    }
    require(
        d["mode"] == "--resume"
            && d["resumed_state_sha256"] == sha
            && num(&d["resumed_from_s"])? == 28800.
            && num(&d["time_s"])? == 86400.
            && digest_at(&d, 86400.)? == digest_at(&old.day, 86400.)?
            && file_sha(&chk)? == sha,
        "resume identity",
    )?;
    for k in [
        "persons",
        "vehicles",
        "cargo_kg",
        "freight",
        "product",
        "multimodal",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
    ] {
        require(
            !d[k].is_null() && d[k] == old.day[k],
            &format!("restart physical difference: {k}"),
        )?;
    }
    old.unchanged()?;
    let rec = json!({"case":case,"source":old.hash,"passed":true,"checkpoint_s":28800,"checkpoint_sha256":sha,
        "final_state_sha256":digest_at(&d,86400.)?,"save_execution":es,"resume_execution":er,
        "save_sha256":file_sha(&save)?,"resume_sha256":file_sha(&resume)?});
    write(&out.join("restart.json"), &rec)?;
    println!("{rec}");
    Ok(())
}
