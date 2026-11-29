//! Native measured K10 window. Counting allocator is opt-in for separate instrumentation.
use metroflow_headless::akm3::dynamic_carriers::connected_scale as k09;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs::{File, OpenOptions},
    io::{BufWriter, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};
struct Count;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static REALLOCS: AtomicU64 = AtomicU64::new(0);
static REQUESTED: AtomicU64 = AtomicU64::new(0);
#[global_allocator]
static ALLOC: Count = Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() && TRACK.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            REQUESTED.fetch_add(l.size() as u64, Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() && TRACK.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            REQUESTED.fetch_add(l.size() as u64, Relaxed);
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let p = unsafe { System.realloc(p, l, n) };
        if !p.is_null() && TRACK.load(Relaxed) {
            REALLOCS.fetch_add(1, Relaxed);
            REQUESTED.fetch_add(n as u64, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
    }
}
fn probe() -> [u64; 3] {
    [
        ALLOCS.load(Relaxed),
        REALLOCS.load(Relaxed),
        REQUESTED.load(Relaxed),
    ]
}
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
fn pin(path: &str, expect: &str) -> Result<(), String> {
    if digest(path)? != expect {
        return Err(format!("input identity: {path}"));
    }
    Ok(())
}
fn raw(e: &k09::Execution, path: &str) -> Result<u64, String> {
    let f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::with_capacity(65536, f);
    serde_json::to_writer(&mut w, e).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    w.get_ref().sync_all().map_err(|e| e.to_string())?;
    Ok(w.get_ref().metadata().map_err(|e| e.to_string())?.len())
}
fn reference(raw: &[u8], cfg: k09::Config) -> Result<Value, String> {
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let c = serde_json::to_value(cfg).map_err(|e| e.to_string())?;
    let row = m["arms"]
        .as_array()
        .ok_or("K09 arms")?
        .iter()
        .find(|a| a["summary"]["config"] == c)
        .ok_or("unregistered K09 config")?;
    Ok(row.clone())
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let [mode, g, k08, k09, n, dt, stress, variant, workers, out, cp] = a.as_slice() else {
        return Err("usage: metroflow-akm3-k10 run|resume MANIFEST K08 K09 N STEP STRESS VARIANT THREADS RAW_OR_- CP_OR_-".into());
    };
    if !matches!(mode.as_str(), "run" | "resume") {
        return Err("operation".into());
    }
    let track = std::env::var_os("K10_ALLOC").is_some_and(|x| x == "1");
    TRACK.store(track, Relaxed);
    let begin = Instant::now();
    pin(
        k08,
        "7b96562f67c1ee615363debf116b08ed034077d75b2ccf8006e5a994ac068e76",
    )?;
    pin(
        k09,
        "e3bd8eaf415dbb24ff810a62241231a6834ed422519e13db9fc1870718049fc1",
    )?;
    let cfg = k09::Config {
        population: n.parse().map_err(|_| "population")?,
        step: dt.parse().map_err(|_| "step")?,
        stress: stress.parse().map_err(|_| "stress")?,
    };
    let prior = reference(&read(k09)?, cfg)?;
    let o = k09::EconomyOptions::named(variant, workers.parse().map_err(|_| "workers")?)?;
    let p = k09::build(cfg, &read(g)?)?;
    let pool = if o.parallel_snapshot {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(o.threads)
                .build()
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let prep = begin.elapsed().as_secs_f64();
    let path = (cp != "-").then(|| Path::new(cp));
    if mode == "resume" && path.is_none() {
        return Err("resume requires checkpoint".into());
    }
    let measure = track.then_some(probe as fn() -> [u64; 3]);
    let run = || {
        k09::execute_economy_probed(
            p,
            o,
            if mode == "run" { path } else { None },
            if mode == "resume" { path } else { None },
            true,
            measure,
        )
    };
    let e = if let Some(p) = pool {
        p.install(run)?
    } else {
        run()?
    };
    let a = k09::receipt(&e.execution)?;
    let want = &prior["summary"];
    if a["physical_sha256"] != want["physical_sha256"]
        || a["input_sha256"] != want["input_sha256"]
        || a["snapshots"] != want["snapshots"]
    {
        return Err("K10 exact K09 state or snapshot mismatch".into());
    }
    let t = Instant::now();
    let raw_bytes = if out == "-" {
        0
    } else {
        raw(&e.execution, out)?
    };
    let output_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let cp_hash = if cp == "-" { None } else { Some(digest(cp)?) };
    if let Some(h) = &cp_hash {
        let name = prior["name"].as_str().ok_or("prior name")?;
        if prior["files"][format!("{name}-am.json")]["raw_sha256"].as_str() != Some(h) {
            return Err("checkpoint bytes differ from K09".into());
        }
    }
    let cp_bytes = if cp == "-" {
        0
    } else {
        std::fs::metadata(cp).map_err(|e| e.to_string())?.len()
    };
    let raw_hash = if out == "-" { None } else { Some(digest(out)?) };
    let hash_io_s = t.elapsed().as_secs_f64();
    let total = begin.elapsed().as_secs_f64();
    let allocation = if track { Some(probe()) } else { None };
    TRACK.store(false, Relaxed);
    let v = json!({"schema":"metroflow_akm3_k10_trial_v0","status":"EXACT_K09_PHYSICS","model_identity":"akm3-k10-matched-economy-v0","variant":variant,"options":o,"threads":o.threads,"config":cfg,
 "same_physics":true,"same_snapshots":true,"checkpoint_sha256":cp_hash,"checkpoint_bytes":cp_bytes,"raw_sha256":raw_hash,"raw_bytes":raw_bytes,
 "preparation_s":prep,"window_s":e.wall_s,"output_s":output_s,"hash_io_s":hash_io_s,"total_s":total,"economy":e.economy,"road_work":e.execution.work,"index_work":e.execution.index_work,
 "allocation_instrumented":track,"allocation_total_alloc_realloc_requested_bytes":allocation,"physical_sha256":a["physical_sha256"],"input_sha256":a["input_sha256"],"snapshots":a["snapshots"],
 "original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0});
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
