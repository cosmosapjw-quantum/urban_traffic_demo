//! Historical phase-receiving report, streaming per file with deterministic reduction.
use super::Res;
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};
fn req(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn vals(line: &str, out: &mut Vec<f64>) -> Res<()> {
    out.clear();
    for v in line.split_whitespace().skip(1) {
        let x = v.parse::<f64>()?;
        req(x.is_finite(), "nonfinite phase field")?;
        out.push(x);
    }
    Ok(())
}
fn one(path: &Path) -> Res<(String, Value)> {
    let mut rd = BufReader::new(File::open(path)?);
    let mut line = String::new();
    let mut first: Option<[f64; 3]> = None;
    let mut v = Vec::with_capacity(12);
    let mut last = None;
    let mut end = None;
    let mut max_ledger = f64::NEG_INFINITY;
    loop {
        line.clear();
        if rd.read_line(&mut line)? == 0 {
            break;
        }
        if line.starts_with("snap ") {
            vals(&line, &mut v)?;
            req(
                v.len() >= 10 && v[7] < 1e-7 && (0. ..=1. + 1e-9).contains(&v[9]),
                "phase snapshot ledger/storage",
            )?;
            max_ledger = max_ledger.max(v[7]);
            if first.is_none() {
                first = Some([v[2], v[3], v[6]]);
            }
            last = Some(([v[0], v[4], v[5], v[6], v[9]], v.len()));
        } else if line.starts_with("end ") {
            req(end.is_none(), "multiple phase end rows")?;
            vals(&line, &mut v)?;
            req(v.len() >= 5, "phase end width")?;
            end = Some([v[1], v[2], v[3], v[4], v[v.len() - 1]]);
        }
    }
    let (f, width) = last.ok_or("phase snapshots missing")?;
    let o = first.ok_or("phase onset missing")?;
    let e = end.ok_or("phase end missing")?;
    req(
        width == 12
            && f[0] == 86400.
            && e.len() >= 5
            && (f[1] - 57095.9403264).abs() < 1e-6
            && f[2].abs() < 1e-7
            && f[3].abs() < 1e-7,
        "historical phase full-day scope",
    )?;
    req(
        e[0] >= 0. && e[1] >= 0. && e[0] < u64::MAX as f64 && e[1] < u64::MAX as f64,
        "event count domain",
    )?;
    let t = fs::read_to_string(path.with_extension("time"))?;
    let t = t.trim_end();
    let (wall, rss) = t.split_once(" peak_rss_kib=").ok_or("phase time format")?;
    let wall = wall.strip_prefix("wall_s=").ok_or("wall field")?;
    req(
        !wall.is_empty()
            && wall.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            && !rss.is_empty()
            && rss.bytes().all(|c| c.is_ascii_digit()),
        "phase time tokens",
    )?;
    let wall = wall.parse::<f64>()?;
    req(wall.is_finite(), "finite wall")?;
    let rss = rss.parse::<u64>()?;
    Ok((
        path.file_stem()
            .and_then(|v| v.to_str())
            .ok_or("phase filename")?
            .into(),
        json!({
        "complete_veh":f[1],"active_veh":f[2],"max_ledger_error":max_ledger,"peak_storage_fraction":f[4],
        "receiving_wait_veh_s":e[3],"trip_time_veh_s":e[4],"service_wait_veh_s":e[2],
        "events":e[1] as u64,"initial_batches":e[0] as u64,"onset_admitted":o[0],"onset_exited":o[1],
        "onset_stock":o[2],"wall_s":wall,"peak_rss_kib":rss}),
    ))
}
pub fn run(paths: &[PathBuf]) -> Res<Value> {
    let rows = paths.par_iter().map(|p| one(p)).collect::<Res<Vec<_>>>()?;
    Ok(json!(rows.into_iter().collect::<BTreeMap<_, _>>()))
}
