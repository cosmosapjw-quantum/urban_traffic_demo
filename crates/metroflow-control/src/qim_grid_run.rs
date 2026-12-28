//! Four real time steps, identical inputs. The optional feeder comparison uses its own network.
use crate::{
    file_sha,
    qim_acceptance::{path, write, Harness},
    qim_plan as p, require, Result,
};
use rayon::prelude::*;
use serde_json::json;
use std::{fs, path::Path};
const FAB: &str = "fabric_compact_river_s11";
const MORPH: &str = "scenarios/morph/matrix.json";
const D: [&str; 4] = ["10", "5", "2.5", "1.25"];
fn cell(h: &Harness, city: &Path, out: &Path, case: &str, dt: &str, feeder: bool) -> Result<()> {
    let c = out.join(case).join(dt);
    fs::create_dir(&c).map_err(|e| e.to_string())?;
    let mm = path(&c.join("mm.json"))?;
    let (man, mat, label) = if case == FAB {
        let folder = c.join("prepared");
        h.launch(
            "metroflow-native-city",
            &[
                "prepare".into(),
                MORPH.into(),
                "morph_weekday_a".into(),
                "1".into(),
                dt.into(),
                path(&folder)?,
                path(city)?,
            ],
            &c.join("prepare"),
            None,
        )?;
        (
            path(&folder.join("manifest.json"))?,
            MORPH,
            "morph_weekday_a",
        )
    } else {
        let m = path(&c.join("manifest.json"))?;
        h.launch(
            "metroflow-frozen-prepare",
            &[
                ".".into(),
                p::MATRIX.into(),
                case.into(),
                "1".into(),
                dt.into(),
                m.clone(),
                path(&c.join("prepare.json"))?,
            ],
            &c.join("prepare"),
            None,
        )?;
        (m, p::MATRIX, case)
    };
    let svc = if feeder {
        "arterial-feeder"
    } else {
        "arterial-high"
    };
    let mut a = vec![
        ".".into(),
        mat.into(),
        label.into(),
        man.clone(),
        svc.into(),
        mm.clone(),
    ];
    if case == FAB {
        a.extend(["bridge_urban".into(), format!("snapshot={}", path(city)?)]);
    }
    h.launch("metroflow-qim-mm-prepare", &a, &c.join("sidecar"), None)?;
    let spec = if feeder {
        "kinematic-wave;admit=offer;routing=dynamic;enroute=on"
    } else {
        p::CANDIDATE_SPEC
    };
    let prefix = p::refinement_horizon("1.4.0", case);
    for end in [prefix, 86400] {
        if end == 86400 && dt != "5" && case != p::COASTAL_CASE && !feeder {
            continue;
        }
        let checks = if end == 86400 {
            "28800,43200,86400".into()
        } else {
            end.to_string()
        };
        let wall = h.launch(
            "metroflow-qim-run",
            &[
                "--threads=1".into(),
                man.clone(),
                end.to_string(),
                path(&c.join(format!("{end}.json")))?,
                checks,
                format!("{spec};mm={mm}"),
            ],
            &c.join(end.to_string()),
            None,
        )?;
        eprintln!("{case}  dt={dt}  t={end}  {wall:.3}s");
    }
    Ok(())
}
pub fn campaign(bins: &Path, city: &Path, out: &Path, feeder: bool) -> Result<()> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let city = city.canonicalize().map_err(|e| e.to_string())?;
    let h = Harness::with_extra(
        root,
        bins.canonicalize().map_err(|e| e.to_string())?,
        &["metroflow-native-city"],
    )?;
    let city_hash = if feeder {
        "44ca662be5d03a5dbeff0c5f2d017ec0e9153c00d40d4f5abf1223fd39c83b98"
    } else {
        "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3"
    };
    let check = || {
        h.unchanged()?;
        let plan_target = if crate::read_json(&h.root.join(p::AUTHORITY))
            .ok()
            .is_some_and(|v| matches!(v["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")))
        {
            h.root.join("artifacts/q09_production_release_20261213/PLAN_1_4.json")
        } else {
            h.root.join(p::AUTHORITY)
        };
        require(
            file_sha(&city)? == city_hash
                && file_sha(&h.root.join(MORPH))?
                    == "88e3e4b8f270f8d4955589057cb16398ea3f2d3b18c02042cf7175ee7713dc2a"
                && file_sha(&plan_target)?
                    == "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c",
            "unexpected city, matrix or plan",
        )
    };
    check()?;
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let mut cases = vec![FAB];
    if !feeder {
        cases.extend(p::CASES);
    }
    let mut jobs = vec![];
    for &case in &cases {
        fs::create_dir(out.join(case)).map_err(|e| e.to_string())?;
        for dt in D {
            jobs.push((case, dt));
        }
    }
    write(
        &out.join("inputs.json"),
        &json!({"bins":h.hashes,"controller":file_sha(&std::env::current_exe().map_err(|e|e.to_string())?)?,"city":city_hash,"plan":file_sha(&h.root.join(p::AUTHORITY))?,"cases":cases,"steps_s":D,"feeder":feeder,"parallel_processes":4}),
    )?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|e| e.to_string())?;
    let failures: Vec<_> = pool.install(|| {
        jobs.par_iter()
            .filter_map(|&(case, dt)| {
                cell(&h, &city, &out, case, dt, feeder)
                    .err()
                    .map(|e| json!([case, dt, e]))
            })
            .collect()
    });
    write(&out.join("failures.json"), &json!(failures))?;
    check()?;
    require(failures.is_empty(), &format!("failures {failures:?}"))
}
pub mod probe;
pub mod step;
