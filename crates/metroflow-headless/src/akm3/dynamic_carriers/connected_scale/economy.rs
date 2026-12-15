//! Exact K10 optimizations of the fixed K09 transition; scientific state is unchanged.
use super::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Options {
    pub fused: bool,
    pub skip: bool,
    pub simd: bool,
    pub reuse_hash: bool,
    pub parallel_snapshot: bool,
    pub threads: usize,
}
impl Options {
    pub fn named(name: &str, threads: usize) -> Result<Self> {
        if !matches!(threads, 1 | 2 | 4 | 8) {
            return Err("unsupported worker count".into());
        }
        let mut o = Self {
            fused: false,
            skip: false,
            simd: false,
            reuse_hash: false,
            parallel_snapshot: false,
            threads,
        };
        match name {
            "baseline" => {}
            "fused" => o.fused = true,
            "skip" => o.skip = true,
            "identity" => o.reuse_hash = true,
            "combined" => {
                o.fused = true;
                o.skip = true;
                o.reuse_hash = true;
            }
            "simd" => {
                o.fused = true;
                o.skip = true;
                o.reuse_hash = true;
                o.simd = true;
            }
            "parallel" => {
                o.fused = true;
                o.skip = true;
                o.reuse_hash = true;
                o.parallel_snapshot = true;
            }
            _ => return Err("unknown K10 variant".into()),
        }
        if !o.parallel_snapshot && threads != 1 {
            return Err("serial variant with nonunit thread count".into());
        }
        Ok(o)
    }
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct EconomyWork {
    pub executed_steps: u64,
    pub skipped_steps: u64,
    pub jump_count: u64,
    pub budget_reads: u64,
    pub scalar_budget_lanes: u64,
    pub simd_budget_lanes: u64,
    pub reused_input_hashes: u64,
    pub reused_final_state_hash: bool,
    pub parallel_snapshot_tasks: u64,
    pub sampled_steps: usize,
    pub step_p50_ns: u64,
    pub step_p95_ns: u64,
    pub step_p99_ns: u64,
    pub sample_max_ns: u64,
    pub simulation_s: f64,
    pub initialization_s: f64,
    pub snapshot_s: f64,
    pub checkpoint_s: f64,
    pub physical_s: f64,
    pub hot_loop_alloc_realloc_requested_bytes: Option<[u64; 3]>,
}
#[derive(Debug, Serialize)]
pub struct Economy {
    pub execution: Execution,
    pub options: Options,
    pub economy: EconomyWork,
    pub wall_s: f64,
}
fn latency(work: &mut EconomyWork, samples: &mut [u64]) {
    if samples.is_empty() {
        return;
    }
    samples.sort_unstable();
    let n = samples.len();
    let q = |p: usize| samples[(n * p).div_ceil(100).saturating_sub(1).min(n - 1)];
    work.sampled_steps = n;
    work.step_p50_ns = q(50);
    work.step_p95_ns = q(95);
    work.step_p99_ns = q(99);
    work.sample_max_ns = samples[n - 1];
}
fn skip_target(
    input: &Input,
    s: &State,
    calendar: &[usize],
    scratch: &Scratch,
    am: u64,
    pm: u64,
) -> Option<u64> {
    if s.queues.iter().any(|q| !q.is_empty()) || s.pending.iter().any(|q| !q.is_empty()) {
        return None;
    }
    let t = s.tick;
    let mut next = input.horizon;
    if let Some(&r) = calendar.get(s.cursor) {
        next = next.min(input.trips[r].depart);
    }
    if let Some((due, _)) = scratch.manifest.as_ref()?.due.first_key_value() {
        next = next.min(*due);
    }
    for x in [am, pm] {
        if x > t {
            next = next.min(x);
        }
    }
    if next <= t || next % input.step != 0 || (next - t) / input.step < 8 {
        return None;
    }
    Some(next)
}
fn snapshot(
    p: &Plan,
    s: &State,
    walks: &[WalkReceipt],
    final_inclusive: bool,
    identity: &str,
    o: Options,
    ec: &mut EconomyWork,
) -> Result<Snapshot> {
    if !o.reuse_hash {
        return snap(p, s, walks, final_inclusive);
    }
    ec.reused_input_hashes += 1;
    let digest = if o.parallel_snapshot {
        ec.parallel_snapshot_tasks += 2;
        let (valid, digest) = rayon::join(|| s.validate_against(&p.road, identity), || sha(s));
        valid?;
        digest?
    } else {
        s.validate_against(&p.road, identity)?;
        sha(s)?
    };
    snap_verified(p, s, walks, final_inclusive, digest)
}
pub fn execute_economy(
    p: Plan,
    o: Options,
    checkpoint: Option<&Path>,
    resume: Option<&Path>,
    sample: bool,
) -> Result<Economy> {
    execute_economy_probed(p, o, checkpoint, resume, sample, None)
}
pub fn execute_economy_probed(
    p: Plan,
    o: Options,
    checkpoint: Option<&Path>,
    resume: Option<&Path>,
    sample: bool,
    probe: Option<fn() -> [u64; 3]>,
) -> Result<Economy> {
    if !matches!(o.threads, 1 | 2 | 4 | 8)
        || (!o.parallel_snapshot && o.threads != 1)
        || (o.simd && !o.fused)
        || (o.parallel_snapshot && !o.reuse_hash)
    {
        return Err("invalid K10 option contract".into());
    }
    let begin = Instant::now();
    p.check()?;
    let input = &p.road;
    let walks = walking(&p)?;
    let mut state = if let Some(path) = resume {
        load(input, path)?
    } else {
        State::new(input)?
    };
    let identity = state.input_sha.clone();
    let resumed_from = resume.map(|_| state.tick);
    let am = secs(4 * 3600);
    let pm = secs(10 * 3600);
    if resumed_from.is_some_and(|t| t != am) || checkpoint.is_some() && resume.is_some() {
        return Err("K10 checkpoint clock/operation".into());
    }
    let cal = order(input);
    let mut scratch = Scratch::new(input.edges.len());
    scratch.manifest = Some(manifest_index::ManifestIndex::new(input, &state)?);
    scratch.fused_budgets = o.fused;
    scratch.simd_budgets = o.simd && budget_simd::available();
    let mut work = Work::default();
    let mut ec = EconomyWork::default();
    let mut snapshots = vec![];
    let mut checkpoint_bytes = None;
    let mut samples = Vec::with_capacity(if sample { 4096 } else { 0 });
    ec.initialization_s = begin.elapsed().as_secs_f64();
    let loop_alloc = probe.map(|f| f());
    let mut excluded = [0u64; 3];
    let loop_start = Instant::now();
    while state.tick < input.horizon {
        if state.tick == am || state.tick == pm {
            let before = probe.map(|f| f());
            let t = Instant::now();
            snapshots.push(snapshot(&p, &state, &walks, false, &identity, o, &mut ec)?);
            ec.snapshot_s += t.elapsed().as_secs_f64();
            if state.tick == am {
                if let Some(path) = checkpoint {
                    let t = Instant::now();
                    checkpoint_bytes = Some(save(&state, input, path)?);
                    ec.checkpoint_s += t.elapsed().as_secs_f64();
                }
            }
            if let (Some(a), Some(f)) = (before, probe) {
                let b = f();
                for i in 0..3 {
                    excluded[i] += b[i] - a[i];
                }
            }
        }
        if o.skip {
            if let Some(next) = skip_target(input, &state, &cal, &scratch, am, pm) {
                let n = (next - state.tick) / input.step;
                for d in &mut state.ds {
                    d.advance_empty(n as usize)?;
                }
                state.tick = next;
                work.steps += n;
                ec.skipped_steps += n;
                ec.jump_count += 1;
                continue;
            }
        }
        let measure = sample && ec.executed_steps % 512 == 0;
        let t = measure.then(Instant::now);
        state.step(input, &cal, CalendarMode::Indexed, &mut scratch, &mut work)?;
        if let Some(t) = t {
            samples.push(t.elapsed().as_nanos() as u64);
        }
        ec.executed_steps += 1;
    }
    ec.simulation_s =
        (loop_start.elapsed().as_secs_f64() - ec.snapshot_s - ec.checkpoint_s).max(0.);
    if let (Some(a), Some(f)) = (loop_alloc, probe) {
        let b = f();
        ec.hot_loop_alloc_realloc_requested_bytes =
            Some(std::array::from_fn(|i| b[i] - a[i] - excluded[i]));
    }

    let t = Instant::now();
    state.settle_indexed(input, scratch.manifest.as_mut().unwrap())?;
    snapshots.push(snapshot(&p, &state, &walks, true, &identity, o, &mut ec)?);
    ec.snapshot_s += t.elapsed().as_secs_f64();
    let t = Instant::now();
    let output = if o.reuse_hash {
        ec.reused_final_state_hash = true;
        physical_verified(
            input,
            &state,
            snapshots
                .last()
                .ok_or("missing final snapshot")?
                .state_sha256
                .clone(),
        )?
    } else {
        physical(input, &state)?
    };
    ec.physical_s = t.elapsed().as_secs_f64();
    if ec.executed_steps + ec.skipped_steps != work.steps {
        return Err("logical tick accounting".into());
    }
    ec.budget_reads = ec.executed_steps * input.edges.len() as u64 * if o.fused { 1 } else { 2 };
    ec.simd_budget_lanes = if scratch.simd_budgets {
        ec.executed_steps * (input.edges.len() / 4 * 4) as u64
    } else {
        0
    };
    ec.scalar_budget_lanes = ec.executed_steps * input.edges.len() as u64 - ec.simd_budget_lanes;
    latency(&mut ec, &mut samples);
    let index_work = scratch.manifest.unwrap().work;
    let wall = begin.elapsed().as_secs_f64();
    let execution = Execution {
        schema: "metroflow_akm3_k09_execution_v0".into(),
        model_identity: ID.into(),
        plan: p,
        physical: output,
        walks,
        snapshots,
        work,
        index_work,
        indexed: true,
        resumed_from,
        checkpoint_bytes,
        wall_s: wall,
    };
    Ok(Economy {
        execution,
        options: o,
        economy: ec,
        wall_s: wall,
    })
}
#[cfg(test)]
mod exact {
    use super::*;
    #[test]
    fn fused_and_empty_skip_same_actual_window() {
        for stress in [false, true] {
            let cfg = Config {
                population: 1000,
                step: 4,
                stress,
            };
            let a = execute_window(
                build_with_freight(cfg, &[("test".into(), 1000)]).unwrap(),
                true,
                None,
                None,
            )
            .unwrap();
            let b = execute_economy(
                build_with_freight(cfg, &[("test".into(), 1000)]).unwrap(),
                Options::named("combined", 1).unwrap(),
                None,
                None,
                false,
            )
            .unwrap();
            assert_eq!(a.physical, b.execution.physical);
            assert_eq!(
                serde_json::to_value(a.snapshots).unwrap(),
                serde_json::to_value(&b.execution.snapshots).unwrap()
            );
            assert!(b.economy.skipped_steps > 0 && b.economy.jump_count > 0);
            assert!(b.economy.reused_final_state_hash);
            let v = if stress { "parallel" } else { "simd" };
            let opts = Options::named(v, if stress { 2 } else { 1 }).unwrap();
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(opts.threads)
                .build()
                .unwrap();
            let c = pool
                .install(|| {
                    execute_economy(
                        build_with_freight(cfg, &[("test".into(), 1000)]).unwrap(),
                        opts,
                        None,
                        None,
                        false,
                    )
                })
                .unwrap();
            assert_eq!(b.execution.physical, c.execution.physical);
            assert_eq!(
                serde_json::to_value(&b.execution.snapshots).unwrap(),
                serde_json::to_value(&c.execution.snapshots).unwrap()
            );

            assert_eq!(
                b.economy.executed_steps + b.economy.skipped_steps,
                a.work.steps
            );
        }
    }
}
