//! Standalone two-speed runner and matched benchmark. Python is not used.
use metroflow_headless::receipt;
use metroflow_headless::two_speed::*;
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};
struct Count;
static MEASURE: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
#[global_allocator]
static A: Count = Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if MEASURE.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(l.size() as u64, Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        if MEASURE.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(l.size() as u64, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let p = System.realloc(p, l, n);
        if MEASURE.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(n as u64, Relaxed);
        }
        p
    }
}
fn hash(v: &impl serde::Serialize) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(err)?)
    ))
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn write(path: &Path, v: &Value) -> Result<()> {
    let f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(err)?;
    serde_json::to_writer_pretty(f, v).map_err(err)
}
fn read_spec(path: &Path) -> Result<Spec> {
    if fs::metadata(path).map_err(err)?.len() > 128 * 1024 * 1024 {
        return Err("input JSON exceeds 128 MiB".into());
    }
    serde_json::from_reader(std::io::BufReader::new(fs::File::open(path).map_err(err)?))
        .map_err(err)
}
fn run(spec: &Spec, k: Kernel, history: bool) -> Result<Value> {
    let begin = Instant::now();
    let model = Model::new(spec.links.clone(), spec.groups.clone(), spec.config.clone())?;
    let mut s = model.seeded(spec.initial.as_ref())?;
    let mut w = model.workspace();
    if spec.sample_every == 0 || spec.frames.is_empty() || spec.frames.iter().any(|f| f.repeat == 0)
    {
        return Err("invalid sample or frame repeat".into());
    }
    let ticks = spec.frames.iter().try_fold(0usize, |a, x| {
        a.checked_add(x.repeat).ok_or("tick overflow")
    })?;
    if ticks > 2_000_000 {
        return Err("two-speed tick limit".into());
    }
    let prep = begin.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut snapshots = Vec::new();
    let (mut maxerr, mut peak, mut maxjump, mut sumjump) = (0f64, 0f64, 0f64, 0f64);
    for f in &spec.frames {
        for _ in 0..f.repeat {
            let old = if history && s.tick % spec.config.route_every as u64 == 0 {
                Some(s.shares.clone())
            } else {
                None
            };
            model.step(&mut s, &mut w, f, k)?;
            if history {
                let d = model.diagnostics(&s);
                maxerr = maxerr.max(d.mass_error.abs()).max(d.max_group_mass_error);
                peak = peak.max(
                    d.occupancy
                        .iter()
                        .zip(&spec.links)
                        .map(|(n, e)| n / e.storage_veh)
                        .fold(0f64, f64::max),
                );
                if let Some(old) = old {
                    let at = (s.tick - 1) as f64 * spec.config.dt;
                    if at != 200. && at != 400. {
                        let v = old
                            .iter()
                            .zip(&s.shares)
                            .map(|(a, b)| (a - b).abs())
                            .fold(0f64, f64::max);
                        maxjump = maxjump.max(v);
                        sumjump += v;
                    }
                }
                if s.tick % spec.sample_every as u64 == 0 || s.tick == ticks as u64 {
                    snapshots.push(d);
                }
            }
        }
    }
    let elapsed = t.elapsed().as_secs_f64();
    let final_d = model.diagnostics(&s);
    let h = hash(&s)?;
    Ok(
        json!({"schema":"metroflow_two_speed_native_v1","status":"EXECUTED_SCOPED","contract":"active_meso_two_speed_cohorts_v1","implementation":"rust_flat_soa_v1","scope":"legacy two-speed residence-stage closure, not AKM3 rank or original V03","original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"python_runtime_dependency":"none","name":spec.name,"kernel":k,"input_sha256":hash(spec)?,"state_sha256":h,"fingerprint":h,"fingerprint_contract":"Rust flat state SHA256; not legacy Python JSON bytes","dt":spec.config.dt,"steps":s.tick,"state_values":model.state_values(),"stage_count":model.stages(),"state_scalar_payload_bytes":8*model.state_values(),"compile_s":prep,"elapsed_s":elapsed,"wall_s":begin.elapsed().as_secs_f64(),"peak_rss_bytes":receipt::peak_rss_bytes(),"work":w.work,"routes":model.route_names(),"route_indices":model.routes(),"group_completed":s.completed,"final":final_d,"final_state":s,"history":snapshots,"peak_storage_ratio":peak,"max_mass_error":maxerr,"max_regular_share_jump":maxjump,"sum_regular_share_changes":sumjump}),
    )
}
fn link(key: &str, tail: &str, head: &str, l: f64, v: f64, c: f64, s: f64) -> Link {
    Link {
        key: key.into(),
        tail: tail.into(),
        head: head.into(),
        length_m: l,
        speed_mps: v,
        capacity_vps: c,
        storage_veh: s,
    }
}
fn group(name: &str, o: &str, d: &str, v: f64, a: f64, b: f64) -> Group {
    Group {
        name: name.into(),
        origin: o.into(),
        destination: d.into(),
        desired_speed_mps: v,
        acceleration_rate: a,
        braking_rate: b,
    }
}
fn frame(a: Vec<f64>, scales: Vec<f64>, green: Vec<bool>, repeat: usize) -> Frame {
    Frame {
        arrivals: a,
        scales,
        green,
        repeat,
    }
}
fn diamond(dt: f64, policy: &str, closure: bool, count: usize, ticks: usize) -> Spec {
    let links = vec![
        link("sa", "s", "a", 150., 15., 0.5, 25.),
        link("at", "a", "t", 300., 15., 0.3, 45.),
        link("sb", "s", "b", 240., 15., 0.5, 35.),
        link("bt", "b", "t", 240., 15., 0.6, 35.),
    ];
    let groups = (0..count)
        .map(|i| {
            let name = if count == 2 {
                if i == 0 {
                    "normal".into()
                } else {
                    "cautious".into()
                }
            } else {
                format!("g{i}")
            };
            if i % 2 == 0 {
                group(&name, "s", "t", 15., 0.2, 0.03)
            } else {
                group(&name, "s", "t", 12., 0.12, 0.04)
            }
        })
        .collect::<Vec<_>>();
    let mut config = Config {
        dt,
        route_every: (10. / dt).round().max(1.) as usize,
        max_paths: 2,
        max_state_values: 2_000_000,
        ..Config::default()
    };
    if policy == "greedy" {
        config.temperature_s = 0.01;
        config.cost_tau_s = 0.01;
        config.choice_tau_s = 0.01;
    }
    let mut frames = Vec::new();
    // Compact constant inputs; only closure/demand boundary changes make a frame.
    let mut i = 0;
    while i < ticks {
        let t = i as f64 * dt;
        let closed = closure && (200. ..400.).contains(&t);
        let on = t < 600.;
        let mut j = i + 1;
        while j < ticks {
            let t = j as f64 * dt;
            if (closure && (200. ..400.).contains(&t)) != closed || (t < 600.) != on {
                break;
            }
            j += 1;
        }
        frames.push(frame(
            (0..count)
                .map(|g| {
                    if on {
                        (if g % 2 == 0 { 0.45 } else { 0.2 }) * dt * 2. / count as f64
                    } else {
                        0.
                    }
                })
                .collect(),
            vec![1., if closed { 0. } else { 1. }, 1., 1.],
            vec![true; 4],
            j - i,
        ));
        i = j;
    }
    Spec {
        name: format!("diamond_{dt}_{policy}_{closure}_{count}"),
        links,
        groups,
        config,
        frames,
        sample_every: (5. / dt).round().max(1.) as usize,
        initial: None,
    }
}
fn benchmark(
    groups: usize,
    ticks: usize,
    repeats: usize,
    k: Kernel,
    threads: usize,
) -> Result<Value> {
    if groups < 2 || groups > 2048 || ticks < 2 || ticks > 10000 || repeats == 0 || repeats > 10 {
        return Err("benchmark bound".into());
    }
    let spec = diamond(1., "relaxed", true, groups, ticks);
    let m = Model::new(spec.links.clone(), spec.groups.clone(), spec.config.clone())?;
    let mut times = vec![];
    let mut want = None;
    let mut work = None;
    let mut final_state = None;
    for _ in 0..repeats {
        let mut s = m.initial();
        let mut w = m.workspace();
        let t = Instant::now();
        for f in &spec.frames {
            for _ in 0..f.repeat {
                m.step(&mut s, &mut w, f, k)?;
            }
        }
        times.push(t.elapsed().as_secs_f64());
        let h = hash(&s)?;
        if want.as_ref().is_some_and(|x| x != &h) {
            return Err("non-deterministic benchmark".into());
        }
        want = Some(h);
        work = Some(w.work);
        final_state = Some(s);
    }
    // Measure allocations separately from the timing arm. Include first tick and
    // distinguish full window from the last steady frame after a warmup.
    let mut s = m.initial();
    let mut w = m.workspace();
    let mut warm = 0;
    let mut all = 0;
    let mut late = 0;
    CALLS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    MEASURE.store(true, Relaxed);
    let mut allocs = 0;
    let mut bytes = 0;
    let mut late_allocs = 0;
    let mut late_bytes = 0;
    let res = (|| -> Result<()> {
        for f in &spec.frames {
            for _ in 0..f.repeat {
                m.step(&mut s, &mut w, f, k)?;
                all += 1;
                if all == ticks / 2 {
                    warm = all;
                    allocs = CALLS.load(Relaxed);
                    bytes = BYTES.load(Relaxed);
                }
            }
        }
        Ok(())
    })();
    MEASURE.store(false, Relaxed);
    res?;
    let total_allocs = CALLS.load(Relaxed);
    let total_bytes = BYTES.load(Relaxed);
    if warm > 0 {
        late = all - warm;
        late_allocs = total_allocs - allocs;
        late_bytes = total_bytes - bytes;
    }
    if hash(&s)? != want.as_ref().unwrap().as_str() {
        return Err("allocator probe differs".into());
    }
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    let med = sorted[sorted.len() / 2];
    Ok(
        json!({"schema":"metroflow_two_speed_bench_v1","status":"MEASURED","model_identity":"active_meso_two_speed_cohorts_v1:rust_flat_soa_v1","kernel":k,"threads":threads,"groups":groups,"ticks":ticks,"state_values":m.state_values(),"stage_count":m.stages(),"base_cost_values":m.base_cost_values(),"uncompressed_base_cost_values":m.group_count()*spec.links.len(),"spec":spec,"input_sha256":hash(&spec)?,"state_sha256":want,"times_s":times,"median_s":med,"work":work,"final":m.diagnostics(final_state.as_ref().unwrap()),"final_legacy_state":m.legacy_view(final_state.as_ref().unwrap()),"allocations":{"calls_in_tick_window":total_allocs,"requested_bytes_in_tick_window":total_bytes,"late_ticks":late,"late_calls":late_allocs,"late_requested_bytes":late_bytes,"scope":"allocator counter, separate same-state run, after state/workspace construction, includes worker allocations while enabled"},"peak_rss_bytes":receipt::peak_rss_bytes(),"release_accepted":false,"original_v03":"BLOCKED_UNCHANGED","python_runtime_dependency":"none"}),
    )
}
fn batch_bench(
    groups: usize,
    ticks: usize,
    cases: usize,
    repeats: usize,
    k: Kernel,
    threads: usize,
) -> Result<Value> {
    if groups < 2
        || groups > 512
        || ticks < 2
        || ticks > 2000
        || cases < 2
        || cases > 64
        || repeats == 0
        || repeats > 10
    {
        return Err("batch benchmark bound".into());
    }
    let specs: Vec<_> = (0..cases)
        .map(|i| {
            let mut x = diamond(
                1.,
                if i % 2 == 0 { "relaxed" } else { "greedy" },
                i % 3 == 0,
                groups,
                ticks,
            );
            x.name = format!("batch_{i}");
            for f in &mut x.frames {
                for a in &mut f.arrivals {
                    *a *= 1. + i as f64 / 32.;
                }
            }
            x
        })
        .collect();
    let models: Vec<Model> = specs
        .iter()
        .map(|s| Model::new(s.links.clone(), s.groups.clone(), s.config.clone()))
        .collect::<Result<_>>()?;
    let mut times = vec![];
    let mut want: Option<Vec<String>> = None;
    for _ in 0..repeats {
        let t = Instant::now();
        let outputs: Vec<Result<State>> = models
            .par_iter()
            .zip(&specs)
            .map(|(m, spec)| {
                let mut state = m.initial();
                let mut w = m.workspace();
                for f in &spec.frames {
                    for _ in 0..f.repeat {
                        m.step(&mut state, &mut w, f, k)?;
                    }
                }
                Ok(state)
            })
            .collect();
        let elapsed = t.elapsed().as_secs_f64();
        let h = outputs
            .into_iter()
            .map(|v| hash(&v?))
            .collect::<Result<Vec<_>>>()?;
        if want.as_ref().is_some_and(|x| x != &h) {
            return Err("batch nondeterministic result".into());
        }
        want = Some(h);
        times.push(elapsed);
    }
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    Ok(
        json!({"schema":"metroflow_two_speed_batch_v1","status":"MEASURED","scope":"independent physical experiments, indexed Rayon, no replicated city scaling claim","groups_per_case":groups,"ticks_per_case":ticks,"cases":cases,"repeats":repeats,"threads":threads,"kernel":k,"input_sha256":hash(&specs)?,"ordered_state_sha256":want,"times_s":times,"median_s":sorted[sorted.len()/2],"peak_rss_bytes":receipt::peak_rss_bytes(),"python_runtime_dependency":"none","release_accepted":false}),
    )
}
fn suite(map: Option<&Path>, k: Kernel) -> Result<Value> {
    let mut diamonds = vec![];
    let mut responses = vec![];
    for dt in [2., 1., 0.5] {
        let mut v = run(
            &diamond(dt, "relaxed", true, 2, (1500. / dt) as usize),
            k,
            true,
        )?;
        v["policy"] = json!("relaxed");
        v["closure"] = json!(true);
        diamonds.push(v);
    }
    for policy in ["greedy", "relaxed"] {
        let mut v = run(&diamond(1., policy, false, 2, 1500), k, true)?;
        v["policy"] = json!(policy);
        v["closure"] = json!(false);
        responses.push(v);
    }
    let mut service = vec![];
    for rate in [0.02, 0.05, 0.07, 0.15] {
        for dt in [10., 5., 2.5, 1.] {
            for signal in [false, true] {
                let model = Model::new(
                    vec![link("e", "s", "t", 1500., 15., rate, 225.)],
                    vec![group("g", "s", "t", 15., 0.2, 0.)],
                    Config {
                        dt,
                        ..Config::default()
                    },
                )?;
                let mut s = model.seeded(Some(&Initial {
                    ready: vec![160.],
                    released: vec![160.],
                }))?;
                let mut w = model.workspace();
                let mut red_leak = 0.;
                for i in 0..(600. / dt) as usize {
                    let green = !signal || (i as f64 * dt) % 60. < 30.;
                    let old = s.completed[0];
                    model.step(
                        &mut s,
                        &mut w,
                        &frame(vec![0.], vec![1.], vec![green], 1),
                        k,
                    )?;
                    if !green {
                        red_leak += s.completed[0] - old;
                    }
                }
                let expected = rate * 600. * if signal { 0.5 } else { 1. };
                let error = s.completed[0] - expected;
                if error.abs() >= 1e-9 || red_leak != 0. {
                    return Err("service oracle mismatch".into());
                }
                service.push(json!({"rate_vps":rate,"dt":dt,"signal":signal,"completed":s.completed[0],"expected":expected,"error":error,"red_leak":red_leak}));
            }
        }
    }
    let mut workload = vec![];
    for mass in [1000., 10000., 100000.] {
        let mut spec = diamond(1., "relaxed", false, 2, 400);
        spec.frames = vec![
            frame(vec![mass * 0.7, mass * 0.3], vec![1.; 4], vec![true; 4], 1),
            frame(vec![0.; 2], vec![1.; 4], vec![true; 4], 399),
        ];
        let mut times = vec![];
        let mut last = Value::Null;
        for _ in 0..3 {
            last = run(&spec, k, false)?;
            times.push(last["elapsed_s"].as_f64().unwrap());
        }
        let mut sorted = times.clone();
        sorted.sort_by(f64::total_cmp);
        workload.push(json!({"released_mass":mass,"steps":400,"state_values":last["state_values"],"median_elapsed_s":sorted[1],"timings_s":times,"final":last["final"],"state_sha256":last["state_sha256"]}));
    }
    let mut arcs = vec![
        ("s".into(), "a".into(), 0., 100.),
        ("a".into(), "t".into(), 100., 0.),
        ("s".into(), "b".into(), 100., 0.),
        ("b".into(), "t".into(), 0., 100.),
    ];
    let before = wardrop_affine(&arcs, "s", "t", 1., 5000, 1e-8)?;
    arcs.push(("a".into(), "b".into(), 1., 0.));
    let after = wardrop_affine(&arcs, "s", "t", 1., 5000, 1e-8)?;
    let mut v = json!({"schema":"metroflow_two_speed_suite_v1","contract":"aggregate_active_matter_experiments_v1","implementation":"rust_flat_soa_v1","status":"EXECUTED_SCOPED","scope":"native port of historical diamond/service/workload and static affine oracle","diamond":diamonds,"routing_response":responses,"service":service,"workload":workload,"braess_static":{"before":before,"after":after},"python_runtime_dependency":"none","original_v03":"BLOCKED_UNCHANGED","release_accepted":false});
    if let Some(p) = map {
        v["map_integration"] = run(&map_spec(p)?, k, true)?;
    }
    Ok(v)
}
fn map_spec(path: &Path) -> Result<Spec> {
    let m: Value =
        serde_json::from_reader(std::io::BufReader::new(fs::File::open(path).map_err(err)?))
            .map_err(err)?;
    let arr = |k: &str| m[k].as_array().ok_or_else(|| format!("map missing {k}"));
    let num = |v: &Value| {
        v.as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| "map numeric field".to_owned())
    };
    let id = |v: &Value| -> Result<String> {
        if let Some(x) = v.as_str() {
            Ok(x.into())
        } else if v.is_number() {
            Ok(v.to_string())
        } else {
            Err("map ID".into())
        }
    };
    let mut links = vec![];
    let mut chord = None;
    for e in arr("edges")? {
        let (speed, cap, lanes) = match e["hierarchy"].as_str() {
            Some("primary") => (15., 0.8, 2.),
            Some("secondary") => (12., 0.55, 1.),
            Some("local") => (8., 0.35, 1.),
            _ => return Err("unknown map hierarchy".into()),
        };
        let (u, v) = (id(&e["u"])?, id(&e["v"])?);
        let key = id(&e["edge_id"])?;
        let l = num(&e["length_m"])?;
        links.push(link(
            &format!("{key}:{u}>{v}"),
            &u,
            &v,
            l,
            speed,
            cap,
            l * 0.15 * lanes,
        ));
        links.push(link(
            &format!("{key}:{v}>{u}"),
            &v,
            &u,
            l,
            speed,
            cap,
            l * 0.15 * lanes,
        ));
        if e["role"] == "infill_chord" && chord.is_none() {
            chord = Some((u, v));
        }
    }
    let nearest = |c: &Value| -> Result<String> {
        let (x, y) = (num(&c["x_m"])?, num(&c["y_m"])?);
        let mut best = None;
        let mut dist = f64::INFINITY;
        for n in arr("nodes")? {
            let d = (num(&n["x_m"])? - x).powi(2) + (num(&n["y_m"])? - y).powi(2);
            if d < dist {
                dist = d;
                best = Some(id(&n["node_id"])?);
            }
        }
        best.ok_or("empty map nodes".into())
    };
    let centers = arr("centres")?;
    if centers.len() < 2 {
        return Err("two map centres required".into());
    }
    let a = nearest(&centers[0])?;
    let b = nearest(&centers[1])?;
    let mut groups = vec![
        group("outbound", &a, &b, 15., 0.2, 0.03),
        group("inbound", &b, &a, 12., 0.12, 0.04),
    ];
    let mut arrival = vec![0.24, 0.16];
    if let Some((u, v)) = chord {
        groups.push(group("infill_probe", &u, &v, 8., 0.2, 0.03));
        arrival.push(0.1);
    }
    let n = links.len();
    let g = groups.len();
    Ok(Spec {
        name: format!("map:{}", m["fingerprint"]),
        links,
        groups,
        config: Config {
            dt: 2.,
            route_every: 10,
            max_paths: 2,
            max_state_values: 20000,
            ..Config::default()
        },
        frames: vec![
            frame(arrival, vec![1.; n], vec![true; n], 120),
            frame(vec![0.; g], vec![1.; n], vec![true; n], 480),
        ],
        sample_every: 10,
        initial: None,
    })
}
fn main() -> Result<()> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let (k,threads)=match a.first().map(String::as_str){
        Some("batch") if a.len()==5=>(Kernel::parse(&a[3])?,a[4].parse::<usize>().map_err(err)?),
        Some("run") if a.len()==5=>(Kernel::parse(&a[3])?,a[4].parse::<usize>().map_err(err)?),
        Some("bench") if a.len()==7=>(Kernel::parse(&a[4])?,a[5].parse::<usize>().map_err(err)?),
        Some("batch-bench") if a.len()==8=>(Kernel::parse(&a[5])?,a[6].parse::<usize>().map_err(err)?),
        Some("suite") if a.len()>=4&&a.len()<=5=>(Kernel::parse(&a[2])?,a[3].parse::<usize>().map_err(err)?),
        _=>return Err("usage: metroflow-two-speed run INPUT OUT KERNEL THREADS | batch INPUT OUT KERNEL THREADS | bench GROUPS TICKS REPEATS KERNEL THREADS OUT | batch-bench GROUPS TICKS CASES REPEATS KERNEL THREADS OUT | suite OUTPUT_DIR KERNEL THREADS [MAP]".into()),
    };
    k.check()?;
    if !(1..=64).contains(&threads) {
        return Err("threads must be 1..64".into());
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(err)?;
    let (out, v) = pool.install(|| -> Result<(PathBuf, Value)> {
        match a[0].as_str() {
            "batch"=>{
                let p=Path::new(&a[1]);
                if fs::metadata(p).map_err(err)?.len()>128*1024*1024{return Err("batch input JSON exceeds128MiB".into())}
                let specs:Vec<Spec>=serde_json::from_reader(std::io::BufReader::new(fs::File::open(p).map_err(err)?)).map_err(err)?;
                if specs.is_empty()||specs.len()>64||specs.iter().map(|s|s.name.as_str()).collect::<std::collections::BTreeSet<_>>().len()!=specs.len(){return Err("batch requires1..64 distinct case names".into())}
                let t=Instant::now();
                let rows:Vec<Result<Value>>=specs.par_iter().map(|s|run(s,k,true)).collect();
                let rows=rows.into_iter().collect::<Result<Vec<_>>>()?;
                Ok((a[2].clone().into(),json!({"schema":"metroflow_two_speed_batch_run_v1","status":"EXECUTED_SCOPED","scope":"ordered independent experiments; not a single connected city","input_sha256":hash(&specs)?,"threads":threads,"kernel":k,"cases":rows,"wall_s":t.elapsed().as_secs_f64(),"python_runtime_dependency":"none","release_accepted":false,"original_v03":"BLOCKED_UNCHANGED"})))
            },
            "run" => Ok((
                a[2].clone().into(),
                run(&read_spec(Path::new(&a[1]))?, k, true)?,
            )),
            "bench" => Ok((
                a[6].clone().into(),
                benchmark(
                    a[1].parse().map_err(err)?,
                    a[2].parse().map_err(err)?,
                    a[3].parse().map_err(err)?,
                    k,
                    threads,
                )?,
            )),
            "batch-bench" => Ok((
                a[7].clone().into(),
                batch_bench(
                    a[1].parse().map_err(err)?,
                    a[2].parse().map_err(err)?,
                    a[3].parse().map_err(err)?,
                    a[4].parse().map_err(err)?,
                    k,
                    threads,
                )?,
            )),
            "suite" => {
                let p = Path::new(&a[1]);
                fs::create_dir_all(p).map_err(err)?;
                Ok((
                    p.join("traffic_results.json"),
                    suite(a.get(4).map(Path::new), k)?,
                ))
            }
            _ => unreachable!(),
        }
    })?;
    write(&out, &v)?;
    println!("{}",serde_json::to_string(&json!({"status":v["status"],"output":out,"kernel":k,"threads":threads,"state_sha256":v["state_sha256"],"python_runtime_dependency":"none"})).map_err(err)?);
    Ok(())
}
