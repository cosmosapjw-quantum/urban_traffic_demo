//! Reaggregate isolated Q12 trials without the Python proposal harness.
use metroflow_control::q10_perf_verify::{
    COARSE_MANIFEST_SHA256, COARSE_MM_SHA256, FINE_MANIFEST_SHA256, FINE_MM_SHA256,
};
use metroflow_control::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};
fn cpu_ticks(s: &str) -> Result<(u64, u64)> {
    let line = s
        .lines()
        .find(|s| s.starts_with("cpu "))
        .ok_or("missing CPU sample")?;
    let ticks = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| "CPU sample")?;
    require(ticks.len() == 8, "incomplete CPU sample")?;
    Ok((ticks.iter().sum(), ticks[3]))
}

fn idle(before: &str, after: &str) -> Result<f64> {
    let (t0, i0) = cpu_ticks(before)?;
    let (t1, i1) = cpu_ticks(after)?;
    require(
        t1 > t0 && i1 >= i0 && i1 - i0 <= t1 - t0,
        "invalid CPU sample",
    )?;
    Ok((i1 - i0) as f64 / (t1 - t0) as f64)
}

fn text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn normalized(mut day: Value) -> Result<Value> {
    let obj = day.as_object_mut().ok_or("day object")?;
    for name in ["executable_sha256", "wall_s", "peak_rss_bytes", "timing_s"] {
        obj.remove(name);
    }
    for h in day["hourly"].as_array_mut().ok_or("hourly")? {
        h.as_object_mut().ok_or("hour")?.remove("wall_s");
    }
    Ok(day)
}
fn median(mut xs: [f64; 3]) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[1]
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let final_run = a.len() == 3 && a[2] == "--final";
    require(
        a.len() == 2 || final_run,
        "usage: q13_crossover RAW_LANES LANE [--final]",
    )?;
    if a[1] == "idle" {
        let d = Path::new(&a[0]);
        let fraction = idle(&text(&d.join("before"))?, &text(&d.join("after"))?)?;
        println!("{fraction}");
        return require(fraction >= 0.75, "busy host");
    }
    let root = Path::new(&a[0]).join(&a[1]);
    let (name, grid) = match a[1].as_str() {
        "edt" => ("lane_fabric_edt", None),
        "cuda" => ("lane_fabric_gpu", None),
        "coarse" => (
            "lane_qim_86400",
            Some(("connected", 1.25, COARSE_MANIFEST_SHA256, COARSE_MM_SHA256)),
        ),
        "fine" => (
            "lane_qim_86400",
            Some(("fine-standard", 0.625, FINE_MANIFEST_SHA256, FINE_MM_SHA256)),
        ),
        _ => return Err("unknown lane".into()),
    };
    let pins = include_str!("../../../results/q13_route_certification/C08/1/binaries.tsv");
    let maps = include_str!("../../../results/q13_route_certification/C08/1/maps.tsv");
    let cities = include_str!("../../../results/q13_route_certification/C08/1/cities.sha256");
    let items: Vec<_> = if let Some((dir, ..)) = grid {
        vec![(dir, "")]
    } else {
        maps.lines().map(|s| s.split_once('\t').unwrap()).collect()
    };
    require(
        items.len() == if grid.is_some() { 1 } else { 13 },
        "incomplete inputs",
    )?;
    let mut runs = vec![];
    let mut totals = [0.; 2];
    let mut meets = true;
    for (item, expected) in items {
        let mut baseline = None;
        let mut times = [[0.; 3]; 2];
        let mut inputs = None;
        let mut tags = vec!["0A", "1B", "2B", "3A", "4A", "5B"];
        if final_run {
            require(grid.is_some(), "final QIM only")?;
            tags.push("6P");
        }
        for (i, tag) in tags.iter().enumerate() {
            let dir = root.join(item).join(tag);
            let arm = &tag[1..];
            let bin = text(&dir.join("exe"))?;
            let sha = bin.split_whitespace().next().ok_or("binary")?;
            require(
                if arm == "P" {
                    sha == include_str!(
                        "../../../results/q13_route_certification/C08/1/final-qim.sha256"
                    )
                    .trim()
                } else {
                    pins.lines().any(|s| s == format!("{name}\t{arm}\t{sha}"))
                },
                "unexpected binary",
            )?;
            let input = text(&dir.join("input"))?;
            require(inputs.get_or_insert(input.clone()) == &input, "input drift")?;
            let raw = text(&dir.join("time"))?;
            let v: Vec<_> = raw.split_whitespace().collect();
            require(v.len() == 5 && v[0] == "0", "unsuccessful slot")?;
            let wall: f64 = v[1].parse().map_err(|_| "wall")?;
            let rss: u64 = v[4].parse::<u64>().map_err(|_| "rss")? * 1024;
            require(
                wall > 0. && wall <= 7200. && rss > 0 && rss <= 8 << 30,
                "resource limit",
            )?;
            let output = dir.join("out.json");
            let mut row = json!({"item":item,"slot":tag,"binary":sha,"wall_s":wall,"rss":rss,"rusage":raw.trim(),
                "before":text(&dir.join("before"))?,"after":text(&dir.join("after"))?,"sha":file_sha(&output)?});
            row["idle_fraction"] = json!(idle(
                row["before"].as_str().unwrap(),
                row["after"].as_str().unwrap()
            )?);
            if let Some((_, dt, manifest, mm)) = grid {
                require(
                    row["idle_fraction"].as_f64().is_some_and(|x| x >= 0.75),
                    "contended QIM trial",
                )?;
                let day = read_json(&output)?;
                let mut locks = read_json(&dir.join("locks.json"))?;
                require(
                    input
                        .lines()
                        .filter_map(|l| l.split_whitespace().next())
                        .eq([manifest, mm]),
                    "grid input",
                )?;
                require(
                    day["executable_sha256"] == sha
                        && day["manifest_sha256"] == manifest
                        && day["step_s"] == dt
                        && day["time_s"] == 86400.
                        && day["threads"] == 1
                        && day["python_runtime_dependency"] == "none",
                    "wrong execution",
                )?;
                let digests = day["state_digests"].as_array().ok_or("digests")?;
                require(
                    digests.len() == 4
                        && digests
                            .iter()
                            .zip([28800., 43200., 64800., 86400.])
                            .all(|(d, t)| {
                                d["time_s"] == t
                                    && d["sha256"].as_str().is_some_and(|s| s.len() == 64)
                            }),
                    "incomplete digests",
                )?;
                row["states"] = Value::Array(digests.iter().map(|d| d["sha256"].clone()).collect());
                require(
                    locks["digests"] == row["states"]
                        && locks["locked_end"] == 0
                        && locks["cycles"] == json!([])
                        && locks["samples"].as_array().is_some_and(|s| s.len() == 288),
                    "invalid locks",
                )?;
                let peak = day["peak_rss_bytes"].as_u64().ok_or("peak")?.max(rss);
                require(peak <= 8 << 30, "peak")?;
                let fast = wall < 600. && peak < 4 << 30;
                if arm == "B" {
                    meets &= fast;
                }
                row["fast_limits"] = json!(fast);
                // v1_queue_lock.rs records host clock durations independently of the physical lock trace.
                row["locks_sha256"] = json!(file_sha(&dir.join("locks.json"))?);
                for field in ["scan_s", "graph_s", "audit_s"] {
                    let elapsed = locks
                        .as_object_mut()
                        .ok_or("locks")?
                        .remove(field)
                        .ok_or("missing lock timing")?;
                    require(
                        elapsed.as_f64().is_some_and(|v| v >= 0.),
                        "invalid lock timing",
                    )?;
                    row[field] = elapsed;
                }
                let current = (normalized(day)?, locks);
                require(
                    baseline.get_or_insert_with(|| current.clone()) == &current,
                    "physical day/lock mismatch",
                )?;
            } else {
                let city = input.split_whitespace().next().ok_or("missing city")?;
                require(
                    cities.lines().any(|line| line == format!("{city}  {item}")),
                    "map input drift",
                )?;
                row["city_sha256"] = json!(city);
                require(row["sha"] == expected, "map output mismatch")?;
                row["inner_s"] = read_json(&dir.join("stdout"))?["wall_s"].clone();
            }
            if arm != "P" {
                times[usize::from(arm == "B")][i / 2] = wall;
            }
            runs.push(row);
        }
        for k in 0..2 {
            totals[k] += median(times[k]);
        }
    }
    println!(
        "{}",
        json!({"lane":a[1],"sum_median_wall_s":totals,"all_candidate_slots_within_design_limits":if grid.is_some(){Some(meets)}else{None},"runs":runs})
    );
    Ok(())
}
