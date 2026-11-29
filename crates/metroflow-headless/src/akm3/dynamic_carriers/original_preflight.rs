//! K11 native original-derived weighted carrier research declaration.
use super::*;
use crate::service_feasibility as source;
use serde_json::{json, Value};
pub const MODEL: &str = "akm3-k11-valley-weighted-rank-v0";
pub const HELDOUT_MODEL: &str = "akm3-k13-source-weighted-rank-v0";
const K06: &str = "a511ba481344f6dcaf27ff6f0517344a80ca4ddc386f942c29d44a76399c5fba";
const K10: &str = "c0f28d1b1987edf199570e58bb5a4206984504e37beb9c8a864efea95bea29f0";
const DAY: u64 = 86400 * HZ;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Census {
    pub source_population: u64,
    pub source_calendar_legs: u64,
    pub source_car_q: u64,
    pub source_bus_q: u64,
    pub source_noncar_q: u64,
    pub source_cargo_g: u64,
    pub car_supported_q: u64,
    pub car_unassessed_q: u64,
    pub bus_supported_q: u64,
    pub bus_unassessed_q: u64,
    pub noncar_unassessed_q: u64,
    pub cargo_supported_g: u64,
    pub cargo_unassessed_g: u64,
    pub car_cohorts: usize,
    pub bus_cohorts: usize,
    pub car_intrazonal_q: u64,
    pub car_no_route_q: u64,
    pub cargo_unassessed_rows: usize,
    pub original_empty_bus_runs: usize,
    pub alternative_bus_runs: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreflightPlan {
    pub road: Input,
    pub census: Census,
    pub topology_sha: String,
    pub source_schedule: String,
    pub source_city: String,
    pub k06_sha: String,
    pub k10_sha: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heldout_registry: Option<Value>,
}
fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or("source array".into())
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or("source string".into())
}
fn u(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("source integer".into())
}
fn integer(v: &Value) -> Result<u64> {
    let x = v.as_f64().ok_or("source number")?;
    if !x.is_finite() || x < 0. || x.fract() != 0. || x > 1e12 {
        return Err("source exact integer".into());
    }
    Ok(x as u64)
}
struct Graph {
    nodes: Vec<String>,
    edges: Vec<Edge>,
    laws: Vec<RankLaw>,
    edge_idx: BTreeMap<String, usize>,
    node_idx: BTreeMap<String, usize>,
    adjacency: Vec<Vec<usize>>,
    starts: Vec<Vec<usize>>,
    trees: BTreeMap<usize, (Vec<usize>, Vec<usize>)>,
    turns: BTreeSet<(usize, usize)>,
}
impl Graph {
    fn new(m: &Value, step: u64, source_sha: &str) -> Result<Self> {
        let st = &m["static"];
        let ids = array(&st["link_ids"])?;
        let rows = array(&st["groups"])?;
        let arcs = array(&st["route_arcs"])?;
        if ids.len() != rows.len() || ids.len() != arcs.len() {
            return Err("original graph shape".into());
        }
        let mut nodes = BTreeSet::new();
        let mut ends = BTreeMap::new();
        for a in arcs {
            let id = string(&a[0])?.to_owned();
            let o = string(&a[1])?.to_owned();
            let d = string(&a[2])?.to_owned();
            nodes.insert(o.clone());
            nodes.insert(d.clone());
            if ends.insert(id, (o, d)).is_some() {
                return Err("duplicate source arc".into());
            }
        }
        let nodes = nodes.into_iter().collect::<Vec<_>>();
        let node_idx = nodes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i))
            .collect::<BTreeMap<_, _>>();
        let mut edge_idx = BTreeMap::new();
        let mut edges = vec![];
        let mut laws = vec![];
        for (i, (id, row)) in ids.iter().zip(rows).enumerate() {
            let id = string(id)?.to_owned();
            let (o, d) = ends.get(&id).ok_or("arc missing")?;
            let row: [f64; 6] = serde_json::from_value(row.clone()).map_err(|e| e.to_string())?;
            let law = RankLaw::project(&row, step, Q)?;
            if edge_idx.insert(id.clone(), i).is_some() {
                return Err("duplicate geometry".into());
            }
            edges.push(Edge {
                id,
                from: node_idx[o],
                to: node_idx[d],
                length_m: row[0].ceil() as u64,
                original_length_bits: Some(row[0].to_bits()),
            });
            laws.push(law);
        }
        let mut adjacency = vec![vec![]; edges.len()];
        let mut starts = vec![vec![]; nodes.len()];
        let mut turns = BTreeSet::new();
        for (i, e) in edges.iter().enumerate() {
            starts[e.from].push(i);
        }
        for a in array(&st["allowed_turns"])? {
            let x = *edge_idx.get(string(&a[0])?).ok_or("turn source")?;
            let y = *edge_idx.get(string(&a[1])?).ok_or("turn target")?;
            if edges[x].to != edges[y].from || !turns.insert((x, y)) {
                return Err("invalid source turn".into());
            }
            adjacency[x].push(y);
        }
        for a in starts.iter_mut().chain(adjacency.iter_mut()) {
            a.sort_unstable_by(|&i, &j| edges[i].id.cmp(&edges[j].id));
        }
        let expected = match source_sha {
            source::SOURCE_SHA => (1586, 549, 3314),
            source::RIVER_SHA => (3158, 992, 7442),
            source::COASTAL_SHA => (2696, 849, 6348),
            _ => return Err("unregistered graph".into()),
        };
        if (edges.len(), nodes.len(), turns.len()) != expected {
            return Err("source graph census".into());
        }
        Ok(Self {
            nodes,
            edges,
            laws,
            edge_idx,
            node_idx,
            adjacency,
            starts,
            trees: BTreeMap::new(),
            turns,
        })
    }
    fn path(&mut self, o: usize, d: usize) -> Option<Vec<usize>> {
        if o == d {
            return None;
        }
        if !self.trees.contains_key(&o) {
            let mut pred = vec![usize::MAX; self.edges.len()];
            let mut end = vec![usize::MAX; self.nodes.len()];
            let mut q = VecDeque::new();
            for &e in &self.starts[o] {
                pred[e] = usize::MAX - 1;
                q.push_back(e);
            }
            while let Some(e) = q.pop_front() {
                let v = self.edges[e].to;
                if end[v] == usize::MAX {
                    end[v] = e;
                }
                for &j in &self.adjacency[e] {
                    if pred[j] == usize::MAX {
                        pred[j] = e;
                        q.push_back(j);
                    }
                }
            }
            self.trees.insert(o, (pred, end));
        }
        let (pred, end) = &self.trees[&o];
        let mut e = end[d];
        if e == usize::MAX {
            return None;
        }
        let mut path = vec![e];
        while pred[e] != usize::MAX - 1 {
            e = pred[e];
            path.push(e);
        }
        path.reverse();
        Some(path)
    }
    fn named_path(&self, p: &Value) -> Result<Vec<usize>> {
        array(p)?
            .iter()
            .map(|x| {
                self.edge_idx
                    .get(string(x)?)
                    .copied()
                    .ok_or("unknown path arc".into())
            })
            .collect()
    }
    fn node(&self, s: &source::Source, b: &str) -> Result<usize> {
        let n = s.service_nodes.get(b).ok_or("missing source block")?;
        self.node_idx
            .get(n)
            .copied()
            .ok_or("missing service node".into())
    }
    fn verify(&self, p: &[usize]) -> Result<()> {
        if p.is_empty()
            || p.iter().any(|&i| i >= self.edges.len())
            || p.windows(2).any(|a| !self.turns.contains(&(a[0], a[1])))
        {
            return Err("illegal research route".into());
        }
        Ok(())
    }
}
fn rep(id: u64, window: [u64; 2], salt: u64) -> u64 {
    let x = id.wrapping_mul(2654435761).wrapping_add(salt * 104729);
    window[0] + x % (window[1] - window[0])
}
fn trip(
    input: &mut Input,
    id: String,
    vehicle: usize,
    class: Class,
    path: Vec<usize>,
    depart: u64,
    seats: u64,
    cargo: u64,
    rank: u64,
) -> Result<usize> {
    let from = input.edges[*path.first().ok_or("empty route")?].from;
    let to = input.edges[*path.last().unwrap()].to;
    if from == to || depart >= DAY || rank == 0 {
        return Err("invalid research trip".into());
    }
    let i = input.trips.len();
    input.trips.push(Trip {
        id,
        vehicle,
        class,
        path,
        from,
        to,
        depart,
        seats_q: seats,
        cargo_g: cargo,
        enabled: true,
    });
    input.weighted.as_mut().unwrap().run_ranks.push(rank);
    Ok(i)
}
fn vehicle(x: &mut Input, id: String) -> usize {
    let i = x.vehicle_ids.len();
    x.vehicle_ids.push(id);
    i
}
fn leg(rides: Vec<usize>, release: u64, access_in: u64, access_out: u64, dwell_before: u64) -> Leg {
    Leg {
        rides,
        release,
        access_in,
        access_out,
        dwell_before,
    }
}
pub fn build(manifest: &[u8], k06: &[u8], k10: &[u8], step: u64) -> Result<PreflightPlan> {
    build_inner(manifest, k06, k10, step, false)
}
/// Only two registered held-out sources; exact same rank and cohort laws.
pub fn build_heldout(manifest: &[u8], k06: &[u8], k10: &[u8], step: u64) -> Result<PreflightPlan> {
    build_inner(manifest, k06, k10, step, true)
}
fn build_inner(
    manifest: &[u8],
    k06: &[u8],
    k10: &[u8],
    step: u64,
    heldout: bool,
) -> Result<PreflightPlan> {
    if !matches!(step, 2 | 4) || hash_bytes(k06) != K06 || hash_bytes(k10) != K10 {
        return Err("preflight input identity".into());
    }
    let source_sha = hash_bytes(manifest);
    let s = if heldout {
        if !matches!(source_sha.as_str(), source::RIVER_SHA | source::COASTAL_SHA) {
            return Err("heldout source not registered".into());
        }
        source::read_registered_source(manifest)?
    } else {
        source::read_source(manifest)?
    };
    let m: Value = serde_json::from_slice(manifest).map_err(|e| e.to_string())?;
    let k: Value = serde_json::from_slice(k06).map_err(|e| e.to_string())?;
    let mut graph = Graph::new(&m, step, &source_sha)?;
    let heldout_registry = if heldout {
        Some(crate::akm3::timetable::transfer_robust_registry(&s, &m)?)
    } else {
        None
    };
    let registry_sha = if let Some(v) = &heldout_registry {
        sha(v)?
    } else {
        K06.into()
    };
    let bus_q = sum(s.cohorts.iter().map(|x| x.mass_q))?
        .checked_mul(2)
        .ok_or("source bus total overflow")?;
    if bus_q % 5 != 0 {
        return Err("source mode lattice".into());
    }
    let car_q = bus_q.checked_mul(12).ok_or("source car total overflow")? / 5;
    let noncar_q = bus_q.checked_mul(3).ok_or("source noncar total overflow")? / 5;
    let topology_sha = sha(&(&graph.nodes, &graph.edges, &graph.turns))?;
    let mut road = Input {
        name: if heldout {
            HELDOUT_MODEL.into()
        } else {
            MODEL.into()
        },
        absolute_start: 0,
        horizon: DAY,
        step,
        stops: graph.nodes.clone(),
        edges: graph.edges.clone(),
        vehicle_ids: vec![],
        trips: vec![],
        people: vec![],
        cargo: vec![],
        incidents: vec![],
        original_source_sha256: Some(source_sha),
        original_registry_sha256: Some(registry_sha),
        original_bus_unassessed_trip_q: 0,
        original_cargo_unassessed_g: 0,
        weighted: Some(WeightedLaw {
            rank_per_m: Q,
            link_laws: graph.laws.clone(),
            run_ranks: vec![],
        }),
    };
    let mut c = Census {
        source_population: 100000,
        source_calendar_legs: s.calendar_legs,
        source_car_q: car_q,
        source_bus_q: bus_q,
        source_noncar_q: noncar_q,
        source_cargo_g: s.cargo_millikg,
        car_supported_q: 0,
        car_unassessed_q: 0,
        bus_supported_q: 0,
        bus_unassessed_q: 0,
        noncar_unassessed_q: noncar_q,
        cargo_supported_g: 0,
        cargo_unassessed_g: 0,
        car_cohorts: 0,
        bus_cohorts: 0,
        car_intrazonal_q: 0,
        car_no_route_q: 0,
        cargo_unassessed_rows: 0,
        original_empty_bus_runs: 0,
        alternative_bus_runs: 0,
    };
    let mut all_car = 0u64;
    let mut all_noncar = 0u64;
    for o in &s.cohorts {
        let num = o.mass_q.checked_mul(12).ok_or("car mass overflow")?;
        if num % 5 != 0 || o.mass_q * 3 % 5 != 0 {
            return Err("source mass not representable".into());
        }
        let q = num / 5;
        all_car += 2 * q;
        all_noncar += 2 * o.mass_q * 3 / 5;
        if o.intrazonal {
            c.car_intrazonal_q += 2 * q;
            continue;
        }
        let a = graph.node(&s, &o.origin)?;
        let b = graph.node(&s, &o.destination)?;
        let (Some(p), Some(h)) = (graph.path(a, b), graph.path(b, a)) else {
            c.car_no_route_q += 2 * q;
            continue;
        };
        let birth = rep(o.id, o.outward, 1) * HZ;
        let home = rep(o.id, o.home, 2) * HZ;
        let ac = o.origin_access_s * HZ;
        let dc = o.destination_access_s * HZ;
        let id = format!("c{}", o.id - 1);
        let v = vehicle(&mut road, format!("weighted-car-{id}"));
        let r = trip(
            &mut road,
            format!("{id}-out"),
            v,
            Class::Car,
            p,
            birth + ac,
            q,
            0,
            4 * q,
        )?;
        let t = trip(
            &mut road,
            format!("{id}-home"),
            v,
            Class::Car,
            h,
            home + dc,
            q,
            0,
            4 * q,
        )?;
        road.people.push(Person {
            id,
            class: Class::Car,
            q,
            legs: vec![
                leg(vec![r], birth, ac, dc, 0),
                leg(vec![t], home, dc, ac, s.dwell_s * HZ),
            ],
        });
        c.car_supported_q += 2 * q;
        c.car_cohorts += 1;
    }
    if all_car != c.source_car_q || all_noncar != c.source_noncar_q {
        return Err("source mode mass mismatch".into());
    }
    c.car_unassessed_q = c.source_car_q - c.car_supported_q;
    if c.car_unassessed_q != c.car_intrazonal_q + c.car_no_route_q {
        return Err("car support partition".into());
    }
    // Original independent one-way bus runs, retained with no assigned passengers.
    let original = s.original_path_checks()?;
    for a in original {
        let id = string(&a["id"])?;
        let r = s
            .runs
            .iter()
            .find(|r| r.slot.id == id)
            .ok_or("original run")?;
        let p = graph.named_path(&a["path"])?;
        graph.verify(&p)?;
        let v = vehicle(&mut road, format!("original-bus-{id}"));
        trip(
            &mut road,
            id.into(),
            v,
            Class::Bus,
            p,
            r.slot.departure_s * HZ,
            r.slot.capacity_q,
            0,
            12 * Q,
        )?;
        c.original_empty_bus_runs += 1;
    }
    // K06 alternate service (all 12 groups, not original capacity). Actual K07
    // physical arrivals alone may release transfers and return activities.
    let arm = &k["arms"][1];
    if arm["arm"] != "RobustRed" {
        return Err("K06 registry arm".into());
    }
    let registry = heldout_registry
        .as_ref()
        .unwrap_or(&arm["receipt"]["registry"]);
    let mut bus_ids = BTreeSet::new();
    let mut fleet = BTreeMap::new();
    for g in array(&registry["groups"])? {
        let o = string(&g["od"][0])?;
        let d = string(&g["od"][1])?;
        let mut rides = vec![];
        for a in array(&g["connections"])? {
            let p = graph.named_path(&a["path"])?;
            graph.verify(&p)?;
            let id = string(&a["id"])?;
            let vname = string(&a["vehicle"])?;
            let v = *fleet
                .entry(vname.to_owned())
                .or_insert_with(|| vehicle(&mut road, vname.to_owned()));
            rides.push(trip(
                &mut road,
                id.into(),
                v,
                Class::Bus,
                p,
                u(&a["depart"])?,
                u(&a["seat_q"])?,
                0,
                12 * Q,
            )?);
            c.alternative_bus_runs += 1;
        }
        if rides.len() != 4 {
            return Err("alternate bus chain".into());
        }
        for p in s
            .cohorts
            .iter()
            .filter(|x| !x.intrazonal && x.origin == o && x.destination == d)
        {
            if !bus_ids.insert(p.id) {
                return Err("duplicate bus cohort".into());
            }
            road.people.push(Person {
                id: format!("c{}", p.id),
                class: Class::Bus,
                q: p.mass_q,
                legs: vec![
                    leg(
                        rides[..2].to_vec(),
                        p.outward[1] * HZ,
                        p.origin_access_s * HZ,
                        p.destination_access_s * HZ,
                        0,
                    ),
                    leg(
                        rides[2..].to_vec(),
                        p.home[1] * HZ,
                        p.destination_access_s * HZ,
                        p.origin_access_s * HZ,
                        s.dwell_s * HZ,
                    ),
                ],
            });
            c.bus_supported_q += 2 * p.mass_q;
            c.bus_cohorts += 1;
        }
    }
    c.bus_unassessed_q = c.source_bus_q - c.bus_supported_q;
    road.original_bus_unassessed_trip_q = c.bus_unassessed_q;
    let cal = &m["calendar"];
    let labels = array(&cal["labels"])?;
    let act = array(&m["static"]["activities"])?
        .iter()
        .map(|a| Ok((string(&a[0])?, string(&a[1])?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let depot = graph.node(&s, string(&m["static"]["depot_block_id"])?)?;
    for (i, a) in array(&cal["freight"])?.iter().enumerate() {
        let id = string(&a[0])?;
        let label = string(&labels[integer(&a[1])? as usize])?;
        let b = graph.node(&s, act.get(label).ok_or("freight activity")?)?;
        let grams = (a[2].as_f64().ok_or("freight kg")? * 1000.).round() as u64;
        if grams == 0 {
            return Err("zero source freight".into());
        }
        let Some(p) = graph.path(depot, b) else {
            c.cargo_unassessed_g += grams;
            c.cargo_unassessed_rows += 1;
            continue;
        };
        let window = if i % 5 < 3 {
            [32400, 36000]
        } else {
            [54000, 57600]
        };
        let dep = rep(i as u64, window, 3) * HZ;
        let v = vehicle(&mut road, format!("weighted-truck-{id}"));
        let r = trip(
            &mut road,
            id.into(),
            v,
            Class::Truck,
            p,
            dep,
            0,
            grams,
            grams * (Q / 100000),
        )?;
        road.cargo.push(Cargo {
            id: id.into(),
            grams,
            run: r,
            ready: dep,
        });
        c.cargo_supported_g += grams;
    }
    if c.cargo_supported_g + c.cargo_unassessed_g != c.source_cargo_g {
        return Err("cargo partition".into());
    }
    road.original_cargo_unassessed_g = c.cargo_unassessed_g;
    for r in &road.trips {
        graph.verify(&r.path)?;
    }
    road.check()?;
    Ok(PreflightPlan {
        road,
        census: c,
        topology_sha,
        source_schedule: s.schedule_identity,
        source_city: s.city_identity,
        k06_sha: K06.into(),
        k10_sha: K10.into(),
        heldout_registry,
    })
}
pub fn plan_receipt(p: &PreflightPlan) -> Result<Value> {
    let x = &p.road;
    let w = x.weighted.as_ref().ok_or("weighted plan")?;
    let mut used = BTreeSet::new();
    for r in &x.trips {
        used.extend(r.path.iter().copied());
    }
    let car_rank = sum(x
        .trips
        .iter()
        .enumerate()
        .filter(|(_, r)| r.class == Class::Car)
        .map(|(i, _)| w.run_ranks[i]))?;
    if car_rank != 4 * p.census.car_supported_q {
        return Err("weighted car rank census".into());
    }
    let mut receipt = json!({"schema":"metroflow_akm3_k11_plan_v0","model_identity":x.name,"input_sha":sha(x)?,"topology_sha":p.topology_sha,"source_city":p.source_city,"source_schedule":p.source_schedule,"source_sha":x.original_source_sha256,"step":x.step,"horizon":x.horizon,"rank_per_m":Q,"nodes":x.stops.len(),"links":x.edges.len(),"links_on_routes":used.len(),"carrier_groups":x.vehicle_ids.len(),"runs":x.trips.len(),"person_cohorts":x.people.len(),"cargo_rows":x.cargo.len(),"car_rank":car_rank,"census":p.census,"scope":"source-derived weighted cohorts, alternative bus service, original modes unassessed separately; not V03"});
    if let Some(v) = &p.heldout_registry {
        receipt["schema"] = json!("metroflow_akm3_k13_plan_v0");
        receipt["law_identity"] = json!(MODEL);
        receipt["heldout_registry"] = v.clone();
        receipt["registry_sha256"] = json!(x.original_registry_sha256);
    }
    Ok(receipt)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graph_and_rank_weights_preserve_frozen_source() {
        let r = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts");
        let p = build(
            &fs::read(
                r.join("akm2_g06_service_certificate_20261129/valley-original.manifest.json"),
            )
            .unwrap(),
            &fs::read(r.join("akm3_k06_timetable_20261129/C07_matrix.json")).unwrap(),
            &fs::read(r.join("akm3_k10_matched_economy_20261129/C10_DISPOSITION.json")).unwrap(),
            4,
        )
        .unwrap();
        assert_eq!(p.road.edges.len(), 1586);
        assert_eq!(
            p.census.car_supported_q + p.census.car_unassessed_q,
            72000 * Q
        );
        assert_eq!(p.census.original_empty_bus_runs, 24);
        assert_eq!(p.census.alternative_bus_runs, 48);
        assert!(p.census.car_supported_q > 70000 * Q);
        let r = plan_receipt(&p).unwrap();
        assert!(r["links_on_routes"].as_u64().unwrap() > 1000);
    }
}

use std::io::{BufReader, BufWriter, Seek, SeekFrom};
const MAGIC: &[u8; 8] = b"MFK11ST1";
const MAX_CHECKPOINT: u64 = 512 * 1024 * 1024;
struct DigestWriter<W> {
    inner: W,
    h: Sha256,
    n: u64,
}
impl<W: Write> Write for DigestWriter<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.n.saturating_add(b.len() as u64) > MAX_CHECKPOINT {
            return Err(std::io::Error::other("K11 state byte cap"));
        }
        let n = self.inner.write(b)?;
        self.h.update(&b[..n]);
        self.n += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
struct DigestReader<R> {
    inner: R,
    h: Sha256,
    n: u64,
}
impl<R: Read> Read for DigestReader<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(b)?;
        self.h.update(&b[..n]);
        self.n += n as u64;
        Ok(n)
    }
}
fn io_error(e: std::io::Error) -> String {
    e.to_string()
}
fn state_digest(s: &State) -> Result<(String, u64)> {
    let mut w = DigestWriter {
        inner: std::io::sink(),
        h: Sha256::new(),
        n: 0,
    };
    serde_json::to_writer(&mut w, s).map_err(|e| e.to_string())?;
    Ok((format!("{:x}", w.h.finalize()), w.n))
}
fn save_state(s: &State, path: &Path) -> Result<(String, u64, u64)> {
    let tmp = path.with_extension(format!("stage.{}", std::process::id()));
    let f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(io_error)?;
    let mut file = BufWriter::with_capacity(65536, f);
    file.write_all(MAGIC)
        .and_then(|_| file.write_all(&[0u8; 40]))
        .map_err(io_error)?;
    let mut w = DigestWriter {
        inner: &mut file,
        h: Sha256::new(),
        n: 0,
    };
    serde_json::to_writer(&mut w, s).map_err(|e| e.to_string())?;
    w.flush().map_err(io_error)?;
    let n = w.n;
    let h = w.h.finalize();
    file.seek(SeekFrom::Start(8))
        .and_then(|_| file.write_all(&n.to_le_bytes()))
        .and_then(|_| file.write_all(&h))
        .and_then(|_| file.flush())
        .map_err(io_error)?;
    file.get_ref().sync_all().map_err(io_error)?;
    drop(file);
    fs::rename(&tmp, path).map_err(io_error)?;
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .and_then(|f| f.sync_all())
    .map_err(io_error)?;
    Ok((format!("{:x}", h), n, n + 48))
}
fn load_state(input: &Input, identity: &str, path: &Path) -> Result<State> {
    if input.name == HELDOUT_MODEL {
        return heldout_codec::load(input, identity, path);
    }
    let mut f = File::open(path).map_err(io_error)?;
    let mut magic = [0; 8];
    let mut b = [0; 8];
    let mut expected = [0; 32];
    f.read_exact(&mut magic)
        .and_then(|_| f.read_exact(&mut b))
        .and_then(|_| f.read_exact(&mut expected))
        .map_err(io_error)?;
    let n = u64::from_le_bytes(b);
    if &magic != MAGIC || n > MAX_CHECKPOINT || f.metadata().map_err(io_error)?.len() != n + 48 {
        return Err("K11 checkpoint framing or bound".into());
    }
    let mut r = DigestReader {
        inner: BufReader::with_capacity(65536, f.take(n)),
        h: Sha256::new(),
        n: 0,
    };
    let state: State = serde_json::from_reader(&mut r).map_err(|e| e.to_string())?;
    if r.n != n || r.h.finalize().as_slice() != expected {
        return Err("K11 checkpoint payload digest".into());
    }
    state.validate_against(input, identity)?;
    Ok(state)
}
fn proc_bytes(key: &str) -> Option<u64> {
    let raw = fs::read_to_string("/proc/self/status").ok()?;
    raw.lines()
        .find_map(|l| l.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}
pub fn address_cap() -> Result<u64> {
    let raw = fs::read_to_string("/proc/self/limits").map_err(io_error)?;
    let cap = raw
        .lines()
        .find_map(|l| l.strip_prefix("Max address space"))
        .ok_or("address space limit absent")?
        .split_whitespace()
        .next()
        .ok_or("address space limit")?
        .parse::<u64>()
        .map_err(|_| "finite address space cap required")?;
    if cap > 6 * 1024u64.pow(3) {
        return Err("K11 research requires <=6GiB AS".into());
    }
    Ok(cap)
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct OwnerLedger {
    supported_q: u64,
    completed_q: u64,
    scheduled_q: u64,
    scheduled_incomplete_q: u64,
    future_q: u64,
    waiting_owner_q: u64,
    onboard_owner_q: u64,
    egress_owner_q: u64,
    done_owner_q: u64,
    complete_chain_q: u64,
}
fn owner_ledger(x: &Input, s: &State, class: Class) -> Result<OwnerLedger> {
    let mut l = OwnerLedger::default();
    for (p, z) in x
        .people
        .iter()
        .zip(&s.people)
        .filter(|(p, _)| p.class == class)
    {
        l.supported_q += p.q * p.legs.len() as u64;
        l.completed_q += p.q * z.completed.len() as u64;
        l.scheduled_q += p.q * p.legs.iter().filter(|leg| leg.release < s.tick).count() as u64;
        l.complete_chain_q += p.q * (z.completed.len() / 2) as u64;
        *match z.phase {
            Phase::Waiting { .. } => &mut l.waiting_owner_q,
            Phase::On { .. } => &mut l.onboard_owner_q,
            Phase::Egress { .. } => &mut l.egress_owner_q,
            Phase::Done => &mut l.done_owner_q,
        } += p.q;
    }
    l.scheduled_incomplete_q = l
        .scheduled_q
        .checked_sub(l.completed_q)
        .ok_or("completion before request")?;
    l.future_q = l
        .supported_q
        .checked_sub(l.scheduled_q)
        .ok_or("schedule mass")?;
    if 2 * sum([
        l.waiting_owner_q,
        l.onboard_owner_q,
        l.egress_owner_q,
        l.done_owner_q,
    ])? != l.supported_q
    {
        return Err("owner stock partition".into());
    }
    Ok(l)
}
fn snapshot(
    p: &PreflightPlan,
    s: &State,
    identity: &str,
    digest: String,
    bytes: u64,
) -> Result<Value> {
    let x = &p.road;
    let car = owner_ledger(x, s, Class::Car)?;
    let bus = owner_ledger(x, s, Class::Bus)?;
    if car.supported_q != p.census.car_supported_q || bus.supported_q != p.census.bus_supported_q {
        return Err("source and physical owner stock".into());
    }
    let mut counts = [0u64; 6];
    let (mut dispatched, mut delivered) = (0u64, 0u64);
    for (i, r) in s.runs.iter().enumerate() {
        counts[match r.status {
            RunStatus::Planned => 0,
            RunStatus::Active => 1,
            RunStatus::Done => 2,
            RunStatus::Cancelled => 3,
            RunStatus::Disabled => 4,
        }] += 1;
        if r.actual_depart.is_some() {
            counts[5] += 1;
            dispatched += x.rank(i);
        }
        delivered += r.delivered;
    }
    let live = sum(s.ds.iter().map(Delay::occupied))?;
    let pending = sum(s.pending.iter().flat_map(|q| q.iter()).map(|p| p.len()))?;
    if dispatched != sum([live, pending, delivered])? || counts[5] != counts[1] + counts[2] {
        return Err("weighted rank stock partition".into());
    }
    let mut cg = [0u64; 3];
    for (c, z) in x.cargo.iter().zip(&s.cargo) {
        cg[match z {
            CargoState::Waiting => 0,
            CargoState::On { .. } => 1,
            CargoState::Delivered { .. } => 2,
        }] += c.grams;
    }
    if sum(cg)? != p.census.cargo_supported_g {
        return Err("cargo source partition".into());
    }
    let a = sum(s.ds.iter().map(|d| d.now.a))?;
    let b = sum(s.ds.iter().map(|d| d.now.b))?;
    if a.checked_sub(b) != Some(live) {
        return Err("road aggregate partition".into());
    }
    Ok(
        json!({"tick":s.tick,"time_s":s.tick as f64/HZ as f64,"state_sha256":digest,"canonical_state_bytes":bytes,"input_sha256":identity,
 "car":car,"bus":bus,"source_unassessed_q":{"car":p.census.car_unassessed_q,"bus":p.census.bus_unassessed_q,"noncar":p.census.noncar_unassessed_q},
 "cargo":{"waiting_g":cg[0],"loaded_g":cg[1],"delivered_g":cg[2],"unassessed_g":p.census.cargo_unassessed_g},
 "runs":{"planned":counts[0],"active":counts[1],"done":counts[2],"cancelled":counts[3],"disabled":counts[4],"dispatched":counts[5]},
 "rank":{"dispatched":dispatched,"delivered":delivered,"live":live,"pending":pending,"road_entered":a,"road_exited":b},
 "links_used":s.ds.iter().filter(|d|d.now.a>0).count(),"links_occupied":s.ds.iter().filter(|d|d.occupied()>0).count(),
 "events":s.events.len(),"span_rows":s.queues.iter().chain(s.pending.iter()).map(|q|q.len()).sum::<usize>(),"ring_slots":s.ds.iter().map(Delay::slots).sum::<usize>()}),
    )
}
fn next_empty(input: &Input, s: &State, cal: &[usize], sc: &Scratch, target: u64) -> Option<u64> {
    if s.queues.iter().any(|q| !q.is_empty()) || s.pending.iter().any(|q| !q.is_empty()) {
        return None;
    }
    let mut next = target;
    if let Some(&r) = cal.get(s.cursor) {
        next = next.min(input.trips[r].depart);
    }
    if let Some((due, _)) = sc.manifest.as_ref()?.due.first_key_value() {
        next = next.min(*due);
    }
    if next <= s.tick || next % input.step != 0 || (next - s.tick) / input.step < 8 {
        return None;
    }
    Some(next)
}
pub fn execute_prefix(
    p: PreflightPlan,
    end_s: u64,
    checkpoint: &Path,
    prior: Option<&Path>,
    progress: &Path,
    optimized: bool,
) -> Result<Value> {
    execute_prefix_with_cut(p, end_s, checkpoint, prior, progress, optimized, None)
}
/// Same physical transition; optionally retain the committed 20h checkpoint
/// during a fresh full-day execution. Later writes atomically replace the live
/// checkpoint inode, not the cut.
pub fn execute_prefix_with_cut(
    p: PreflightPlan,
    end_s: u64,
    checkpoint: &Path,
    prior: Option<&Path>,
    progress: &Path,
    optimized: bool,
    cut20: Option<&Path>,
) -> Result<Value> {
    execute_with_cuts(
        p, end_s, checkpoint, prior, progress, optimized, cut20, None,
    )
}
/// Same finite-rank transition, preserve exact 8h and 20h checkpoints for
/// held-out full runs. Prefix/replay may omit both.
pub fn execute_heldout_prefix(
    p: PreflightPlan,
    end_s: u64,
    checkpoint: &Path,
    prior: Option<&Path>,
    progress: &Path,
    cut20: Option<&Path>,
    cut8: Option<&Path>,
) -> Result<Value> {
    if p.road.name != HELDOUT_MODEL {
        return Err("heldout instance required".into());
    }
    execute_with_cuts(p, end_s, checkpoint, prior, progress, true, cut20, cut8)
}
fn execute_with_cuts(
    p: PreflightPlan,
    end_s: u64,
    checkpoint: &Path,
    prior: Option<&Path>,
    progress: &Path,
    optimized: bool,
    cut20: Option<&Path>,
    cut8: Option<&Path>,
) -> Result<Value> {
    let begin = Instant::now();
    let cap = address_cap()?;
    if cut20.is_some_and(|c| {
        c.exists() || c == checkpoint || c == progress || prior.is_some() || end_s != 86400
    }) {
        return Err("invalid full-day cut output contract".into());
    }
    if checkpoint.exists()
        || progress.exists()
        || prior.is_some_and(|p| p == checkpoint)
        || end_s > 86400
        || end_s == 0
    {
        return Err("preflight output or horizon".into());
    }
    if cut8.is_some_and(|c| {
        c.exists()
            || c == checkpoint
            || c == progress
            || cut20 == Some(c)
            || prior.is_some()
            || end_s != 86400
    }) {
        return Err("invalid 8h cut output".into());
    }
    let x = &p.road;
    let compressed = x.name == HELDOUT_MODEL;
    let plan = plan_receipt(&p)?;
    let identity = string(&plan["input_sha"])?.to_owned();
    let t = Instant::now();
    let mut state = if let Some(path) = prior {
        load_state(x, &identity, path)?
    } else {
        State::new(x)?
    };
    let start = state.tick;
    let end = end_s * HZ;
    let load_s = t.elapsed().as_secs_f64();
    if start >= end || end % x.step != 0 {
        return Err("prefix clock".into());
    }
    let cal = order(x);
    let mut sc = Scratch::new(x.edges.len());
    sc.manifest = Some(manifest_index::ManifestIndex::new(x, &state)?);
    sc.fused_budgets = optimized;
    let mut work = Work::default();
    let mut executed = 0u64;
    let mut skipped = 0u64;
    let mut rows = vec![];
    let mut phase_file = BufWriter::new(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(progress)
            .map_err(io_error)?,
    );
    let mut targets = [
        21600u64, 25200, 28800, 32400, 39600, 57600, 61200, 64800, 72000, 86400,
    ]
    .into_iter()
    .map(|t| t * HZ)
    .filter(|&t| start < t && t < end)
    .collect::<Vec<_>>();
    targets.push(end);
    let init_s = begin.elapsed().as_secs_f64();
    let mut last_checkpoint = 0u64;
    for target in targets {
        let phase_start = state.tick;
        let clock = Instant::now();
        let a = executed;
        let b = skipped;
        while state.tick < target {
            if optimized {
                if let Some(next) = next_empty(x, &state, &cal, &sc, target) {
                    let n = (next - state.tick) / x.step;
                    for d in &mut state.ds {
                        d.advance_empty(n as usize)?;
                    }
                    state.tick = next;
                    work.steps += n;
                    skipped += n;
                    continue;
                }
            }
            state.step(x, &cal, CalendarMode::Indexed, &mut sc, &mut work)?;
            executed += 1;
        }
        // At prefix endpoints preserve the exact pre-settle state, not an inclusive
        // completion adjustment that would alter the continuation.
        if state.tick == DAY {
            state.settle_indexed(x, sc.manifest.as_mut().unwrap())?;
        }
        let advance_s = clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        state.validate_against(x, &identity)?;
        let validation_s = clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        let at_cut = target == 72000 * HZ && cut20.is_some();
        let save = target == end || target == 28800 * HZ || target == 61200 * HZ || at_cut;
        let (digest, n, file_bytes) = if save {
            let v = if compressed {
                heldout_codec::save(&state, checkpoint)?
            } else {
                save_state(&state, checkpoint)?
            };
            last_checkpoint = target;
            if at_cut {
                retain_cut(checkpoint, cut20.unwrap())?;
            }
            if target == 28800 * HZ {
                if let Some(path) = cut8 {
                    retain_cut(checkpoint, path)?;
                }
            }
            v
        } else {
            let (h, n) = if compressed {
                heldout_codec::digest(&state)?
            } else {
                state_digest(&state)?
            };
            (h, n, 0)
        };
        let checkpoint_or_digest_s = clock.elapsed().as_secs_f64();
        let mut snap = snapshot(&p, &state, &identity, digest, n)?;
        let obj = snap.as_object_mut().unwrap();
        for (k, v) in [
            ("phase_start_s", json!(phase_start as f64 / HZ as f64)),
            ("advance_s", json!(advance_s)),
            ("validation_s", json!(validation_s)),
            ("checkpoint_or_digest_s", json!(checkpoint_or_digest_s)),
            ("checkpoint_bytes", json!(file_bytes)),
            ("executed_steps", json!(executed - a)),
            ("skipped_steps", json!(skipped - b)),
            ("peak_rss_bytes", json!(proc_bytes("VmHWM:"))),
            ("peak_as_bytes", json!(proc_bytes("VmPeak:"))),
        ] {
            obj.insert(k.into(), v);
        }
        serde_json::to_writer(&mut phase_file, &snap).map_err(|e| e.to_string())?;
        phase_file
            .write_all(b"\n")
            .and_then(|_| phase_file.flush())
            .map_err(io_error)?;
        phase_file.get_ref().sync_all().map_err(io_error)?;
        eprintln!(
            "K11 phase {:.0}s: advance {:.3}s, state bytes {}, used links {}, active runs {}",
            target as f64 / HZ as f64,
            advance_s,
            n,
            snap["links_used"],
            snap["runs"]["active"]
        );
        rows.push(snap);
    }
    if work.steps != executed + skipped
        || work.steps != (end - start) / x.step
        || last_checkpoint != end
    {
        return Err("prefix logical step census".into());
    }
    Ok(
        json!({"schema":"metroflow_akm3_k11_preflight_v0","model_identity":x.name,"status":"WEIGHTED_PREFIX_EXECUTED_SCOPED","plan":plan,
 "start_s":start as f64/HZ as f64,"time_s":end_s,"optimized":optimized,"init_s":init_s,"state_init_or_load_s":load_s,"phases":rows,"logical_steps":work.steps,"executed_steps":executed,"skipped_steps":skipped,
 "road_work":work,"index_work":sc.manifest.unwrap().work,"wall_s":begin.elapsed().as_secs_f64(),"peak_rss_bytes":proc_bytes("VmHWM:"),"peak_as_bytes":proc_bytes("VmPeak:"),"address_space_limit_bytes":cap,
 "original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,"python_runtime_dependency":"none","scope":"distinct source-derived weighted research closure; original noncar/intrazonal/unserved bus remain unassessed"}),
    )
}
pub fn recover(p: PreflightPlan, cp: &Path) -> Result<Value> {
    let begin = Instant::now();
    let cap = address_cap()?;
    let plan = plan_receipt(&p)?;
    let identity = string(&plan["input_sha"])?;
    let state = load_state(&p.road, identity, cp)?;
    let (h, n) = if p.road.name == HELDOUT_MODEL {
        heldout_codec::digest(&state)?
    } else {
        state_digest(&state)?
    };
    let snap = snapshot(&p, &state, identity, h, n)?;
    Ok(
        json!({"schema":"metroflow_akm3_k11_recovery_v0","model_identity":p.road.name,"status":"RECOVERED_WEIGHTED_ONLY","plan":plan,"snapshot":snap,"wall_s":begin.elapsed().as_secs_f64(),"address_space_limit_bytes":cap,"peak_rss_bytes":proc_bytes("VmHWM:"),"peak_as_bytes":proc_bytes("VmPeak:"),"release_accepted":false,"original_transport_ticks":0}),
    )
}
fn retain_cut(checkpoint: &Path, cut: &Path) -> Result<()> {
    fs::hard_link(checkpoint, cut).map_err(io_error)?;
    File::open(
        cut.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .and_then(|f| f.sync_all())
    .map_err(io_error)
}
#[cfg(test)]
mod codec_tests {
    use super::*;
    #[test]
    fn immutable_cut_survives_atomic_replacement() {
        let x = small("robust_red", 4).unwrap();
        let mut s = State::new(&x).unwrap();
        let p = std::env::temp_dir().join(format!("k12-main-{}.bin", std::process::id()));
        let q = std::env::temp_dir().join(format!("k12-cut-{}.bin", std::process::id()));
        save_state(&s, &p).unwrap();
        retain_cut(&p, &q).unwrap();
        assert!(retain_cut(&p, &q).is_err());
        let original = fs::read(&q).unwrap();
        let c = order(&x);
        let mut sc = Scratch::new(x.edges.len());
        let mut w = Work::default();
        s.step(&x, &c, CalendarMode::Indexed, &mut sc, &mut w)
            .unwrap();
        save_state(&s, &p).unwrap();
        assert_eq!(fs::read(&q).unwrap(), original);
        assert_ne!(fs::read(&p).unwrap(), original);
        assert_eq!(load_state(&x, &s.input_sha, &q).unwrap().tick, 0);
        fs::remove_file(p).unwrap();
        fs::remove_file(q).unwrap();
    }
    #[test]
    fn framed_stream_exact_and_rejects_corruption() {
        let x = small("robust_red", 4).unwrap();
        let mut s = State::new(&x).unwrap();
        let c = order(&x);
        let mut sc = Scratch::new(x.edges.len());
        let mut w = Work::default();
        while s.tick < 12 * HZ {
            s.step(&x, &c, CalendarMode::Indexed, &mut sc, &mut w)
                .unwrap();
        }
        let p = std::env::temp_dir().join(format!("k11-codec-{}.bin", std::process::id()));
        let (digest, n, bytes) = save_state(&s, &p).unwrap();
        assert_eq!(state_digest(&s).unwrap(), (digest.clone(), n));
        assert_eq!(sha(&s).unwrap(), digest);
        assert_eq!(bytes, n + 48);
        assert_eq!(s, load_state(&x, &s.input_sha, &p).unwrap());
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        f.seek(SeekFrom::Start(16)).unwrap();
        f.write_all(&[0; 32]).unwrap();
        f.sync_all().unwrap();
        assert!(load_state(&x, &s.input_sha, &p).is_err());
        fs::remove_file(p).unwrap();
    }
}

mod terminal;

/// Separate final-state decode and exhaustive obligation accounting.  No
/// advancement, no new model, and never an original V03 release verdict.
pub fn recover_terminal(p: PreflightPlan, cp: &Path) -> Result<Value> {
    let begin = Instant::now();
    let cap = address_cap()?;
    let plan = plan_receipt(&p)?;
    let identity = string(&plan["input_sha"])?;
    let s = load_state(&p.road, identity, cp)?;
    let l = terminal::ledger(&p, &s)?;
    let (h, n) = if p.road.name == HELDOUT_MODEL {
        heldout_codec::digest(&s)?
    } else {
        state_digest(&s)?
    };
    let snap = snapshot(&p, &s, identity, h, n)?;
    Ok(
        json!({"schema":"metroflow_akm3_k12_terminal_recovery_v0","status":"RECOVERED_FULL_DAY_RESEARCH_ONLY","model_identity":p.road.name,
      "snapshot":snap,"terminal_ledger":l,"plan":plan,"time_s":86400,"wall_s":begin.elapsed().as_secs_f64(),
      "address_space_limit_bytes":cap,"peak_rss_bytes":proc_bytes("VmHWM:"),"peak_as_bytes":proc_bytes("VmPeak:"),
      "original_v03":"BLOCKED_UNCHANGED","original_transport_ticks":0,"release_accepted":false,"python_runtime_dependency":"none"}),
    )
}

#[cfg(test)]
mod heldout_registry_tests {
    use super::*;
    #[test]
    fn frozen_generator_reproduces_valley_and_weekend_rejects_late_window() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts");
        let m = root.join("akm3_k11_original_preflight_20261130/manifests");
        let raw = fs::read(m.join("valley_weekday_s7.dt10.json")).unwrap();
        let s = source::read_registered_source(&raw).unwrap();
        let v: Value = serde_json::from_slice(&raw).unwrap();
        let generated = crate::akm3::timetable::transfer_robust_registry(&s, &v).unwrap();
        let k: Value = serde_json::from_slice(
            &fs::read(root.join("akm3_k06_timetable_20261129/C07_matrix.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            generated["groups"],
            k["arms"][1]["receipt"]["registry"]["groups"]
        );
        let raw = fs::read(m.join("coastal_weekend_s41.dt10.json")).unwrap();
        let s = source::read_registered_source(&raw).unwrap();
        let v: Value = serde_json::from_slice(&raw).unwrap();
        let g = crate::akm3::timetable::transfer_robust_registry(&s, &v).unwrap();
        assert_eq!(g["selected_before_split"], 0);
        assert_eq!(g["groups"].as_array().unwrap().len(), 0);
    }
}

mod heldout_codec;
