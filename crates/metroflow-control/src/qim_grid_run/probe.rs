//! Controlled read-only diagnostics and two additional physical timesteps.
use super::*;
use crate::read_json;
fn run(
    h: &Harness,
    work: &Path,
    name: &str,
    man: &Path,
    mm: &Path,
    end: u64,
    dyn_routes: bool,
    trip: bool,
) -> Result<()> {
    let stem = work.join(name);
    let mut env = vec![(
        "METROFLOW_QIM_PHYSICS",
        path(&work.join(format!("{name}.physics.json")))?,
    )];
    if trip {
        env.push((
            "METROFLOW_QIM_TRIP_TABLE",
            path(&work.join(format!("{name}.csv")))?,
        ));
        env.push(("METROFLOW_QIM_TRIP_CELLS", "2,3".into()));
    }
    let law = format!(
        "{}{};mm={}",
        p::CANDIDATE_SPEC,
        if dyn_routes { ";routing=dynamic" } else { "" },
        path(mm)?
    );
    let checks = if end == 86400 {
        "28800,43200,64800,86400"
    } else {
        "28800"
    };
    let args = vec![
        "--threads=1".into(),
        path(man)?,
        end.to_string(),
        path(&work.join(format!("{name}.json")))?,
        checks.into(),
        law,
    ];
    h.launch_recorded("metroflow-qim-run", &args, &stem, None, false, &env)?;
    let r = read_json(&work.join(format!("{name}.json")))?;
    require(
        r["manifest_sha256"] == file_sha(man)?
            && r["multimodal"]["input_identity"] == read_json(mm)?["identity"],
        "run provenance",
    )?;
    eprintln!("observed {name}");
    Ok(())
}
pub fn experiments(bins: &Path, raw: &Path, grid: &Path, out: &Path) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let h = Harness::with_extra(
        root,
        bins.canonicalize().map_err(|e| e.to_string())?,
        &["metroflow-native-city"],
    )?;
    h.unchanged()?;
    let src = raw
        .canonicalize()
        .map_err(|e| e.to_string())?
        .join("sim")
        .join(FAB);
    let closure = src.join("closure0.manifest.sparse.json");
    let mm = src.join("closure0.mm.json");
    let city = src.join("city.json");
    let g = grid.canonicalize().map_err(|e| e.to_string())?.join(FAB);
    require(
        file_sha(&closure)? == "22ce4f7d543307e3cdf06d14699450124a3bdf29cf56ce84b955684b2f78da4a"
            && file_sha(&mm)? == "bf892a12fcfebd00c3e7df30314eb1ce87235b21ebdbcae909d4550d54f0b90f"
            && file_sha(&city)?
                == "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3",
        "bridge or city inputs",
    )?;
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    write(
        &out.join("inputs.json"),
        &json!({"bins":h.hashes,"bridge_manifest":file_sha(&closure)?,"mm":file_sha(&mm)?,"grid":g,"city":file_sha(&city)?,"additional_steps_s":[0.625,0.3125]}),
    )?;
    let jobs = [
        "static", "dynamic", "0.3125", "0.625", "10", "5", "2.5", "1.25",
    ];
    let job = |name: &str| -> Result<()> {
        if name == "static" || name == "dynamic" {
            return run(
                &h,
                &out,
                name,
                &closure,
                &mm,
                86400,
                name == "dynamic",
                true,
            );
        }
        let c = if D.contains(&name) {
            g.join(name)
        } else {
            let c = out.join(name);
            fs::create_dir(&c).map_err(|e| e.to_string())?;
            let folder = c.join("prepared");
            h.launch(
                "metroflow-native-city",
                &[
                    "prepare".into(),
                    MORPH.into(),
                    "morph_weekday_a".into(),
                    "1".into(),
                    name.into(),
                    path(&folder)?,
                    path(&city)?,
                ],
                &c.join("prepare"),
                None,
            )?;
            h.launch(
                "metroflow-qim-mm-prepare",
                &[
                    ".".into(),
                    MORPH.into(),
                    "morph_weekday_a".into(),
                    path(&folder.join("manifest.json"))?,
                    "arterial-high".into(),
                    path(&c.join("mm.json"))?,
                    "bridge_urban".into(),
                    format!("snapshot={}", path(&city)?),
                ],
                &c.join("sidecar"),
                None,
            )?;
            c
        };
        run(
            &h,
            &out,
            &format!("dt_{}", name.replace('.', "_")),
            &c.join("prepared/manifest.json"),
            &c.join("mm.json"),
            28800,
            false,
            false,
        )
    };
    let failures: Vec<_> = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?
        .install(|| {
            jobs.par_iter()
                .filter_map(|name| job(name).err().map(|e| json!([name, e])))
                .collect()
        });
    write(&out.join("failures.json"), &json!(failures))?;
    h.unchanged()?;
    require(
        failures.is_empty(),
        &format!("observation failures {failures:?}"),
    )
}

pub fn confirm(bins: &Path, grid: &Path, probe: &Path, out: &Path) -> Result<()> {
    use crate::{
        qim_acceptance::{equal_inputs, refinement, reseal},
        qim_grid, qim_physics_audit,
    };
    let h = Harness::with_extra(
        std::env::current_dir().map_err(|e| e.to_string())?,
        bins.canonicalize().map_err(|e| e.to_string())?,
        &["metroflow-native-city"],
    )?;
    h.unchanged()?;
    let g = grid.join(FAB);
    let base = qim_grid::inputs(&g.join("5"), FAB, 5.)?;
    let s = &base.manifest_value["static"];
    let policy = super::step::select(s, 10.)?;
    let physical = policy["physical_step_s"].as_f64().ok_or("policy step")?;
    let steps = [physical, physical / 2., physical / 4., physical / 8.];
    require(
        steps == [1.25, 0.625, 0.3125, 0.15625],
        "confirmatory experiment requires the registered fabric network",
    )?;
    let day = read_json(&g.join("5/86400.json"))?;
    require(
        day["manifest_sha256"] == base.manifest_sha
            && day["multimodal"]["input_identity"] == base.mm_value["identity"]
            && day["step_s"] == 5.,
        "denominator binding",
    )?;
    let demand = qim_grid::validate_observables(&day, 24)? as f64;
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let mut m = base.manifest_value.clone();
    let mut mm = base.mm_value.clone();
    m["static"]["step_s"] = json!(steps[3]);
    mm["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    reseal(&mut mm, "identity")?;
    fs::create_dir(out.join("prepared")).map_err(|e| e.to_string())?;
    let man = out.join("prepared/manifest.json");
    let side = out.join("mm.json");
    write(&man, &m)?;
    write(&side, &mm)?;
    write(
        &out.join("design.json"),
        &json!({"steps_s":steps,"policy":policy,"horizon_s":28800,"demand":demand,"solver":h.hashes["metroflow-qim-run"]}),
    )?;
    run(&h, &out, "dt_0_15625", &man, &side, 28800, false, false)?;
    let mut receipts = vec![];
    let mut reports = vec![];
    for (i, dt) in steps.into_iter().enumerate() {
        let key = dt.to_string();
        let dir = if i == 0 {
            g.join(&key)
        } else if i == 3 {
            out.clone()
        } else {
            probe.join(&key)
        };
        let p = qim_grid::inputs(&dir, FAB, dt)?;
        equal_inputs(&base, &p)?;
        let (r, info) = qim_physics_audit::observe(
            if i == 3 { &out } else { probe },
            &format!("dt_{}", key.replace('.', "_")),
            dt,
            28800,
            s["groups"].as_array().ok_or("cells")?.len() as u64,
            &s["city_identity"],
            &h.hashes["metroflow-qim-run"],
        )?;
        require(
            r["manifest_sha256"] == p.manifest_sha
                && r["multimodal"]["input_identity"] == p.mm_value["identity"]
                && r["run_spec"]
                    == format!(
                        "{};mm={}",
                        qim_physics_audit::BASE,
                        p.mm_value["identity"].as_str().ok_or("mm seal")?
                    ),
            "confirm identity",
        )?;
        receipts.push(r);
        reports.push(info);
    }
    let pairs = receipts
        .windows(2)
        .map(|pair| refinement(&pair[0], &pair[1], demand, 8))
        .collect::<Result<Vec<_>>>()?;
    let pass = pairs.iter().all(|r| r["passed"] == true)
        && reports
            .iter()
            .all(|r| r["passed"] == true && r["ready_before_end"]["count"] == 0);
    let v = json!({"schema":"metroflow_fabric_confirm_v1","step_s":steps,"policy":policy,"horizon_s":28800,"pairs":pairs,"observations":reports,"pass":pass,"scope":"Three prior probes and one new held-out step. Separate from the original grid. No extrapolated limit."});
    h.unchanged()?;
    write(&out.join("confirmation.json"), &v)?;
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
    Ok(())
}
