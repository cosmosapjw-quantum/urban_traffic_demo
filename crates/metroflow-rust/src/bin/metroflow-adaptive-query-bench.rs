use _metroflow_rust::adaptive_policy::{frozen_suffix, gain_margin, SearchScratch};
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::{BTreeSet, HashMap},
    error::Error,
    fs,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};

struct Alloc;
static COUNT: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        COUNT.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static ALLOCATOR: Alloc = Alloc;
struct Graph {
    edges: Vec<Vec<usize>>,
    costs: Vec<f64>,
}
struct Query {
    original: Vec<usize>,
    blocked: Vec<usize>,
    activity: f64,
}
type Answer = Option<(f64, Vec<usize>)>;
#[derive(Clone, Copy, Default)]
struct Work {
    settled: u64,
    pushes: u64,
    pops: u64,
    peak: usize,
}
impl Work {
    fn add(&mut self, w: Work) {
        self.settled += w.settled;
        self.pushes += w.pushes;
        self.pops += w.pops;
        self.peak = self.peak.max(w.peak)
    }
}
fn graph(st: &Value) -> Result<Graph, Box<dyn Error>> {
    let ids: Vec<String> = serde_json::from_value(st["link_ids"].clone())?;
    let ix: HashMap<_, _> = ids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut edges = vec![vec![]; ids.len()];
    let turns: Vec<[String; 2]> = serde_json::from_value(st["allowed_turns"].clone())?;
    for [a, b] in turns {
        edges[ix[a.as_str()]].push(ix[b.as_str()]);
    }
    for e in &mut edges {
        e.sort_unstable();
        e.dedup();
    }
    let mut costs = vec![f64::NAN; ids.len()];
    let free: Vec<(String, f64)> = serde_json::from_value(st["route_costs"].clone())?;
    for (s, t) in free {
        let i = ix[s.as_str()];
        costs[i] = t + if i % 13 == 0 { 180. } else { 0. };
    }
    if !costs.iter().all(|x| x.is_finite() && *x >= 0.) {
        return Err("invalid route costs".into());
    }
    Ok(Graph { edges, costs })
}
// Deterministic legal walks on the frozen graph. Failure-heavy contexts isolate the current link.
fn queries(g: &Graph, heavy: bool) -> Vec<Query> {
    (0..2048)
        .map(|i| {
            let mut rng = (i as u64 + 1) * 314159;
            let mut p = vec![i * 149 % g.edges.len()];
            for _ in 0..8 + i % 19 {
                let options = &g.edges[*p.last().unwrap()];
                if options.is_empty() {
                    break;
                }
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                p.push(options[(rng >> 32) as usize % options.len()]);
            }
            let blocked = if heavy && i % 4 != 0 && p[0] != *p.last().unwrap() {
                g.edges[p[0]].clone()
            } else {
                vec![]
            };
            Query {
                original: p,
                blocked,
                activity: ((i * 37) % 101) as f64 / 100.,
            }
        })
        .collect()
}
struct Worker {
    scratch: SearchScratch,
    forbidden: Vec<bool>,
}
impl Worker {
    fn new(n: usize) -> Self {
        Self {
            scratch: Default::default(),
            forbidden: vec![false; n],
        }
    }
    fn solve(&mut self, g: &Graph, q: &Query) -> (Arc<Answer>, Work) {
        for &i in &q.blocked {
            self.forbidden[i] = true
        }
        let a = frozen_suffix(
            &g.edges,
            &g.costs,
            q.original[0],
            *q.original.last().unwrap(),
            &self.forbidden,
            &mut self.scratch,
        );
        let (settled, pushes, pops, peak) = self.scratch.last_search_work();
        for &i in &q.blocked {
            self.forbidden[i] = false
        }
        (
            Arc::new(a),
            Work {
                settled,
                pushes,
                pops,
                peak,
            },
        )
    }
}
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 6 {
        return Err(
            "expected MANIFEST NORMAL|FAILED_SEARCH_HEAVY SCALAR|OPTIMIZED THREADS COLD|WARM"
                .into(),
        );
    }
    let bytes = fs::read(&args[1])?;
    let manifest: Value = serde_json::from_slice(&bytes)?;
    let g = graph(&manifest["static"])?;
    if g.edges.len() != 1586 {
        return Err("H0 input expected".into());
    }
    let heavy = match args[2].as_str() {
        "NORMAL" => false,
        "FAILED_SEARCH_HEAVY" => true,
        _ => return Err("unknown workload".into()),
    };
    let optimized = match args[3].as_str() {
        "OPTIMIZED" => true,
        "SCALAR" => false,
        _ => return Err("unknown implementation".into()),
    };
    let threads = args[4].parse::<usize>()?;
    if ![1, 2, 4, 8].contains(&threads) || (!optimized && threads != 1) {
        return Err("invalid threads".into());
    }
    let warm = match args[5].as_str() {
        "COLD" => false,
        "WARM" => true,
        _ => return Err("unknown cache".into()),
    };
    let catalog = queries(&g, heavy);
    // Keys index immutable, fully specified contexts within this one graph, belief and policy snapshot.
    let schedule: Vec<usize> = (0..8192).map(|i| i * 131 % catalog.len()).collect();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()?;
    let mut worker = Worker::new(g.edges.len());
    let mut cache = vec![None; catalog.len()];
    if warm {
        for i in (0..catalog.len()).step_by(4) {
            cache[i] = Some(worker.solve(&g, &catalog[i]).0);
        }
    }
    let allocated = COUNT.load(Ordering::Relaxed);
    let start = Instant::now();
    let mut work = Work::default();
    let mut calls = 0;
    if optimized {
        let missing: Vec<_> = (0..catalog.len()).filter(|&i| cache[i].is_none()).collect();
        let block = (missing.len() + threads - 1) / threads;
        let batches: Vec<_> = pool.install(|| {
            missing
                .par_chunks(block.max(1))
                .map(|part| {
                    let mut w = Worker::new(g.edges.len());
                    part.iter()
                        .map(|&i| (i, w.solve(&g, &catalog[i])))
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        for batch in batches {
            for (i, (a, w)) in batch {
                cache[i] = Some(a);
                work.add(w);
                calls += 1;
            }
        }
    }
    let mut digest = Sha256::new();
    let mut routes = BTreeSet::new();
    let (mut failures, mut switches) = (0, 0);
    for &i in &schedule {
        let q = &catalog[i];
        let a = if let Some(a) = &cache[i] {
            Arc::clone(a)
        } else {
            let (a, w) = worker.solve(&g, q);
            work.add(w);
            calls += 1;
            a
        };
        match a.as_ref() {
            Some((t, p)) => {
                let old: f64 = q.original.iter().map(|&j| g.costs[j]).sum();
                let switch =
                    gain_margin(old, *t, q.activity, 1., 60., 0.15) >= 0. && p != &q.original;
                switches += usize::from(switch);
                digest.update([1, switch as u8]);
                digest.update(t.to_bits().to_le_bytes());
                digest.update((p.len() as u64).to_le_bytes());
                for &j in p {
                    digest.update((j as u64).to_le_bytes())
                }
                routes.insert(p.clone());
            }
            None => {
                failures += 1;
                digest.update([0]);
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    let allocations = COUNT.load(Ordering::Relaxed) - allocated;
    println!(
        "{}",
        json!({"input_sha256":format!("{:x}",Sha256::digest(&bytes)),"digest":format!("{:x}",digest.finalize()),
        "elapsed_s":elapsed,"alloc_realloc_calls":allocations,"queries":schedule.len(),"contexts":catalog.len(),"queries_per_second":schedule.len() as f64/elapsed,
        "actual_search_calls":calls,"settled":work.settled,"heap_push":work.pushes,"heap_pop":work.pops,"heap_peak":work.peak,
        "unique_routes":routes.len(),"unique_route_payload_bytes":routes.iter().map(|p|p.len()*std::mem::size_of::<usize>()).sum::<usize>(),"no_suffix":failures,"switches":switches})
    );
    Ok(())
}
