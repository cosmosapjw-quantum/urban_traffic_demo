//! Fixed-input 08:00 checkpoint ablation. Compare the same executable in ABBA order.
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, write, Harness},
    read_json, require, Result,
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};
const EXPECTED: &str = "c3964241d45347495119db9e9357a2127c908e6abd3f54af11b3b46623c7e79b";
const ORDER: [bool; 4] = [false, true, true, false];
fn summarize(rows: &[Value]) -> Result<Value> {
    require(rows.len() == 4, "unfinished crossover")?;
    let mut times = [0.; 4];
    for (i, row) in rows.iter().enumerate() {
        require(
            row["fast"] == ORDER[i]
                && row["state_sha256"] == EXPECTED
                && row["executable_sha256"]
                    .as_str()
                    .is_some_and(|s| s.len() == 64)
                && row["executable_sha256"] == rows[0]["executable_sha256"],
            "identity",
        )?;
        times[i] = row["wall_s"]
            .as_f64()
            .filter(|t| *t > 0. && *t <= 7200.)
            .ok_or("bad time")?;
    }
    Ok(
        json!({"scope":"00:00–08:00 coarse fixed anchors; identical binary, sequential crossover, shared host",
        "step_s":1.25,"samples":rows,"ratios":[times[0]/times[1],times[3]/times[2]],
        "ratio_of_sums":(times[0]+times[3])/(times[1]+times[2])}),
    )
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    require(a.len() == 3, "usage: metroflow-event-abba BINS INPUT NEW")?;
    let canonical = |p: &PathBuf| fs::canonicalize(p).map_err(|e| e.to_string());
    let bins = canonical(&a[0])?;
    let input = canonical(&a[1])?.join("connected");
    let h = Harness::with_extra(
        std::env::current_dir().map_err(|e| e.to_string())?,
        bins.clone(),
        &[],
    )?;
    let manifest = input.join("closure0.manifest.sparse.json");
    let mm = input.join("closure0.mm.json");
    let check = || -> Result<()> {
        h.unchanged()?;
        require(
            file_sha(&manifest)?
                == "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e"
                && file_sha(&mm)?
                    == "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff",
            "inputs changed",
        )
    };
    check()?;
    fs::create_dir(&a[2]).map_err(|e| e.to_string())?;
    let dest = canonical(&a[2])?;
    let mut rows = vec![];
    for (i, fast) in ORDER.into_iter().enumerate() {
        let d = dest.join(i.to_string());
        fs::create_dir(&d).map_err(|e| e.to_string())?;
        let file = d.join("day.json");
        let locks = d.join("day.locks.json");
        let spec = format!(
            "{};source=causal;clock=anchors;mm={}",
            metroflow_control::qim_plan::CANDIDATE_SPEC,
            path(&mm)?
        );
        let args = vec![
            "--threads=1".into(),
            path(&manifest)?,
            "28800".into(),
            path(&file)?,
            "28800".into(),
            spec,
        ];
        let mut env = vec![("METROFLOW_QIM_QUEUE_CERT", path(&locks)?)];
        if fast {
            env.push(("METROFLOW_QIM_EVENT_FAST", "1".into()));
        }
        let wall = h.launch_recorded(
            "metroflow-qim-run",
            &args,
            &d.join("day"),
            None,
            false,
            &env,
        )?;
        check()?;
        let v = read_json(&file)?;
        let l = read_json(&locks)?;
        let e = d.join("day.execution.json");
        let hash = &v["state_digests"][0]["sha256"];
        require(
            v["time_s"] == 28800.
                && v["step_s"] == 1.25
                && v["state_digests"][0]["time_s"] == 28800.
                && *hash == EXPECTED
                && l["digests"] == json!([EXPECTED])
                && l["samples"].as_array().is_some_and(|s| s.len() == 96)
                && v["event_work"].is_object() == fast
                && v["executable_sha256"] == file_sha(&bins.join("metroflow-qim-run"))?,
            "08:00 checkpoint contract",
        )?;
        rows.push(json!({"fast":fast,"state_sha256":hash,"wall_s":wall,"executable_sha256":v["executable_sha256"],
            "work":v["event_work"],"logical":v["clock_event_audit"],"peak_rss_bytes":v["peak_rss_bytes"],
            "execution_sha256":file_sha(&e)?,"receipt_sha256":file_sha(&file)?,"locks_sha256":file_sha(&locks)?}));
        eprintln!("sample {i} fast={fast} {wall}s");
    }
    write(&dest.join("crossover.json"), &summarize(&rows)?)
}
#[test]
fn rejects_missing_reordered_and_mixed_runs() {
    let mut rows=ORDER.map(|fast|json!({"fast":fast,"wall_s":if fast {2} else {3},"state_sha256":EXPECTED,"executable_sha256":"a".repeat(64)}));
    assert_eq!(summarize(&rows).unwrap()["ratio_of_sums"], 1.5);
    assert!(summarize(&rows[..3]).is_err());
    rows.swap(0, 1);
    assert!(summarize(&rows).is_err());
    rows.swap(0, 1);
    rows[2]["executable_sha256"] = json!("b".repeat(64));
    assert!(summarize(&rows).is_err());
}
