//! Multimodal input of the QIM runtime, research identity `qim-mm-input-v1`. No transport runs here.
//!
//! Derived from the frozen source city (after the byte-verified binding of `frozen_city::load`)
//! and the native manifest:
//! * Legal walking and cycling graphs from the section attributes under the generator's declared
//!   cross-section policy (`map/section_compiler._roadside_profile_for_class`,
//!   `city/scalable_topology_adapter._NUMERIC_PROFILE_POLICY`): ground surface or tunnel sections of
//!   hierarchy local, collector or arterial have the urban roadside profile (sidewalks); bridges and
//!   expressways have the limited-access profile (barrier and shoulder), ramps the rural profile
//!   (shoulder). Walking and cycling use urban-profile sections only: pedestrians on the sidewalks in
//!   both directions, cyclists in the carriageway in the directions of the motor lanes (no
//!   contraflow, no bicycle lane in the generator). Neither interacts with motor traffic here.
//!   Option `bridge_urban` gives bridge sections an urban profile: an explicit geometry
//!   counterfactual with its own identity, not the generator's city.
//! * Block doors (the manifest's activity door nodes) and node coordinates.
//! * One bus service candidate: directed lines (stops on road nodes), the road links of every
//!   stop-to-stop leg (allowed turns checked), scheduled arrival offsets and departures.
use crate::core_error::{CoreError, CoreResult};
use crate::frozen_city::{self, Case, Matrix};
use crate::v1_routing::V1RoutingGraph;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::path::Path;

pub const MM_INPUT_SCHEMA: &str = "qim_multimodal_input_v1";
/// Schema of inputs with bus detours (a binary that predates detours refuses them).
pub const MM_INPUT_SCHEMA_DETOUR: &str = "qim_multimodal_input_v1+bus_detour";
/// Arterial service periods (start, end, headway s): base and high frequency.
pub const ARTERIAL_BASE_PERIODS: [(f64, f64, f64); 5] = [(21600., 23400., 1200.), (23400., 34200., 600.), (34200., 57600., 1200.), (57600., 70200., 600.), (70200., 79200., 1200.)];
pub const ARTERIAL_HIGH_PERIODS: [(f64, f64, f64); 5] = [(21600., 23400., 600.), (23400., 34200., 300.), (34200., 57600., 600.), (57600., 70200., 300.), (70200., 79200., 600.)];
/// Walking speed of the access and intrazonal laws (`v1_area`, 1.4 m/s), reduced on grades.
const WALK_MPS: f64 = 1.4;
const WALK_GRADE: f64 = 3.0;
const BIKE_MPS: f64 = 4.5;
const BIKE_GRADE: f64 = 8.0;
/// Exogenous split of the calendar's noncar mode: walk if the crow-fly door distance is at most
/// this, else bicycle (not a mode choice).
const WALK_MAX_CROW_M: f64 = 1500.;
const ACCESS_WALK_MAX_S: f64 = 900.;
const TRANSFER_WALK_MAX_S: f64 = 300.;
const BOARD_S: f64 = 2.5;
const ALIGHT_S: f64 = 1.5;

fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s)
}
fn je(e: serde_json::Error) -> CoreError {
    CoreError::value(e.to_string())
}

#[derive(Deserialize)]
struct RNode {
    id: String,
    layer: u32,
    xyz: [f64; 3],
}
#[derive(Deserialize)]
struct RSection {
    id: String,
    start: String,
    end: String,
    facility: String,
    hierarchy: String,
    length_m: f64,
    max_grade: f64,
    forward_lanes: u32,
    backward_lanes: u32,
}
#[derive(Deserialize)]
struct RRoad {
    nodes: Vec<RNode>,
    sections: Vec<RSection>,
}
#[derive(Deserialize)]
struct RCity {
    schema: String,
    roadmap: RRoad,
}
#[derive(Deserialize)]
struct RPatch {
    base_source: String,
    base_sha256: String,
}
#[derive(Deserialize)]
struct RAudit {
    case: String,
    seed: u64,
    patch: String,
    patch_sha256: String,
    source_sha256: String,
}

fn leaf(s: &str) -> CoreResult<&str> {
    if s.is_empty() || s.contains('/') || s.contains('\\') || s == "." || s == ".." {
        return Err(bad("invalid frozen source leaf"));
    }
    Ok(s)
}

/// Raw section attributes of the source city, read after `frozen_city::load` verified the binding.
fn raw_city(root: &Path, case: &Case) -> CoreResult<RCity> {
    let ev = root.join("artifacts/v1_portal_resolution_20261027");
    let audit: RAudit =
        serde_json::from_slice(&frozen_city::load_bytes(&ev.join(format!("{:02}.audit.json", case.map_index)))?).map_err(je)?;
    if audit.case != case.map_case || audit.seed != case.seed {
        return Err(bad("map case/seed differs"));
    }
    let pb = frozen_city::load_bytes(&ev.join(leaf(&audit.patch)?))?;
    if frozen_city::hash(&pb) != audit.patch_sha256 {
        return Err(bad("portal patch SHA differs"));
    }
    let patch: RPatch = frozen_city::from_xz(&pb)?;
    let sb = frozen_city::load_bytes(&root.join("artifacts/v1/map_audit").join(leaf(&patch.base_source)?))?;
    let sha = frozen_city::hash(&sb);
    if sha != audit.source_sha256 || sha != patch.base_sha256 {
        return Err(bad("source map SHA differs"));
    }
    let raw: RCity = frozen_city::from_xz(&sb)?;
    if raw.schema != "metroflow_city_v1" {
        return Err(bad("source city schema"));
    }
    Ok(raw)
}

/// Roadside profile of a section under the generator's policy.
fn profile(s: &RSection, layer: &HashMap<&str, u32>, bridge_urban: bool) -> &'static str {
    let ground = layer.get(s.start.as_str()) == Some(&0) && layer.get(s.end.as_str()) == Some(&0);
    let street = matches!(s.hierarchy.as_str(), "local" | "collector" | "arterial");
    match s.facility.as_str() {
        "surface" | "tunnel" if ground && street => "urban",
        "bridge" if ground && street && bridge_urban => "urban",
        "ramp" => "rural",
        _ => "limited_access",
    }
}

/// Service candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// No bus lines (walking and cycling only).
    None,
    /// The manifest's fixed fleet: 4 ring stops x 6 departures = 24 runs, 40 persons, 20 s dwell.
    Original24,
    /// Original 24 runs plus the AKM2 G06 / K12 paired direct rule (12 OD pairs, 12:00 out and
    /// 21:00 home, 40 seats): 48 runs.
    K12Paired48,
    /// Arterial corridor lines, 10 min peak / 20 min base headway, 60 persons.
    ArterialBase,
    /// Arterial corridor lines, 5 min peak / 10 min base headway, 60 persons.
    ArterialHigh,
    /// Bidirectional feeder legs and a full-day high-frequency arterial service.
    ArterialFeeder,
    /// Arterial-base lines with the base headways halved on one chain only (`arterial-targeted:N`,
    /// chain N of the arterial design); the planner picks N from an earlier day's observed loads.
    ArterialTargeted(u8),
    /// Arterial-base lines with the high periods on a set of chains (`arterial-upgrade:1,3`; bit
    /// c-1 of the mask = chain c), chosen by a prior-day rule (`transit_plan`).
    ArterialUpgrade(u64),
}
impl Service {
    pub fn parse(s: &str) -> CoreResult<Self> {
        Ok(match s {
            "none" => Service::None,
            "original24" => Service::Original24,
            "k12paired48" => Service::K12Paired48,
            "arterial-base" => Service::ArterialBase,
            "arterial-high" => Service::ArterialHigh,
            "arterial-feeder" => Service::ArterialFeeder,
            t if t.starts_with("arterial-targeted:") => {
                let c: u8 = t["arterial-targeted:".len()..].parse().map_err(|_| bad("arterial-targeted:N with a chain number N >= 1"))?;
                if c == 0 || c > 64 {
                    return Err(bad("arterial-targeted:N with a chain number 1 <= N <= 64"));
                }
                Service::ArterialTargeted(c)
            }
            t if t.starts_with("arterial-upgrade:") => {
                let mut mask = 0u64;
                for x in t["arterial-upgrade:".len()..].split(',') {
                    let c: u32 = x.trim().parse().map_err(|_| bad("arterial-upgrade:C1,C2,... with chain numbers 1..64"))?;
                    if !(1..=64).contains(&c) {
                        return Err(bad("arterial-upgrade:C1,C2,... with chain numbers 1..64"));
                    }
                    mask |= 1u64 << (c - 1);
                }
                Service::ArterialUpgrade(mask)
            }
            _ => return Err(bad("service must be none, original24, k12paired48, arterial-base, arterial-high, arterial-feeder, arterial-targeted:N or arterial-upgrade:C1,C2")),
        })
    }
    fn id(&self) -> String {
        if let Service::ArterialTargeted(c) = self {
            return format!("arterial-targeted:{c}");
        }
        if let Service::ArterialUpgrade(m) = self {
            let cs: Vec<String> = (0..64).filter(|b| m >> b & 1 == 1).map(|b| (b + 1).to_string()).collect();
            return format!("arterial-upgrade:{}", cs.join(","));
        }
        match self {
            Service::None => "none",
            Service::Original24 => "original24",
            Service::K12Paired48 => "k12paired48",
            Service::ArterialBase => "arterial-base",
            Service::ArterialHigh => "arterial-high",
            Service::ArterialFeeder => "arterial-feeder",
            Service::ArterialTargeted(_) | Service::ArterialUpgrade(_) => unreachable!(),
        }
        .to_string()
    }
}

struct Line {
    id: String,
    stops: Vec<usize>,
    legs: Vec<Vec<usize>>,
    capacity: f64,
    dwell: f64,
    departures: Vec<f64>,
}

struct Net<'a> {
    link_ix: HashMap<&'a str, usize>,
    tail: Vec<String>,
    head: Vec<String>,
    length: Vec<f64>,
    speed: Vec<f64>,
    turns: HashSet<(usize, usize)>,
    bus_mps: f64,
}
impl<'a> Net<'a> {
    fn check_leg(&self, leg: &[usize], a: &str, b: &str) -> CoreResult<()> {
        if leg.is_empty() || self.tail[leg[0]] != a || self.head[*leg.last().unwrap()] != b {
            return Err(bad("bus leg does not join its stops"));
        }
        for w in leg.windows(2) {
            if !self.turns.contains(&(w[0], w[1])) {
                return Err(bad("bus leg uses a turn that is not allowed"));
            }
        }
        Ok(())
    }
    fn leg_time(&self, leg: &[usize]) -> f64 {
        leg.iter().map(|&c| self.length[c] / self.bus_mps.min(self.speed[c])).sum()
    }
    fn ids(&self, path: &[String]) -> CoreResult<Vec<usize>> {
        path.iter().map(|x| self.link_ix.get(x.as_str()).copied().ok_or_else(|| bad("unknown route link"))).collect()
    }
}

/// Departure times of a timetable built from service periods.
pub fn departures(periods: &[(f64, f64, f64)]) -> Vec<f64> {
    let mut out = Vec::new();
    let (start, end) = (periods.first().map_or(0., |p| p.0), periods.last().map_or(0., |p| p.1));
    let mut t = start;
    while t < end - 1e-9 {
        out.push(t);
        let h = periods.iter().find(|p| p.0 <= t + 1e-9 && t < p.1 - 1e-9).map_or(3600., |p| p.2);
        t += h;
    }
    out
}

fn block_of(label: &str) -> Option<String> {
    let v: Value = serde_json::from_str(label).ok()?;
    v.get("block_id").and_then(|b| b.as_str()).map(|s| s.to_string())
}

fn original_lines(st: &Value, net: &Net, doors: &BTreeMap<String, usize>, ids: &[&str]) -> CoreResult<Vec<Line>> {
    let corr: Vec<(String, String, String, f64, f64, f64)> = serde_json::from_value(st["corridors"].clone()).map_err(je)?;
    let routes: Vec<(String, Vec<String>)> = serde_json::from_value(st["corridor_routes"].clone()).map_err(je)?;
    let rmap: HashMap<&str, &Vec<String>> = routes.iter().map(|(a, p)| (a.as_str(), p)).collect();
    let mut lines: Vec<Line> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (id, a, b, dep, cap, dwell) in &corr {
        let key = id.rsplit_once(':').map(|x| x.0).unwrap_or(id).to_string();
        let path = net.ids(rmap.get(id.as_str()).ok_or_else(|| bad("corridor route missing"))?)?;
        let da = *doors.get(a).ok_or_else(|| bad("corridor stop block without a door"))?;
        let db = *doors.get(b).ok_or_else(|| bad("corridor stop block without a door"))?;
        match by_key.get(&key) {
            Some(&k) => {
                if lines[k].legs[0] != path || lines[k].stops != vec![da, db] || lines[k].capacity != *cap || lines[k].dwell != *dwell {
                    return Err(bad("runs of one ring corridor differ"));
                }
                lines[k].departures.push(*dep);
            }
            None => {
                net.check_leg(&path, ids[da], ids[db])?;
                by_key.insert(key.clone(), lines.len());
                lines.push(Line { id: format!("orig-{key}"), stops: vec![da, db], legs: vec![path], capacity: *cap, dwell: *dwell, departures: vec![*dep] });
            }
        }
    }
    for l in lines.iter_mut() {
        l.departures.sort_by(f64::total_cmp);
    }
    Ok(lines)
}

/// AKM2 G06 / K12 paired direct rule on this calendar: interzonal bus OD pairs ranked by
/// min(demand, 40) (then OD), admitted when the 12:00 outward and 21:00 home runs fit the windows
/// and legal paths of nominal cost <= 3600 s exist; at most 12 pairs (24 runs).
#[allow(clippy::too_many_arguments)]
fn paired_lines(
    manifest: &Value,
    net: &Net,
    graph: &mut V1RoutingGraph,
    doors: &BTreeMap<String, usize>,
    ids: &[&str],
    cost: &HashMap<&str, f64>,
    access_max: &BTreeMap<String, f64>,
) -> CoreResult<(Vec<Line>, Value)> {
    const OUT_DEP: f64 = 43200.;
    const HOME_DEP: f64 = 75600.;
    const RIDE: f64 = 3600.;
    const SEATS: f64 = 40.;
    const PAIRS: usize = 12;
    let cal = &manifest["calendar"];
    let labels: Vec<String> = serde_json::from_value(cal["labels"].clone()).map_err(je)?;
    let homes: Vec<(u32, f64, u32)> = serde_json::from_value(cal["homes"].clone()).map_err(je)?;
    #[allow(clippy::type_complexity)]
    let targets: Vec<(u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>)> = serde_json::from_value(cal["targets"].clone()).map_err(je)?;
    let modes: Vec<(u32, u32, f64, f64, bool)> = serde_json::from_value(cal["modes"].clone()).map_err(je)?;
    let laws: Vec<(u32, u32, u32, u32)> = serde_json::from_value(cal["laws"].clone()).map_err(je)?;
    let config: Vec<f64> = serde_json::from_value(cal["config"].clone()).map_err(je)?;
    let profiles: Vec<Vec<(f64, f64, f64)>> = serde_json::from_value(cal["profiles"].clone()).map_err(je)?;
    let (pop, dwell) = (config[0], config[3]);
    let law_set: HashSet<(u32, u32, u32)> = laws.iter().map(|l| (l.0, l.1, l.2)).collect();
    let share = modes.iter().find(|m| labels[m.0 as usize] == "\"bus\"").ok_or_else(|| bad("bus mode missing"))?.2;
    let mut demand: BTreeMap<(String, String), (f64, f64, f64)> = BTreeMap::new();
    for &(h, hm, _) in &homes {
        let hb = block_of(&labels[h as usize]).ok_or_else(|| bad("home label without a block"))?;
        for t in &targets {
            if t.5 || t.3 == 0. {
                continue;
            }
            for &(d, dm) in &t.6 {
                if law_set.contains(&(h, d, t.0)) {
                    continue;
                }
                let db = block_of(&labels[d as usize]).ok_or_else(|| bad("destination label without a block"))?;
                let mass = t.3 * (hm / pop) * dm / t.4 * share;
                if db == hb || mass <= 0. {
                    continue;
                }
                let oe = profiles[t.1 as usize].iter().map(|w| w.1).fold(0., f64::max);
                let re = profiles[t.2 as usize].iter().map(|w| w.1).fold(0., f64::max);
                let e = demand.entry((hb.clone(), db)).or_insert((0., 0., 0.));
                e.0 += mass;
                e.1 = e.1.max(oe);
                e.2 = e.2.max(re);
            }
        }
    }
    let mut ranked: Vec<_> = demand.into_iter().collect();
    ranked.sort_by(|a, b| b.1 .0.min(SEATS).total_cmp(&a.1 .0.min(SEATS)).then(a.0.cmp(&b.0)));
    let (mut lines, mut decisions) = (Vec::new(), Vec::new());
    let path_cost = |p: &[String]| p.iter().map(|x| cost.get(x.as_str()).copied().unwrap_or(f64::INFINITY)).sum::<f64>();
    for ((o, d), (mass, oe, re)) in ranked {
        if lines.len() == 2 * PAIRS {
            break;
        }
        let (ao, ad) = (access_max.get(&o).copied().unwrap_or(0.), access_max.get(&d).copied().unwrap_or(0.));
        let out_complete = OUT_DEP + RIDE + ad;
        let home_ready = re.max(out_complete + dwell) + ad;
        let decision = if oe + ao > OUT_DEP || home_ready > HOME_DEP || HOME_DEP + RIDE + ao > 86400. {
            "TIME_WINDOW_NOT_ADMITTED".to_string()
        } else {
            match (doors.get(&o), doors.get(&d)) {
                (Some(&a), Some(&b)) => {
                    let f = graph.search_inner(ids[a], ids[b], 1, 2000).map_err(bad)?.0.into_iter().next().filter(|p| !p.is_empty());
                    let r = graph.search_inner(ids[b], ids[a], 1, 2000).map_err(bad)?.0.into_iter().next().filter(|p| !p.is_empty());
                    match (f, r) {
                        (Some(f), Some(r)) if path_cost(&f) <= RIDE && path_cost(&r) <= RIDE => {
                            let k = lines.len() / 2 + 1;
                            let (fp, rp) = (net.ids(&f)?, net.ids(&r)?);
                            net.check_leg(&fp, ids[a], ids[b])?;
                            net.check_leg(&rp, ids[b], ids[a])?;
                            lines.push(Line { id: format!("pair-{k:02}-out"), stops: vec![a, b], legs: vec![fp], capacity: SEATS, dwell: 20., departures: vec![OUT_DEP] });
                            lines.push(Line { id: format!("pair-{k:02}-home"), stops: vec![b, a], legs: vec![rp], capacity: SEATS, dwell: 20., departures: vec![HOME_DEP] });
                            "ADMITTED".to_string()
                        }
                        (Some(_), Some(_)) => "NOMINAL_ROUTE_COST_EXCEEDS_AUTHORED_DURATION".to_string(),
                        _ => "NO_LEGAL_PATH".to_string(),
                    }
                }
                _ => "NO_DOOR".to_string(),
            }
        };
        decisions.push(json!({"origin": o, "destination": d, "demand_persons": mass, "decision": decision}));
    }
    Ok((lines, json!({"rule": "AKM2 G06 paired direct (K12 alternative): 12 pairs, 12:00 out / 21:00 home, 40 seats, nominal path cost <= 3600 s", "considered": decisions})))
}

/// Arterial corridor lines: maximal chains of arterial sections (through a node with two arterial
/// sections the chain follows the road; at a junction it continues through the straightest unused
/// arterial section within 40 degrees); chains of at least 1.5 km become two directed lines (a
/// closed chain is a loop line). Stops at the chain ends, every node at least 350 m after the
/// previous stop, and nodes shared with another chain at least 150 m after the previous stop.
#[allow(clippy::too_many_arguments)]
fn arterial_lines(
    sections: &[&RSection],
    node_ix: &HashMap<&str, usize>,
    xy: &[[f64; 2]],
    net: &Net,
    ids: &[&str],
    periods: &[(f64, f64, f64)],
    capacity: f64,
    upgrade: Option<(u64, &[(f64, f64, f64)], bool)>,
) -> CoreResult<(Vec<Line>, Value)> {
    let art: Vec<&RSection> = sections
        .iter()
        .filter(|s| s.hierarchy == "arterial" && matches!(s.facility.as_str(), "surface" | "bridge" | "tunnel"))
        .copied()
        .collect();
    let nix = |s: &str| node_ix.get(s).copied().ok_or_else(|| bad("section node unknown"));
    let mut ends = Vec::with_capacity(art.len());
    let mut adj: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (k, s) in art.iter().enumerate() {
        let (a, b) = (nix(&s.start)?, nix(&s.end)?);
        ends.push((a, b));
        adj.entry(a).or_default().push((k, b));
        adj.entry(b).or_default().push((k, a));
    }
    let dir = |u: usize, v: usize| {
        let d = [xy[v][0] - xy[u][0], xy[v][1] - xy[u][1]];
        let n = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
        [d[0] / n, d[1] / n]
    };
    let mut used = vec![false; art.len()];
    let mut chains: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    for k0 in 0..art.len() {
        if used[k0] {
            continue;
        }
        used[k0] = true;
        let (mut nodes, mut secs) = (vec![ends[k0].0, ends[k0].1], vec![k0]);
        for pass in 0..2 {
            loop {
                let (u, prev) = (nodes[nodes.len() - 1], nodes[nodes.len() - 2]);
                let din = dir(prev, u);
                // Through a node with two arterial sections the corridor follows the road whatever
                // its angle; at a junction it takes the straightest unused section within 40 deg.
                let through = adj.get(&u).map_or(0, |x| x.len()) == 2;
                let mut best: Option<(f64, usize, usize)> = None;
                for &(k, v) in adj.get(&u).map(|x| x.as_slice()).unwrap_or(&[]) {
                    if used[k] {
                        continue;
                    }
                    let dout = dir(u, v);
                    let ang = (din[0] * dout[0] + din[1] * dout[1]).clamp(-1., 1.).acos();
                    if best.map_or(true, |b| ang < b.0 - 1e-12 || (ang <= b.0 + 1e-12 && k < b.1)) {
                        best = Some((ang, k, v));
                    }
                }
                match best {
                    Some((ang, k, v)) if through || ang <= 40f64.to_radians() => {
                        used[k] = true;
                        nodes.push(v);
                        secs.push(k);
                    }
                    _ => break,
                }
            }
            if pass == 0 {
                nodes.reverse();
                secs.reverse();
            }
        }
        let (f, l) = (xy[nodes[0]], xy[*nodes.last().unwrap()]);
        if (l[0], l[1]) < (f[0], f[1]) {
            nodes.reverse();
            secs.reverse();
        }
        let len: f64 = secs.iter().map(|&k| art[k].length_m).sum();
        if len >= 1500. {
            chains.push((nodes, secs));
        }
    }
    let mut count: HashMap<usize, usize> = HashMap::new();
    for (nodes, _) in &chains {
        for u in nodes.iter().copied().collect::<BTreeSet<usize>>() {
            *count.entry(u).or_default() += 1;
        }
    }
    let deps = departures(periods);
    let (mut lines, mut stats) = (Vec::new(), Vec::new());
    for (c, (nodes, secs)) in chains.iter().enumerate() {
        let n = nodes.len();
        let mut cum = vec![0.; n];
        for i in 1..n {
            cum[i] = cum[i - 1] + art[secs[i - 1]].length_m;
        }
        let mut pos = vec![0usize];
        let mut last = 0.;
        for i in 1..n - 1 {
            let gap = cum[i] - last;
            if gap >= 350. || (count.get(&nodes[i]).copied().unwrap_or(0) > 1 && gap >= 150.) {
                pos.push(i);
                last = cum[i];
            }
        }
        if cum[n - 1] - last < 150. && pos.len() > 1 {
            pos.pop();
        }
        pos.push(n - 1);
        let link = |i: usize, fwd: bool| -> CoreResult<usize> {
            let s = art[secs[i]];
            let (u, v) = if fwd { (nodes[i], nodes[i + 1]) } else { (nodes[i + 1], nodes[i]) };
            let d = if nix(&s.start)? == u && nix(&s.end)? == v { 0 } else { 1 };
            net.link_ix.get(format!("{}|{d}", s.id).as_str()).copied().ok_or_else(|| bad("arterial link direction missing"))
        };
        for fwd in [true, false] {
            let mut legs = Vec::new();
            for w in pos.windows(2) {
                let mut leg = Vec::new();
                if fwd {
                    for i in w[0]..w[1] {
                        leg.push(link(i, true)?);
                    }
                } else {
                    for i in (w[0]..w[1]).rev() {
                        leg.push(link(i, false)?);
                    }
                }
                legs.push(leg);
            }
            let mut stops: Vec<usize> = pos.iter().map(|&p| nodes[p]).collect();
            if !fwd {
                legs.reverse();
                stops.reverse();
            }
            for (k, leg) in legs.iter().enumerate() {
                net.check_leg(leg, ids[stops[k]], ids[stops[k + 1]])?;
            }
            let dep = match upgrade {
                Some((m, hp, _)) if c < 64 && m >> c & 1 == 1 => departures(hp),
                _ => deps.clone(),
            };
            lines.push(Line { id: format!("art-{:02}-{}", c + 1, if fwd { "f" } else { "b" }), stops, legs, capacity, dwell: 10., departures: dep });
        }
        stats.push(json!({"chain": c + 1, "length_m": cum[n - 1], "nodes": n, "stops": pos.len(), "first": ids[nodes[0]], "last": ids[nodes[n - 1]]}));
    }
    let total: f64 = art.iter().map(|s| s.length_m).sum();
    let covered: f64 = chains.iter().flat_map(|c| c.1.iter()).map(|&k| art[k].length_m).sum();
    let mut design = json!({"rule": "arterial chains (straightest continuation <= 40 deg), >= 1.5 km, stops >= 350 m apart and at shared nodes >= 150 m", "arterial_m": total, "covered_m": covered, "chains": stats, "periods": periods});
    if let Some((m, hp, single)) = upgrade {
        if single {
            design["upgraded_chain"] = json!({"chain": m.trailing_zeros() as usize + 1, "periods": hp});
        } else {
            let cs: Vec<usize> = (0..64).filter(|b| m >> b & 1 == 1).map(|b| b + 1).collect();
            design["upgraded_chains"] = json!({"chains": cs, "periods": hp});
        }
    }
    Ok((lines, design))
}

/// Multi-source Dijkstra on an undirected edge list (time in seconds).
fn walk_field(n: usize, edges: &[(usize, usize, f64)], sources: &[usize]) -> Vec<f64> {
    let mut adj = vec![Vec::new(); n];
    for &(a, b, t) in edges {
        adj[a].push((b, t));
        adj[b].push((a, t));
    }
    let mut dist = vec![f64::INFINITY; n];
    let mut heap = BinaryHeap::new();
    for &s in sources {
        dist[s] = 0.;
        heap.push(Reverse((0u64, s)));
    }
    while let Some(Reverse((k, u))) = heap.pop() {
        let d = f64::from_bits(k);
        if d > dist[u] {
            continue;
        }
        for &(v, t) in &adj[u] {
            if d + t < dist[v] {
                dist[v] = d + t;
                heap.push(Reverse(((d + t).to_bits(), v)));
            }
        }
    }
    dist
}

#[path = "qim_feeders.rs"]
mod feeders;
#[path = "qim_feeder_snapshot.rs"]
mod feeder_snapshot;
pub use feeder_snapshot::with_bridge_platforms;

/// Build the multimodal input of `case` (identity: SHA-256 of the JSON with a blank identity).
pub fn prepare(root: &Path, matrix: &Matrix, case: &Case, manifest: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    prepare_lineage(root, matrix, case, manifest, service, bridge_urban, None)
}

/// `prepare_lineage` with stop-to-stop bus detours around the manifest's announced closures.
pub fn prepare_lineage_detour(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {
    prepare_inner(root, matrix, case, manifest, service, bridge_urban, lineage, true, None)
}

/// As `prepare`, for a native `metroflow_city_v1` snapshot that is not one of the frozen
/// release maps (a generated research city). The snapshot is validated by
/// `frozen_city::bind_snapshot` and must be the city of the manifest; no frozen archive is read
/// and no lineage applies. The multimodal input carries the snapshot's own identity.
pub fn prepare_snapshot(matrix: &Matrix, case: &Case, manifest: &Value, snapshot: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    prepare_inner(Path::new("."), matrix, case, manifest, service, bridge_urban, None, false, Some(snapshot))
}

/// Doors (block -> door node index) of a manifest's activity rows.
fn manifest_doors(st: &Value, node_ix: &HashMap<&str, usize>) -> CoreResult<BTreeMap<String, usize>> {
    let acts: Vec<Value> = serde_json::from_value(st["activities"].clone()).map_err(je)?;
    let mut doors: BTreeMap<String, usize> = BTreeMap::new();
    for a in &acts {
        let block = a[1].as_str().ok_or_else(|| bad("activity block"))?.to_string();
        if let Some(d) = a[3].as_str() {
            let i = *node_ix.get(d).ok_or_else(|| bad("door node unknown"))?;
            if doors.get(&block).is_some_and(|&j| j != i) {
                return Err(bad("block with two doors"));
            }
            doors.insert(block, i);
        }
    }
    Ok(doors)
}

/// Accept the historical single summary or a nonempty chain with an explicit city at each end of every step.
fn applied_growth_chain(growth: &Value) -> CoreResult<Vec<&Value>> {
    let steps = match growth.get("chain") {
        None => vec![growth],
        Some(Value::Array(steps)) if !steps.is_empty() => steps.iter().collect(),
        Some(_) => return Err(bad("lineage: expected a nonempty growth chain")),
    };
    let mut previous_end = None;
    for step in &steps {
        let city = |key: &str| step[key].as_str().filter(|id| !id.trim().is_empty());
        let start = city("city_identity").ok_or_else(|| bad("lineage: missing starting city identity"))?;
        let end = city("next_city_identity").ok_or_else(|| bad("lineage: missing resulting city identity"))?;
        if step["status"] != "APPLIED" || previous_end.is_some_and(|prev| prev != start) {
            return Err(bad("lineage: the growth chain is not a sequence of applied steps"));
        }
        previous_end = Some(end);
    }
    Ok(steps)
}

/// As `prepare`, for a manifest of a later land-use epoch of the frozen city. `lineage` = (the
/// growth step's summary, the frozen city's manifest it started from). Accepted only when the
/// growth step was applied to the frozen city and produced this manifest's city, and the road
/// tables and block doors are those of the frozen city (growth changes residents, not streets);
/// the walking and cycling graphs then remain the frozen city's. The lineage enters the input.
pub fn prepare_lineage(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {
    prepare_inner(root, matrix, case, manifest, service, bridge_urban, lineage, false, None)
}

#[allow(clippy::too_many_arguments)]
fn prepare_inner(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
    detour: bool,
    snapshot: Option<&Value>,
) -> CoreResult<Value> {
    // Supply for a destination-choice intervention is deliberately fixed. The
    // legacy paired-lines demand heuristic does not consume conditional weights.
    if manifest["calendar"]["destination_choice"].as_array().is_some_and(|r| !r.is_empty()) {
        return Err(bad("adaptive destination calendar requires re-sealed fixed-service sidecar; supply re-preparation is not supported"));
    }
    let (city, raw) = match snapshot {
        Some(value) => {
            let (bound, city) = frozen_city::bind_snapshot(value.clone())?;
            (city, serde_json::from_value::<RCity>(bound).map_err(je)?)
        }
        None => (frozen_city::load(root, case, matrix.population)?, raw_city(root, case)?),
    };
    let st = &manifest["static"];
    let mut lineage_json = Value::Null;
    if snapshot.is_some() && (lineage.is_some() || st["city_identity"].as_str() != Some(city.identity.as_str())) {
        return Err(bad("snapshot input: the manifest is not of this snapshot, or a lineage was given"));
    }
    if st["city_identity"].as_str() != Some(city.identity.as_str()) {
        let Some((growth, base)) = lineage else {
            return Err(bad("manifest city identity differs from the frozen city"));
        };
        let bs = &base["static"];
        if bs["city_identity"].as_str() != Some(city.identity.as_str()) {
            return Err(bad("lineage: the base manifest is not of the frozen city"));
        }
        // One growth summary, or a multi-epoch chain `{"chain": [epoch 1, ..., epoch n]}` of APPLIED
        // steps, each starting from the city the previous one produced (qim-luti-v1).
        let chain = applied_growth_chain(growth)?;
        let (first, last) = (chain[0], chain[chain.len() - 1]);
        if last["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }
        // ... and it started from the frozen city (D08's native snapshot identity of the case)
        let (_, start) = native_snapshot(root, case, matrix)?;
        if first["city_identity"].as_str() != Some(start.identity.as_str()) {
            return Err(bad("lineage: the growth step did not start from the frozen city"));
        }
        for k in ["link_ids", "route_arcs", "route_costs", "groups", "allowed_turns", "classes", "class_names", "incoming", "corridors", "corridor_routes"] {
            if bs[k] != st[k] {
                return Err(bad(format!("lineage: road table {k} differs from the frozen city")));
            }
        }
        let ix: HashMap<&str, usize> = raw.roadmap.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        if manifest_doors(bs, &ix)? != manifest_doors(st, &ix)? {
            return Err(bad("lineage: block doors differ from the frozen city"));
        }
        lineage_json = if growth.get("chain").is_some() {
            let shas = chain.iter().map(|g| serde_json::to_vec(g).map(|v| frozen_city::hash(&v)).map_err(je)).collect::<CoreResult<Vec<_>>>()?;
            json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"], "epochs": chain.len(),
                "chain_sha256": shas, "growth_model": last["growth_model"], "next_city_identity": st["city_identity"]})
        } else {
            json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"],
                "growth_summary_sha256": frozen_city::hash(&serde_json::to_vec(growth).map_err(je)?),
                "growth_model": growth["growth_model"], "next_city_identity": st["city_identity"]})
        };
    }
    let layer: HashMap<&str, u32> = raw.roadmap.nodes.iter().map(|n| (n.id.as_str(), n.layer)).collect();
    let mut rnodes: Vec<&RNode> = raw.roadmap.nodes.iter().collect();
    rnodes.sort_by(|a, b| a.id.cmp(&b.id));
    let ids: Vec<&str> = rnodes.iter().map(|n| n.id.as_str()).collect();
    let node_ix: HashMap<&str, usize> = ids.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let xy: Vec<[f64; 2]> = rnodes.iter().map(|n| [n.xyz[0], n.xyz[1]]).collect();
    let mut sections: Vec<&RSection> = raw.roadmap.sections.iter().collect();
    sections.sort_by(|a, b| a.id.cmp(&b.id));
    let (mut walk, mut bike, mut wedges) = (Vec::new(), Vec::new(), Vec::new());
    let mut profiles: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for s in &sections {
        let p = profile(s, &layer, bridge_urban);
        let e = profiles.entry(format!("{}:{}:{}", s.facility, s.hierarchy, p)).or_insert((0, 0.));
        e.0 += 1;
        e.1 += s.length_m;
        if p != "urban" {
            continue;
        }
        let a = *node_ix.get(s.start.as_str()).ok_or_else(|| bad("section start unknown"))?;
        let b = *node_ix.get(s.end.as_str()).ok_or_else(|| bad("section end unknown"))?;
        let tw = s.length_m * (1. + WALK_GRADE * s.max_grade) / WALK_MPS;
        let tb = s.length_m * (1. + BIKE_GRADE * s.max_grade) / BIKE_MPS;
        walk.push(json!([a, b, s.length_m, tw]));
        wedges.push((a, b, tw));
        if s.forward_lanes > 0 {
            bike.push(json!([a, b, s.length_m, tb]));
        }
        if s.backward_lanes > 0 {
            bike.push(json!([b, a, s.length_m, tb]));
        }
    }
    // Doors and access maxima from the manifest's activity rows
    // (label, block, car node, door node, car law, walking law, maximum walking time).
    let acts: Vec<Value> = serde_json::from_value(st["activities"].clone()).map_err(je)?;
    let mut doors: BTreeMap<String, usize> = BTreeMap::new();
    let mut access_max: BTreeMap<String, f64> = BTreeMap::new();
    for a in &acts {
        let block = a[1].as_str().ok_or_else(|| bad("activity block"))?.to_string();
        if let Some(d) = a[3].as_str() {
            let i = *node_ix.get(d).ok_or_else(|| bad("door node unknown"))?;
            if doors.get(&block).is_some_and(|&j| j != i) {
                return Err(bad("block with two doors"));
            }
            doors.insert(block.clone(), i);
            let m = a[6].as_f64().unwrap_or(0.);
            let e = access_max.entry(block).or_insert(0.);
            *e = e.max(m);
        }
    }
    // Manifest road tables (cell index = link index).
    let link_ids: Vec<String> = serde_json::from_value(st["link_ids"].clone()).map_err(je)?;
    let arcs: Vec<(String, String, String)> = serde_json::from_value(st["route_arcs"].clone()).map_err(je)?;
    let costs: Vec<(String, f64)> = serde_json::from_value(st["route_costs"].clone()).map_err(je)?;
    let groups: Vec<Vec<f64>> = serde_json::from_value(st["groups"].clone()).map_err(je)?;
    let turns_s: Vec<(String, String)> = serde_json::from_value(st["allowed_turns"].clone()).map_err(je)?;
    let classes: Vec<Vec<f64>> = serde_json::from_value(st["classes"].clone()).map_err(je)?;
    let names: Vec<String> = serde_json::from_value(st["class_names"].clone()).map_err(je)?;
    let bus_k = names.iter().position(|x| x == "scheduled_bus").ok_or_else(|| bad("bus class missing"))?;
    let n = link_ids.len();
    let link_ix: HashMap<&str, usize> = link_ids.iter().enumerate().map(|(i, x)| (x.as_str(), i)).collect();
    let (mut tail, mut head) = (vec![String::new(); n], vec![String::new(); n]);
    for (l, a, b) in &arcs {
        let i = *link_ix.get(l.as_str()).ok_or_else(|| bad("arc of an unknown link"))?;
        tail[i] = a.clone();
        head[i] = b.clone();
    }
    let mut turns = HashSet::new();
    for (a, b) in &turns_s {
        turns.insert((*link_ix.get(a.as_str()).ok_or_else(|| bad("turn link"))?, *link_ix.get(b.as_str()).ok_or_else(|| bad("turn link"))?));
    }
    let cost_map: HashMap<&str, f64> = costs.iter().map(|(a, c)| (a.as_str(), *c)).collect();
    let ordered = arcs.iter().map(|a| cost_map.get(a.0.as_str()).copied().ok_or_else(|| bad("route cost missing"))).collect::<CoreResult<Vec<f64>>>()?;
    let mut graph = V1RoutingGraph::new(arcs.clone(), ordered, Some(turns_s.clone()), 8)?;
    let net = Net {
        link_ix,
        tail,
        head,
        length: groups.iter().map(|g| g[0]).collect(),
        speed: groups.iter().map(|g| g[1]).collect(),
        turns,
        bus_mps: classes[bus_k][0],
    };
    let (base_periods, high_periods) = (ARTERIAL_BASE_PERIODS, ARTERIAL_HIGH_PERIODS);
    let (lines, design) = match service {
        Service::None => (Vec::new(), json!({"rule": "no bus lines"})),
        Service::Original24 => (original_lines(st, &net, &doors, &ids)?, json!({"rule": "manifest fixed fleet: ring corridors x departures, 40 persons, 20 s dwell"})),
        Service::K12Paired48 => {
            let mut l = original_lines(st, &net, &doors, &ids)?;
            let (p, d) = paired_lines(manifest, &net, &mut graph, &doors, &ids, &cost_map, &access_max)?;
            l.extend(p);
            (l, d)
        }
        Service::ArterialBase => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., None)?,
        Service::ArterialHigh => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &high_periods, 60., None)?,
        Service::ArterialFeeder => {
            let periods = [(high_periods[0].0, matrix.horizon_s, high_periods[1].2)];
            let (mut lines, mut design) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &periods, 60., None)?;
            design["feeders"] = feeders::extend(&mut lines, &doors, &wedges, &xy, &ids, &net, &periods)?;
            (lines, design)
        }
        Service::ArterialTargeted(c) => {
            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((1u64 << (c - 1), &high_periods[..], true)))?;
            if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", c))) {
                return Err(bad("arterial-targeted: no such chain"));
            }
            (l, d)
        }
        Service::ArterialUpgrade(m) => {
            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((m, &high_periods[..], false)))?;
            for b in (0..64).filter(|b| m >> b & 1 == 1) {
                if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", b + 1))) {
                    return Err(bad("arterial-upgrade: no such chain"));
                }
            }
            (l, d)
        }
    };
    // Announced closures (static windows with factor 0) and, with `detour`, a stop-to-stop detour
    // for every bus leg through a closed cell: the shortest legal road path between the same two
    // stops avoiding every closed cell. Stops, their order, the runs and their vehicles stay; a leg
    // without such a path keeps its route (an exact service interruption while it is closed).
    let mut closures: Vec<(usize, f64, f64)> = Vec::new();
    let mut detours: Vec<Vec<(usize, Vec<usize>)>> = vec![Vec::new(); lines.len()];
    let mut interrupted: Vec<Vec<usize>> = vec![Vec::new(); lines.len()];
    if detour {
        let wins: Vec<(f64, f64, f64, f64)> = serde_json::from_value(st["windows"].clone()).map_err(je)?;
        for w in &wins {
            if w.3 == 0. {
                closures.push((w.0 as usize, w.1, w.2));
            }
        }
        let closed: HashSet<usize> = closures.iter().map(|c| c.0).collect();
        if !closed.is_empty() {
            // Cell-to-cell search under the manifest's turn restrictions on open cells: the detour
            // starts with a legal turn from the previous leg's last cell (any cell leaving the stop
            // for a line's first leg) and ends with a cell from which the turn into the next leg's
            // first cell is legal (any cell reaching the stop for the last leg): the same junction
            // rule as for regular legs. Cost: the bus traversal time of the cells. Exhaustive.
            let nl = net.length.len();
            let mut succ: Vec<Vec<usize>> = vec![Vec::new(); nl];
            for &(x, y) in &net.turns {
                if x < nl && y < nl && !closed.contains(&x) && !closed.contains(&y) {
                    succ[x].push(y);
                }
            }
            for v in succ.iter_mut() {
                v.sort_unstable();
            }
            let time = |c: usize| net.length[c] / net.bus_mps.min(net.speed[c]);
            for (li, l) in lines.iter().enumerate() {
                for (k, leg) in l.legs.iter().enumerate() {
                    if !leg.iter().any(|c| closed.contains(c)) {
                        continue;
                    }
                    let (a, b) = (ids[l.stops[k]], ids[l.stops[k + 1]]);
                    let prev = if k > 0 { l.legs[k - 1].last().copied() } else { None };
                    let next = l.legs.get(k + 1).map(|x| x[0]);
                    let starts: Vec<usize> = match prev {
                        Some(p) => succ[p].iter().copied().filter(|&c| net.tail[c] == a).collect(),
                        None => (0..nl).filter(|&c| !closed.contains(&c) && net.tail[c] == a).collect(),
                    };
                    let is_end = |c: usize| net.head[c] == b && next.map_or(true, |q| net.turns.contains(&(c, q)));
                    let mut dist = vec![f64::INFINITY; nl];
                    let mut from = vec![usize::MAX; nl];
                    let mut heap = std::collections::BinaryHeap::new();
                    for &c in &starts {
                        dist[c] = time(c);
                        heap.push(std::cmp::Reverse((dist[c].to_bits(), c)));
                    }
                    let mut end = None;
                    while let Some(std::cmp::Reverse((d, c))) = heap.pop() {
                        if d != dist[c].to_bits() {
                            continue;
                        }
                        if is_end(c) {
                            end = Some(c);
                            break;
                        }
                        for &y in &succ[c] {
                            let nd = dist[c] + time(y);
                            if nd < dist[y] {
                                dist[y] = nd;
                                from[y] = c;
                                heap.push(std::cmp::Reverse((nd.to_bits(), y)));
                            }
                        }
                    }
                    let path = end.map(|mut c| {
                        let mut p = vec![c];
                        while from[c] != usize::MAX {
                            c = from[c];
                            p.push(c);
                        }
                        p.reverse();
                        p
                    });
                    match path {
                        Some(cells) if net.check_leg(&cells, a, b).is_ok() && !cells.iter().any(|c| closed.contains(c)) => detours[li].push((k, cells)),
                        _ => interrupted[li].push(k),
                    }
                }
            }
        }
    }
    let mut lines_json = Vec::new();
    let mut stop_nodes = BTreeSet::new();
    let (mut runs, mut bus_km) = (0usize, 0f64);
    for (li, l) in lines.iter().enumerate() {
        let mut sched = vec![0.];
        let mut t = 0.;
        for (k, leg) in l.legs.iter().enumerate() {
            if k > 0 {
                t += l.dwell;
            }
            t += net.leg_time(leg);
            sched.push(t);
        }
        stop_nodes.extend(l.stops.iter().copied());
        runs += l.departures.len();
        bus_km += l.departures.len() as f64 * l.legs.iter().flatten().map(|&c| net.length[c]).sum::<f64>() / 1000.;
        let mut lj = json!({"id": l.id, "stops": l.stops, "legs": l.legs, "sched_s": sched, "departures": l.departures,
            "capacity": l.capacity, "dwell_base_s": l.dwell, "board_s": BOARD_S, "alight_s": ALIGHT_S});
        if detour {
            lj["detours"] = json!(detours[li]);
            lj["interrupted_legs"] = json!(interrupted[li]);
        }
        lines_json.push(lj);
    }
    // Coverage: walking time from every door to the nearest stop, weighted by residents.
    let field = walk_field(ids.len(), &wedges, &stop_nodes.iter().copied().collect::<Vec<_>>());
    let cal = &manifest["calendar"];
    let labels: Vec<String> = serde_json::from_value(cal["labels"].clone()).map_err(je)?;
    let homes: Vec<(u32, f64, u32)> = serde_json::from_value(cal["homes"].clone()).map_err(je)?;
    let (mut res, mut within) = (0f64, [0f64; 4]);
    for &(h, m, _) in &homes {
        res += m;
        if let Some(t) = block_of(&labels[h as usize]).and_then(|b| doors.get(&b)).map(|&d| field[d]) {
            for (k, lim) in [300., 600., 900., f64::INFINITY].iter().enumerate() {
                if t.is_finite() && t <= *lim {
                    within[k] += m;
                }
            }
        }
    }
    let rules = json!({
        "walk": "urban-profile sections (ground surface/tunnel, hierarchy local/collector/arterial; generator policy: bridges and expressways limited-access, ramps rural, no sidewalk), both directions, v = 1.4/(1+3g) m/s with the section's max grade g",
        "bike": "urban-profile sections, carriageway in the directions of the motor lanes, v = 4.5/(1+8g) m/s; no interaction with motor traffic",
        "bridge_urban": bridge_urban,
        "noncar_split": "exogenous: walk if crow-fly distance between the doors <= walk_max_crow_m, else bicycle (not a mode choice)",
        "walk_mps": WALK_MPS, "walk_grade_k": WALK_GRADE, "bike_mps": BIKE_MPS, "bike_grade_k": BIKE_GRADE,
        "walk_max_crow_m": WALK_MAX_CROW_M, "access_walk_max_s": ACCESS_WALK_MAX_S, "transfer_walk_max_s": TRANSFER_WALK_MAX_S,
        "bus_schedule": "arrival offsets from the bus class free traversal (length / min(class speed, link speed)) plus the base dwell at intermediate stops",
        "dwell": "base dwell + board_s per boarding + alight_s per alighting person when anyone boards or alights, else 0; the bus leaves the road at a stop (bay) and re-enters through the source of the next leg",
    });
    let mut out = json!({
        "schema": MM_INPUT_SCHEMA,
        "identity": "",
        "case": case.id,
        "city_identity": st["city_identity"],
        "manifest_static_identity": st["identity"],
        "rules": rules,
        "profiles": profiles.iter().map(|(k, v)| json!([k, v.0, v.1])).collect::<Vec<_>>(),
        "nodes": ids,
        "xy": xy,
        "walk": walk,
        "bike": bike,
        "doors": doors.iter().map(|(b, d)| json!([b, d])).collect::<Vec<_>>(),
        "service": {"id": service.id(), "design": design, "lines": lines_json, "runs": runs, "bus_km": bus_km, "stops": stop_nodes.len(),
            "residents_within_s": {"300": within[0] / res, "600": within[1] / res, "900": within[2] / res, "reachable": within[3] / res}},
    });
    if !lineage_json.is_null() {
        out["lineage"] = lineage_json;
    }
    if detour {
        out["schema"] = json!(MM_INPUT_SCHEMA_DETOUR);
        out["closures"] = json!(closures);
        out["bus_detour"] = json!({"rule": "announced closures (static windows, factor 0): a bus leaves a stop by the detour of its next leg when the leg's original route would be closed at departure (departure within [start - scheduled leg time, end) of a closed cell of the leg); same stops, order, runs and vehicles; the published timetable is unchanged; a leg without a legal detour keeps its route (exact interruption)",
            "detoured_legs": detours.iter().map(|d| d.len()).sum::<usize>(), "interrupted_legs": interrupted.iter().map(|d| d.len()).sum::<usize>()});
    }
    let id = frozen_city::hash(&serde_json::to_vec(&out).map_err(je)?);
    out["identity"] = json!(id);
    Ok(out)
}

/// Verify the identity of a multimodal input (SHA-256 with a blank identity).
pub fn verify_identity(input: &Value) -> CoreResult<String> {
    let id = input["identity"].as_str().ok_or_else(|| bad("multimodal input identity missing"))?.to_string();
    let mut v = input.clone();
    v["identity"] = json!("");
    if frozen_city::hash(&serde_json::to_vec(&v).map_err(je)?) != id || (input["schema"] != MM_INPUT_SCHEMA && input["schema"] != MM_INPUT_SCHEMA_DETOUR) {
        return Err(bad("multimodal input identity or schema differs"));
    }
    Ok(id)
}

/// The frozen source city with its registered portals as a native snapshot (schema
/// `metroflow_city_v1`, identity scheme `metroflow_native_city_v1`): the same physical content as
/// `frozen_city::load` under a native identity, for the lagged-growth materialization of D08.
/// Blocks of a native snapshot: identity, (block id, residents, housing capacity), door node by block.
pub struct SnapshotBlocks {
    pub identity: String,
    pub blocks: Vec<(String, u64, u64)>,
    pub doors: BTreeMap<String, String>,
}
pub fn native_snapshot(root: &Path, case: &Case, matrix: &Matrix) -> CoreResult<(Value, SnapshotBlocks)> {
    let frozen = frozen_city::load(root, case, matrix.population)?;
    let ev = root.join("artifacts/v1_portal_resolution_20261027");
    let audit: RAudit =
        serde_json::from_slice(&frozen_city::load_bytes(&ev.join(format!("{:02}.audit.json", case.map_index)))?).map_err(je)?;
    let pb = frozen_city::load_bytes(&ev.join(leaf(&audit.patch)?))?;
    if frozen_city::hash(&pb) != audit.patch_sha256 {
        return Err(bad("portal patch SHA differs"));
    }
    let patch: Value = frozen_city::from_xz(&pb)?;
    let base = patch["base_source"].as_str().ok_or_else(|| bad("patch base source"))?;
    let sb = frozen_city::load_bytes(&root.join("artifacts/v1/map_audit").join(leaf(base)?))?;
    if frozen_city::hash(&sb) != audit.source_sha256 {
        return Err(bad("source map SHA differs"));
    }
    let mut v: Value = frozen_city::from_xz(&sb)?;
    v["portals"] = patch["portals"].clone();
    v["identity_scheme"] = json!("metroflow_native_city_v1");
    v["identity"] = json!("");
    let (v, city) = frozen_city::bind_snapshot(v)?;
    if city.blocks.len() != frozen.blocks.len()
        || city.links.len() != frozen.links.len()
        || city.blocks.iter().zip(&frozen.blocks).any(|(a, b)| a.id != b.id || a.residents != b.residents || a.housing_capacity != b.housing_capacity)
    {
        return Err(bad("native snapshot differs from the frozen city"));
    }
    let mut doors = BTreeMap::new();
    for p in &city.portals {
        doors.entry(p.block_id.clone()).or_insert_with(|| p.node_id.clone());
    }
    let blocks = city.blocks.iter().map(|b| (b.id.clone(), b.residents, b.housing_capacity)).collect();
    Ok((v, SnapshotBlocks { identity: city.identity.clone(), blocks, doors }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qim_prepare_valley_bridge_detours_obey_both_stop_turns() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (matrix, _) = Matrix::load(&root.join("scenarios/v1/release_matrix.json")).unwrap();
        let case = matrix.cases.iter().find(|c| c.id == "valley_weekday_s7").unwrap();
        let base = root.join("artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt5.json");
        let mut manifest: Value = serde_json::from_slice(&std::fs::read(base).unwrap()).unwrap();
        let st = &mut manifest["static"];
        st["windows"] = json!([[0, 25200.0, 43200.0, 0.0], [1, 25200.0, 43200.0, 0.0]]);
        st["identity"] = json!("");
        st["identity"] = json!(frozen_city::hash(&serde_json::to_vec(st).unwrap()));

        let mm = prepare_lineage_detour(&root, &matrix, case, &manifest, Service::ArterialHigh, false, None).unwrap();
        let ids: Vec<String> = serde_json::from_value(manifest["static"]["link_ids"].clone()).unwrap();
        let turns: HashSet<(&str, &str)> = manifest["static"]["allowed_turns"].as_array().unwrap()
            .iter().map(|t| (t[0].as_str().unwrap(), t[1].as_str().unwrap())).collect();
        let legal = |a: usize, b: usize| turns.contains(&(ids[a].as_str(), ids[b].as_str()));
        let mut checked = 0;
        for line in mm["service"]["lines"].as_array().unwrap() {
            let legs: Vec<Vec<usize>> = serde_json::from_value(line["legs"].clone()).unwrap();
            let detours: Vec<(usize, Vec<usize>)> = serde_json::from_value(line["detours"].clone()).unwrap();
            for (k, path) in detours {
                assert!(k > 0 && k + 1 < legs.len(), "these two detours join interior stops");
                assert!(legs[k].iter().any(|&c| c < 2));
                assert!(path.iter().all(|&c| c >= 2));
                assert!(legal(*legs[k - 1].last().unwrap(), path[0]));
                assert!(path.windows(2).all(|w| legal(w[0], w[1])));
                assert!(legal(*path.last().unwrap(), legs[k + 1][0]));
                checked += 1;
            }
        }
        assert_eq!(checked, 2);
        assert_eq!(mm["bus_detour"]["interrupted_legs"], 0);
    }

    #[test]
    fn qim_luti_lineage_requires_an_explicit_city_at_each_transition() {
        let first = json!({"status": "APPLIED", "city_identity": "a", "next_city_identity": "b"});
        let second = json!({"status": "APPLIED", "city_identity": "b", "next_city_identity": "c"});
        assert_eq!(applied_growth_chain(&first).unwrap().len(), 1);
        let chain = json!({"chain": [first, second]});
        assert_eq!(applied_growth_chain(&chain).unwrap().len(), 2);

        let mut missing = chain.clone();
        missing["chain"][0].as_object_mut().unwrap().remove("next_city_identity");
        missing["chain"][1].as_object_mut().unwrap().remove("city_identity");
        assert!(applied_growth_chain(&missing).is_err());
        for invalid in [Value::Null, json!(""), json!(3)] {
            let mut broken = chain.clone();
            broken["chain"][0]["next_city_identity"] = invalid.clone();
            broken["chain"][1]["city_identity"] = invalid;
            assert!(applied_growth_chain(&broken).is_err());
        }
        let mut mismatch = chain;
        mismatch["chain"][1]["city_identity"] = json!("d");
        assert!(applied_growth_chain(&mismatch).is_err());
        let mut malformed = first;
        malformed["chain"] = json!("unexpected");
        assert!(applied_growth_chain(&malformed).is_err());
    }
}
