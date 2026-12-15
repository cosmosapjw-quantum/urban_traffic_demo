//! Historical frozen prediction comparison; preserve byte identity of each JSONL row.
use super::Res;
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn n(v: &Value) -> Res<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("finite number required".into())
}
fn req(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn one(f: &Path, pred: &Value) -> Res<Vec<(String, Value, Value)>> {
    let name = f.file_name().and_then(|x| x.to_str()).ok_or("filename")?;
    let mut rd = BufReader::new(fs::File::open(f)?);
    let mut line = vec![];
    let mut out = vec![];
    loop {
        line.clear();
        if rd.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let r: Value = serde_json::from_slice(&line)?;
        if r["phase"] != "validated" || r.get("physical").is_none() {
            continue;
        }
        let t = n(&r["time_s"])?;
        req(t >= 0. && t < i64::MAX as f64, "time domain")?;
        let t = (t as i64).to_string();
        let Some(p) = pred["predictions"].get(&t) else {
            continue;
        };
        let d = &r["physical"];
        req(
            d["city_identity"] == pred["city"] && d["schedule_identity"] == pred["schedule"],
            "frozen identity",
        )?;
        let s = &d["service"];
        req(
            n(&s["bus_road_vehicles"])? == 0.
                && n(&s["freight_completed_vehicles"])? == 0.
                && t.parse::<i64>()? < 32400,
            "scope",
        )?;
        let buses = n(&s["completed_bus_vehicles"])?;
        let a = n(&s["road_released_veh"])?;
        let b = n(&s["road_completed_veh"])?;
        let mut m = BTreeMap::new();
        for (k, v) in [
            ("car_admitted_veh", a - buses),
            ("car_exited_veh", b - buses),
            ("car_subsystem_stock_veh", a - b),
        ] {
            let y = n(&p[k])?;
            req(
                v != 0. && v.is_finite() && (y / v - 1.).is_finite() && (y - v).is_finite(),
                "undefined relative error",
            )?;
            m.insert(
                k,
                json!({"predicted":y,"observed":v,"delta":y-v,"relative_error":y/v-1.}),
            );
        }
        out.push((
            t,
            json!(m),
            json!({"file":name,"native_phase":r["phase"],"completed_single_segment_buses":buses,
            "physical_row_sha256":sha(&line),"native_wall_s":r["wall_s"]}),
        ));
    }
    Ok(out)
}
pub fn run(pred: &Path, files: &[PathBuf]) -> Res<Value> {
    let bytes = fs::read(pred)?;
    let h = sha(&bytes);
    req(
        h == "7ff4d01b8dcd596723a56efa00cba5a9def0c8557fc636e93fc6900c2cd4625d",
        "frozen prediction hash",
    )?;
    let pred: Value = serde_json::from_slice(&bytes)?;
    let runs = files
        .par_iter()
        .map(|p| one(p, &pred))
        .collect::<Res<Vec<_>>>()?;
    let mut out = BTreeMap::<String, Value>::new();
    for r in runs {
        for (t, m, receipt) in r {
            let x = out
                .entry(t)
                .or_insert_with(|| json!({"metrics":m,"receipts":[]}));
            req(x["metrics"] == m, "inconsistent observations")?;
            x["receipts"]
                .as_array_mut()
                .ok_or("receipt list")?
                .push(receipt);
        }
    }
    let missing = pred["predictions"]
        .as_object()
        .ok_or("predictions")?
        .keys()
        .filter(|k| !out.contains_key(*k))
        .collect::<Vec<_>>();
    Ok(
        json!({"frozen_sha256":h,"scope":"native diagnostic internal-policy arm, not original release acceptance","scored":out,"prediction_only":missing}),
    )
}
