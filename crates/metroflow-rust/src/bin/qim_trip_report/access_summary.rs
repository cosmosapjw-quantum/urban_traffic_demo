//! Historical access-resolved projection report; original strict source gate retained.
use super::Res;
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};
fn req(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn number(v: &Value) -> Res<f64> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or("invalid metadata number".into())
}
fn close(a: f64, b: f64) -> Res<()> {
    req((a - b).abs() <= 1e-6, "historical mass closure")
}
fn sha(p: &Path) -> Res<String> {
    let mut r = BufReader::new(File::open(p)?);
    let mut h = Sha256::new();
    let mut b = vec![0u8; 65536];
    loop {
        let n = r.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn exact_uint(x: f64) -> Res<u64> {
    req(
        x.is_finite() && x >= 0. && x.fract() == 0. && x <= 9007199254740992.,
        "integer event/count field",
    )?;
    Ok(x as u64)
}
fn timing(p: &Path) -> Res<(f64, u64)> {
    let t = fs::read_to_string(p)?;
    let (w, r) = t
        .trim_end()
        .split_once(" peak_rss_kib=")
        .ok_or("time fields")?;
    let w = w.strip_prefix("wall_s=").ok_or("wall field")?;
    req(
        !w.is_empty()
            && w.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            && !r.is_empty()
            && r.bytes().all(|c| c.is_ascii_digit()),
        "time tokens",
    )?;
    let w = w.parse::<f64>()?;
    req(w.is_finite() && w >= 0., "wall finite")?;
    Ok((w, r.parse()?))
}
fn one(p: &Path, expected: &[f64; 3], names: &[Value]) -> Res<Value> {
    let name = p.file_name().and_then(|x| x.to_str()).ok_or("file name")?;
    let n = name
        .strip_prefix("access")
        .and_then(|x| x.strip_suffix(".txt"))
        .ok_or("file grammar")?;
    let (mesh, horizon) = n.split_once('_').ok_or("mesh horizon")?;
    req(
        !mesh.is_empty()
            && !horizon.is_empty()
            && mesh.bytes().all(|b| b.is_ascii_digit())
            && horizon.bytes().all(|b| b.is_ascii_digit()),
        "mesh/horizon digits",
    )?;
    let mesh = mesh.parse::<u64>()?;
    let horizon = horizon.parse::<u64>()?;
    let mut rd = BufReader::new(File::open(p)?);
    let mut line = String::new();
    let mut v = Vec::with_capacity(16);
    let mut snaps = BTreeMap::<u64, [f64; 16]>::new();
    let mut classes = BTreeMap::<(u64, u64), [f64; 11]>::new();
    let mut end = None;
    loop {
        line.clear();
        if rd.read_line(&mut line)? == 0 {
            break;
        }
        let mut it = line.split_whitespace();
        let tag = it.next().ok_or("empty phase row")?;
        v.clear();
        for x in it {
            let x = x.parse::<f64>()?;
            req(x.is_finite(), "finite historical row")?;
            v.push(x);
        }
        match tag {
            "snap" => {
                req(v.len() == 16, "snap width")?;
                let t = exact_uint(v[0])?;
                req(
                    v[7].abs() <= 1e-6
                        && v[14].abs() <= 1e-6
                        && (-1e-9..=1. + 1e-9).contains(&v[9])
                        && (-1e-9..=1. + 1e-9).contains(&v[15]),
                    "snap bounds",
                )?;
                close(v[1], v[4] + v[5])?;
                close(v[2] - v[3], v[6])?;
                req(
                    snaps.insert(t, v.as_slice().try_into()?).is_none(),
                    "duplicate snap",
                )?;
            }
            "class" => {
                req(v.len() == 11, "class width")?;
                let t = exact_uint(v[0])?;
                let c = exact_uint(v[1])?;
                req(c < 3, "class range")?;
                close(v[2], expected[c as usize])?;
                close(v[3], v[6] + v[7])?;
                close(v[4] - v[5], v[8])?;
                req(v[9].abs() <= 1e-6, "class closure")?;
                req(
                    classes.insert((t, c), v.as_slice().try_into()?).is_none(),
                    "duplicate class",
                )?;
            }
            "end" => {
                req(v.len() == 9 && end.is_none(), "end width/count")?;
                end = Some(<[f64; 9]>::try_from(v.as_slice())?);
            }
            "purpose" => req(v.len() == 3 && v.iter().all(|&x| x >= 0.), "purpose row")?,
            _ => return Err("unknown historical row".into()),
        }
    }
    req(
        snaps.keys().next_back() == Some(&horizon) && classes.len() == 3 * snaps.len(),
        "horizon/class census",
    )?;
    let e = end.ok_or("missing end")?;
    let mut mass = 0f64;
    let mut meter = 0f64;
    for (&t, s) in &snaps {
        for (i, j) in [(1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)] {
            let mut sum = 0.;
            for c in 0..3 {
                sum += classes.get(&(t, c)).ok_or("class missing")?[j];
            }
            close(s[i], sum)?;
        }
        mass = mass.max(s[7].abs());
        meter = meter.max(s[14].abs());
    }
    for c in classes.values() {
        mass = mass.max(c[9].abs());
    }
    let (wall, rss) = timing(&p.with_extension("time"))?;
    let s = snaps.get(&horizon).ok_or("last snapshot")?;
    let total = expected.iter().sum::<f64>();
    let mut pc = vec![];
    for c in 0..3 {
        let v = classes.get(&(horizon, c)).ok_or("final class")?;
        pc.push(json!({"class_name":names[c as usize],"expected":v[2],"completed":v[6],"active":v[7],"trip_seconds":v[10]}));
    }
    Ok(
        json!({"mesh_s":mesh,"horizon_s":horizon,"wall_s":wall,"peak_rss_kib":rss,"expected_total":total,
        "released":s[1],"admitted":s[2],"exited":s[3],"completed":s[4],"active":s[5],"road_stock":s[6],
        "max_mass_error":mass,"max_meter_error":meter,"max_storage_ratio":s[9],"max_receiving_ratio":s[15],
        "storage_blocks":exact_uint(s[12])?,"rate_blocks":exact_uint(s[13])?,"waiting_veh_s":e[3],"blocked_veh_s":e[4],"event_count":exact_uint(e[2])?,
        "veh_trip_seconds":e[8],"full_day_all_projected_trips_completed":horizon==86400&&(s[4]-total).abs()<1e-6&&s[5].abs()<1e-6,"per_class":pc}),
    )
}
pub fn run(meta_path: &Path, dir: &Path, strict: bool) -> Res<Value> {
    let meta: Value = serde_json::from_reader(BufReader::new(File::open(meta_path)?))?;
    if strict {
        for (name, key) in [
            ("network.txt", "network_sha256"),
            ("passages.txt", "passages_sha256"),
        ] {
            req(
                sha(&dir.join("access").join(name))? == meta[key].as_str().ok_or("source hash")?,
                "source hash mismatch",
            )?;
        }
    } else {
        eprintln!("ARCHIVED_REPORT_ONLY: original network/passages bytes not checked; metadata hashes are historical");
    }
    let names = meta["classes"].as_array().ok_or("metadata classes")?;
    req(
        names.len() == 3 && names.iter().all(|x| x.is_string()),
        "three classes",
    )?;
    let mut ex = [0.; 3];
    for (i, n) in names.iter().enumerate() {
        ex[i] = number(&meta["expected_vehicle_trips"][n.as_str().unwrap()])?;
    }
    let mut files = Vec::<PathBuf>::new();
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.file_name()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.starts_with("access") && x.ends_with(".txt") && x.contains('_'))
        {
            files.push(p);
        }
    }
    files.sort();
    req(!files.is_empty(), "no access text files")?;
    let rows = files
        .par_iter()
        .map(|p| one(p, &ex, names))
        .collect::<Res<Vec<_>>>()?;
    Ok(
        json!({"scope":"fixed-route access-resolved three-class projection; not native V03",
        "input_sha256":meta["network_sha256"],"passages_sha256":meta["passages_sha256"],"runs":rows}),
    )
}
