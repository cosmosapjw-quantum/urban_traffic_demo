//! Native K11 bounded source-derived preflight; no Python execution path.
use metroflow_headless::akm3::dynamic_carriers::original_preflight as k11;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufWriter, Read, Write},
    path::Path,
    time::Instant,
};
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn digest(p: &str) -> Result<String, String> {
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut b = [0u8; 65536];
    loop {
        let n = f.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        return Err("usage: metroflow-akm3-k11 plan MANIFEST K06 K10 STEP [PLAN] | run MANIFEST K06 K10 STEP END CP PROGRESS [PRIOR_CP] | recover MANIFEST K06 K10 STEP CP".into());
    }
    let cap = k11::address_cap()?;
    let begin = Instant::now();
    let step = a[4].parse().map_err(|_| "invalid step")?;
    let p = k11::build(&read(&a[1])?, &read(&a[2])?, &read(&a[3])?, step)?;
    let prepare_s = begin.elapsed().as_secs_f64();
    let mut v: Value = match a[0].as_str() {
        "plan" if a.len() == 5 || a.len() == 6 => {
            let r = k11::plan_receipt(&p)?;
            if a.len() == 6 {
                let mut w = BufWriter::new(File::create_new(&a[5]).map_err(|e| e.to_string())?);
                serde_json::to_writer(&mut w, &p).map_err(|e| e.to_string())?;
                w.flush().map_err(|e| e.to_string())?;
                w.get_ref().sync_all().map_err(|e| e.to_string())?;
            }
            r
        }
        "run" if a.len() == 8 || a.len() == 9 => {
            let cp = Path::new(&a[6]);
            let prior = a.get(8).map(Path::new);
            let mut r = k11::execute_prefix(
                p,
                a[5].parse().map_err(|_| "invalid end")?,
                cp,
                prior,
                Path::new(&a[7]),
                true,
            )?;
            r["checkpoint_sha256"] = json!(digest(&a[6])?);
            r
        }
        "recover" if a.len() == 6 => {
            let mut r = k11::recover(p, Path::new(&a[5]))?;
            r["checkpoint_sha256"] = json!(digest(&a[5])?);
            r
        }
        _ => return Err("invalid K11 command".into()),
    };
    v["prepare_s"] = json!(prepare_s);
    v["total_s"] = json!(begin.elapsed().as_secs_f64());
    v["address_space_limit_bytes"] = json!(cap);
    v["release_accepted"] = json!(false);
    v["original_v03"] = json!("BLOCKED_UNCHANGED");
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
