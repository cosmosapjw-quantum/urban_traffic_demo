use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Span {
    pub owner: usize,
    pub lo: u64,
    pub hi: u64,
}
impl Span {
    pub fn len(self) -> u64 {
        self.hi - self.lo
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Representation {
    Compact,
    Atoms,
}
pub(crate) fn append(q: &mut VecDeque<Span>, p: Span, mode: Representation) -> Result<()> {
    if p.lo >= p.hi {
        return Err("empty span".into());
    }
    match mode {
        Representation::Compact => {
            if let Some(last) = q.back_mut() {
                if last.owner == p.owner && last.hi == p.lo {
                    last.hi = p.hi;
                    return Ok(());
                }
            }
            q.push_back(p);
        }
        Representation::Atoms => {
            for i in p.lo..p.hi {
                q.push_back(Span {
                    owner: p.owner,
                    lo: i,
                    hi: i + 1,
                });
            }
        }
    }
    Ok(())
}
pub(crate) fn take(q: &mut VecDeque<Span>, k: u64) -> Result<Span> {
    let p = q.front_mut().ok_or("empty queue")?;
    if k == 0 || k > p.len() {
        return Err("invalid take".into());
    }
    let out = Span {
        owner: p.owner,
        lo: p.lo,
        hi: p.lo + k,
    };
    p.lo += k;
    if p.lo == p.hi {
        q.pop_front();
    }
    Ok(out)
}
#[cfg(test)]
mod prefix_tests {
    use super::*;
    #[test]
    fn coalesce_same_owner_only_and_split() {
        let mut q = VecDeque::new();
        for p in [
            Span {
                owner: 0,
                lo: 0,
                hi: 5,
            },
            Span {
                owner: 0,
                lo: 5,
                hi: 9,
            },
            Span {
                owner: 1,
                lo: 0,
                hi: 2,
            },
        ] {
            append(&mut q, p, Representation::Compact).unwrap();
        }
        assert_eq!(q.len(), 2);
        assert_eq!(
            take(&mut q, 6).unwrap(),
            Span {
                owner: 0,
                lo: 0,
                hi: 6
            }
        );
        assert_eq!(
            q[0],
            Span {
                owner: 0,
                lo: 6,
                hi: 9
            }
        );
        assert_eq!(q[1].owner, 1);
    }
}

use crate::akm3::finite_volume::Delay;
use rayon::prelude::*;
/// Parallelism is read-only: indexed budgets are written to disjoint slots.
/// Allocation and physical ownership commit remain canonical and serial.
fn budgets(ds: &[Delay], out: &mut [(u64, u64)], pool: Option<&rayon::ThreadPool>) -> Result<()> {
    if ds.len() != out.len() {
        return Err("budget shape".into());
    }
    if let Some(pool) = pool {
        pool.install(|| {
            ds.par_iter()
                .zip(out.par_iter_mut())
                .try_for_each(|(d, o)| {
                    *o = d.budgets()?;
                    Ok::<(), String>(())
                })
        })
    } else {
        for (d, o) in ds.iter().zip(out) {
            *o = d.budgets()?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::akm3::finite_volume::HistoryMode;
    #[test]
    fn parallel_budgets_equal() {
        let ds = (0..12)
            .map(|_| Delay::new(10, 1, 4, 100, HistoryMode::Ring).unwrap())
            .collect::<Vec<_>>();
        let (mut a, mut b) = (vec![(0, 0); 12], vec![(0, 0); 12]);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        budgets(&ds, &mut a, None).unwrap();
        budgets(&ds, &mut b, Some(&pool)).unwrap();
        assert_eq!(a, b);
    }
}

use crate::akm3::finite_volume::{HistoryMode, Totals, BASE_TICKS};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    time::Instant,
};

pub const ID: &str = "akm3-k05-owner-span-checkpoint-v0";
const LENGTHS: [u64; 5] = [10, 20, 40, 10, 20];
const HORIZON: u64 = 3840;
const VERSION: u64 = 1;
const OWNER_COUNT: usize = 48;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scenario {
    pub red: bool,
    pub segments: usize,
    pub step: u64,
    pub topology: u64,
}
impl Scenario {
    pub fn registered(red: bool, segments: usize, step: u64) -> Self {
        Self {
            red,
            segments,
            step,
            topology: VERSION,
        }
    }
    fn check(self) -> Result<()> {
        if ![1, 2, 4].contains(&self.segments)
            || ![1, 2, 4].contains(&self.step)
            || self.topology != VERSION
        {
            return Err("unregistered K05 topology/grid".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Owner {
    pub id: usize,
    pub source: usize,
    pub destination: usize,
    pub schedule: u64,
    pub parent: Option<usize>,
    pub dwell: u64,
    pub rank: u64,
    pub footprint_m: u64,
    pub class: u8,
    pub people: u64,
    pub cargo_g: u64,
    pub birth_tick: u64,
    pub velocity_mm_s: u64,
}
fn registered_owners() -> Vec<Owner> {
    (0..OWNER_COUNT)
        .map(|i| {
            let parent = if i >= 24 { Some(i - 24) } else { None };
            let schedule = if i == 23 {
                3800
            } else if i >= 24 {
                128 + (i % 8) as u64 * 32
            } else {
                (i % 8) as u64 * 64
            };
            let class = (i % 3) as u8;
            Owner {
                id: i,
                source: i % 2,
                destination: 3 + (i / 2) % 2,
                schedule,
                parent,
                dwell: 16 * (i % 3) as u64,
                rank: 480 + (i as u64 * 37) % 1200,
                footprint_m: [4, 5, 8][i % 3],
                class,
                people: if class == 2 { 0 } else { 1 + (i % 4) as u64 },
                cargo_g: if class == 2 {
                    10000 + 100 * i as u64
                } else {
                    0
                },
                birth_tick: schedule,
                velocity_mm_s: 4000 + 125 * i as u64,
            }
        })
        .collect()
}
impl Owner {
    fn factor(&self) -> u64 {
        40 / self.footprint_m
    }
    fn ready(&self, progress: &[Progress], t: u64) -> bool {
        t >= self.schedule
            && self.parent.map_or(true, |p| {
                progress[p]
                    .arrival
                    .is_some_and(|a| t > a && t >= a + self.dwell)
            })
    }
    fn link_allowed(&self, l: usize) -> bool {
        l == self.source || l == 2 || l == self.destination
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Progress {
    pub released: Option<u64>,
    pub delivered: u64,
    pub arrival: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    spec: Scenario,
    mode: Representation,
    tick: u64,
    owners: Vec<Owner>,
    progress: Vec<Progress>,
    ds: Vec<Delay>,
    queues: Vec<VecDeque<Span>>,
    pending: Vec<VecDeque<Span>>,
    trace: [u8; 32],
}
struct Scratch {
    budgets: Vec<(u64, u64)>,
    send: Vec<u64>,
    recv: Vec<u64>,
    enter: Vec<u64>,
    leave: Vec<u64>,
    out_count: [u64; 5],
    in_count: [u64; 5],
    incoming: Vec<VecDeque<Span>>,
    peak_slots: usize,
    transfers: u64,
}
impl Scratch {
    fn new(n: usize) -> Self {
        Self {
            budgets: vec![(0, 0); n],
            send: vec![0; n],
            recv: vec![0; n],
            enter: vec![0; n],
            leave: vec![0; n],
            out_count: [0; 5],
            in_count: [0; 5],
            incoming: vec![VecDeque::new(); n],
            peak_slots: 0,
            transfers: 0,
        }
    }
}
impl State {
    pub fn new(spec: Scenario, mode: Representation) -> Result<Self> {
        spec.check()?;
        let owners = registered_owners();
        let progress = vec![Progress::default(); owners.len()];
        let mut ds = Vec::new();
        for len in LENGTHS {
            for _ in 0..spec.segments {
                ds.push(Delay::new(
                    len,
                    spec.segments,
                    spec.step,
                    (HORIZON / spec.step) as usize,
                    HistoryMode::Ring,
                )?);
            }
        }
        let n = ds.len();
        let s = Self {
            spec,
            mode,
            tick: 0,
            owners,
            progress,
            ds,
            queues: vec![VecDeque::new(); n],
            pending: vec![VecDeque::new(); 2],
            trace: [0; 32],
        };
        s.validate()?;
        Ok(s)
    }
    fn validate(&self) -> Result<()> {
        self.spec.check()?;
        let k = self.spec.segments;
        let n = 5 * k;
        if self.tick > HORIZON
            || self.tick % self.spec.step != 0
            || self.owners != registered_owners()
            || self.progress.len() != self.owners.len()
            || self.ds.len() != n
            || self.queues.len() != n
            || self.pending.len() != 2
        {
            return Err("checkpoint state shape or identity".into());
        }
        let mut intervals = vec![Vec::<(u64, u64)>::new(); self.owners.len()];
        let mut check_queue = |q: &VecDeque<Span>, link: usize, pending: bool| -> Result<u64> {
            let mut total = 0u64;
            let mut prior: Option<Span> = None;
            for p in q {
                let o = self.owners.get(p.owner).ok_or("unknown span owner")?;
                if p.lo >= p.hi
                    || p.hi > o.rank
                    || self.progress[p.owner].released.is_none()
                    || (if pending {
                        o.source != link
                    } else {
                        !o.link_allowed(link)
                    })
                    || (self.mode == Representation::Atoms && p.len() != 1)
                    || (self.mode == Representation::Compact
                        && prior.is_some_and(|v| v.owner == p.owner && v.hi == p.lo))
                {
                    return Err("invalid queue span".into());
                }
                total = total.checked_add(p.len()).ok_or("rank overflow")?;
                intervals[p.owner].push((p.lo, p.hi));
                prior = Some(*p);
            }
            Ok(total)
        };
        for i in 0..n {
            self.ds[i].validate_ring(
                LENGTHS[i / k],
                k,
                self.spec.step,
                (HORIZON / self.spec.step) as usize,
                (self.tick / self.spec.step) as usize,
            )?;
            if check_queue(&self.queues[i], i / k, false)? != self.ds[i].occupied() {
                return Err("queue delay rank mismatch".into());
            }
        }
        for (i, q) in self.pending.iter().enumerate() {
            check_queue(q, i, true)?;
        }
        for (i, o) in self.owners.iter().enumerate() {
            let p = &self.progress[i];
            if p.delivered > o.rank || p.arrival.is_some() != (p.delivered == o.rank) {
                return Err("owner completion mismatch".into());
            }
            if let Some(t) = p.released {
                if t >= self.tick || t % self.spec.step != 0 || !o.ready(&self.progress, t) {
                    return Err("invalid actual release".into());
                }
                if p.arrival
                    .is_some_and(|a| a <= t || a > self.tick || a % self.spec.step != 0)
                {
                    return Err("invalid actual arrival".into());
                }
                if p.delivered > 0 {
                    intervals[i].push((0, p.delivered));
                }
            } else {
                if p.delivered != 0 || p.arrival.is_some() {
                    return Err("unreleased owner progressed".into());
                }
                intervals[i].push((0, o.rank));
            }
            intervals[i].sort_unstable();
            let mut end = 0;
            for &(a, b) in &intervals[i] {
                if a != end || a >= b {
                    return Err("owner rank overlap or gap".into());
                }
                end = b;
            }
            if end != o.rank {
                return Err("owner rank not conserved".into());
            }
        }
        // Every owner must form a contiguous prefix from sink back to source.
        // A checksum and unordered interval census alone cannot certify FIFO order.
        let mut cursors = self
            .progress
            .iter()
            .map(|p| p.delivered)
            .collect::<Vec<_>>();
        for q in self.queues.iter().rev().chain(self.pending.iter()) {
            for p in q {
                if p.lo != cursors[p.owner] {
                    return Err("owner path order mismatch".into());
                }
                cursors[p.owner] = p.hi;
            }
        }
        for (i, o) in self.owners.iter().enumerate() {
            let want = if self.progress[i].released.is_some() {
                o.rank
            } else {
                0
            };
            if cursors[i] != want {
                return Err("owner path cursor mismatch".into());
            }
        }
        Ok(())
    }
    fn step(&mut self, s: &mut Scratch, pool: Option<&rayon::ThreadPool>) -> Result<()> {
        let k = self.spec.segments;
        let n = 5 * k;
        let t = self.tick;
        let end = t + self.spec.step;
        if end > HORIZON {
            return Err("past horizon".into());
        }
        for o in &self.owners {
            if self.progress[o.id].released.is_none() && o.ready(&self.progress, t) {
                append(
                    &mut self.pending[o.source],
                    Span {
                        owner: o.id,
                        lo: 0,
                        hi: o.rank,
                    },
                    self.mode,
                )?;
                self.progress[o.id].released = Some(t);
            }
        }
        budgets(&self.ds, &mut s.budgets, pool)?;
        for i in 0..n {
            (s.send[i], s.recv[i]) = s.budgets[i];
            s.enter[i] = 0;
            s.leave[i] = 0;
            if !s.incoming[i].is_empty() {
                return Err("staged previous arrivals".into());
            }
        }
        s.out_count.fill(2880 * self.spec.step);
        s.in_count.fill(2880 * self.spec.step);
        // Downstream to upstream; only old queue contents can be moved.
        for i in (0..n).rev() {
            let link = i / k;
            let boundary = i % k == k - 1;
            while s.send[i] > 0 {
                let p = *self.queues[i].front().ok_or("eligible empty queue")?;
                let o = &self.owners[p.owner];
                let f = o.factor();
                let dest = if !boundary {
                    Some(i + 1)
                } else if link < 2 {
                    Some(2 * k)
                } else if link == 2 {
                    Some(o.destination * k)
                } else {
                    None
                };
                if boundary
                    && link == 2
                    && o.destination == 4
                    && self.spec.red
                    && (320..960).contains(&t)
                {
                    break;
                }
                let mut r = s.send[i].min(p.len());
                if boundary {
                    r = r.min(s.out_count[link] / f);
                }
                if let Some(z) = dest {
                    r = r.min(s.recv[z]);
                    if boundary {
                        r = r.min(s.in_count[z / k] / f);
                    }
                }
                if r == 0 {
                    break;
                }
                let p = take(&mut self.queues[i], r)?;
                s.transfers += 1;
                s.send[i] -= r;
                s.leave[i] += r;
                if boundary {
                    s.out_count[link] -= r * f;
                }
                if let Some(z) = dest {
                    s.recv[z] -= r;
                    s.enter[z] += r;
                    if boundary {
                        s.in_count[z / k] -= r * f;
                    }
                    append(&mut s.incoming[z], p, self.mode)?;
                } else {
                    let pr = &mut self.progress[p.owner];
                    if p.lo != pr.delivered || pr.arrival.is_some() {
                        return Err("nonprefix delivery".into());
                    }
                    pr.delivered = p.hi;
                    if pr.delivered == o.rank {
                        pr.arrival = Some(end);
                    }
                }
            }
        }
        // Source admissions are subject to the same old receiving supply.
        for link in 0..2 {
            let z = link * k;
            while let Some(p) = self.pending[link].front().copied() {
                let f = self.owners[p.owner].factor();
                let r = p.len().min(s.recv[z]).min(s.in_count[link] / f);
                if r == 0 {
                    break;
                }
                let p = take(&mut self.pending[link], r)?;
                s.transfers += 1;
                s.recv[z] -= r;
                s.enter[z] += r;
                s.in_count[link] -= r * f;
                append(&mut s.incoming[z], p, self.mode)?;
            }
        }
        let slots = self
            .queues
            .iter()
            .chain(self.pending.iter())
            .chain(s.incoming.iter())
            .map(|q| q.capacity())
            .sum::<usize>();
        s.peak_slots = s.peak_slots.max(slots);
        for i in 0..n {
            while let Some(p) = s.incoming[i].pop_front() {
                append(&mut self.queues[i], p, self.mode)?;
            }
            self.ds[i].commit(s.enter[i], s.leave[i])?;
        }
        s.peak_slots = s.peak_slots.max(
            self.queues
                .iter()
                .chain(self.pending.iter())
                .chain(s.incoming.iter())
                .map(|q| q.capacity())
                .sum(),
        );
        self.tick = end;
        // Trace physical endpoints only, excluding representation/partition details.
        let mut h = Sha256::new();
        h.update(self.trace);
        h.update(end.to_le_bytes());
        for l in 0..5 {
            h.update(self.ds[l * k].now.a.to_le_bytes());
            h.update(self.ds[(l + 1) * k - 1].now.b.to_le_bytes());
        }
        for p in &self.progress {
            h.update(p.released.unwrap_or(u64::MAX).to_le_bytes());
            h.update(p.delivered.to_le_bytes());
            h.update(p.arrival.unwrap_or(u64::MAX).to_le_bytes());
        }
        self.trace = h.finalize().into();
        Ok(())
    }
    fn physical(&self) -> Result<Physical> {
        self.validate()?;
        let k = self.spec.segments;
        let mut links = Vec::new();
        for l in 0..5 {
            let mut q = VecDeque::new();
            for i in (l * k..(l + 1) * k).rev() {
                for &p in &self.queues[i] {
                    append(&mut q, p, Representation::Compact)?;
                }
            }
            links.push(q.into_iter().collect());
        }
        let mut pending = Vec::new();
        for src in &self.pending {
            let mut q = VecDeque::new();
            for &p in src {
                append(&mut q, p, Representation::Compact)?;
            }
            pending.push(q.into_iter().collect());
        }
        let mut ledger = [Phase::default(); 3];
        for (o, p) in self.owners.iter().zip(&self.progress) {
            let i = if p.released.is_none() {
                0
            } else if p.arrival.is_some() {
                2
            } else {
                1
            };
            let a = &mut ledger[i];
            a.owners += 1;
            a.rank += o.rank;
            a.count += o.rank * o.factor();
            a.people += o.people;
            a.cargo_g += o.cargo_g;
        }
        Ok(Physical {
            tick: self.tick,
            owners: self.owners.clone(),
            progress: self.progress.clone(),
            links,
            pending,
            ledger,
            boundary: (0..5)
                .map(|l| Totals {
                    a: self.ds[l * k].now.a,
                    b: self.ds[(l + 1) * k - 1].now.b,
                })
                .collect(),
            trace_sha256: hex(&self.trace),
        })
    }
    pub fn save(&self, path: &Path) -> Result<u64> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        let e = Envelope {
            schema: ID.into(),
            sha256: hex(&Sha256::digest(&bytes)),
            payload: String::from_utf8(bytes).map_err(|e| e.to_string())?,
        };
        let encoded = serde_json::to_vec(&e).map_err(|e| e.to_string())?;
        if encoded.len() > 64 * 1024 * 1024 {
            return Err("checkpoint exceeds bounded size".into());
        }
        let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        file.write_all(&encoded)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        File::open(dir)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(encoded.len() as u64)
    }
    pub fn load(path: &Path, spec: Scenario, mode: Representation) -> Result<Self> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("checkpoint too large".into());
        }
        let e: Envelope = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if e.schema != ID || e.sha256 != hex(&Sha256::digest(e.payload.as_bytes())) {
            return Err("checkpoint digest/schema".into());
        }
        let s: Self = serde_json::from_str(&e.payload).map_err(|e| e.to_string())?;
        if s.spec != spec || s.mode != mode {
            return Err("checkpoint scenario/topology/representation mismatch".into());
        }
        s.validate()?;
        Ok(s)
    }
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
#[derive(Serialize, Deserialize)]
struct Envelope {
    schema: String,
    sha256: String,
    payload: String,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Phase {
    pub owners: u64,
    pub rank: u64,
    pub count: u64,
    pub people: u64,
    pub cargo_g: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Physical {
    pub tick: u64,
    pub owners: Vec<Owner>,
    pub progress: Vec<Progress>,
    pub links: Vec<Vec<Span>>,
    pub pending: Vec<Vec<Span>>,
    pub ledger: [Phase; 3],
    pub boundary: Vec<Totals>,
    pub trace_sha256: String,
}
#[derive(Debug, Serialize)]
pub struct Run {
    pub spec: Scenario,
    pub mode: Representation,
    pub threads: usize,
    pub physical: Physical,
    pub wall_s: f64,
    pub peak_queue_bytes: usize,
    pub transfers: u64,
    pub checkpoints: Vec<(u64, u64)>,
}
pub fn run(
    spec: Scenario,
    mode: Representation,
    threads: usize,
    restart: Option<&Path>,
) -> Result<Run> {
    if ![1, 2, 4].contains(&threads) {
        return Err("unregistered thread count".into());
    }
    let begin = Instant::now();
    let mut state = State::new(spec, mode)?;
    let pool = if threads == 1 {
        None
    } else {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(|e| e.to_string())?,
        )
    };
    let mut s = Scratch::new(5 * spec.segments);
    let mut checkpoints = Vec::new();
    while state.tick < HORIZON {
        state.step(&mut s, pool.as_ref())?;
        if state.tick % 128 == 0 {
            state.validate()?;
        }
        if let Some(dir) = restart {
            if [256, 640, 1280, 3808].contains(&state.tick) {
                let p = dir.join(format!(
                    "red{}-k{}-dt{}-{}.json",
                    spec.red, spec.segments, spec.step, state.tick
                ));
                let bytes = state.save(&p)?;
                // Verify actual on-disk data and reject topology mismatch before resuming.
                let wrong = Scenario {
                    topology: spec.topology + 1,
                    ..spec
                };
                if State::load(&p, wrong, mode).is_ok() {
                    return Err("accepted wrong topology".into());
                }
                state = State::load(&p, spec, mode)?;
                checkpoints.push((state.tick, bytes));
            }
        }
    }
    let physical = state.physical()?;
    Ok(Run {
        spec,
        mode,
        threads,
        physical,
        wall_s: begin.elapsed().as_secs_f64(),
        peak_queue_bytes: s.peak_slots * std::mem::size_of::<Span>(),
        transfers: s.transfers,
        checkpoints,
    })
}
#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]
    fn compact_atoms_and_partition_agree() {
        let sp = Scenario::registered(true, 1, 4);
        let a = run(sp, Representation::Compact, 1, None).unwrap();
        let b = run(sp, Representation::Atoms, 1, None).unwrap();
        let c = run(
            Scenario { segments: 4, ..sp },
            Representation::Compact,
            2,
            None,
        )
        .unwrap();
        assert_eq!(a.physical, b.physical);
        assert_eq!(a.physical, c.physical);
        assert!(a.physical.ledger[2].owners > 0);
        assert!(a.physical.ledger[1].owners + a.physical.ledger[0].owners > 0);
        assert!(a.peak_queue_bytes < b.peak_queue_bytes);
    }
    #[test]
    fn checkpoint_and_tamper() {
        let dir = std::env::temp_dir().join(format!("metroflow-k05-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let spec = Scenario::registered(true, 2, 4);
        let a = run(spec, Representation::Compact, 1, None).unwrap();
        let b = run(spec, Representation::Compact, 1, Some(&dir)).unwrap();
        assert_eq!(a.physical, b.physical);
        assert_eq!(b.checkpoints.len(), 4);
        let p = dir.join("redtrue-k2-dt4-640.json");
        let mut env: Envelope = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
        env.sha256 = "0".repeat(64);
        fs::write(&p, serde_json::to_vec(&env).unwrap()).unwrap();
        assert!(State::load(&p, spec, Representation::Compact).is_err());
        // Rehash a structurally invalid payload; digest alone is not validation.
        let mut state: State = serde_json::from_str(&env.payload).unwrap();
        state.progress[0].delivered = state.owners[0].rank + 1;
        env.payload = serde_json::to_string(&state).unwrap();
        env.sha256 = hex(&Sha256::digest(env.payload.as_bytes()));
        fs::write(&p, serde_json::to_vec(&env).unwrap()).unwrap();
        assert!(State::load(&p, spec, Representation::Compact).is_err());
        for (tick, _) in b.checkpoints {
            fs::remove_file(dir.join(format!("redtrue-k2-dt4-{tick}.json"))).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}

pub fn resume_from(
    spec: Scenario,
    mode: Representation,
    threads: usize,
    path: &Path,
) -> Result<Run> {
    if ![1, 2, 4].contains(&threads) {
        return Err("unregistered thread count".into());
    }
    let begin = Instant::now();
    let mut state = State::load(path, spec, mode)?;
    let pool = if threads == 1 {
        None
    } else {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(|e| e.to_string())?,
        )
    };
    let mut s = Scratch::new(5 * spec.segments);
    while state.tick < HORIZON {
        state.step(&mut s, pool.as_ref())?;
        if state.tick % 128 == 0 {
            state.validate()?;
        }
    }
    let physical = state.physical()?;
    Ok(Run {
        spec,
        mode,
        threads,
        physical,
        wall_s: begin.elapsed().as_secs_f64(),
        peak_queue_bytes: s.peak_slots * std::mem::size_of::<Span>(),
        transfers: s.transfers,
        checkpoints: vec![],
    })
}
pub fn matrix(dir: &Path) -> Result<serde_json::Value> {
    let mut rows = Vec::new();
    let mut spatial_groups = 0;
    for red in [false, true] {
        for step in [1, 2, 4] {
            let mut reference: Option<Physical> = None;
            for k in [1, 2, 4] {
                let spec = Scenario::registered(red, k, step);
                let compact = run(spec, Representation::Compact, 1, None)?;
                let atoms = run(spec, Representation::Atoms, 1, None)?;
                let parallel = run(spec, Representation::Compact, 2, None)?;
                let restart = run(spec, Representation::Compact, 1, Some(dir))?;
                if compact.physical != atoms.physical
                    || compact.physical != parallel.physical
                    || compact.physical != restart.physical
                {
                    return Err(format!("K05 same-law mismatch {red}/{k}/{step}"));
                }
                if let Some(p) = &reference {
                    if *p != compact.physical {
                        return Err(format!("K05 partition mismatch {red}/{k}/{step}"));
                    }
                } else {
                    reference = Some(compact.physical.clone());
                }
                if restart.checkpoints.len() != 4 {
                    return Err("missing restart checks".into());
                }
                rows.push(serde_json::json!({"spec":spec,"physical":compact.physical,
                    "compact_peak_queue_bytes":compact.peak_queue_bytes,"atoms_peak_queue_bytes":atoms.peak_queue_bytes,
                    "compact_transfers":compact.transfers,"atoms_transfers":atoms.transfers,
                    "checkpoints":restart.checkpoints,"atom_equal":true,"parallel_equal":true,"restart_equal":true}));
            }
            spatial_groups += 1;
        }
    }
    let red_trace = rows
        .iter()
        .find(|r| r["spec"]["red"] == true && r["spec"]["segments"] == 1 && r["spec"]["step"] == 1)
        .ok_or("missing red")?;
    let clear_trace = rows
        .iter()
        .find(|r| r["spec"]["red"] == false && r["spec"]["segments"] == 1 && r["spec"]["step"] == 1)
        .ok_or("missing clear")?;
    let changed = red_trace["physical"]["trace_sha256"] != clear_trace["physical"]["trace_sha256"];
    if !changed {
        return Err("red/clear control did not discriminate".into());
    }
    Ok(
        serde_json::json!({"schema":"metroflow_akm3_k05_matrix_v0","status":"OWNER_REPRESENTATION_EXACT_SCOPED","scope":"registered fixed directed K04 footprint-rank network; passive velocity mark, not continuous kinetic closure or person trajectory",
       "model_identity":ID,"release_accepted":false,"original_v03":"BLOCKED_UNCHANGED","original_transport_ticks":0,
       "physical_horizon_s":HORIZON/BASE_TICKS,"network_runs":rows.len(),"spatial_groups":spatial_groups,"owner_gate":true,"restart_gate":true,
       "parallel_equal":true,"red_discriminator":changed,"network_rows":rows}),
    )
}
pub fn benchmark() -> Result<serde_json::Value> {
    let spec = Scenario::registered(true, 4, 1);
    let mut trials = Vec::new();
    let mut reference: Option<Physical> = None;
    for pair in 0..3 {
        let arms = if pair % 2 == 0 {
            [
                (Representation::Atoms, 1),
                (Representation::Compact, 1),
                (Representation::Compact, 2),
            ]
        } else {
            [
                (Representation::Compact, 2),
                (Representation::Compact, 1),
                (Representation::Atoms, 1),
            ]
        };
        for (mode, threads) in arms {
            let r = run(spec, mode, threads, None)?;
            if let Some(p) = &reference {
                if *p != r.physical {
                    return Err("benchmark different physics".into());
                }
            } else {
                reference = Some(r.physical.clone());
            }
            trials.push(serde_json::json!({"pair":pair,"mode":mode,"threads":threads,"wall_s":r.wall_s,
              "peak_queue_bytes":r.peak_queue_bytes,"transfer_operations":r.transfers,"trace_sha256":r.physical.trace_sha256}));
        }
    }
    Ok(
        serde_json::json!({"schema":"metroflow_akm3_k05_bench_v0","status":"SAME_PHYSICS","model_identity":ID,"scope":"actual registered red merge-diverge k4 dt1, run incl initialization/validation/trace and canonical final physical result, excluding JSON/IO; queue buffer capacity only",
        "same_physics":true,"release_accepted":false,"trials":trials}),
    )
}
