//! Independent native port of the frozen E7 Python audit.
//! No simulator imports: geometry, source and terminal receipt verification only.
use flate2::read::MultiGzDecoder;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
type R<T> = Result<T, String>;
const HZ: u64 = 32;
const DAY: u64 = 86400 * HZ;
const Q: u64 = 16_000_000_000;
const MAX_DECODE: u64 = 1 << 30;
const CITIES: [(&str, &str); 3] = [
    ("valley", "valley_weekday_s7"),
    ("river", "river_weekday_s17"),
    ("coastal", "coastal_weekend_s41"),
];
const E7: &str = "artifacts/akm4_existing_e7_20261130";
const MANIFEST: &str = "artifacts/akm3_k11_original_preflight_20261130/manifests";
macro_rules! ck {
    ($e:expr) => {
        if !$e {
            return Err(format!("E7 audit line {}: {}", line!(), stringify!($e)));
        }
    };
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn arr(x: &Value) -> R<&Vec<Value>> {
    x.as_array().ok_or("array".into())
}
fn s(x: &Value) -> R<&str> {
    x.as_str().ok_or("string".into())
}
fn n(x: &Value) -> R<u64> {
    x.as_u64().ok_or("unsigned integer".into())
}
fn f(x: &Value) -> R<f64> {
    x.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("finite number".into())
}
fn read(p: &Path) -> R<Vec<u8>> {
    fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn json_bytes<T: serde::de::DeserializeOwned>(raw: &[u8]) -> R<T> {
    serde_json::from_slice(raw).map_err(err)
}
fn decode<T: serde::de::DeserializeOwned>(r: impl Read) -> R<T> {
    let mut limited = MultiGzDecoder::new(r).take(MAX_DECODE + 1);
    let mut bytes = Vec::new();
    limited.read_to_end(&mut bytes).map_err(err)?;
    ck!(bytes.len() as u64 <= MAX_DECODE);
    json_bytes(&bytes)
}
fn gz<T: serde::de::DeserializeOwned>(p: &Path) -> R<T> {
    decode(File::open(p).map_err(err)?).map_err(|e| format!("{}: {e}", p.display()))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Edge {
    id: String,
    from: usize,
    to: usize,
    length_m: u64,
    original_length_bits: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Route {
    h: usize,
    d: usize,
    primary: Vec<usize>,
    alternate: Option<Vec<usize>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Geo {
    source_sha256: String,
    source_city: String,
    source_schedule: String,
    original_links: usize,
    original_nodes: usize,
    original_turns: usize,
    scc_links: usize,
    eligible_anchors: usize,
    anchors: Vec<usize>,
    stops: Vec<String>,
    edges: Vec<Edge>,
    routes: Vec<Route>,
    closed_edges: Vec<usize>,
    selected_bridge_prefix: Option<String>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
enum Mode {
    Car,
    Bus,
    Truck,
    Walk,
    Stationary,
}
#[derive(Debug, Deserialize)]
struct RunState {
    status: String,
    delivered: u64,
    actual_depart: u64,
    actual_arrival: u64,
    boarded: Vec<usize>,
    loaded: Vec<usize>,
}
type Run = (
    Mode,
    usize,
    usize,
    usize,
    Vec<usize>,
    u64,
    u64,
    u64,
    RunState,
);
#[derive(Debug, Deserialize)]
struct Leg {
    release: u64,
    access_in: u64,
    access_out: u64,
    dwell_before: u64,
    rides: Vec<usize>,
}
#[derive(Debug, Deserialize)]
struct Owner {
    id: String,
    q: u64,
    class: Mode,
    legs: Vec<Leg>,
}
#[derive(Debug, Deserialize)]
struct PersonState {
    phase: String,
    leg: usize,
    ride: usize,
    completed: [u64; 2],
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Vehicle {
    at: usize,
    active: Option<usize>,
    ready: u64,
}
#[derive(Debug, Deserialize)]
struct Cargo {
    id: String,
    grams: u64,
    run: usize,
    ready: u64,
}
#[derive(Debug, Deserialize)]
enum CargoState {
    Delivered { tick: u64 },
}
type Row = (
    usize,
    usize,
    Mode,
    Option<usize>,
    Option<[u64; 2]>,
    Vec<u64>,
);
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Metrics {
    requested: u64,
    completed: u64,
    censored: u64,
    truncated_ticks: u64,
    completed_chains: u64,
    cross_side_requested: u64,
    cross_side_completed: u64,
    by_mode: BTreeMap<Mode, [u64; 3]>,
    access: [[u64; 2]; 16],
}
#[derive(Debug, Deserialize)]
struct Work {
    steps: u64,
    transfer_operations: u64,
}
#[derive(Debug, Deserialize)]
struct Epoch {
    day: u64,
    absolute_start_tick: u64,
    observation_tick: u64,
    update_tick: u64,
    extra_before: Vec<usize>,
    boundary: BTreeMap<String, bool>,
    executed_steps: u64,
    skipped_steps: u64,
    queues: Vec<Vec<Value>>,
    pending: Vec<Vec<Value>>,
    road_runs: Vec<Run>,
    road_owners: Vec<(Owner, PersonState)>,
    rows: Vec<Row>,
    cargo: Vec<(Cargo, CargoState)>,
    vehicles: Vec<Vehicle>,
    road_completed_runs: usize,
    road_cancelled_runs: usize,
    road_active_runs: usize,
    road_totals: Vec<[u64; 2]>,
    cargo_requested_g: u64,
    cargo_delivered_g: u64,
    metrics: Metrics,
    source_od_sha256: String,
    activated_after: Vec<usize>,
    destination_spare_used: [usize; 16],
    work: Work,
}
#[derive(Debug, Deserialize)]
struct Arm {
    city: String,
    population: usize,
    weekend: bool,
    geometry: Geo,
    release_accepted: bool,
    status: String,
    epochs: Vec<Epoch>,
}
#[derive(Clone, Copy, Debug)]
struct ArmSpec {
    city: usize,
    n: usize,
    weekend: bool,
}
fn archive(root: &Path, a: ArmSpec) -> PathBuf {
    root.join(E7).join(format!(
        "C07_{}_{}_n{}_r1.json.gz",
        CITIES[a.city].0,
        if a.weekend { "weekend" } else { "weekday" },
        a.n
    ))
}
fn manifest(root: &Path, city: usize) -> PathBuf {
    root.join(MANIFEST)
        .join(format!("{}.dt10.json", CITIES[city].1))
}
fn dfs_order(adj: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; adj.len()];
    let mut order = vec![];
    for i in 0..adj.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut st = vec![(i, 0)];
        while let Some((u, k)) = st.last_mut() {
            if *k == adj[*u].len() {
                order.push(*u);
                st.pop();
            } else {
                let v = adj[*u][*k];
                *k += 1;
                if !seen[v] {
                    seen[v] = true;
                    st.push((v, 0));
                }
            }
        }
    }
    order
}
fn scc(ids: &[&str], adj: &[Vec<usize>]) -> Vec<bool> {
    let mut rev = vec![vec![]; adj.len()];
    for (i, vs) in adj.iter().enumerate() {
        for &j in vs {
            rev[j].push(i)
        }
    }
    let mut seen = vec![false; adj.len()];
    let mut best = Vec::<usize>::new();
    let mut tie = "";
    for i in dfs_order(adj).into_iter().rev() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut st = vec![i];
        let mut group = vec![];
        while let Some(u) = st.pop() {
            group.push(u);
            for &v in &rev[u] {
                if !seen[v] {
                    seen[v] = true;
                    st.push(v)
                }
            }
        }
        let key = group.iter().map(|&i| ids[i]).min().unwrap();
        if group.len() > best.len() || (group.len() == best.len() && key < tie) {
            best = group;
            tie = key;
        }
    }
    let mut keep = vec![false; adj.len()];
    for i in best {
        keep[i] = true
    }
    keep
}
struct Tree {
    pred: Vec<usize>,
    end: Vec<usize>,
}
impl Tree {
    fn new(
        adj: &[Vec<usize>],
        ends: &[[usize; 2]],
        starts: &[usize],
        keep: &[bool],
        ban: &[bool],
        nodes: usize,
    ) -> Self {
        let mut pred = vec![usize::MAX; adj.len()];
        let mut end = vec![usize::MAX; nodes];
        let mut q = VecDeque::new();
        for &i in starts {
            if keep[i] && !ban[i] {
                pred[i] = usize::MAX - 1;
                q.push_back(i)
            }
        }
        while let Some(i) = q.pop_front() {
            let d = ends[i][1];
            if end[d] == usize::MAX {
                end[d] = i;
            }
            for &j in &adj[i] {
                if keep[j] && !ban[j] && pred[j] == usize::MAX {
                    pred[j] = i;
                    q.push_back(j)
                }
            }
        }
        Self { pred, end }
    }
    fn path(&self, d: usize) -> Option<Vec<usize>> {
        let mut i = self.end[d];
        if i == usize::MAX {
            return None;
        }
        let mut p = vec![i];
        while self.pred[i] != usize::MAX - 1 {
            i = self.pred[i];
            p.push(i)
        }
        p.reverse();
        Some(p)
    }
}
struct Context {
    g: Geo,
    stats: Value,
    freight: Vec<(String, u64)>,
    route: [Option<usize>; 256],
    district: Vec<usize>,
}
fn geometry(root: &Path, city: usize, g: Geo) -> R<Context> {
    let raw = read(&manifest(root, city))?;
    let m: Value = json_bytes(&raw)?;
    let st = &m["static"];
    ck!(sha(&raw) == g.source_sha256);
    ck!(s(&st["city_identity"])? == g.source_city
        && s(&st["schedule_identity"])? == g.source_schedule);
    let ids = arr(&st["link_ids"])?.iter().map(s).collect::<R<Vec<_>>>()?;
    let ix = ids
        .iter()
        .enumerate()
        .map(|(i, &x)| (x, i))
        .collect::<BTreeMap<_, _>>();
    let arcs = arr(&st["route_arcs"])?;
    ck!(ids.len() == g.original_links && arcs.len() == ids.len() && ix.len() == ids.len());
    let mut nodes = BTreeSet::new();
    for r in arcs {
        nodes.insert(s(&r[1])?);
        nodes.insert(s(&r[2])?);
    }
    let nodes = nodes.into_iter().collect::<Vec<_>>();
    ck!(nodes.len() == g.original_nodes
        && g.stops.iter().map(String::as_str).eq(nodes.iter().copied()));
    let ni = nodes
        .iter()
        .enumerate()
        .map(|(i, &x)| (x, i))
        .collect::<BTreeMap<_, _>>();
    let mut ends = vec![[usize::MAX; 2]; ids.len()];
    let mut starts = vec![vec![]; nodes.len()];
    for r in arcs {
        let i = ix[s(&r[0])?];
        ck!(ends[i][0] == usize::MAX);
        ends[i] = [ni[s(&r[1])?], ni[s(&r[2])?]];
        starts[ends[i][0]].push(i);
    }
    let mut adj = vec![vec![]; ids.len()];
    let mut turns = BTreeSet::new();
    for r in arr(&st["allowed_turns"])? {
        let i = ix[s(&r[0])?];
        let j = ix[s(&r[1])?];
        ck!(ends[i][1] == ends[j][0] && turns.insert((i, j)));
        adj[i].push(j);
    }
    ck!(turns.len() == g.original_turns);
    for v in starts.iter_mut().chain(adj.iter_mut()) {
        v.sort_unstable_by_key(|&i| ids[i]);
    }
    let keep = scc(&ids, &adj);
    ck!(keep.iter().filter(|&&k| k).count() == g.scc_links);
    let mut incoming = vec![false; nodes.len()];
    let mut outgoing = vec![false; nodes.len()];
    for (i, e) in ends.iter().enumerate() {
        if keep[i] {
            outgoing[e[0]] = true;
            incoming[e[1]] = true;
        }
    }
    let mut candidates = BTreeSet::new();
    for a in arr(&st["activities"])? {
        let label: Value = serde_json::from_str(s(&a[0])?).map_err(err)?;
        if label["kind"] == "residential" {
            if let Some(&i) = ni.get(s(&a[3])?) {
                if incoming[i] && outgoing[i] {
                    candidates.insert(i);
                }
            }
        }
    }
    let c = candidates.into_iter().collect::<Vec<_>>();
    ck!(c.len() == g.eligible_anchors && c.len() >= 16);
    let anchors = (0..16)
        .map(|i| c[i * (c.len() - 1) / 15])
        .collect::<Vec<_>>();
    ck!(anchors == g.anchors);
    let bridge = ids
        .iter()
        .enumerate()
        .filter(|(i, x)| keep[*i] && x.starts_with("b:"))
        .filter_map(|(_, x)| x.rsplit_once('|').map(|(p, _)| p))
        .min();
    ck!(bridge == g.selected_bridge_prefix.as_deref());
    let ban = ids
        .iter()
        .map(|x| bridge.is_some_and(|b| x.rsplit_once('|').is_some_and(|(a, _)| a == b)))
        .collect::<Vec<_>>();
    let none = vec![false; ids.len()];
    let trees = anchors
        .iter()
        .map(|&i| Tree::new(&adj, &ends, &starts[i], &keep, &none, nodes.len()))
        .collect::<Vec<_>>();
    let alt = anchors
        .iter()
        .map(|&i| Tree::new(&adj, &ends, &starts[i], &keep, &ban, nodes.len()))
        .collect::<Vec<_>>();
    let lengths = arr(&st["groups"])?
        .iter()
        .map(|x| f(&x[0]))
        .collect::<R<Vec<_>>>()?;
    ck!(lengths.len() == ids.len());
    let chosen = g
        .edges
        .iter()
        .map(|e| ix[e.id.as_str()])
        .collect::<Vec<_>>();
    let mut map = vec![usize::MAX; ids.len()];
    for (i, &j) in chosen.iter().enumerate() {
        ck!(map[j] == usize::MAX);
        map[j] = i;
        let e = &g.edges[i];
        let l = lengths[j];
        let a = e.length_m;
        ck!([e.from, e.to] == ends[j]
            && e.original_length_bits == l.to_bits()
            && a % 5 == 0
            && a as f64 >= l
            && a as f64 - l < 5.);
        ck!(1920 * a == 800 * (4 * a / 5 + 8 * a / 5));
    }
    let mut used = BTreeSet::new();
    let mut route = [None; 256];
    let mut lens = vec![];
    let mut hops = vec![];
    let mut detours = 0;
    let mut round = 0f64;
    ck!(g.routes.len() == 240);
    for (i, r) in g.routes.iter().enumerate() {
        ck!(r.h < 16 && r.d < 16 && r.h != r.d && route[r.h * 16 + r.d].replace(i).is_none());
        let p = trees[r.h].path(anchors[r.d]).ok_or("missing primary")?;
        let a = if p.iter().any(|&i| ban[i]) {
            alt[r.h].path(anchors[r.d])
        } else {
            None
        };
        let remap = |v: &[usize]| v.iter().map(|&j| map[j]).collect::<Vec<_>>();
        ck!(r.primary == remap(&p) && r.alternate == a.as_ref().map(|v| remap(v)));
        for path in std::iter::once(&p).chain(a.iter()) {
            ck!(
                path.iter().copied().collect::<BTreeSet<_>>().len() == path.len()
                    && path.windows(2).all(|w| turns.contains(&(w[0], w[1])))
            );
            used.extend(path.iter().copied());
            let mut orig = 0.;
            let mut aligned = 0u64;
            for &j in path {
                ck!(map[j] != usize::MAX);
                orig += lengths[j];
                aligned += g.edges[map[j]].length_m;
            }
            let bias = aligned as f64 - orig;
            ck!(bias >= 0. && bias < 5. * path.len() as f64 + 1e-8);
            round = round.max(bias);
        }
        lens.push(p.iter().map(|&j| g.edges[map[j]].length_m).sum::<u64>());
        hops.push(p.len());
        detours += usize::from(a.is_some());
    }
    ck!(used.iter().copied().eq(chosen.iter().copied()));
    ck!(g.closed_edges
        == chosen
            .iter()
            .enumerate()
            .filter_map(|(i, &j)| ban[j].then_some(i))
            .collect::<Vec<_>>());
    let mut freight = vec![];
    let mut fi = BTreeSet::new();
    for r in arr(&m["calendar"]["freight"])? {
        let id = s(&r[0])?.to_owned();
        let grams = (f(&r[2])? * 1000.).round_ties_even();
        ck!(grams >= 0. && grams <= 1_000_000. && fi.insert(id.clone()));
        freight.push((id, grams as u64));
    }
    ck!(freight.iter().map(|x| x.1).sum::<u64>() == 1_000_000);
    let stats = json!({"original_links":ids.len(),"scc_links":g.scc_links,"eligible_anchors":c.len(),"anchors":anchors.iter().map(|&i|nodes[i]).collect::<Vec<_>>(),
        "projected_links":chosen.len(),"primary_paths":g.routes.len(),"alternates":detours,"closed_edges":g.closed_edges.iter().map(|&i|&g.edges[i].id).collect::<Vec<_>>(),
        "primary_min_m":lens.iter().min(),"primary_max_m":lens.iter().max(),"primary_mean_m":lens.iter().sum::<u64>()as f64/lens.len()as f64,
        "primary_max_hops":hops.iter().max(),"max_path_rounding_m":round,"max_path_free_time_bias_s":round/10.,"freight_source_rows":freight.len()});
    let mut district = vec![usize::MAX; nodes.len()];
    for (i, &j) in anchors.iter().enumerate() {
        district[j] = i;
    }
    Ok(Context {
        g,
        stats,
        freight,
        route,
        district,
    })
}
fn destination(i: usize, h: usize) -> usize {
    let side = if i / 16 % 2 == 0 { 1 - h / 8 } else { h / 8 };
    8 * side + (h % 8 + 1 + i / 32 % 7) % 8
}
fn cohort(i: usize, n: usize, w: bool) -> (usize, Mode) {
    let mut cursor = 0;
    let mut used = 0;
    for (p, tot) in [
        (0, if w { n / 10 } else { n * 40 / 100 }),
        (1, if w { 0 } else { n * 5 / 100 }),
        (2, if w { n * 40 / 100 } else { n * 15 / 100 }),
    ] {
        let car = tot * 60 / 100;
        let bus = if p == 2 {
            (if w { n / 8 } else { n * 15 / 100 }) - used
        } else {
            tot * 25 / 100
        };
        used += bus;
        for (mode, count) in [
            (Mode::Car, car),
            (Mode::Bus, bus),
            (Mode::Walk, tot - car - bus),
        ] {
            if i >= cursor && i < cursor + count {
                return (p, mode);
            }
            cursor += count;
        }
    }
    (3, Mode::Stationary)
}
fn windows(p: usize, w: bool) -> [u64; 4] {
    if w {
        [
            [32400, 36000, 50400, 54000],
            [36000, 39600, 50400, 54000],
            [36000, 43200, 57600, 64800],
        ][p]
    } else {
        [
            [25200, 32400, 61200, 68400],
            [28800, 32400, 54000, 57600],
            [36000, 39600, 46800, 50400],
        ][p]
    }
}
fn nominal(i: usize, p: usize, j: usize, w: bool) -> u64 {
    let v = windows(p, w);
    let (lo, hi) = (v[2 * j], v[2 * j + 1]);
    HZ * (lo + (i as u64 * 2654435761 + (j as u64 + 1) * 104729) % (hi - lo))
}
fn owner_id(o: &Owner) -> R<usize> {
    o.id.strip_prefix('r')
        .ok_or("owner prefix")?
        .parse()
        .map_err(err)
}
struct HashWriter(Sha256);
impl Write for HashWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.update(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn od_hash(rows: &[Row]) -> R<String> {
    let mut w = HashWriter(Sha256::new());
    w.write_all(b"[").map_err(err)?;
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            w.write_all(b",").map_err(err)?;
        }
        serde_json::to_writer(&mut w, &(r.0, r.1, r.2, r.3, r.4)).map_err(err)?;
    }
    w.write_all(b"]").map_err(err)?;
    Ok(format!("{:x}", w.0.finalize()))
}
fn audit_arm(x: Arm, spec: ArmSpec, c: &Context) -> R<Value> {
    let n = x.population;
    let w = x.weekend;
    let g = &c.g;
    ck!(x.city == CITIES[spec.city].0
        && n == spec.n
        && w == spec.weekend
        && x.geometry == *g
        && !x.release_accepted
        && x.status == "COMPLETE_THREE_DAYS"
        && x.epochs.len() == 3);
    let mut extra = vec![];
    let mut extra_flag = vec![false; n];
    let mut stock = [0usize; 16];
    let mut days = vec![];
    let mut counts = BTreeMap::<&str, u64>::new();
    for (day, e) in x.epochs.into_iter().enumerate() {
        let day = day as u64;
        ck!(e.day == day
            && e.absolute_start_tick == day * DAY
            && e.observation_tick == day * DAY + 43200 * HZ
            && e.update_tick == (day + 1) * DAY
            && e.extra_before == extra);
        let boundary_keys = [
            "all_cargo_delivered",
            "all_carriers_done",
            "all_people_returned",
            "all_vehicles_returned",
            "quiescent",
            "road_empty_mature",
        ];
        ck!(boundary_keys
            .iter()
            .all(|k| e.boundary.get(*k) == Some(&true))
            && e.boundary.values().all(|&v| v));
        ck!(e.executed_steps + e.skipped_steps == DAY / 4
            && e.work.steps == DAY / 4
            && e.queues.iter().chain(&e.pending).all(Vec::is_empty));
        let runs = &e.road_runs;
        let owners = &e.road_owners;
        let cargo = &e.cargo;
        let rows = &e.rows;
        let vehicles = &e.vehicles;
        ck!(rows.len() == n
            && runs.len() == 2 * vehicles.len()
            && e.road_completed_runs == runs.len()
            && e.road_cancelled_runs == 0
            && e.road_active_runs == 0);
        for (k, v) in [
            ("owner_day_records", rows.len()),
            ("road_owner_records", owners.len()),
            ("vehicle_runs", runs.len()),
            ("vehicle_records", vehicles.len()),
            ("cargo_records", cargo.len()),
            ("rank_ledgers", g.edges.len()),
        ] {
            *counts.entry(k).or_default() += v as u64;
        }
        let mut expected_rank = vec![0u64; g.edges.len()];
        let mut pairs = vec![[usize::MAX; 2]; vehicles.len()];
        let mut free_ticks = vec![0u64; runs.len()];
        let mut riders = vec![Vec::<usize>::new(); runs.len()];
        let mut loads = vec![Vec::<usize>::new(); runs.len()];
        for (i, r) in runs.iter().enumerate() {
            let (cl, v, o, d, path, dep, seats, cg, st) = r;
            ck!(*v < vehicles.len() && *o < c.district.len() && *d < c.district.len());
            let (h, d) = (c.district[*o], c.district[*d]);
            ck!(h < 16 && d < 16 && h != d);
            let q = &g.routes[c.route[h * 16 + d].ok_or("missing route")?];
            let expected = if (v / 16 + v) % 2 == 0 {
                q.alternate.as_ref().unwrap_or(&q.primary)
            } else {
                &q.primary
            };
            ck!(path == expected);
            let rank = match cl {
                Mode::Car => 7680,
                Mode::Bus => 15360,
                Mode::Truck => 19200,
                _ => return Err("road mode".into()),
            };
            ck!(st.status == "Done"
                && st.delivered == rank
                && st.actual_depart == *dep
                && *dep < st.actual_arrival
                && st.actual_arrival <= DAY);
            let mut len = 0;
            for &j in path {
                ck!(j < g.edges.len());
                len += g.edges[j].length_m * 16 / 5;
                expected_rank[j] += rank;
            }
            free_ticks[i] = len + HZ;
            ck!(st.actual_arrival - *dep >= len && st.boarded.len() as u64 * Q <= *seats);
            let mut mass = 0u64;
            for &j in &st.loaded {
                ck!(j < cargo.len());
                mass += cargo[j].0.grams;
            }
            ck!(mass <= *cg);
            let p = &mut pairs[*v];
            if p[0] == usize::MAX {
                p[0] = i
            } else {
                ck!(p[1] == usize::MAX);
                p[1] = i;
            }
        }
        ck!(e.road_totals.len() == expected_rank.len()
            && e.road_totals
                .iter()
                .zip(&expected_rank)
                .all(|(a, &b)| *a == [b, b]));
        for (v, p) in pairs.iter().enumerate() {
            ck!(p[0] != usize::MAX && p[1] != usize::MAX);
            let (a, b) = (&runs[p[0]], &runs[p[1]]);
            ck!(a.0 == b.0
                && (a.2, a.3) == (b.3, b.2)
                && a.8.actual_arrival + 160 <= b.5
                && vehicles[v]
                    == (Vehicle {
                        at: a.2,
                        active: None,
                        ready: b.8.actual_arrival + 160
                    }));
        }
        let mut byid = vec![usize::MAX; n];
        let mut owner_ids = vec![];
        for (i, (o, st)) in owners.iter().enumerate() {
            let id = owner_id(o)?;
            ck!(id < n && o.q == Q && byid[id] == usize::MAX);
            byid[id] = i;
            owner_ids.push(id);
            ck!(st.phase == "Done" && st.leg == 2 && st.ride == 0 && o.legs.len() == 2);
            for (l, &t) in o.legs.iter().zip(&st.completed) {
                ck!(l.rides.len() == 1 && l.rides[0] < runs.len());
                let ri = l.rides[0];
                riders[ri].push(i);
                ck!(t == runs[ri].8.actual_arrival + l.access_out);
            }
        }
        let mut mass = 0u64;
        ck!(cargo.len() == c.freight.len());
        for (i, ((o, z), (oid, grams))) in cargo.iter().zip(&c.freight).enumerate() {
            ck!(&o.id == oid && o.grams == *grams && o.run < runs.len());
            let r = &runs[o.run];
            let CargoState::Delivered { tick } = z;
            ck!(r.0 == Mode::Truck && *tick == r.8.actual_arrival && o.ready == day * DAY + r.5);
            let dep = r.5 / HZ;
            let lo = if i * 5 < c.freight.len() * 3 {
                32400
            } else {
                54000
            };
            ck!(dep >= lo && dep < lo + 3600);
            loads[o.run].push(i);
            mass += grams;
        }
        ck!(mass == 1_000_000 && mass == e.cargo_requested_g && mass == e.cargo_delivered_g);
        for (i, r) in runs.iter().enumerate() {
            // Actual K07 order is not assumed; sort only if needed.
            let mut a = r.8.boarded.clone();
            let mut b = r.8.loaded.clone();
            a.sort_unstable();
            b.sort_unstable();
            ck!(a == riders[i] && b == loads[i]);
        }
        let mut access = [[0u64; 2]; 16];
        let mut free = [[0u64; 2]; 16];
        let mut modes = BTreeMap::<Mode, [u64; 3]>::new();
        let (mut req, mut elapsed, mut cross) = (0u64, 0u64, 0u64);
        for (i, r) in rows.iter().enumerate() {
            let (owner, h, mode, d, rel, done) = r;
            ck!(*owner == i && *h == i % 16);
            let (mut p, mut base) = cohort(i, n, w);
            if extra_flag[i] {
                p = 2;
                base = Mode::Car;
            }
            ck!(*mode == base);
            modes.entry(*mode).or_default()[0] += 1;
            if *mode == Mode::Stationary {
                ck!(d.is_none() && rel.is_none() && done.is_empty() && byid[i] == usize::MAX);
                continue;
            }
            let d = d.ok_or("destination")?;
            let rel = rel.ok_or("release")?;
            ck!(d == destination(i, *h) && done.len() == 2);
            for j in 0..2 {
                let v = windows(p, w);
                ck!(v[2 * j] * HZ <= rel[j]
                    && rel[j] < v[2 * j + 1] * HZ
                    && rel[j] <= done[j]
                    && done[j] <= DAY);
            }
            ck!(done[1] >= done[0] + 3600 * HZ);
            let lower = if *mode == Mode::Walk {
                ck!(byid[i] == usize::MAX);
                let l = if h / 8 == d / 8 { 200 } else { 500 };
                let travel = (l * 5 * HZ + 7 * 4 - 1) / (7 * 4) * 4 + HZ;
                ck!(done.as_slice()
                    == [
                        rel[0] + travel,
                        rel[1].max(rel[0] + travel + 3600 * HZ) + travel
                    ]);
                ck!((0..2).all(|j| rel[j] == nominal(i, p, j, w)));
                travel
            } else {
                ck!(byid[i] != usize::MAX);
                let (o, st) = &owners[byid[i]];
                ck!(o.class == *mode && st.completed == done.as_slice());
                for (j, l) in o.legs.iter().enumerate() {
                    ck!(l.release == rel[j] + day * DAY
                        && l.access_in == 0
                        && l.access_out == HZ
                        && l.dwell_before == if j == 0 { 0 } else { 3600 * HZ });
                    let ri = l.rides[0];
                    let rr = &runs[ri];
                    ck!(rr.5 == rel[j]
                        && [rr.2, rr.3]
                            == if j == 0 {
                                [g.anchors[*h], g.anchors[d]]
                            } else {
                                [g.anchors[d], g.anchors[*h]]
                            });
                    if *mode == Mode::Car {
                        ck!(rel[j] == nominal(i, p, j, w));
                    } else {
                        let rep = riders[ri]
                            .iter()
                            .map(|&k| owner_ids[k])
                            .min()
                            .ok_or("empty riders")?;
                        ck!(riders[ri].len() <= 25 && rel[j] == nominal(rep, p, j, w));
                    }
                }
                free_ticks[o.legs[0].rides[0]]
            };
            ck!(done[0] - rel[0] >= lower);
            req += 2;
            elapsed += done[0] - rel[0] + done[1] - rel[1];
            cross += 2 * u64::from(h / 8 != d / 8);
            access[*h][1] += 1;
            access[*h][0] += u64::from(done[0] <= 43200 * HZ && done[0] - rel[0] <= 120 * HZ);
            free[*h][1] += 1;
            free[*h][0] += u64::from(lower <= 120 * HZ && rel[0] + lower <= 43200 * HZ);
            let m = modes.get_mut(mode).unwrap();
            m[1] += 2;
            m[2] += 2;
        }
        let metrics = Metrics {
            requested: req,
            completed: req,
            censored: 0,
            truncated_ticks: elapsed,
            completed_chains: req / 2,
            cross_side_requested: cross,
            cross_side_completed: cross,
            by_mode: modes,
            access,
        };
        ck!(metrics == e.metrics
            && req == 2 * (n * (if w { 50 } else { 60 }) / 100 + extra.len()) as u64
            && od_hash(rows)? == e.source_od_sha256);
        let mut new = vec![];
        let mut used = [0usize; 16];
        let quota = (n + 1599) / 1600;
        if day < 2 {
            for i in n * (if w { 50 } else { 60 }) / 100..n {
                let h = i % 16;
                let d = destination(i, h);
                let [a, b] = access[h];
                if !extra_flag[i] && used[h] < quota && b > 0 && 2 * a >= b && stock[d] < 2 * quota
                {
                    used[h] += 1;
                    stock[d] += 1;
                    new.push(i);
                }
            }
        }
        ck!(new == e.activated_after && stock == e.destination_spare_used);
        for &i in &new {
            extra_flag[i] = true;
        }
        extra.extend_from_slice(&new);
        *counts.entry("requested_legs").or_default() += req;
        ck!(access
            .iter()
            .zip(&free)
            .all(|(a, b)| a[0] <= b[0] && a[1] == b[1]));
        let maxfrac = |v: &[[u64; 2]; 16]| {
            v.iter()
                .filter(|a| a[1] > 0)
                .map(|a| a[0] as f64 / a[1] as f64)
                .fold(0., f64::max)
        };
        let sumgood = |v: &[[u64; 2]; 16]| v.iter().map(|a| a[0]).sum::<u64>();
        let qualify =
            |v: &[[u64; 2]; 16]| v.iter().filter(|a| a[1] > 0 && 2 * a[0] >= a[1]).count();
        days.push(json!({"day":day,"requested":req,"completed":req,"mean_elapsed_s":elapsed as f64/HZ as f64/req as f64,
            "fast_access_good":sumgood(&access),"fast_access_total":access.iter().map(|a|a[1]).sum::<u64>(),
            "max_home_access_fraction":maxfrac(&access),"max_home_free_time_upper_fraction":maxfrac(&free),"homes_free_upper_can_qualify":qualify(&free),
            "fast_access_free_upper":sumgood(&free),"qualifying_homes":qualify(&access),"new_activated":new.len(),
            "road_completed_runs":runs.len(),"cargo_delivered_g":mass,"actual_rank_sum":expected_rank.iter().sum::<u64>(),"transfer_operations":e.work.transfer_operations}));
    }
    Ok(json!({"city":x.city,"population":n,"weekend":w,"days":days,"counts":counts}))
}
fn old_source(root: &Path, city: usize) -> R<Value> {
    let (city, case) = CITIES[city];
    let p = root.join(format!(
        "artifacts/akm3_k13_heldout_cities_20261130/runs/{case}/full.json"
    ));
    let raw = read(&p)?;
    let x: Value = json_bytes(&raw)?;
    let c = &x["plan"]["census"];
    let last = arr(&x["phases"])?.last().ok_or("empty historical phases")?;
    ck!(f(&last["time_s"])? == 86400.);
    let requested = n(&c["source_car_q"])? + n(&c["source_bus_q"])? + n(&c["source_noncar_q"])?;
    let car = n(&last["car"]["completed_q"])?;
    let bus = n(&last["bus"]["completed_q"])?;
    let done = car + bus;
    ck!(requested % Q == 0 && done <= requested);
    let q = |x: u64| x as f64 / Q as f64;
    Ok(
        json!({"city":city,"scope":"historical K13 original-source weighted reference, distinct law and denominator","requested_person_legs":q(requested),
        "completed_person_legs":q(done),"uncompleted_or_unsupported_person_legs":q(requested-done),"car_completed":q(car),"bus_completed":q(bus),
        "noncar_unassessed":q(n(&c["source_noncar_q"])?),"cargo_delivered_g":n(&last["cargo"]["delivered_g"])?,"source_receipt_sha256":sha(&raw)}),
    )
}
pub fn audit(root: &Path, threads: usize) -> R<Value> {
    ck!([1, 2, 4].contains(&threads));
    let mut contexts = vec![];
    let mut geo = BTreeMap::new();
    let mut specs = vec![];
    for city in 0..3 {
        let a = ArmSpec {
            city,
            n: 1000,
            weekend: false,
        };
        let x: Arm = gz(&archive(root, a))?;
        let c = geometry(root, city, x.geometry)?;
        geo.insert(CITIES[city].0, c.stats.clone());
        contexts.push(c);
        for weekend in [false, true] {
            specs.push(ArmSpec {
                city,
                n: 1000,
                weekend,
            });
        }
    }
    specs.extend([
        ArmSpec {
            city: 1,
            n: 100000,
            weekend: false,
        },
        ArmSpec {
            city: 2,
            n: 100000,
            weekend: true,
        },
    ]);
    let work = |&spec: &ArmSpec| {
        audit_arm(gz(&archive(root, spec))?, spec, &contexts[spec.city])
            .map_err(|e| format!("{spec:?}: {e}"))
    };
    let results = if threads == 1 {
        specs.iter().map(work).collect::<Vec<_>>()
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(err)?
            .install(|| specs.par_iter().map(work).collect::<Vec<_>>())
    };
    let arms = results.into_iter().collect::<R<Vec<_>>>()?;
    let mut total = BTreeMap::<String, u64>::new();
    let mut pairs = vec![];
    for a in &arms {
        for (k, v) in a["counts"].as_object().ok_or("counts")? {
            *total.entry(k.clone()).or_default() += n(v)?;
        }
    }
    for (city, (name, _)) in CITIES.iter().enumerate() {
        let a = f(&arms[2 * city]["days"][0]["mean_elapsed_s"])?;
        let b = f(&arms[2 * city + 1]["days"][0]["mean_elapsed_s"])?;
        pairs.push(json!({"city":name,"weekday_mean_s":a,"weekend_mean_s":b,"weekend_minus_weekday_s":b-a,"relative_change":b/a-1.}));
    }
    Ok(
        json!({"scope":"Independent native Rust reconstruction of frozen E7 source geometry, BFS and path legality, aligned lengths, actual owner clocks/rank/vehicle/cargo/activation and day-type contrasts; not independent solver or original source equivalence",
        "geometry":geo,"arms":arms,"totals":total,"paired_day_type":pairs,"historical_original_source":[old_source(root,1)?,old_source(root,2)?],"matched_geometry":true,"primary_days":24}),
    )
}
/// Compare independently recomputed result with the immutable old Python summary.
/// Exact types and integer fields; only finite float values use declared tolerance.
pub fn compare(actual: &Value, expected: &Value) -> R<Value> {
    let mut counts = [0u64; 3];
    let mut max_abs = 0f64;
    let mut max_rel = 0f64;
    fn rec(
        a: &Value,
        b: &Value,
        path: &str,
        c: &mut [u64; 3],
        ma: &mut f64,
        mr: &mut f64,
    ) -> R<()> {
        match (a, b) {
            (Value::Object(a), Value::Object(b)) => {
                ck!(a.len() == b.len() && a.keys().eq(b.keys()));
                for (k, v) in a {
                    let p = format!("{path}/{k}");
                    if p == "/scope" {
                        ck!(v.as_str().is_some_and(
                            |s| s.starts_with("Independent native Rust reconstruction")
                        ) && b[k].as_str().is_some_and(
                            |s| s.starts_with("Independent Python offline reconstruction")
                        ));
                        continue;
                    }
                    rec(v, &b[k], &p, c, ma, mr)?;
                }
            }
            (Value::Array(a), Value::Array(b)) => {
                ck!(a.len() == b.len());
                for (i, (v, w)) in a.iter().zip(b).enumerate() {
                    rec(v, w, &format!("{path}/{i}"), c, ma, mr)?;
                }
            }
            (Value::Number(a), Value::Number(b)) if b.is_i64() || b.is_u64() => {
                if a != b {
                    return Err(format!("integer mismatch {path}: {a} != {b}"));
                }
                c[0] += 1;
            }
            (Value::Number(a), Value::Number(b)) => {
                let x = a.as_f64().ok_or("float")?;
                let y = b.as_f64().ok_or("float")?;
                let d = (x - y).abs();
                let r = d / y.abs().max(1.);
                if !r.is_finite() || r > 1e-11 {
                    return Err(format!("float mismatch {path}: {x} != {y}"));
                }
                *ma = ma.max(d);
                *mr = mr.max(r);
                c[1] += 1;
            }
            _ => {
                if a != b {
                    return Err(format!("mismatch {path}: {a} != {b}"));
                }
                c[2] += 1;
            }
        }
        Ok(())
    }
    rec(
        actual,
        expected,
        "",
        &mut counts,
        &mut max_abs,
        &mut max_rel,
    )?;
    Ok(
        json!({"integer_fields":counts[0],"float_fields":counts[1],"other_fields":counts[2],"max_abs_float_error":max_abs,"max_scaled_float_error":max_rel,"scope_label_versioned":true}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_frozen_audit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let v = audit(&root, 1).unwrap();
        assert_eq!(v["primary_days"], 24);
        assert_eq!(v["totals"]["owner_day_records"], 618000);
        assert_eq!(v["totals"]["requested_legs"], 679800);
        let old: Value =
            json_bytes(&read(&root.join(E7).join("C08_independent.json")).unwrap()).unwrap();
        compare(&v, &old).unwrap();
    }
    #[test]
    fn gzip_crc_and_trailing_rejected() {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(b"{\"x\":1}").unwrap();
        let raw = e.finish().unwrap();
        assert_eq!(decode::<Value>(&raw[..]).unwrap(), json!({"x":1}));
        let mut bad = raw.clone();
        let n = bad.len();
        bad[n - 8] ^= 1;
        assert!(decode::<Value>(&bad[..]).is_err());
        let mut tail = raw;
        tail.extend_from_slice(b"bad");
        assert!(decode::<Value>(&tail[..]).is_err());
    }
}
