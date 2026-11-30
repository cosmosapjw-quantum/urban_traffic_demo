//! Independent native audit of the three frozen E6 cuts; no simulator imports.
mod rank;
mod ring;
use flate2::read::MultiGzDecoder;
use rank::Placed;
use rayon::prelude::*;
use ring::Counts;
use serde::{de::IgnoredAny, Deserialize};
use serde_json::{json, value::RawValue, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

type R<T> = Result<T, String>;
const H: u64 = 86400 * 32;
const Q: u64 = 16_000_000_000;
const MAX_DECODE: u64 = 256 * 1024 * 1024;
const E6: &str = "artifacts/akm4_existing_e6_20261130";
const E3: &str = "artifacts/akm4_existing_e3_20261130";
const E5: &str = "artifacts/akm4_existing_e5_20261130";
const SOURCE: &str =
    "artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json";
macro_rules! ck {
    ($e:expr) => {
        if !$e {
            return Err(format!("E6 line {}: {}", line!(), stringify!($e)));
        }
    };
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn gz(p: &Path) -> R<Vec<u8>> {
    let mut out = Vec::new();
    MultiGzDecoder::new(File::open(p).map_err(err)?)
        .take(MAX_DECODE + 1)
        .read_to_end(&mut out)
        .map_err(err)?;
    ck!(out.len() as u64 <= MAX_DECODE);
    Ok(out)
}
fn read(p: &Path) -> R<Vec<u8>> {
    let mut out = Vec::new();
    File::open(p)
        .map_err(err)?
        .take(MAX_DECODE + 1)
        .read_to_end(&mut out)
        .map_err(err)?;
    ck!(out.len() as u64 <= MAX_DECODE);
    Ok(out)
}
fn parse<'a, T: Deserialize<'a>>(b: &'a [u8]) -> R<T> {
    serde_json::from_slice(b).map_err(err)
}
fn add(a: u64, b: u64) -> R<u64> {
    a.checked_add(b).ok_or("u64 overflow".into())
}
fn sub(a: u64, b: u64) -> R<u64> {
    a.checked_sub(b).ok_or("u64 underflow".into())
}
fn mul(a: u64, b: u64) -> R<u64> {
    a.checked_mul(b).ok_or("u64 overflow".into())
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum Class {
    Car,
    Bus,
    Truck,
}
impl Class {
    fn rank(self) -> u64 {
        match self {
            Self::Car => 7680,
            Self::Bus => 15360,
            Self::Truck => 19200,
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum Status {
    Planned,
    Active,
    Done,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct RunState {
    status: Status,
    delivered: u64,
    boarded: Vec<usize>,
    loaded: Vec<usize>,
    actual_depart: Option<u64>,
    actual_arrival: Option<u64>,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum Phase {
    Waiting { ready: u64 },
    On { run: usize },
    Egress { due: u64 },
    Done,
}
impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Waiting { .. } => "Waiting",
            Self::On { .. } => "On",
            Self::Egress { .. } => "Egress",
            Self::Done => "Done",
        }
    }
}
#[derive(Debug, Deserialize)]
struct PersonState {
    leg: usize,
    ride: usize,
    phase: Phase,
    completed: Vec<u64>,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum CargoState {
    Waiting,
    On { run: usize },
    Delivered { tick: u64 },
}
impl CargoState {
    fn name(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::On { .. } => "On",
            Self::Delivered { .. } => "Delivered",
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
struct Vehicle {
    at: Option<usize>,
    active: Option<usize>,
    ready: u64,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Dispatch,
    Board,
    Load,
    Arrive,
    Alight,
    Deliver,
    LegComplete,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
struct Event {
    tick: u64,
    kind: Kind,
    run: usize,
    owner: Option<usize>,
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Span {
    owner: usize,
    lo: u64,
    hi: u64,
}
#[derive(Debug, Deserialize)]
struct Delay {
    f: u64,
    b: u64,
    k: u64,
    c: u64,
    n: u64,
    mode: String,
    hist: Vec<Counts>,
    now: Counts,
}
#[derive(Deserialize)]
struct State {
    input_sha: String,
    tick: u64,
    cursor: usize,
    ds: Vec<Delay>,
    queues: Vec<Vec<Span>>,
    pending: Vec<Vec<Span>>,
    runs: Vec<RunState>,
    people: Vec<PersonState>,
    cargo: Vec<CargoState>,
    vehicles: Vec<Vehicle>,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct Envelope {
    schema: String,
    input_sha: String,
    payload_sha: String,
    payload: String,
}
#[derive(Deserialize)]
struct Outer<'a> {
    context_sha256: String,
    #[serde(borrow)]
    context: &'a RawValue,
}
#[derive(Deserialize)]
struct Context<'a> {
    schema: String,
    source_sha256: String,
    registry_sha256: String,
    population: usize,
    day: usize,
    tick: u64,
    #[serde(borrow)]
    prior: Vec<&'a RawValue>,
    extra: Vec<usize>,
    input_sha256: String,
    state_sha256: String,
    road_file_sha256: String,
    road_bytes: usize,
    executed: u64,
    skipped: u64,
}
#[derive(Deserialize)]
struct Arm<'a> {
    source_sha256: String,
    initial_registry_sha256: String,
    #[serde(borrow)]
    epochs: Vec<&'a RawValue>,
}
#[derive(Deserialize)]
struct Epoch {
    input_sha256: String,
    executed_steps: u64,
    skipped_steps: u64,
    rows: Vec<Row>,
}
#[derive(Deserialize)]
struct Row(
    usize,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    Vec<u64>,
);
#[derive(Deserialize)]
struct E5<'a> {
    #[serde(borrow)]
    arm: &'a RawValue,
    #[serde(borrow)]
    profiles: Vec<Profile<'a>>,
}
#[derive(Deserialize)]
struct Profile<'a> {
    #[serde(borrow)]
    source: &'a RawValue,
}
#[derive(Deserialize)]
struct Source {
    run_rows: Vec<RunRow>,
    road_owners: Vec<Owner>,
    freight: Vec<Freight>,
    edges: Vec<Edge>,
    vehicles: Vec<IgnoredAny>,
}
#[derive(Deserialize)]
struct RunRow(
    Class,
    usize,
    usize,
    usize,
    Vec<usize>,
    u64,
    u64,
    u64,
    Status,
    u64,
    u64,
    u64,
    Vec<usize>,
    Vec<usize>,
);
#[derive(Deserialize)]
struct Owner(String, IgnoredAny, u64, Vec<Leg>);
#[derive(Deserialize)]
struct Leg {
    access_in: u64,
    access_out: u64,
    dwell_before: u64,
    release: u64,
    rides: Vec<usize>,
}
#[derive(Deserialize)]
struct Freight(IgnoredAny, u64, usize, IgnoredAny, IgnoredAny);
#[derive(Deserialize)]
struct Edge {
    length_m: u64,
}
#[derive(Deserialize, PartialEq, Eq)]
struct Summary {
    absolute_tick: u64,
    active_runs: usize,
    by_edge: Vec<[u64; 7]>,
    completed_legs: usize,
    day: usize,
    departure_cursor: usize,
    due_buckets: usize,
    due_people: usize,
    egress_people: usize,
    events: usize,
    inflight_cargo: usize,
    input_sha256: String,
    onboard_people: usize,
    partial_spans: usize,
    pending_spans: usize,
    population: usize,
    queue_spans: usize,
    state_sha256: String,
    tick: u64,
}
#[derive(Deserialize)]
struct Save {
    #[serde(flatten)]
    summary: Summary,
    context_sha256: String,
    road_file_sha256: String,
    road_bytes: usize,
    outer_bytes: usize,
    prefix_steps: u64,
    prior_days: usize,
    extra_count: usize,
}
#[derive(Deserialize)]
struct Resumed<'a> {
    #[serde(borrow)]
    arm: &'a RawValue,
    resume: Resume,
}
#[derive(Deserialize)]
struct Resume {
    #[serde(flatten)]
    summary: Summary,
    prefix_reintegrated_steps: u64,
    prior_days_reintegrated: u64,
    suffix_steps: u64,
    suffix_executed: u64,
    suffix_skipped: u64,
}

fn get<T>(s: &[T], i: usize) -> R<&T> {
    s.get(i)
        .ok_or_else(|| format!("index {i} outside {}", s.len()))
}
fn event(v: &mut Vec<Event>, t: u64, k: Kind, r: usize, o: Option<usize>) {
    v.push(Event {
        tick: t,
        kind: k,
        run: r,
        owner: o,
    })
}
fn audit(root: &Path, n: usize, day: usize, source_sha: &str, simd: bool) -> R<Value> {
    let prefix = root.join(E6).join(format!("C07_n{n}_d{day}"));
    let file = |suffix: &str| prefix.with_file_name(format!("C07_n{n}_d{day}.{suffix}"));
    let road_raw = gz(&file("road.json.gz"))?;
    let road_bytes = road_raw.len();
    let road_sha = sha(&road_raw);
    let env: Envelope = parse(&road_raw)?;
    drop(road_raw);
    ck!(env.schema == "akm3-k07-carrier-manifest-rank-v0");
    let payload_sha = sha(env.payload.as_bytes());
    let mut st: State = parse(env.payload.as_bytes())?;
    ck!(payload_sha == env.payload_sha);
    drop(env.payload);
    let ctx_raw = gz(&file("context.json.gz"))?;
    let outer_bytes = ctx_raw.len();
    let outer: Outer = parse(&ctx_raw)?;
    let c: Context = parse(outer.context.get().as_bytes())?;
    ck!(c.schema == "akm4-e6-active-fixed-v0");
    let sv: Save = parse(&read(&file("save.json"))?)?;
    let s = &sv.summary;
    let ref_raw = gz(&root.join(E3).join(format!("C07_n{n}_b1_g1.json.gz")))?;
    let ref_text = std::str::from_utf8(&ref_raw).map_err(err)?.trim();
    let reference: Arm = parse(ref_text.as_bytes())?;
    let e: Epoch = parse(get(&reference.epochs, day)?.get().as_bytes())?;
    let resume_raw = gz(&file("resume.json.gz"))?;
    let rr: Resumed = parse(&resume_raw)?;
    ck!(rr.arm.get() == ref_text);
    let rr = rr.resume;
    drop(resume_raw);
    let e5_raw = gz(&root.join(E5).join(format!("C07_n{n}_jump_r1.json.gz")))?;
    let e5: E5 = parse(&e5_raw)?;
    ck!(e5.arm.get() == ref_text);
    let src: Source = parse(get(&e5.profiles, day)?.source.get().as_bytes())?;
    drop(e5_raw);
    ck!(sha(outer.context.get().as_bytes()) == outer.context_sha256
        && outer.context_sha256 == sv.context_sha256);
    ck!(road_sha == c.road_file_sha256 && road_sha == sv.road_file_sha256);
    ck!(payload_sha == c.state_sha256 && payload_sha == s.state_sha256);
    ck!(source_sha == c.source_sha256 && source_sha == reference.source_sha256);
    ck!(road_bytes == c.road_bytes && road_bytes == sv.road_bytes && outer_bytes == sv.outer_bytes);
    ck!(c.prior.len() == day && reference.epochs.len() > day);
    let mut extra = Vec::new();
    for (x, y) in c.prior.iter().zip(&reference.epochs) {
        let x_value: Value = parse(x.get().as_bytes())?;
        let y_value: Value = parse(y.get().as_bytes())?;
        ck!(x_value == y_value);
        let ids: Vec<usize> = serde_json::from_value(
            x_value
                .get("activated_after")
                .ok_or("prior activation")?
                .clone(),
        )
        .map_err(err)?;
        extra.extend(ids);
    }
    ck!(extra == c.extra && c.registry_sha256 == reference.initial_registry_sha256);
    ck!(c.population == n && c.day == day);
    let cut = if day == 0 { 30600 * 32 } else { 63000 * 32 };
    ck!(st.tick == cut && c.tick == cut && s.tick == cut && s.day == day && s.population == n);
    ck!(s.absolute_tick == add(mul(day as u64, H)?, cut)?
        && sv.prefix_steps == cut / 4
        && sv.prior_days == day
        && sv.extra_count == extra.len());
    ck!(c.input_sha256 == env.input_sha
        && c.input_sha256 == st.input_sha
        && c.input_sha256 == e.input_sha256
        && c.input_sha256 == s.input_sha256);
    ck!(add(c.executed, c.skipped)? == cut / 4);
    ck!(rr.prefix_reintegrated_steps == 0
        && rr.prior_days_reintegrated == 0
        && rr.suffix_steps == (H - cut) / 4);
    ck!(
        add(rr.suffix_executed, rr.suffix_skipped)? == rr.suffix_steps
            && add(c.executed, rr.suffix_executed)? == e.executed_steps
            && add(c.skipped, rr.suffix_skipped)? == e.skipped_steps
    );
    ck!(*s == rr.summary);
    let (runs, owners, freight, edges) =
        (&src.run_rows, &src.road_owners, &src.freight, &src.edges);
    ck!(runs.len() == st.runs.len()
        && owners.len() == st.people.len()
        && freight.len() == st.cargo.len()
        && src.vehicles.len() == st.vehicles.len());
    ck!(edges.len() == 36 && st.ds.len() == 36 && st.queues.len() == 36 && st.pending.len() == 36);
    ck!(st.cursor == runs.iter().filter(|r| r.5 < cut).count() && st.cursor == s.departure_cursor);
    let (mut qn, mut pn, mut partial, mut ring_rows) = (0usize, 0usize, 0usize, 0usize);
    let mut placements = Vec::new();
    let mut edge_summary = Vec::with_capacity(36);
    for i in 0..36 {
        let (q, p, d, edge) = (&st.queues[i], &st.pending[i], &st.ds[i], &edges[i]);
        let l = edge.length_m;
        let f = mul(l, 32)? / 40;
        let b = mul(l, 32)? / 20;
        ck!((d.f, d.b, d.k, d.c, d.n, d.mode.as_str())
            == (f, b, mul(l, 1920)?, 800, cut / 4, "Ring"));
        let len = d.hist.len() as u64;
        ck!(len == add(f.max(b), 1)? && len > 0 && d.hist[(d.n % len) as usize] == d.now);
        ck!(ring::valid(&d.hist, d.n, d.k, d.c, simd));
        ring_rows += d.hist.len();
        let at = |delay: u64| {
            if d.n <= delay {
                Counts { a: 0, b: 0 }
            } else {
                d.hist[((d.n - delay) % len) as usize]
            }
        };
        let eligible = sub(at(f).a, d.now.b)?;
        let vacancy = sub(add(d.k, at(b).b)?, d.now.a)?;
        let mut masses = [0u64; 2];
        for (j, seq) in [q, p].into_iter().enumerate() {
            let mut prev: Option<Span> = None;
            for (ordinal, z) in seq.iter().enumerate() {
                let r = get(runs, z.owner)?;
                let w = r.0.rank();
                ck!(z.lo < z.hi && z.hi <= w && get(&st.runs, z.owner)?.status == Status::Active);
                ck!(!prev.is_some_and(|old| old.owner == z.owner && old.hi == z.lo));
                let pos = if j == 1 {
                    ck!(r.4.first() == Some(&i));
                    0
                } else {
                    r.4.iter().position(|&e| e == i).ok_or("span route")? + 1
                };
                placements.push(Placed {
                    run: z.owner,
                    pos,
                    ordinal,
                    lo: z.lo,
                    hi: z.hi,
                });
                partial += usize::from(z.lo > 0 || z.hi < w);
                prev = Some(*z);
                masses[j] = add(masses[j], z.hi - z.lo)?;
            }
        }
        qn += q.len();
        pn += p.len();
        ck!(masses[0] == sub(d.now.a, d.now.b)?);
        edge_summary.push([
            i as u64, masses[0], masses[1], d.now.a, d.now.b, eligible, vacancy,
        ]);
    }
    ck!(edge_summary == s.by_edge
        && (qn, pn, partial) == (s.queue_spans, s.pending_spans, s.partial_spans));
    placements.sort_unstable_by_key(|x| (x.run, std::cmp::Reverse(x.pos), x.ordinal));
    let (mut expected_a, mut expected_b) = ([0u64; 36], [0u64; 36]);
    let mut expected = Vec::with_capacity(st.events.len());
    let mut active = 0usize;
    let mut active_vehicle = vec![None; st.vehicles.len()];
    let (mut first, mut latest) = (
        vec![None::<usize>; st.vehicles.len()],
        vec![None::<usize>; st.vehicles.len()],
    );
    let mut offset = 0usize;
    for (i, (r, v)) in runs.iter().zip(&st.runs).enumerate() {
        let RunRow(
            class,
            vehicle,
            _,
            _,
            path,
            dep,
            seats,
            cap,
            status,
            terminal_rank,
            actual_dep,
            arr,
            boarded,
            loaded,
        ) = r;
        let w = class.rank();
        ck!(*vehicle < st.vehicles.len()
            && *status == Status::Done
            && *terminal_rank == w
            && dep == actual_dep
            && !path.is_empty());
        let mut mask = 0u64;
        for &edge in path {
            ck!(edge < 36 && mask & (1 << edge) == 0);
            mask |= 1 << edge;
        }
        let less = |j: usize, k: usize| (runs[j].5, j) < (runs[k].5, k);
        if first[*vehicle].is_none_or(|j| less(i, j)) {
            first[*vehicle] = Some(i);
        }
        let start = offset;
        while offset < placements.len() && placements[offset].run == i {
            offset += 1
        }
        let spans = &placements[start..offset];
        let fired = *dep < cut;
        let done = fired && *arr <= cut;
        ck!(v.status
            == if done {
                Status::Done
            } else if fired {
                Status::Active
            } else {
                Status::Planned
            });
        if !fired {
            ck!(v.delivered == 0
                && v.boarded.is_empty()
                && v.loaded.is_empty()
                && v.actual_depart.is_none()
                && v.actual_arrival.is_none()
                && spans.is_empty());
            continue;
        }
        if latest[*vehicle].is_none_or(|j| less(j, i)) {
            latest[*vehicle] = Some(i);
        }
        ck!(v.actual_depart == Some(*dep)
            && v.actual_arrival == done.then_some(*arr)
            && v.boarded == *boarded
            && v.loaded == *loaded);
        ck!(mul(v.boarded.len() as u64, Q)? <= *seats);
        let mut mass = 0u64;
        for &j in loaded {
            mass = add(mass, get(freight, j)?.1)?;
        }
        ck!(mass <= *cap);
        event(&mut expected, *dep, Kind::Dispatch, i, None);
        for &j in boarded {
            ck!(j < owners.len());
            event(&mut expected, *dep, Kind::Board, i, Some(j));
        }
        for &j in loaded {
            event(&mut expected, *dep, Kind::Load, i, Some(j));
        }
        if done {
            ck!(v.delivered == w && spans.is_empty());
            event(&mut expected, *arr, Kind::Arrive, i, None);
            for &j in boarded {
                event(&mut expected, *arr, Kind::Alight, i, Some(j));
            }
            for &j in loaded {
                event(&mut expected, *arr, Kind::Deliver, i, Some(j));
            }
        } else {
            ck!(v.delivered < w && active_vehicle[*vehicle].is_none());
            active += 1;
            active_vehicle[*vehicle] = Some(i);
        }
        rank::reconstruct(
            path,
            v.delivered,
            w,
            spans,
            &mut expected_a,
            &mut expected_b,
        )?;
    }
    ck!(offset == placements.len() && active == s.active_runs);
    for (i, d) in st.ds.iter().enumerate() {
        ck!(expected_a[i] == d.now.a && expected_b[i] == d.now.b);
    }
    for (i, v) in st.vehicles.iter().enumerate() {
        let want = if let Some(j) = active_vehicle[i] {
            Vehicle {
                at: None,
                active: Some(j),
                ready: 0,
            }
        } else if let Some(j) = latest[i] {
            let r = &runs[j];
            ck!(r.11 <= cut);
            Vehicle {
                at: Some(r.3),
                active: None,
                ready: add(r.11, 160)?,
            }
        } else {
            let r = get(runs, first[i].ok_or("vehicle without runs")?)?;
            Vehicle {
                at: Some(r.2),
                active: None,
                ready: 0,
            }
        };
        ck!(*v == want);
    }
    ck!(e.rows.len() == n);
    let mut rows = vec![None; n];
    for r in &e.rows {
        ck!(r.0 < n && rows[r.0].is_none());
        rows[r.0] = Some(r.5.as_slice());
    }
    let mut phases = BTreeMap::<&str, usize>::new();
    let mut due = BTreeMap::<u64, usize>::new();
    let mut completed = 0usize;
    for (i, (o, v)) in owners.iter().zip(&st.people).enumerate() {
        let id =
            o.0.strip_prefix('r')
                .ok_or("owner prefix")?
                .parse::<usize>()
                .map_err(err)?;
        ck!(id < n && o.2 == Q);
        let final_ticks = rows[id].ok_or("missing terminal row")?;
        let legs = &o.3;
        ck!(final_ticks.len() == 2
            && legs.len() == 2
            && final_ticks.windows(2).all(|w| w[0] <= w[1]));
        let j = final_ticks.partition_point(|&t| t < cut);
        let done = &final_ticks[..j];
        completed += j;
        ck!(v.completed == done && v.leg == j);
        for (k, &t) in done.iter().enumerate() {
            let run = *legs[k].rides.last().ok_or("missing leg run")?;
            ck!(run < runs.len());
            event(&mut expected, t, Kind::LegComplete, run, Some(i));
        }
        let (phase, ride) = if j == legs.len() {
            (Phase::Done, 0)
        } else {
            let l = &legs[j];
            ck!(l.rides.len() == 1);
            let ri = l.rides[0];
            let r = get(runs, ri)?;
            ck!(final_ticks[j] == add(r.11, l.access_out)?);
            if r.5 >= cut {
                let release = sub(l.release, mul(day as u64, H)?)?;
                let ready = if j == 0 {
                    release
                } else {
                    release.max(add(done[j - 1], l.dwell_before.max(1))?)
                };
                (
                    Phase::Waiting {
                        ready: add(ready, l.access_in)?,
                    },
                    0,
                )
            } else if r.11 > cut {
                (Phase::On { run: ri }, 0)
            } else {
                ck!(final_ticks[j] >= cut);
                *due.entry(final_ticks[j]).or_default() += 1;
                (
                    Phase::Egress {
                        due: final_ticks[j],
                    },
                    1,
                )
            }
        };
        ck!(v.phase == phase && v.ride == ride);
        *phases.entry(phase.name()).or_default() += 1;
    }
    ck!(completed == s.completed_legs
        && phases.get("On").copied().unwrap_or(0) == s.onboard_people
        && phases.get("Egress").copied().unwrap_or(0) == s.egress_people);
    ck!(due.len() == s.due_buckets && due.values().sum::<usize>() == s.due_people);
    let mut cargo_phases = BTreeMap::<&str, usize>::new();
    for (o, v) in freight.iter().zip(&st.cargo) {
        let r = get(runs, o.2)?;
        let want = if r.5 >= cut {
            CargoState::Waiting
        } else if r.11 > cut {
            CargoState::On { run: o.2 }
        } else {
            CargoState::Delivered { tick: r.11 }
        };
        ck!(*v == want);
        *cargo_phases.entry(want.name()).or_default() += 1;
    }
    ck!(cargo_phases.get("On").copied().unwrap_or(0) == s.inflight_cargo);
    ck!(st.events.windows(2).all(|v| v[0].tick <= v[1].tick)
        && st.events.last().is_some_and(|v| v.tick <= cut)
        && st.events.len() == s.events);
    expected.sort_unstable();
    st.events.sort_unstable();
    ck!(expected == st.events);
    Ok(
        json!({"population":n,"day":day,"cut_tick":cut,"state_sha256":c.state_sha256,
        "run_records":runs.len(),"person_records":owners.len(),"cargo_records":freight.len(),"vehicle_records":st.vehicles.len(),
        "ring_rows":ring_rows,"event_records":st.events.len(),"edge_rank_ledgers":36,
        "active_runs":active,"queue_spans":qn,"pending_spans":pn,"partial_spans":partial,
        "phase_counts":phases,"cargo_phases":cargo_phases,"due_buckets":due.len(),
        "actual_prior_activated_ids":c.extra.len(),"saved_prefix_steps":cut/4,"resumed_suffix_steps":rr.suffix_steps,
        "prefix_steps_reintegrated":0,"final_arm_byte_identical":true,"road_bytes":road_bytes,"outer_bytes":outer_bytes}),
    )
}
pub fn command(args: &[String]) -> R<Value> {
    ck!(args.len() == 3);
    let root = Path::new(&args[0]);
    let threads = args[1].parse::<usize>().map_err(err)?;
    ck!((1..=3).contains(&threads));
    let simd = match args[2].as_str() {
        "auto" => true,
        "scalar" => false,
        _ => return Err("mode must be auto or scalar".into()),
    };
    let source_sha = sha(&read(&root.join(SOURCE))?);
    let cuts = [(1000, 0), (100000, 0), (100000, 1)];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(err)?;
    let arms: Vec<Value> = pool.install(|| {
        cuts.par_iter()
            .map(|&(n, d)| {
                audit(root, n, d, &source_sha, simd).map_err(|e| format!("cut {n}/{d}: {e}"))
            })
            .collect::<R<Vec<_>>>()
    })?;
    let mut totals = BTreeMap::new();
    for key in [
        "run_records",
        "person_records",
        "cargo_records",
        "vehicle_records",
        "ring_rows",
        "event_records",
        "edge_rank_ledgers",
    ] {
        let mut sum = 0u64;
        for x in &arms {
            sum = add(sum, x[key].as_u64().ok_or("summary count")?)?;
        }
        totals.insert(key, sum);
    }
    Ok(
        json!({"scope":"Independent exact snapshot reconstruction from prior terminal source and rank partitions, event multiset and chronological order, not independent transition reintegration or proof of authenticity","arms":arms,"totals":totals}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_multiset_ties() {
        let mut a = vec![];
        event(&mut a, 1, Kind::Board, 0, Some(1));
        event(&mut a, 1, Kind::Dispatch, 0, None);
        let mut b = a.clone();
        b.reverse();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
        b.push(b[0]);
        assert_ne!(a, b);
    }
    #[test]
    fn rejects_threads_and_mode() {
        assert!(command(&[".".into(), "0".into(), "auto".into()]).is_err());
        assert!(command(&[".".into(), "1".into(), "bad".into()]).is_err());
    }
}
