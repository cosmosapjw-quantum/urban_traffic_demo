//! Multimodal person transport of the QIM runtime (research identity `qim-mm-v3`; spec key
//! `mm=<input path>`, input `qim_multimodal_input_v1` from `metroflow-qim-mm-prepare`).
//!
//! Persons. The calendar legs the road model does not carry (scheduled-bus legs, interzonal noncar
//! legs, car legs without a road route) are integerized exactly as the unsupported census of
//! `integerize` (hierarchical systematic sampling in calendar order), one person per trip. Bus legs
//! travel by transit; noncar legs walk or cycle by the input's exogenous rule (crow-fly door
//! distance, not a mode choice); car legs without a road route and external legs stay
//! model-unsupported. Every person keeps its calendar leg (owner); return legs are created causally
//! when the outward trip completes (activity dwell, return profile), as for road and intrazonal
//! trips. With `mm` the legacy fixed-corridor bus groups are not used: the input's lines replace
//! them (the original 24 runs are the `original24` candidate).
//!
//! Walking and cycling: shortest paths on the input's legal graphs (a free network travel-time law:
//! no congestion, no interaction with motor traffic); door to door = access walk (origin activity's
//! walking law) + network time + egress walk (destination activity's walking law).
//!
//! Transit. At release a person plans the earliest-arrival itinerary on the published timetable
//! (connection scan over scheduled stop times; walking access and egress within the input's
//! access limit, transfers walking within its transfer limit; at least one ride). No actual or
//! future bus position, load or delay enters the plan. The person then follows the plan by line: at
//! a stop it queues for its line in order of arrival at the stop and boards the first bus of that
//! line that arrives with room. A late or full bus delays it and never reroutes it, unless no
//! remaining run of the line will reach the stop: when it reaches such a stop, or when the last
//! run of the line leaves a stop where it still waits (denied or arrived too late), it replans from
//! the stop on the timetable at that time, or is stranded when no itinerary remains. A walk to a
//! stop that ends inside the current step enqueues the person at its exact arrival time at once
//! (v2; v1 waited for the next event pass). A replan at a stop does not board runs that have already
//! left that stop (seen by the person there; v3), and the timetable search ends itineraries at any
//! stop reached by a ride or by a walk after a ride, whatever the stop's earliest label (v3). Buses are QIM road vehicles (class scheduled_bus): a run is a
//! chain of stop-to-stop road legs. At a stop the bus leaves the road (a bay); passengers alight;
//! queued passengers who reached the stop no later than the bus board in queue order up to the
//! capacity (the others are denied and keep their place); the bus dwells (base + per boarding + per
//! alighting person; zero when nobody boards or alights) and re-enters through the source of its
//! next leg. Stop events are handled at the step after the bus left the road (the engine's event
//! processing); eligibility, waits and dwell use the exact exit time.
use super::*;
use serde::Deserialize;
use std::collections::{HashSet, VecDeque};

#[path = "v1_qim_live_transfer.rs"]
mod live;

pub(crate) const MM_ID: &str = "qim-mm-v3";
const ST_PENDING: u8 = 0;
const ST_MOVING: u8 = 1;
const ST_WAITING: u8 = 2;
const ST_ONBOARD: u8 = 3;
const ST_DONE: u8 = 4;
const ST_UNREACHABLE: u8 = 5;
const ST_STRANDED: u8 = 6;
pub(crate) const MODE_WALK: u8 = 0;
pub(crate) const MODE_BIKE: u8 = 1;
pub(crate) const MODE_TRANSIT: u8 = 2;
pub(crate) const MODE_UNSUPPORTED: u8 = 3;
const MODE_NAMES: [&str; 4] = ["walk", "bike", "transit", "model_unsupported"];
const R_NONE: u8 = 0;
const R_NO_DOOR: u8 = 1;
const R_NO_PATH: u8 = 2;
const R_NO_STOP: u8 = 3;
const R_NO_LINE: u8 = 4;
const R_NO_SERVICE: u8 = 5;
/// Reasons of stranded persons (status ST_STRANDED): no itinerary left after the last run of the
/// line left the stop; the replan bound was reached (a defect indicator, expected 0).
const R_NO_ITINERARY_LEFT: u8 = 6;
const R_REPLAN_LIMIT: u8 = 7;
const REASONS: [&str; 8] = ["none", "no_door", "no_legal_path", "no_stop_within_access", "no_line_connection", "no_service_after_release",
    "no_itinerary_left", "replan_limit"];
/// Accessibility: cumulative-opportunity budgets (s) and the impedance scale tau (s) of exp(-c/tau).
const ACCESS_BUDGETS: [f64; 2] = [1800., 2700.];
const ACCESS_TAU: f64 = 1200.;

/// One cluster per outward car trip and one per other requested person. Online
/// weighted central moments avoid subtracting nearly equal raw second moments.
#[derive(Default)]
struct CarTripScoreClusters {
    groups: u64,
    shared_car_trips: u64,
    weight: f64,
    mean: f64,
    m2: f64,
}

impl CarTripScoreClusters {
    fn add(&mut self, persons: u32, shared_car: bool, score: f64) {
        if persons == 0 {
            return;
        }
        let n = f64::from(persons);
        let weight = if shared_car { n * n } else { n };
        self.groups += if shared_car { 1 } else { u64::from(persons) };
        self.shared_car_trips += u64::from(shared_car && persons > 1);
        let total = self.weight + weight;
        let delta = score - self.mean;
        self.m2 += delta * delta * (self.weight * weight / total);
        self.mean += delta * (weight / total);
        self.weight = total;
    }

    fn cr0_se(&self, person_mean: f64, requests: f64) -> f64 {
        let shift = self.mean - person_mean;
        (self.m2 + self.weight * shift * shift).sqrt() / requests
    }
}

#[derive(Deserialize)]
struct LineIn {
    id: String,
    stops: Vec<u32>,
    legs: Vec<Vec<usize>>,
    sched_s: Vec<f64>,
    departures: Vec<f64>,
    capacity: f64,
    dwell_base_s: f64,
    board_s: f64,
    alight_s: f64,
    /// Detour legs (bus_detour inputs): (leg index, road cells between the same stops).
    #[serde(default)]
    detours: Vec<(usize, Vec<usize>)>,
}
#[derive(Deserialize)]
struct ServiceIn {
    id: String,
    lines: Vec<LineIn>,
}
#[derive(Deserialize)]
struct RulesIn {
    walk_max_crow_m: f64,
    access_walk_max_s: f64,
    transfer_walk_max_s: f64,
}
#[derive(Deserialize)]
struct MmIn {
    manifest_static_identity: String,
    rules: RulesIn,
    nodes: Vec<String>,
    xy: Vec<[f64; 2]>,
    walk: Vec<(u32, u32, f64, f64)>,
    bike: Vec<(u32, u32, f64, f64)>,
    doors: Vec<(String, u32)>,
    service: ServiceIn,
    /// Announced closures (cell, start, end) of bus_detour inputs.
    #[serde(default)]
    closures: Vec<(usize, f64, f64)>,
}

pub(crate) struct MmLine {
    pub id: String,
    /// Stop index (into `MmNet::stop_nodes`) per position.
    stops: Vec<u32>,
    /// Route tag of the road leg from position k to k + 1.
    tags: Vec<u32>,
    leg_m: Vec<f64>,
    /// Scheduled arrival offset at each position and departure offset from it.
    sched: Vec<f64>,
    dep: Vec<f64>,
    capacity: u32,
    dwell: f64,
    board: f64,
    alight: f64,
    runs: Vec<u32>,
    /// Per leg: detour route tag, and the departure intervals in which the original route is
    /// closed (from the announced closures); empty without bus_detour.
    detour: Vec<Option<u32>>,
    closed: Vec<Vec<(f64, f64)>>,
}
#[derive(Clone, Copy, Debug)]
struct Conn {
    dep: f64,
    arr: f64,
    from: u32,
    to: u32,
    run: u32,
    pos: u16,
}
/// A timetable itinerary: rides (line, board position, alight position, walk before boarding),
/// the final walk to the destination door node and the scheduled arrival there.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    rides: Vec<(u32, u16, u16, f32)>,
    walk_last: f32,
    arrival: f64,
}

/// Static multimodal network (from the input and the manifest).
pub(crate) struct MmNet {
    pub identity: String,
    pub service: String,
    xy: Vec<[f64; 2]>,
    door_node: Vec<u32>,
    door_block: Vec<String>,
    block_door: HashMap<String, u32>,
    walk_door: Vec<Vec<f32>>,
    bike_from: Vec<Vec<f32>>,
    bike_to: Vec<Vec<f32>>,
    pub lines: Vec<MmLine>,
    run_line: Vec<u32>,
    run_dep: Vec<f64>,
    stop_nodes: Vec<u32>,
    stop_walk: Vec<Vec<(u32, f32)>>,
    door_stops: Vec<Vec<(u32, f32)>>,
    conns: Vec<Conn>,
    walk_max_crow: f64,
    access_max: f64,
    transfer_max: f64,
    // connection-scan scratch (stamped). `best`/`bpar`: earliest arrival at a stop by any means
    // (0 source, 1 ride, 2 walk from the ride arrival at a stop); `rbest`/`rpar`: earliest arrival
    // by a ride (alighting), the label every walk and every extraction step refers to.
    best: Vec<f64>,
    bpar: Vec<(u8, u32)>,
    bstamp: Vec<u32>,
    rbest: Vec<f64>,
    rpar: Vec<u32>,
    rstamp: Vec<u32>,
    /// earliest arrival at a stop after at least one ride (ride, or ride and transfer walk)
    abest: Vec<f64>,
    astamp: Vec<u32>,
    egress_w: Vec<f32>,
    estamp: Vec<u32>,
    trip_in: Vec<u32>,
    tstamp: Vec<u32>,
    stamp: u32,
    /// Road node id -> mm node index; road cells leaving / entering each mm node.
    node_out: Vec<Vec<u32>>,
    node_in: Vec<Vec<u32>>,
}

fn dijkstra(adj: &[Vec<(u32, f64)>], src: u32) -> Vec<f32> {
    let mut dist = vec![f64::INFINITY; adj.len()];
    let mut heap = BinaryHeap::new();
    dist[src as usize] = 0.;
    heap.push(Reverse((0u64, src)));
    while let Some(Reverse((k, u))) = heap.pop() {
        let d = f64::from_bits(k);
        if d > dist[u as usize] {
            continue;
        }
        for &(v, w) in &adj[u as usize] {
            let nd = d + w;
            if nd < dist[v as usize] {
                dist[v as usize] = nd;
                heap.push(Reverse((nd.to_bits(), v)));
            }
        }
    }
    dist.into_iter().map(|x| x as f32).collect()
}

impl MmNet {
    /// Build from the verified input. Bus legs become road extension routes (class `bus_class`),
    /// appended to `ext` with tags from the road's registry count.
    pub(crate) fn build(
        input: &serde_json::Value,
        road: &V1Road,
        ext: &mut Vec<(Vec<usize>, usize)>,
        bus_class: usize,
        link_ids: &[String],
        arcs: &[(String, String, String)],
        turns: &HashSet<(usize, usize)>,
    ) -> CoreResult<Self> {
        let inp: MmIn = serde_json::from_value(input.clone()).map_err(|e| bad(format!("multimodal input: {e}")))?;
        let identity = input["identity"].as_str().unwrap_or("").to_string();
        let nn = inp.nodes.len();
        if inp.xy.len() != nn || nn == 0 || inp.manifest_static_identity.is_empty() {
            return Err(bad("multimodal input: node table or manifest binding"));
        }
        let ok = |x: u32| (x as usize) < nn;
        let (mut walk_adj, mut bike_adj, mut bike_rev) = (vec![Vec::new(); nn], vec![Vec::new(); nn], vec![Vec::new(); nn]);
        for &(a, b, _, t) in &inp.walk {
            if !ok(a) || !ok(b) || !(t.is_finite() && t >= 0.) {
                return Err(bad("multimodal input: walk edge"));
            }
            walk_adj[a as usize].push((b, t));
            walk_adj[b as usize].push((a, t));
        }
        for &(a, b, _, t) in &inp.bike {
            if !ok(a) || !ok(b) || !(t.is_finite() && t >= 0.) {
                return Err(bad("multimodal input: bike edge"));
            }
            bike_adj[a as usize].push((b, t));
            bike_rev[b as usize].push((a, t));
        }
        let (mut door_node, mut door_block, mut block_door) = (Vec::new(), Vec::new(), HashMap::new());
        for (b, n) in &inp.doors {
            if !ok(*n) || block_door.insert(b.clone(), door_node.len() as u32).is_some() {
                return Err(bad("multimodal input: door"));
            }
            door_node.push(*n);
            door_block.push(b.clone());
        }
        let walk_door: Vec<Vec<f32>> = door_node.iter().map(|&n| dijkstra(&walk_adj, n)).collect();
        let bike_from: Vec<Vec<f32>> = door_node.iter().map(|&n| dijkstra(&bike_adj, n)).collect();
        let bike_to: Vec<Vec<f32>> = door_node.iter().map(|&n| dijkstra(&bike_rev, n)).collect();
        let (access_max, transfer_max) = (inp.rules.access_walk_max_s, inp.rules.transfer_walk_max_s);
        let stop_nodes: Vec<u32> = inp.service.lines.iter().flat_map(|l| l.stops.iter().copied()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        if stop_nodes.iter().any(|&s| !ok(s)) {
            return Err(bad("multimodal input: stop node"));
        }
        let stop_ix: HashMap<u32, u32> = stop_nodes.iter().enumerate().map(|(i, &n)| (n, i as u32)).collect();
        let ns = stop_nodes.len();
        let stop_field: Vec<Vec<f32>> = stop_nodes.iter().map(|&n| dijkstra(&walk_adj, n)).collect();
        let stop_walk: Vec<Vec<(u32, f32)>> = (0..ns)
            .map(|i| (0..ns).filter_map(|j| { let w = stop_field[i][stop_nodes[j] as usize]; (w.is_finite() && w as f64 <= transfer_max).then_some((j as u32, w)) }).collect())
            .collect();
        let door_stops: Vec<Vec<(u32, f32)>> = (0..door_node.len())
            .map(|d| (0..ns).filter_map(|j| { let w = walk_door[d][stop_nodes[j] as usize]; (w.is_finite() && w as f64 <= access_max).then_some((j as u32, w)) }).collect())
            .collect();
        // Road cells by mm node; legs checked against their stops.
        let node_ix: HashMap<&str, u32> = inp.nodes.iter().enumerate().map(|(i, s)| (s.as_str(), i as u32)).collect();
        let link_ix: HashMap<&str, usize> = link_ids.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let cells = road.qim_cell_count();
        let (mut tail, mut head) = (vec![u32::MAX; cells], vec![u32::MAX; cells]);
        let (mut node_out, mut node_in) = (vec![Vec::new(); nn], vec![Vec::new(); nn]);
        for (l, a, b) in arcs {
            if let Some(&c) = link_ix.get(l.as_str()) {
                if c < cells {
                    if let Some(&i) = node_ix.get(a.as_str()) {
                        tail[c] = i;
                        node_out[i as usize].push(c as u32);
                    }
                    if let Some(&j) = node_ix.get(b.as_str()) {
                        head[c] = j;
                        node_in[j as usize].push(c as u32);
                    }
                }
            }
        }
        let base = road.qim_route_count() as u32;
        let mut ext_index: HashMap<Vec<usize>, u32> = HashMap::new();
        let (mut lines, mut run_line, mut run_dep) = (Vec::new(), Vec::new(), Vec::new());
        for l in &inp.service.lines {
            let n = l.stops.len();
            let finite = |x: f64| x.is_finite() && x >= 0.;
            if n < 2 || l.legs.len() != n - 1 || l.sched_s.len() != n || !(l.capacity >= 1.) || !finite(l.dwell_base_s) || !finite(l.board_s) || !finite(l.alight_s)
                || l.departures.iter().any(|&t| !finite(t)) || l.departures.windows(2).any(|w| w[0] > w[1]) || l.sched_s.windows(2).any(|w| w[0] > w[1])
            {
                return Err(bad(format!("multimodal input: line {}", l.id)));
            }
            let mut tags = Vec::with_capacity(n - 1);
            let mut leg_m = Vec::with_capacity(n - 1);
            for (k, leg) in l.legs.iter().enumerate() {
                if leg.is_empty() || leg.iter().any(|&c| c >= cells) || tail[leg[0]] != l.stops[k] || head[*leg.last().unwrap()] != l.stops[k + 1] {
                    return Err(bad(format!("multimodal input: leg {k} of line {} does not join its stops", l.id)));
                }
                let tag = match ext_index.get(leg) {
                    Some(&t) => t,
                    None => {
                        ext.push((leg.clone(), bus_class));
                        let t = base + ext.len() as u32 - 1;
                        ext_index.insert(leg.clone(), t);
                        t
                    }
                };
                tags.push(tag);
                leg_m.push(leg.iter().map(|&c| road.qim_cell_length(c)).sum());
                if leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) {
                    return Err(bad(format!("multimodal input: leg {k} of line {} uses a turn the manifest does not allow", l.id)));
                }
                if k > 0 && !turns.contains(&(*l.legs[k - 1].last().unwrap(), leg[0])) {
                    return Err(bad(format!("multimodal input: line {} turns illegally at stop {k}", l.id)));
                }
            }
            let dep: Vec<f64> = (0..n).map(|k| l.sched_s[k] + if k > 0 && k + 1 < n { l.dwell_base_s } else { 0. }).collect();
            if (0..n - 1).any(|k| l.sched_s[k + 1] < dep[k] - 1e-9) {
                return Err(bad(format!("multimodal input: line {} arrives at a stop before it leaves the previous one", l.id)));
            }
            // The bus leaves the road at stops. Each detour must still join the adjacent
            // scheduled legs through turns allowed by the manifest.
            let mut detour = vec![None; n - 1];
            let mut closed = vec![Vec::new(); n - 1];
            for (k, leg) in &l.detours {
                let k = *k;
                if k + 1 >= n || leg.is_empty() || leg.iter().any(|&c| c >= cells) || tail[leg[0]] != l.stops[k] || head[*leg.last().unwrap()] != l.stops[k + 1]
                    || leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) || detour[k].is_some()
                    || (k > 0 && !turns.contains(&(*l.legs[k - 1].last().unwrap(), leg[0])))
                    || (k + 2 < n && !turns.contains(&(*leg.last().unwrap(), l.legs[k + 1][0])))
                {
                    return Err(bad(format!("multimodal input: detour of leg {k} of line {}", l.id)));
                }
                let tag = match ext_index.get(leg) {
                    Some(&t) => t,
                    None => {
                        ext.push((leg.clone(), bus_class));
                        let t = base + ext.len() as u32 - 1;
                        ext_index.insert(leg.clone(), t);
                        t
                    }
                };
                detour[k] = Some(tag);
                let span = l.sched_s[k + 1] - dep[k];
                for &(c, a, b) in &inp.closures {
                    if l.legs[k].contains(&c) {
                        closed[k].push((a - span, b));
                    }
                }
            }
            let li = lines.len() as u32;
            let mut runs = Vec::new();
            for &t in &l.departures {
                runs.push(run_line.len() as u32);
                run_line.push(li);
                run_dep.push(t);
            }
            lines.push(MmLine {
                id: l.id.clone(),
                stops: l.stops.iter().map(|s| stop_ix[s]).collect(),
                tags,
                leg_m,
                sched: l.sched_s.clone(),
                dep,
                capacity: l.capacity.floor() as u32,
                dwell: l.dwell_base_s,
                board: l.board_s,
                alight: l.alight_s,
                runs,
                detour,
                closed,
            });
        }
        let mut conns = Vec::new();
        for l in &lines {
            for &r in &l.runs {
                let t0 = run_dep[r as usize];
                for k in 0..l.stops.len() - 1 {
                    conns.push(Conn { dep: t0 + l.dep[k], arr: t0 + l.sched[k + 1], from: l.stops[k], to: l.stops[k + 1], run: r, pos: k as u16 });
                }
            }
        }
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)).then(a.pos.cmp(&b.pos)));
        let nr = run_line.len();
        Ok(Self {
            identity,
            service: inp.service.id.clone(),
            xy: inp.xy,
            door_node,
            door_block,
            block_door,
            walk_door,
            bike_from,
            bike_to,
            lines,
            run_line,
            run_dep,
            stop_nodes,
            stop_walk,
            door_stops,
            conns,
            walk_max_crow: inp.rules.walk_max_crow_m,
            access_max,
            transfer_max,
            best: vec![0.; ns],
            bpar: vec![(0, 0); ns],
            bstamp: vec![0; ns],
            rbest: vec![0.; ns],
            rpar: vec![0; ns],
            rstamp: vec![0; ns],
            abest: vec![0.; ns],
            astamp: vec![0; ns],
            egress_w: vec![0.; ns],
            estamp: vec![0; ns],
            trip_in: vec![0; nr],
            tstamp: vec![0; nr],
            stamp: 0,
            node_out,
            node_in,
        })
    }

    fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.bstamp.iter_mut().for_each(|x| *x = 0);
            self.rstamp.iter_mut().for_each(|x| *x = 0);
            self.astamp.iter_mut().for_each(|x| *x = 0);
            self.estamp.iter_mut().for_each(|x| *x = 0);
            self.tstamp.iter_mut().for_each(|x| *x = 0);
            self.stamp = 1;
        }
        self.stamp
    }

    /// Connection scan from `sources` (stop, time at the stop) at or after t0; with `dest` the scan
    /// stops once no connection can improve the arrival at that door. `blocked` = (stop, passed):
    /// runs with passed(run, position) cannot be boarded at that stop (a replan at a stop does not
    /// board a bus that already left it). Returns (stamp, target arrival at the door, target stop,
    /// the stop the final transfer walk came from or u32::MAX after a ride, that walk's time).
    fn scan(
        &mut self,
        sources: &[(u32, f64)],
        dest: Option<u32>,
        t0: f64,
        horizon: f64,
        blocked: Option<(u32, &dyn Fn(u32, u16) -> bool)>,
    ) -> (u32, f64, u32, u32, f32) {
        let st = self.next_stamp();
        if let Some(d) = dest {
            for &(s, w) in &self.door_stops[d as usize] {
                self.estamp[s as usize] = st;
                self.egress_w[s as usize] = w;
            }
        }
        for &(s, a) in sources {
            let s = s as usize;
            if self.bstamp[s] != st || a < self.best[s] {
                self.bstamp[s] = st;
                self.best[s] = a;
                self.bpar[s] = (0, 0);
            }
        }
        let (mut target, mut tstop, mut tfrom, mut twalk) = (f64::INFINITY, u32::MAX, u32::MAX, 0f32);
        let start = self.conns.partition_point(|c| c.dep < t0 - 1e-9);
        for ci in start..self.conns.len() {
            let c = self.conns[ci];
            if c.dep >= target || c.dep > t0 + horizon {
                break;
            }
            let r = c.run as usize;
            if self.tstamp[r] != st {
                let f = c.from as usize;
                let gone = blocked.map_or(false, |(bs, passed)| bs == c.from && passed(c.run, c.pos));
                if self.bstamp[f] == st && self.best[f] <= c.dep + 1e-9 && !gone {
                    self.tstamp[r] = st;
                    self.trip_in[r] = ci as u32;
                } else {
                    continue;
                }
            }
            let to = c.to as usize;
            if self.rstamp[to] != st || c.arr < self.rbest[to] - 1e-9 {
                self.rstamp[to] = st;
                self.rbest[to] = c.arr;
                self.rpar[to] = ci as u32;
                if self.astamp[to] != st || c.arr < self.abest[to] {
                    self.astamp[to] = st;
                    self.abest[to] = c.arr;
                }
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {
                    self.bstamp[to] = st;
                    self.best[to] = c.arr;
                    self.bpar[to] = (1, ci as u32);
                }
                // v3: a ride may end the itinerary at any egress stop, also one first reached on
                // foot from the origin (its earliest label is then the access walk).
                if self.estamp[to] == st && c.arr + (self.egress_w[to] as f64) < target {
                    target = c.arr + self.egress_w[to] as f64;
                    (tstop, tfrom, twalk) = (c.to, u32::MAX, 0.);
                }
                for k in 0..self.stop_walk[to].len() {
                    let (s2, w) = self.stop_walk[to][k];
                    let s2u = s2 as usize;
                    if s2u == to {
                        continue;
                    }
                    let a = c.arr + w as f64;
                    if self.astamp[s2u] != st || a < self.abest[s2u] {
                        self.astamp[s2u] = st;
                        self.abest[s2u] = a;
                    }
                    if self.bstamp[s2u] != st || a < self.best[s2u] - 1e-9 {
                        self.bstamp[s2u] = st;
                        self.best[s2u] = a;
                        self.bpar[s2u] = (2, c.to);
                    }
                    if self.estamp[s2u] == st && a + (self.egress_w[s2u] as f64) < target {
                        target = a + self.egress_w[s2u] as f64;
                        (tstop, tfrom, twalk) = (s2, c.to, w);
                    }
                }
            }
        }
        (st, target, tstop, tfrom, twalk)
    }

    /// Earliest-arrival timetable itinerary (at least one ride) from `sources` to door `d`; see
    /// `scan` for `blocked`.
    fn plan(&mut self, sources: &[(u32, f64)], d: u32, t0: f64, blocked: Option<(u32, &dyn Fn(u32, u16) -> bool)>) -> Option<Plan> {
        let (st, target, tstop, tfrom, twalk) = self.scan(sources, Some(d), t0, f64::INFINITY, blocked);
        if tstop == u32::MAX {
            return None;
        }
        let walk_last = self.egress_w[tstop as usize] + twalk;
        let mut s = if tfrom == u32::MAX { tstop as usize } else { tfrom as usize };
        let mut rides = Vec::new();
        for _ in 0..32 {
            // the ride that reached s (its ride label, never a walk label)
            if self.rstamp[s] != st {
                return None;
            }
            let c = self.conns[self.rpar[s] as usize];
            let cb = self.conns[self.trip_in[c.run as usize] as usize];
            let b = cb.from as usize;
            let (wb, next) = match self.bpar[b] {
                (0, _) => ((self.best[b] - t0) as f32, None),
                (1, _) => (0f32, Some(b)),
                (2, from) => ((self.best[b] - self.rbest[from as usize]) as f32, Some(from as usize)),
                _ => return None,
            };
            rides.push((self.run_line[c.run as usize], cb.pos, c.pos + 1, wb));
            match next {
                None => {
                    rides.reverse();
                    return Some(Plan { rides, walk_last, arrival: target });
                }
                Some(x) => s = x,
            }
        }
        None
    }

    /// Earliest arrival at every door by transit (at least one ride) leaving door `o` at t0.
    fn transit_all(&mut self, o: u32, t0: f64, horizon: f64) -> Vec<f64> {
        let src: Vec<(u32, f64)> = self.door_stops[o as usize].iter().map(|&(s, w)| (s, t0 + w as f64)).collect();
        let (st, _, _, _, _) = self.scan(&src, None, t0, horizon, None);
        (0..self.door_node.len())
            .map(|d| {
                self.door_stops[d]
                    .iter()
                    .filter(|&&(s, _)| self.astamp[s as usize] == st)
                    .map(|&(s, w)| self.abest[s as usize] + w as f64)
                    .fold(f64::INFINITY, f64::min)
            })
            .collect()
    }

    fn crow(&self, a: u32, b: u32) -> f64 {
        let (p, q) = (self.xy[self.door_node[a as usize] as usize], self.xy[self.door_node[b as usize] as usize]);
        let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
        (dx * dx + dy * dy).sqrt()
    }
    fn walk_time(&self, a: u32, b: u32) -> f64 {
        self.walk_door[a as usize][self.door_node[b as usize] as usize] as f64
    }
    fn bike_time(&self, a: u32, b: u32) -> f64 {
        self.bike_from[a as usize][self.door_node[b as usize] as usize] as f64
    }
}

/// One person trip of a multimodal leg (one person).
#[derive(Clone, Debug)]
pub(crate) struct PTrip {
    pub(crate) leg: u32,
    pub(crate) mode: u8,
    status: u8,
    reason: u8,
    k: u8,
    origin: u32,
    dest: u32,
    pub(crate) release: f64,
    access: f64,
    egress: f64,
    pub(crate) complete: f64,
    stop_t: f64,
    wait: f64,
    sched_arr: f64,
    denied: u16,
    replans: u16,
    run: u32,
    walk_last: f32,
    plan: Vec<(u32, u16, u16, f32)>,
}
/// Dynamic state of one bus run.
#[derive(Clone, Debug, Default)]
pub(crate) struct RunState {
    /// Next stop position to be served (0 before the run starts).
    next: u16,
    done: bool,
    pub(crate) onboard: Vec<(u32, u16)>,
    boarded: u32,
    max_load: u32,
    pass_m: f64,
    start: f64,
    end: f64,
    /// Opening time for an active live boarding visit.
    open_at: f64,
    /// Actual minus scheduled arrival at the last stop served.
    late: f64,
}
/// Counter names of `MmState::counters`.
const MM_COUNTERS: [&str; 9] = [
    "boardings",
    "alightings",
    "denied_boardings",
    "replans",
    "stranded_on_replan",
    "bus_stop_events",
    "bus_legs_offered",
    "return_trips_created",
    "runs_started",
];
#[derive(Clone, Copy, Debug)]
pub(super) struct TripCauseObs {
    pub(super) outward_slot: u32,
    pub(super) return_slot: u32,
    pub(super) parent_trip_id: i64,
    pub(super) first_denied_t: f64,
    pub(super) first_denied_line: u32,
    pub(super) first_denied_pos: u16,
    pub(super) first_denied_stop: u32,
    pub(super) first_denied_run: u32,
    pub(super) last_run_t: f64,
    pub(super) last_run_line: u32,
    pub(super) last_run_pos: u16,
    pub(super) last_run_stop: u32,
    pub(super) last_run_id: u32,
    pub(super) missed_mode: u8,
    pub(super) replan_fail_t: f64,
    pub(super) replan_fail_line: u32,
    pub(super) replan_fail_pos: u16,
    pub(super) replan_fail_stop: u32,
    pub(super) replan_fail_ride_idx: u8,
}

impl TripCauseObs {
    fn new(outward_slot: u32, return_slot: u32, parent_trip_id: i64) -> Self {
        Self {
            outward_slot,
            return_slot,
            parent_trip_id,
            first_denied_t: NAN,
            first_denied_line: u32::MAX,
            first_denied_pos: 0,
            first_denied_stop: u32::MAX,
            first_denied_run: u32::MAX,
            last_run_t: NAN,
            last_run_line: u32::MAX,
            last_run_pos: 0,
            last_run_stop: u32::MAX,
            last_run_id: u32::MAX,
            missed_mode: 0,
            replan_fail_t: NAN,
            replan_fail_line: u32::MAX,
            replan_fail_pos: 0,
            replan_fail_stop: u32::MAX,
            replan_fail_ride_idx: 0,
        }
    }
}

pub(crate) struct MmState {
    pub net: MmNet,
    /// Per calendar leg: (mode, origin door, destination door, origin law, destination law);
    /// mode u8::MAX when the leg is not multimodal. Doors u32::MAX when the block has none.
    pub(crate) leg_mm: Vec<(u8, u32, u32, u32, u32)>,
    laws: Vec<SharedLaw>,
    law_mean: Vec<f64>,
    leg_persons: HashMap<u32, u32>,
    /// Requested persons by mode (outward and implied returns), computed at attach.
    pub(crate) requested: [u64; 4],
    pub(crate) trips: Vec<PTrip>,
    pub(crate) runs: Vec<RunState>,
    queues: BTreeMap<(u32, u16), VecDeque<u32>>,
    leg_done: BTreeMap<u32, u32>,
    pub(crate) counters: [u64; 9],
    live_stats: live::Stats,
    /// Accessibility: residential doors (door, residents, mean access walk), opportunity doors
    /// (door, jobs, mean egress walk); calendar mode shares (car, bus, noncar).
    homes: Vec<(u32, f64, f64)>,
    jobs: Vec<(u32, f64, f64)>,
    shares: [f64; 3],
    pub access_times: Vec<f64>,
    pub access_next: usize,
    pub access_rows: Vec<serde_json::Value>,
    /// Calendar leg -> (origin block door, destination block door) for road and intrazonal legs
    /// (realized costs of every mode); u32::MAX when unknown.
    leg_doors: Vec<(u32, u32)>,
    leg_purpose: Vec<u8>,
    purposes: Vec<String>,
    /// Read-only per-trip cause trace (never encoded in wire state).
    pub(super) cause_obs: Option<Vec<TripCauseObs>>,
}

fn law_mean(l: &[(f64, f64)]) -> f64 {
    let m: f64 = l.iter().map(|x| x.1).sum();
    if m > 0. { l.iter().map(|x| x.0 * x.1).sum::<f64>() / m } else { 0. }
}

/// What a person does next (applied after the state borrow ends).
enum Next {
    Event(f64, Ev),
    Enqueue(f64),
}

impl<'a> QimEngine<'a> {
    /// Attach the multimodal layer before route choice: bus legs join the road's route extension,
    /// and the multimodal persons of the unsupported census become person trips.
    pub(crate) fn mm_attach(&mut self, input: &serde_json::Value, manifest: &serde_json::Value) -> CoreResult<()> {
        if self.cfg.replica != 1 {
            return Err(bad("multimodal transport is defined for replica 1"));
        }
        if self.route.is_some() || self.mm.is_some() {
            return Err(bad("attach the multimodal layer once, before route choice"));
        }
        if !(self.road_state.source_event && self.road_state.admission == QimAdmission::WholeFootprint) {
            return Err(bad("the multimodal layer needs event-time sources and whole-footprint admission (qim-road-v4)"));
        }
        let (uns_out, uns) = self.mm_seed.take().ok_or_else(|| bad("multimodal census missing (spec mm= not set)"))?;
        let st = &manifest["static"];
        if input["manifest_static_identity"] != st["identity"] {
            return Err(bad("multimodal input built for another manifest"));
        }
        let je = |e: serde_json::Error| bad(e.to_string());
        let get = |k: &str| st.get(k).cloned().ok_or_else(|| bad(format!("manifest static.{k} missing")));
        let link_ids: Vec<String> = serde_json::from_value(get("link_ids")?).map_err(je)?;
        let arcs: Vec<(String, String, String)> = serde_json::from_value(get("route_arcs")?).map_err(je)?;
        let names: Vec<String> = serde_json::from_value(get("class_names")?).map_err(je)?;
        let bus_class = names.iter().position(|x| x == "scheduled_bus").ok_or_else(|| bad("bus class missing"))?;
        let turn_ids: Vec<(String, String)> = serde_json::from_value(get("allowed_turns")?).map_err(je)?;
        let lix: HashMap<&str, usize> = link_ids.iter().enumerate().map(|(i, x)| (x.as_str(), i)).collect();
        let turns: HashSet<(usize, usize)> = turn_ids.iter().filter_map(|(a, b)| Some((*lix.get(a.as_str())?, *lix.get(b.as_str())?))).collect();
        let mut ext = (*self.road_state.extra_routes).clone();
        let net = MmNet::build(input, self.road, &mut ext, bus_class, &link_ids, &arcs, &turns)?;
        self.road_state.extra_routes = Arc::new(ext);
        // Activities: label -> (door, walking law).
        let acts: Vec<serde_json::Value> = serde_json::from_value(get("activities")?).map_err(je)?;
        let (mut laws, mut law_of): (Vec<SharedLaw>, HashMap<String, (u32, u32)>) = (Vec::new(), HashMap::new());
        for a in &acts {
            let (label, block) = (a[0].as_str().ok_or_else(|| bad("activity label"))?, a[1].as_str().ok_or_else(|| bad("activity block"))?);
            let law: Vec<(f64, f64)> = serde_json::from_value(a[5].clone()).map_err(je)?;
            laws.push(Arc::new(law));
            law_of.insert(label.to_string(), (net.block_door.get(block).copied().unwrap_or(u32::MAX), laws.len() as u32 - 1));
        }
        let law_mean_v: Vec<f64> = laws.iter().map(|l| law_mean(l)).collect();
        // Calendar metadata (same compilation and order as the registry's legs).
        let (cal, _) = crate::v1_calendar::compile_manifest(manifest, 6 * 1024usize.pow(3), true)?;
        let (rows, labels) = (cal.owned_legs(), cal.owned_labels());
        if rows.len() != self.legs.len() || rows.iter().zip(&self.legs).any(|(r, l)| r.parent.map(|p| p as usize) != l.2) {
            return Err(bad("calendar legs differ from the registry"));
        }
        let n = rows.len();
        let (mut leg_doors, mut leg_purpose, mut purposes) = (vec![(u32::MAX, u32::MAX); n], vec![u8::MAX; n], Vec::<String>::new());
        for (i, r) in rows.iter().enumerate() {
            let m = r.metadata;
            let door = |x: u32| law_of.get(&labels[x as usize]).map_or(u32::MAX, |v| v.0);
            leg_doors[i] = (door(m[0]), door(m[1]));
            let p = &labels[m[2] as usize];
            let k = match purposes.iter().position(|x| x == p) {
                Some(k) => k,
                None => {
                    purposes.push(p.clone());
                    purposes.len() - 1
                }
            };
            leg_purpose[i] = k.min(254) as u8;
        }
        let classify = |i: usize| -> (u8, u32, u32, u32, u32) {
            let m = rows[i].metadata;
            let (mode, endpoint) = (labels[m[3] as usize].as_str(), labels[m[7] as usize].as_str());
            let (od, ol) = law_of.get(&labels[m[0] as usize]).copied().unwrap_or((u32::MAX, u32::MAX));
            let (dd, dl) = law_of.get(&labels[m[1] as usize]).copied().unwrap_or((u32::MAX, u32::MAX));
            let md = if endpoint == "\"external\"" {
                MODE_UNSUPPORTED
            } else {
                match mode {
                    "\"bus\"" if input["service"]["id"] != "arterial-feeder" ||
                        [od, dd].iter().all(|&door| net.door_stops.get(door as usize).is_some_and(|s| !s.is_empty())) => MODE_TRANSIT,
                    "\"noncar\"" | "\"bus\"" if od == u32::MAX || dd == u32::MAX || net.crow(od, dd) <= net.walk_max_crow => MODE_WALK,
                    "\"noncar\"" | "\"bus\"" => MODE_BIKE,
                    _ => MODE_UNSUPPORTED,
                }
            };
            (md, od, dd, ol, dl)
        };
        let mut leg_mm = vec![(u8::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX); n];
        for &l in &uns_out {
            leg_mm[l] = classify(l);
            for &c in &self.children[l] {
                leg_mm[c as usize] = classify(c as usize);
            }
        }
        // Accessibility support: residents by home door, jobs by job door.
        let cal_v = &manifest["calendar"];
        let homes_in: Vec<(u32, f64, u32)> = serde_json::from_value(cal_v["homes"].clone()).map_err(je)?;
        #[allow(clippy::type_complexity)]
        let targets: Vec<(u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>)> = serde_json::from_value(cal_v["targets"].clone()).map_err(je)?;
        let clabels: Vec<String> = serde_json::from_value(cal_v["labels"].clone()).map_err(je)?;
        let door_of = |x: u32| law_of.get(&clabels[x as usize]).map_or((u32::MAX, 0.), |v| (v.0, law_mean_v[v.1 as usize]));
        let homes: Vec<(u32, f64, f64)> = homes_in.iter().map(|h| { let (d, a) = door_of(h.0); (d, h.1, a) }).filter(|h| h.0 != u32::MAX).collect();
        let jobs: Vec<(u32, f64, f64)> = targets
            .iter()
            .find(|t| clabels[t.0 as usize] == "\"work\"")
            .map(|t| t.6.iter().map(|&(d, m)| { let (x, e) = door_of(d); (x, m, e) }).filter(|x| x.0 != u32::MAX).collect())
            .unwrap_or_default();
        let cmodes: Vec<(u32, u32, f64, f64, bool)> = serde_json::from_value(cal_v["modes"].clone()).map_err(je)?;
        let share = |name: &str| cmodes.iter().filter(|m| clabels[m.0 as usize] == format!("\"{name}\"")).map(|m| m.2).sum::<f64>();
        let shares = [share("car"), share("bus"), share("noncar")];
        drop(cal);
        // Outward persons (same integer counts as the unsupported census).
        let track_causes = std::env::var_os("METROFLOW_QIM_TRIP_CAUSES").is_some();
        let mut cause_obs = track_causes.then(Vec::new);
        let mut requested = [0u64; 4];
        let mut leg_persons = HashMap::new();
        let mut trips = Vec::new();
        for (idx, &l) in uns_out.iter().enumerate() {
            let c = uns[idx];
            if c == 0 {
                continue;
            }
            leg_persons.insert(l as u32, c);
            let (md, od, dd, ol, dl) = leg_mm[l];
            requested[md as usize] += c as u64 * (1 + self.children[l].len() as u64);
            if md == MODE_UNSUPPORTED {
                continue;
            }
            let key = self.sparse.as_ref().map_or(l as f64, |s| s.ordinals[l as usize] as f64);
            let (phi, psi, chi) = (frac((key + 1.) * GOLD), frac((key + 1.) * PLASTIC), frac((key + 1.) * SILVER));
            let profile = self.legs[l].4.clone();
            for k in 0..c {
                let u = (k as f64 + phi) / c as f64;
                let release = inv_profile(&profile, u);
                let access = if ol == u32::MAX { 0. } else { law_pick(&laws[ol as usize], frac((k as f64 + psi) / c as f64)) };
                let egress = if dl == u32::MAX { 0. } else { law_pick(&laws[dl as usize], frac((k as f64 + chi) / c as f64)) };
                trips.push(PTrip { leg: l as u32, mode: md, status: ST_PENDING, reason: R_NONE, k: 0, origin: od, dest: dd, release, access, egress,
                    complete: NAN, stop_t: NAN, wait: 0., sched_arr: NAN, denied: 0, replans: 0, run: u32::MAX, walk_last: 0., plan: Vec::new() });
                if let Some(obs) = cause_obs.as_mut() {
                    obs.push(TripCauseObs::new(k, 0, -1));
                }
            }
        }
        if requested.iter().sum::<u64>() != self.persons_requested[3] {
            return Err(bad("multimodal census differs from the unsupported census"));
        }
        self.persons_unsupported[3] = requested[3];
        let nruns = net.run_line.len();
        let deps: Vec<f64> = net.run_dep.clone();
        for (id, tr) in trips.iter().enumerate() {
            self.schedule(tr.release, Ev::MmRelease, id as u32);
        }
        for (r, &t0) in deps.iter().enumerate() {
            self.schedule(t0, Ev::MmRunStart, r as u32);
        }
        self.mm = Some(Box::new(MmState {
            net,
            leg_mm,
            laws,
            law_mean: law_mean_v,
            leg_persons,
            requested,
            trips,
            runs: vec![RunState {open_at:NAN, ..RunState::default()}; nruns],
            queues: BTreeMap::new(),
            leg_done: BTreeMap::new(),
            counters: [0; 9],
            live_stats: live::Stats::default(),
            homes,
            jobs,
            shares,
            access_times: Vec::new(),
            access_next: 0,
            access_rows: Vec::new(),
            leg_doors,
            leg_purpose,
            purposes,
            cause_obs,
        }));
        Ok(())
    }
}

impl<'a> QimEngine<'a> {
    pub(crate) fn mm_active(&self) -> bool {
        self.mm.is_some()
    }

    /// Handle a multimodal event at its exact time `te` (raw event time) within the step starting
    /// at t (offers of this step are admitted no earlier than their birth, at most t + dt).
    pub(super) fn mm_event(&mut self, ev: Ev, id: u32, te: f64, t: f64, offers: &mut Vec<QimAtom>) -> CoreResult<()> {
        match ev {
            Ev::MmRelease => self.mm_release(id, te, t + self.dt - 1e-10),
            Ev::MmAtStop => {
                self.mm_at_stop(id, te, t + self.dt - 1e-10);
                Ok(())
            }
            Ev::MmDone => {
                self.mm_done(id, te);
                Ok(())
            }
            Ev::MmRunStart => {
                let mm = self.mm.as_mut().ok_or_else(|| bad("multimodal state"))?;
                mm.counters[8] += 1;
                mm.runs[id as usize].start = te;
                self.mm_bus_stop(id, 0, te, t, offers)
            }
            Ev::MmBusStop => {
                let v = self.vtrips[id as usize];
                self.vehicles_completed[2] += 1;
                self.mm_bus_stop(v.run, v.leg as u16 + 1, if self.cfg.live_transfers { te } else { v.exit }, t, offers)
            }
            Ev::MmCheckDoors | Ev::MmCheckIdleDoors => self.mm_live_close(id, te, t, offers, ev == Ev::MmCheckIdleDoors),
            Ev::MmBusDepart => {
                self.mm_bus_depart(id, te, t, offers);
                Ok(())
            }
            _ => Err(bad("not a multimodal event")),
        }
    }

    fn mm_release(&mut self, p: u32, te: f64, horizon: f64) -> CoreResult<()> {
        let next = {
            let mm = self.mm.as_mut().ok_or_else(|| bad("multimodal state"))?;
            let net = &mut mm.net;
            let tr = &mut mm.trips[p as usize];
            let (o, d) = (tr.origin, tr.dest);
            if o == u32::MAX || d == u32::MAX {
                tr.status = ST_UNREACHABLE;
                tr.reason = R_NO_DOOR;
                return Ok(());
            }
            let t_door = te + tr.access;
            match tr.mode {
                MODE_WALK | MODE_BIKE => {
                    let w = if tr.mode == MODE_WALK { net.walk_time(o, d) } else { net.bike_time(o, d) };
                    if !w.is_finite() {
                        tr.status = ST_UNREACHABLE;
                        tr.reason = R_NO_PATH;
                        None
                    } else {
                        tr.status = ST_MOVING;
                        tr.sched_arr = t_door + w;
                        Some(Next::Event(t_door + w + tr.egress, Ev::MmDone))
                    }
                }
                _ => {
                    let src: Vec<(u32, f64)> = net.door_stops[o as usize].iter().map(|&(s, w)| (s, t_door + w as f64)).collect();
                    match net.plan(&src, d, t_door, None) {
                        Some(plan) => {
                            tr.status = ST_MOVING;
                            tr.sched_arr = plan.arrival;
                            tr.walk_last = plan.walk_last;
                            let wb = plan.rides[0].3 as f64;
                            tr.plan = plan.rides;
                            tr.k = 0;
                            Some(Next::Event(t_door + wb, Ev::MmAtStop))
                        }
                        None => {
                            tr.status = ST_UNREACHABLE;
                            tr.reason = if net.door_stops[o as usize].is_empty() || net.door_stops[d as usize].is_empty() {
                                R_NO_STOP
                            } else {
                                let src0: Vec<(u32, f64)> = net.door_stops[o as usize].iter().map(|&(s, w)| (s, w as f64)).collect();
                                if net.plan(&src0, d, 0., None).is_some() { R_NO_SERVICE } else { R_NO_LINE }
                            };
                            None
                        }
                    }
                }
            }
        };
        match next {
            Some(Next::Event(x, Ev::MmAtStop)) if !self.cfg.live_transfers && x <= horizon => self.mm_at_stop(p, x, horizon),
            Some(Next::Event(x, ev)) => self.schedule(x, ev, p),
            _ => {}
        }
        Ok(())
    }

    /// Person p reaches the boarding stop of its current ride at te: queue for the line in order of
    /// arrival, or replan from this stop when no remaining run of the line will reach it. Arrivals
    /// inside the current step (te <= horizon) are handled at once at their exact time.
    fn mm_at_stop(&mut self, p: u32, te: f64, horizon: f64) {
        let mut te = te;
        let mut guard = 0;
        loop {
            guard += 1;
            let next = {
                let Some(mm) = self.mm.as_mut() else { return };
                let tr = &mut mm.trips[p as usize];
                let (line, pos, _, _) = tr.plan[tr.k as usize];
                let l = &mm.net.lines[line as usize];
                let served = l.runs.iter().any(|&r| {
                    let rs = &mm.runs[r as usize];
                    !rs.done && rs.next <= pos
                });
                if served {
                    tr.status = ST_WAITING;
                    tr.stop_t = te;
                    let trips = &mm.trips;
                    let q = mm.queues.entry((line, pos)).or_default();
                    let at = q.partition_point(|&y| {
                        let ty = trips[y as usize].stop_t;
                        ty < te || (ty == te && y < p)
                    });
                    q.insert(at, p);
                    None
                } else {
                    let s = l.stops[pos as usize];
                    if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(p as usize)) {
                        if obs.missed_mode == 0 {
                            obs.missed_mode = 2;
                            obs.last_run_t = te;
                            obs.last_run_line = line;
                            obs.last_run_pos = pos;
                            obs.last_run_stop = mm.net.stop_nodes[s as usize];
                            obs.last_run_id = l.runs.last().copied().unwrap_or(u32::MAX);
                        }
                    }
                    let mut src = vec![(s, te)];
                    src.extend(mm.net.stop_walk[s as usize].iter().filter(|x| x.0 != s).map(|&(s2, w)| (s2, te + w as f64)));
                    let d = tr.dest;
                    tr.replans += 1;
                    mm.counters[3] += 1;
                    // v3: runs that already left this stop cannot be boarded here
                    let runs = &mm.runs;
                    let passed = |r: u32, k: u16| runs[r as usize].done || runs[r as usize].next > k;
                    match mm.net.plan(&src, d, te, Some((s, &passed))) {
                        Some(plan) if guard < 8 && (!self.cfg.live_transfers || tr.replans < 8) => {
                            tr.plan = plan.rides;
                            tr.walk_last = plan.walk_last;
                            tr.sched_arr = plan.arrival;
                            tr.k = 0;
                            tr.status = ST_MOVING;
                            Some(te + tr.plan[0].3 as f64)
                        }
                        other => {
                            tr.status = ST_STRANDED;
                            tr.reason = if other.is_some() { R_REPLAN_LIMIT } else { R_NO_ITINERARY_LEFT };
                            tr.stop_t = te;
                            mm.counters[4] += 1;
                            if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(p as usize)) {
                                obs.replan_fail_t = te;
                                obs.replan_fail_line = line;
                                obs.replan_fail_pos = pos;
                                obs.replan_fail_stop = mm.net.stop_nodes[s as usize];
                                obs.replan_fail_ride_idx = tr.k;
                            }
                            None
                        }
                    }
                }
            };
            match next {
                None => return,
                Some(x) if x <= horizon && (!self.cfg.live_transfers || x == te) => te = x,
                Some(x) => {
                    self.schedule(x, Ev::MmAtStop, p);
                    return;
                }
            }
        }
    }

    fn mm_done(&mut self, p: u32, te: f64) {
        let leg = {
            let Some(mm) = self.mm.as_mut() else { return };
            let tr = &mut mm.trips[p as usize];
            tr.status = ST_DONE;
            tr.complete = te;
            tr.leg
        };
        if self.legs[leg as usize].2.is_none() {
            self.mm_spawn_returns(p, leg, te);
        }
    }

    /// Return legs of a completed outward multimodal person (slot order as for road trips).
    fn mm_spawn_returns(&mut self, parent_trip: u32, leg: u32, te: f64) {
        let children = self.children[leg as usize].clone();
        let mut new = Vec::new();
        {
            let Some(mm) = self.mm.as_mut() else { return };
            let slot = *mm.leg_done.get(&leg).unwrap_or(&0);
            mm.leg_done.insert(leg, slot + 1);
            let outward_slot = mm
                .cause_obs
                .as_ref()
                .and_then(|v| v.get(parent_trip as usize))
                .map_or(slot, |o| o.outward_slot);
            let total = mm.leg_persons.get(&leg).copied().unwrap_or(1).max(1) as f64;
            for &r in &children {
                let (md, od, dd, ol, dl) = mm.leg_mm[r as usize];
                if md == MODE_UNSUPPORTED || md == u8::MAX {
                    continue;
                }
                let (dwell, profile) = (self.legs[r as usize].3, self.legs[r as usize].4.clone());
                let rf = self.sparse.as_ref().map_or(r as f64, |s| s.ordinals[r as usize] as f64) + 1.;
                let (phi, psi, chi) = (frac(rf * GOLD), frac(rf * PLASTIC), frac(rf * SILVER));
                let u = ((slot as f64 + phi) / total).min(1.);
                let release = inv_profile(&profile, u).max(te + dwell);
                let access = if ol == u32::MAX { 0. } else { law_pick(&mm.laws[ol as usize], frac((slot as f64 + psi) / total)) };
                let egress = if dl == u32::MAX { 0. } else { law_pick(&mm.laws[dl as usize], frac((slot as f64 + chi) / total)) };
                let id = mm.trips.len() as u32;
                mm.trips.push(PTrip { leg: r, mode: md, status: ST_PENDING, reason: R_NONE, k: 0, origin: od, dest: dd, release, access, egress,
                    complete: NAN, stop_t: NAN, wait: 0., sched_arr: NAN, denied: 0, replans: 0, run: u32::MAX, walk_last: 0., plan: Vec::new() });
                if let Some(obs) = mm.cause_obs.as_mut() {
                    obs.push(TripCauseObs::new(outward_slot, slot, parent_trip as i64));
                }
                mm.counters[7] += 1;
                new.push((release, id));
            }
        }
        for (x, id) in new {
            self.schedule(x, Ev::MmRelease, id);
        }
    }

    /// Bus `run` at stop position `pos` at time `te` (exact): alighting, boarding in queue order up
    /// to the capacity, dwell, then the next leg (offered now when ready within this step).
    fn mm_bus_stop(&mut self, run: u32, pos: u16, te: f64, t: f64, offers: &mut Vec<QimAtom>) -> CoreResult<()> {
        let horizon = t + self.dt - 1e-10;
        let mut actions: Vec<(u32, Next)> = Vec::new();
        let depart = {
            let mm = self.mm.as_mut().ok_or_else(|| bad("multimodal state"))?;
            let li = mm.net.run_line[run as usize];
            let (n, cap, dwell0, bs, als) = {
                let l = &mm.net.lines[li as usize];
                (l.stops.len(), l.capacity as usize, l.dwell, l.board, l.alight)
            };
            let sched = mm.net.run_dep[run as usize] + mm.net.lines[li as usize].sched[pos as usize];
            let last = pos as usize + 1 == n;
            let rs = &mut mm.runs[run as usize];
            let live = self.cfg.live_transfers;
            rs.next = if live && !last { pos } else { pos + 1 };
            if live && !last { rs.open_at = te; }
            rs.late = te - sched;
            let mut alighted = Vec::new();
            rs.onboard.retain(|&(q, a)| {
                if a == pos || last {
                    alighted.push(q);
                    false
                } else {
                    true
                }
            });
            let mut boarded = Vec::new();
            if !last && !live {
                if let Some(q) = mm.queues.get_mut(&(li, pos)) {
                    let room = cap.saturating_sub(rs.onboard.len());
                    let mut keep = VecDeque::with_capacity(q.len());
                    while let Some(x) = q.pop_front() {
                        let tr = &mut mm.trips[x as usize];
                        if tr.stop_t <= te + 1e-9 {
                            if boarded.len() < room {
                                boarded.push(x);
                            } else {
                                tr.denied += 1;
                                mm.counters[2] += 1;
                                if tr.denied == 1 {
                                    if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(x as usize)) {
                                        let s = mm.net.lines[li as usize].stops[pos as usize];
                                        obs.first_denied_t = te;
                                        obs.first_denied_line = li;
                                        obs.first_denied_pos = pos;
                                        obs.first_denied_stop = mm.net.stop_nodes[s as usize];
                                        obs.first_denied_run = run;
                                    }
                                }
                                keep.push_back(x);
                            }
                        } else {
                            keep.push_back(x);
                        }
                    }
                    *q = keep;
                }
            }
            for &x in &boarded {
                let tr = &mut mm.trips[x as usize];
                tr.status = ST_ONBOARD;
                tr.run = run;
                tr.wait += te - tr.stop_t;
                rs.onboard.push((x, tr.plan[tr.k as usize].2));
            }
            rs.boarded += boarded.len() as u32;
            rs.max_load = rs.max_load.max(rs.onboard.len() as u32);
            mm.counters[0] += boarded.len() as u64;
            mm.counters[1] += alighted.len() as u64;
            mm.counters[5] += 1;
            for &x in &alighted {
                let tr = &mut mm.trips[x as usize];
                tr.k += 1;
                tr.run = u32::MAX;
                if (tr.k as usize) < tr.plan.len() {
                    tr.status = ST_MOVING;
                    let arr = te + tr.plan[tr.k as usize].3 as f64;
                    actions.push((x, if !live && arr <= horizon { Next::Enqueue(arr) } else { Next::Event(arr, Ev::MmAtStop) }));
                } else {
                    tr.status = ST_MOVING;
                    actions.push((x, Next::Event(te + tr.walk_last as f64 + tr.egress, Ev::MmDone)));
                }
            }
            let a = (boarded.len() + alighted.len()) as f64;
            let dwell = if a > 0. { dwell0 + bs * boarded.len() as f64 + als * alighted.len() as f64 } else { 0. };
            let dep = if last {
                rs.done = true;
                rs.end = te;
                None
            } else {
                if !live { rs.pass_m += rs.onboard.len() as f64 * mm.net.lines[li as usize].leg_m[pos as usize]; }
                Some((te + dwell, alighted.is_empty()))
            };
            // v2: when no remaining run of the line will reach this stop, the persons still queued
            // here (denied, or arriving later inside this step) replan or are stranded now.
            if !last && !live {
                let more = mm.net.lines[li as usize].runs.iter().any(|&r2| {
                    let rs2 = &mm.runs[r2 as usize];
                    !rs2.done && rs2.next <= pos
                });
                if !more {
                    let s = mm.net.lines[li as usize].stops[pos as usize];
                    let stop_node = mm.net.stop_nodes[s as usize];
                    if let Some(q) = mm.queues.remove(&(li, pos)) {
                        for x in q {
                            let tr = &mut mm.trips[x as usize];
                            let at = tr.stop_t.max(te);
                            tr.wait += (te - tr.stop_t).max(0.);
                            if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(x as usize)) {
                                if obs.missed_mode == 0 {
                                    obs.missed_mode = 1;
                                    obs.last_run_t = te;
                                    obs.last_run_line = li;
                                    obs.last_run_pos = pos;
                                    obs.last_run_stop = stop_node;
                                    obs.last_run_id = run;
                                }
                            }
                            actions.push((x, Next::Enqueue(at)));
                        }
                    }
                }
            }
            dep
        };
        for (x, a) in actions {
            match a {
                Next::Enqueue(arr) => self.mm_at_stop(x, arr, horizon),
                Next::Event(at, ev) => self.schedule(at, ev, x),
            }
        }
        if let Some((dep, idle)) = depart {
            if self.cfg.live_transfers {
                self.schedule(dep, if idle { Ev::MmCheckIdleDoors } else { Ev::MmCheckDoors }, run);
            } else if dep <= horizon {
                self.mm_bus_depart(run, dep, t, offers);
            } else {
                self.schedule(dep, Ev::MmBusDepart, run);
            }
        }
        Ok(())
    }

    /// Offer the next road leg of `run` (from its current stop position) at time `te`.
    fn mm_bus_depart(&mut self, run: u32, te: f64, t: f64, offers: &mut Vec<QimAtom>) {
        let Some(mm) = self.mm.as_mut() else { return };
        let li = mm.net.run_line[run as usize] as usize;
        let rs = &mm.runs[run as usize];
        let pos = rs.next - 1;
        let line = &mm.net.lines[li];
        let tag = match line.detour[pos as usize] {
            Some(d) if line.closed[pos as usize].iter().any(|&(a, b)| te >= a && te < b) => d,
            _ => line.tags[pos as usize],
        };
        let load = rs.onboard.len();
        // A detoured leg carries its riders over the detour's road length (passenger-km as driven).
        if tag != line.tags[pos as usize] {
            let len: f64 = self.road.qim_path_ext(&self.road_state.extra_routes, tag).iter().map(|&c| self.road.qim_cell_length(c)).sum();
            let extra = len - line.leg_m[pos as usize];
            mm.runs[run as usize].pass_m += load as f64 * extra;
        }
        mm.counters[6] += 1;
        let vid = self.vtrips.len() as u32;
        self.vtrips.push(VTrip {
            tag,
            leg: pos as u32,
            mode: 2,
            vehicle: run,
            occupants: load.min(u16::MAX as usize) as u16,
            release: te,
            offered: te,
            exit: NAN,
            complete: NAN,
            egress: 0.,
            cargo: 0.,
            run,
        });
        self.vehicles_offered[2] += 1;
        offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });
    }

    /// A bus left the road at the end of a leg (its stop): handle the stop at the next event pass.
    pub(crate) fn mm_bus_exit(&mut self, vid: usize, end: f64) {
        self.vtrips[vid].complete = end;
        let visible = if self.cfg.live_transfers { end.max(self.road_state.t) } else { end };
        if let Some(mm) = self.mm.as_mut().filter(|_| self.cfg.live_transfers) {
            let lag = visible - end;
            mm.live_stats.road_exits += 1;
            mm.live_stats.lag_sum += lag;
            mm.live_stats.lag_max = mm.live_stats.lag_max.max(lag);
        }
        self.schedule(visible, Ev::MmBusStop, vid as u32);
    }
}

fn put_u(b: &mut Vec<u8>, x: u64) {
    b.extend_from_slice(&x.to_le_bytes())
}
fn put_f(b: &mut Vec<u8>, x: f64) {
    b.extend_from_slice(&x.to_bits().to_le_bytes())
}
fn get_u(b: &[u8], at: &mut usize) -> CoreResult<u64> {
    let s = b.get(*at..*at + 8).ok_or_else(|| bad("QIM multimodal state truncated"))?;
    *at += 8;
    Ok(u64::from_le_bytes(s.try_into().unwrap()))
}
fn get_f(b: &[u8], at: &mut usize) -> CoreResult<f64> {
    Ok(f64::from_bits(get_u(b, at)?))
}
fn get_len(b: &[u8], at: &mut usize, max: usize) -> CoreResult<usize> {
    let n = get_u(b, at)? as usize;
    if n > max {
        return Err(bad("QIM multimodal state length out of range"));
    }
    Ok(n)
}

fn quantiles(mut x: Vec<f64>) -> serde_json::Value {
    let raw_len = x.len();
    x.retain(|v| v.is_finite());
    let nonfinite = raw_len - x.len();
    if x.is_empty() {
        return if nonfinite > 0 {
            serde_json::json!({"n": 0, "nonfinite_dropped": nonfinite})
        } else {
            serde_json::json!({"n": 0})
        };
    }
    x.sort_by(f64::total_cmp);
    let q = |p: f64| x[((x.len() - 1) as f64 * p).round() as usize];
    let mut out = serde_json::json!({"n": x.len(), "mean": x.iter().sum::<f64>() / x.len() as f64, "p50": q(0.5), "p90": q(0.9), "p95": q(0.95), "p99": q(0.99), "max": x[x.len() - 1]});
    if nonfinite > 0 {
        out["nonfinite_dropped"] = serde_json::json!(nonfinite);
    }
    out
}

impl<'a> QimEngine<'a> {
    /// Multimodal section of the canonical state (QIMMM1).
    pub(crate) fn mm_encode(&self, b: &mut Vec<u8>) {
        let Some(mm) = self.mm.as_ref() else { return };
        b.extend_from_slice(if self.cfg.live_transfers { b"QIMMM2" } else { b"QIMMM1" });
        put_u(b, mm.trips.len() as u64);
        for tr in &mm.trips {
            put_u(b, ((tr.leg as u64) << 32) | ((tr.mode as u64) << 24) | ((tr.status as u64) << 16) | ((tr.reason as u64) << 8) | tr.k as u64);
            put_u(b, ((tr.origin as u64) << 32) | tr.dest as u64);
            for x in [tr.release, tr.access, tr.egress, tr.complete, tr.stop_t, tr.wait, tr.sched_arr] {
                put_f(b, x);
            }
            put_u(b, ((tr.denied as u64) << 48) | ((tr.replans as u64) << 32) | tr.walk_last.to_bits() as u64);
            put_u(b, tr.run as u64);
            put_u(b, tr.plan.len() as u64);
            for &(l, a, c, w) in &tr.plan {
                put_u(b, ((l as u64) << 32) | ((a as u64) << 16) | c as u64);
                put_u(b, w.to_bits() as u64);
            }
        }
        put_u(b, mm.runs.len() as u64);
        for rs in &mm.runs {
            put_u(b, ((rs.next as u64) << 1) | rs.done as u64);
            put_u(b, rs.onboard.len() as u64);
            for &(p, a) in &rs.onboard {
                put_u(b, ((p as u64) << 16) | a as u64);
            }
            put_u(b, ((rs.boarded as u64) << 32) | rs.max_load as u64);
            if self.cfg.live_transfers { put_f(b, rs.open_at); }
            for x in [rs.pass_m, rs.start, rs.end, rs.late] {
                put_f(b, x);
            }
        }
        put_u(b, mm.queues.len() as u64);
        for (&(l, p), q) in &mm.queues {
            put_u(b, ((l as u64) << 16) | p as u64);
            put_u(b, q.len() as u64);
            for &x in q {
                put_u(b, x as u64);
            }
        }
        put_u(b, mm.leg_done.len() as u64);
        for (&l, &n) in &mm.leg_done {
            put_u(b, ((l as u64) << 32) | n as u64);
        }
        for &c in &mm.counters {
            put_u(b, c);
        }
        if self.cfg.live_transfers { mm.live_stats.encode(b); }
    }

    pub(crate) fn mm_decode(&mut self, bytes: &[u8], at: &mut usize) -> CoreResult<()> {
        let Some(mm) = self.mm.as_mut() else { return Ok(()) };
        let magic: &[u8] = if self.cfg.live_transfers { b"QIMMM2" } else { b"QIMMM1" };
        if bytes.get(*at..*at + 6) != Some(magic) {
            return Err(bad("QIM multimodal state magic"));
        }
        *at += 6;
        let n = get_len(bytes, at, 1 << 26)?;
        let mut trips = Vec::with_capacity(n);
        for _ in 0..n {
            let w = get_u(bytes, at)?;
            let od = get_u(bytes, at)?;
            let mut f = [0f64; 7];
            for x in f.iter_mut() {
                *x = get_f(bytes, at)?;
            }
            let dr = get_u(bytes, at)?;
            let run = get_u(bytes, at)? as u32;
            let np = get_len(bytes, at, 64)?;
            let mut plan = Vec::with_capacity(np);
            for _ in 0..np {
                let a = get_u(bytes, at)?;
                let wb = f32::from_bits(get_u(bytes, at)? as u32);
                plan.push(((a >> 32) as u32, (a >> 16) as u16, a as u16, wb));
            }
            let tr = PTrip {
                leg: (w >> 32) as u32,
                mode: (w >> 24) as u8,
                status: (w >> 16) as u8,
                reason: (w >> 8) as u8,
                k: w as u8,
                origin: (od >> 32) as u32,
                dest: od as u32,
                release: f[0],
                access: f[1],
                egress: f[2],
                complete: f[3],
                stop_t: f[4],
                wait: f[5],
                sched_arr: f[6],
                denied: (dr >> 48) as u16,
                replans: (dr >> 32) as u16,
                walk_last: f32::from_bits(dr as u32),
                run,
                plan,
            };
            if tr.mode > MODE_TRANSIT || tr.status > ST_STRANDED || (tr.leg as usize) >= self.legs.len() || tr.plan.iter().any(|r| r.0 as usize >= mm.net.lines.len()) {
                return Err(bad("QIM multimodal trip out of range"));
            }
            trips.push(tr);
        }
        let nr = get_len(bytes, at, 1 << 24)?;
        if nr != mm.runs.len() {
            return Err(bad("QIM multimodal run count differs"));
        }
        let mut runs = Vec::with_capacity(nr);
        for _ in 0..nr {
            let w = get_u(bytes, at)?;
            let k = get_len(bytes, at, 1 << 16)?;
            let mut onboard = Vec::with_capacity(k);
            for _ in 0..k {
                let x = get_u(bytes, at)?;
                onboard.push(((x >> 16) as u32, x as u16));
            }
            let bm = get_u(bytes, at)?;
            let open_at = if self.cfg.live_transfers { get_f(bytes, at)? } else { 0. };
            let mut f = [0f64; 4];
            for x in f.iter_mut() {
                *x = get_f(bytes, at)?;
            }
            runs.push(RunState { open_at, next: (w >> 1) as u16, done: w & 1 == 1, onboard, boarded: (bm >> 32) as u32, max_load: bm as u32, pass_m: f[0], start: f[1], end: f[2], late: f[3] });
        }
        let nq = get_len(bytes, at, 1 << 24)?;
        let mut queues = BTreeMap::new();
        for _ in 0..nq {
            let key = get_u(bytes, at)?;
            let k = get_len(bytes, at, 1 << 26)?;
            let mut q = VecDeque::with_capacity(k);
            for _ in 0..k {
                q.push_back(get_u(bytes, at)? as u32);
            }
            queues.insert(((key >> 16) as u32, key as u16), q);
        }
        let nl = get_len(bytes, at, 1 << 26)?;
        let mut leg_done = BTreeMap::new();
        for _ in 0..nl {
            let x = get_u(bytes, at)?;
            leg_done.insert((x >> 32) as u32, x as u32);
        }
        let mut counters = [0u64; 9];
        for c in counters.iter_mut() {
            *c = get_u(bytes, at)?;
        }
        if self.cfg.live_transfers { mm.live_stats = live::Stats::decode(bytes, at)?; }
        mm.trips = trips;
        mm.runs = runs;
        mm.queues = queues;
        mm.leg_done = leg_done;
        mm.counters = counters;
        Ok(())
    }

    /// Every waiting person is in exactly one queue, every onboard person on exactly one run, no
    /// run above its capacity, boardings minus alightings equal the persons on board.
    pub(crate) fn mm_check(&self) -> CoreResult<()> {
        let Some(mm) = self.mm.as_ref() else { return Ok(()) };
        if self.cfg.live_transfers {
            let mut pending = HashSet::new();
            for &Reverse((_, closing, _, _, run)) in &self.heap {
                if closing && (!pending.insert(run) || run as usize >= mm.runs.len()) {
                    return Err(bad("duplicate or unknown live visit"));
                }
            }
            if mm.runs.iter().enumerate().any(|(i,r)| pending.contains(&(i as u32)) != r.open_at.is_finite()) {
                return Err(bad("open live visit differs from pending door checks"));
            }
        }
        let mut place = vec![0u8; mm.trips.len()];
        for (&(li, pos), q) in mm.queues.iter() {
            if !q.is_empty() && !mm.net.lines[li as usize].runs.iter().any(|&r| !mm.runs[r as usize].done && mm.runs[r as usize].next <= pos) {
                return Err(bad("QIM multimodal: persons queued where no run will come"));
            }
            if q.iter().zip(q.iter().skip(1)).any(|(&a, &b)| {
                let (ta, tb) = (mm.trips[a as usize].stop_t, mm.trips[b as usize].stop_t);
                ta > tb || (ta == tb && a > b)
            }) {
                return Err(bad("QIM multimodal: queue not in order of arrival"));
            }
            for &p in q {
                let s = place.get_mut(p as usize).ok_or_else(|| bad("QIM multimodal queue person"))?;
                *s += 1;
                if mm.trips[p as usize].status != ST_WAITING {
                    return Err(bad("QIM multimodal: queued person not waiting"));
                }
            }
        }
        let mut on = 0u64;
        for (r, rs) in mm.runs.iter().enumerate() {
            let cap = mm.net.lines[mm.net.run_line[r] as usize].capacity as usize;
            if rs.onboard.len() > cap {
                return Err(bad("QIM multimodal: bus above capacity"));
            }
            for &(p, _) in &rs.onboard {
                let s = place.get_mut(p as usize).ok_or_else(|| bad("QIM multimodal onboard person"))?;
                *s += 1;
                if mm.trips[p as usize].status != ST_ONBOARD || mm.trips[p as usize].run != r as u32 {
                    return Err(bad("QIM multimodal: onboard person state"));
                }
            }
            on += rs.onboard.len() as u64;
        }
        for (p, tr) in mm.trips.iter().enumerate() {
            let expect = matches!(tr.status, ST_WAITING | ST_ONBOARD) as u8;
            if place[p] != expect {
                return Err(bad("QIM multimodal: person placed zero or several times"));
            }
        }
        if mm.counters[0] != mm.counters[1] + on {
            return Err(bad("QIM multimodal: boardings != alightings + on board"));
        }
        Ok(())
    }
}

impl<'a> QimEngine<'a> {
    /// Person-level contract and transit service report at the current time.
    pub(crate) fn mm_report(&self) -> serde_json::Value {
        let Some(mm) = self.mm.as_ref() else { return serde_json::Value::Null };
        let now = self.road_state.t;
        let mut modes = serde_json::Map::new();
        for m in 0..3u8 {
            let trips: Vec<&PTrip> = mm.trips.iter().filter(|x| x.mode == m).collect();
            let cnt = |s: u8| trips.iter().filter(|x| x.status == s).count() as u64;
            let (pending, moving, waiting, onboard, done, unreach, stranded) =
                (cnt(ST_PENDING), cnt(ST_MOVING), cnt(ST_WAITING), cnt(ST_ONBOARD), cnt(ST_DONE), cnt(ST_UNREACHABLE), cnt(ST_STRANDED));
            let created = trips.len() as u64;
            let requested = mm.requested[m as usize];
            // Return legs of an unreachable outward trip are never created: they are unreachable too
            // (same doors, same graph or timetable support), not unfinished.
            let implied: u64 = trips
                .iter()
                .filter(|x| x.status == ST_UNREACHABLE && self.legs[x.leg as usize].2.is_none())
                .map(|x| self.children[x.leg as usize].iter().filter(|&&c| mm.leg_mm[c as usize].0 == m).count() as u64)
                .sum();
            let not_created_unfinished = requested.saturating_sub(created).saturating_sub(implied);
            let mut reasons = serde_json::Map::new();
            for (k, name) in REASONS.iter().enumerate().skip(1) {
                let c = trips.iter().filter(|x| x.status == ST_UNREACHABLE && x.reason == k as u8).count();
                if c > 0 {
                    reasons.insert(name.to_string(), serde_json::json!(c));
                }
            }
            let d2d: Vec<f64> = trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.complete - x.release).collect();
            let mut row = serde_json::json!({
                "requested": requested,
                "trips_created": created,
                "returns_not_created": requested.saturating_sub(created),
                "returns_of_unreachable_outward": implied,
                "returns_not_created_outward_unfinished": not_created_unfinished,
                "supported": moving + waiting + onboard + done + stranded,
                "released": created - pending,
                "waiting": waiting,
                "in_transit": moving + onboard,
                "completed": done,
                "unreachable": unreach + implied,
                "unreachable_decided": unreach,
                "unreachable_reasons": reasons,
                "stranded": stranded,
                "unfinished": moving + waiting + onboard + stranded + pending + not_created_unfinished,
                "not_released_yet": pending,
                "completion_of_requested": if requested > 0 { done as f64 / requested as f64 } else { 0. },
                "door_to_door_s": quantiles(d2d),
            });
            if m == MODE_TRANSIT {
                let rides: Vec<f64> = trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.plan.len() as f64).collect();
                let late: Vec<f64> = trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.complete - (x.sched_arr + x.egress)).collect();
                row["wait_s"] = quantiles(trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.wait).collect());
                // waits of every released transit person: completed, stranded (until stranding) and
                // still waiting (censored at the report time)
                row["wait_incl_unfinished_s"] = quantiles(
                    trips
                        .iter()
                        .filter(|x| matches!(x.status, ST_DONE | ST_STRANDED | ST_WAITING | ST_ONBOARD | ST_MOVING))
                        .map(|x| x.wait + if x.status == ST_WAITING { (now - x.stop_t).max(0.) } else { 0. })
                        .collect(),
                );
                row["rides_per_completed_trip"] = quantiles(rides);
                row["persons_denied_at_least_once"] = serde_json::json!(trips.iter().filter(|x| x.denied > 0).count());
                row["persons_replanned"] = serde_json::json!(trips.iter().filter(|x| x.replans > 0).count());
                row["stranded_by_reason"] = serde_json::json!({
                    "no_itinerary_left": trips.iter().filter(|x| x.status == ST_STRANDED && x.reason == R_NO_ITINERARY_LEFT).count(),
                    "replan_limit": trips.iter().filter(|x| x.status == ST_STRANDED && x.reason == R_REPLAN_LIMIT).count()});
                row["realized_minus_planned_arrival_s"] = quantiles(late);
                row["unfinished_by_state"] = serde_json::json!({
                    "waiting_after_denial": trips.iter().filter(|x| x.status == ST_WAITING && x.denied > 0).count(),
                    "waiting_without_denial": trips.iter().filter(|x| x.status == ST_WAITING && x.denied == 0).count(),
                    "on_board": onboard, "walking": moving, "stranded_no_itinerary_left": stranded});
            }
            modes.insert(MODE_NAMES[m as usize].to_string(), row);
        }
        modes.insert("model_unsupported".into(), serde_json::json!({"requested": mm.requested[3],
            "rule": "car legs without a road route and external legs; not converted to another mode"}));
        // Per line, attributed to the first ride of each transit person (exact for one-ride trips):
        // [boarders completed, their summed wait, denied boardings, stranded after the last run with
        // this line next, still waiting for it at the report time, waits of completed first riders].
        let mut per_line: Vec<[f64; 5]> = vec![[0.; 5]; mm.net.lines.len()];
        let mut line_waits: Vec<Vec<f64>> = vec![Vec::new(); mm.net.lines.len()];
        let mut multi_ride_denied = 0u64;
        for x in mm.trips.iter().filter(|x| x.mode == MODE_TRANSIT && !x.plan.is_empty()) {
            let first = x.plan[0].0 as usize;
            let cur = x.plan[(x.k as usize).min(x.plan.len() - 1)].0 as usize;
            if x.status == ST_DONE {
                per_line[first][0] += 1.;
                per_line[first][1] += x.wait;
                line_waits[first].push(x.wait);
            }
            per_line[first][2] += x.denied as f64;
            if x.denied > 0 && x.plan.len() > 1 {
                multi_ride_denied += 1;
            }
            if x.status == ST_STRANDED && x.reason == R_NO_ITINERARY_LEFT {
                per_line[cur][3] += 1.;
            }
            if x.status == ST_WAITING {
                per_line[cur][4] += 1.;
            }
        }
        // Driven length of detoured legs that left the road, per run: detour road length minus the
        // scheduled leg length (bus-km and place-km as driven).
        let ext_d = self.road_state.extra_routes.clone();
        let mut run_extra_m: std::collections::HashMap<u32, f64> = std::collections::HashMap::new();
        for v in self.vtrips.iter().filter(|v| v.mode == 2 && v.exit.is_finite()) {
            let l = &mm.net.lines[mm.net.run_line[v.run as usize] as usize];
            if l.detour.get(v.leg as usize).copied().flatten() == Some(v.tag) {
                let len: f64 = self.road.qim_path_ext(&ext_d, v.tag).iter().map(|&c| self.road.qim_cell_length(c)).sum();
                *run_extra_m.entry(v.run).or_default() += len - l.leg_m[v.leg as usize];
            }
        }
        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {
            let rs: Vec<&RunState> = l.runs.iter().map(|&r| &mm.runs[r as usize]).collect();
            let started = rs.iter().filter(|r| r.next > 0 || (self.cfg.live_transfers && r.open_at.is_finite())).count();
            let done: Vec<&&RunState> = rs.iter().filter(|r| r.done).collect();
            let len_m: f64 = l.leg_m.iter().sum();
            let pass_m: f64 = rs.iter().map(|r| r.pass_m).sum();
            let extra_all: f64 = l.runs.iter().map(|r| run_extra_m.get(&(*r as u32)).copied().unwrap_or(0.)).sum();
            let extra_done: f64 = l.runs.iter().filter(|r| mm.runs[**r as usize].done).map(|r| run_extra_m.get(&(*r as u32)).copied().unwrap_or(0.)).sum();
            let place_m = done.len() as f64 * l.capacity as f64 * len_m + l.capacity as f64 * extra_done;
            let rt: Vec<f64> = done.iter().map(|r| r.end - r.start).collect();
            lines.push(serde_json::json!({"line": l.id, "stops": l.stops.len(), "length_m": len_m, "runs": l.runs.len(), "runs_started": started,
                "runs_completed": done.len(), "boardings": rs.iter().map(|r| r.boarded as u64).sum::<u64>(),
                "max_load": rs.iter().map(|r| r.max_load).max().unwrap_or(0), "capacity": l.capacity,
                "passenger_km": pass_m / 1000., "load_factor_completed": if place_m > 0. { pass_m / place_m } else { 0. },
                "scheduled_run_s": l.sched.last().copied().unwrap_or(0.), "actual_run_s": quantiles(rt),
                "late_at_last_stop_s": quantiles(done.iter().map(|r| r.late).collect()), "line_index": li,
                "planned_bus_km": l.runs.len() as f64 * len_m / 1000.,
                "actual_bus_km": (rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>() + extra_all) / 1000.,
                "detour_extra_bus_km": extra_all / 1000.,
                "first_ride_completed": per_line[li][0], "first_ride_wait_sum_s": per_line[li][1], "first_ride_wait_s": quantiles(line_waits[li].clone()),
                "denied_first_ride_attribution": per_line[li][2], "stranded_after_last_run": per_line[li][3], "waiting_at_report": per_line[li][4]}));
        }
        // Fleet: largest number of runs on the road or at a stop at once.
        let mut ev: Vec<(f64, i32)> = Vec::new();
        for r in mm.runs.iter().filter(|r| r.next > 0 || (self.cfg.live_transfers && r.open_at.is_finite())) {
            ev.push((r.start, 1));
            ev.push((if r.done { r.end } else { now }, -1));
        }
        ev.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (mut cur, mut peak) = (0i32, 0i32);
        for (_, d) in ev {
            cur += d;
            peak = peak.max(cur);
        }
        let mut counters = serde_json::Map::new();
        for (k, name) in MM_COUNTERS.iter().enumerate() {
            counters.insert(name.to_string(), serde_json::json!(mm.counters[k]));
        }
        if self.cfg.live_transfers {
            counters.insert("live_transfers".to_owned(), serde_json::json!(mm.live_stats));
        }
        let detour_tags: HashSet<u32> = mm.net.lines.iter().flat_map(|l| l.detour.iter().flatten().copied()).collect();
        let detour_legs = self.vtrips.iter().filter(|v| v.mode == 2 && detour_tags.contains(&v.tag)).count();
        let mut report = serde_json::json!({
            "bus_legs_on_detour": detour_legs, "detour_legs_available": detour_tags.len(),
            "identity": MM_ID, "input_identity": mm.net.identity, "service": mm.net.service, "time_s": now,
            "by_mode": modes, "lines": lines, "peak_active_runs": peak, "counters": counters,
            "line_attribution": {"rule": "first ride of each transit person (exact for one-ride trips)", "multi_ride_persons_denied": multi_ride_denied},
            "runs": mm.runs.len(), "bus_road_legs_offered": self.vehicles_offered[2], "bus_road_legs_completed": self.vehicles_completed[2],
            "stops": mm.net.stop_nodes.len(), "connections": mm.net.conns.len(),
        });
        if mm.net.service == "arterial-feeder" {
            // Completed passengers without replans retain their entire executed itinerary.
            let mut visits = vec![[0_u64;2]; mm.net.stop_nodes.len()];
            for person in mm.trips.iter().filter(|p| p.mode == MODE_TRANSIT && p.status == ST_DONE && p.replans == 0) {
                for &(line,board,alight,_) in &person.plan {
                    let stops = &mm.net.lines[line as usize].stops;
                    visits[stops[board as usize] as usize][0] += 1;
                    visits[stops[alight as usize] as usize][1] += 1;
                }
            }
            let mut last_exit = vec![None;mm.runs.len()];
            let mut dwell_s = vec![0.;visits.len()];
            let mut legs = vec![0_u64;visits.len()];
            for bus in self.vtrips.iter().filter(|v| v.mode == 2) {
                let r = bus.run as usize;
                let line = &mm.net.lines[mm.net.run_line[r] as usize];
                let stop = line.stops[bus.leg as usize] as usize;
                let arrival = last_exit[r].unwrap_or(mm.runs[r].start);
                dwell_s[stop] += bus.offered-arrival;
                legs[stop] += 1;
                last_exit[r] = Some(bus.exit);
            }
            report["stop_activity"] = serde_json::json!(mm.net.stop_nodes.iter().enumerate().map(|(i,node)|
                serde_json::json!({"node_index":node,"completed_no_replan_boardings":visits[i][0],
                "completed_no_replan_alightings":visits[i][1],"bus_legs_offered":legs[i],
                "arrival_to_offer_sum_s":dwell_s[i]})).collect::<Vec<_>>());
            report["latest_return_release_s"] = serde_json::json!(mm.trips.iter()
                .filter(|p| p.mode == MODE_TRANSIT && self.legs[p.leg as usize].2.is_some())
                .map(|p|p.release).max_by(f64::total_cmp));
        }
        report
    }
}

/// Accessibility measures of one origin over the opportunity doors: cumulative opportunities within
/// each budget and the exponential-impedance sum. Unreachable destinations contribute nothing.
fn measures(costs: &[f64], jobs: &[(u32, f64, f64)]) -> [f64; 3] {
    let mut m = [0f64; 3];
    for (c, j) in costs.iter().zip(jobs) {
        if !c.is_finite() {
            continue;
        }
        for (k, b) in ACCESS_BUDGETS.iter().enumerate() {
            if *c <= *b {
                m[k] += j.1;
            }
        }
        m[2] += j.1 * (-c / ACCESS_TAU).exp();
    }
    m
}

impl<'a> QimEngine<'a> {
    /// Causal expected door-to-door costs and opportunity accessibility of every residential door
    /// at step start t, when a snapshot is due. Car: physical class traversal (length over the car
    /// class speed capped by the link speed) plus the delays observed up to t (the route-choice
    /// state), time-dependent search from t; walking and cycling: network times; transit: the
    /// published timetable from t. Access and egress: means of the activities' walking laws.
    pub(crate) fn mm_access_due(&mut self, t: f64) {
        let due = self.mm.as_ref().map_or(false, |m| m.access_next < m.access_times.len() && m.access_times[m.access_next] <= t + 1e-9);
        if !due {
            return;
        }
        let car_cost: Option<Vec<f64>> = match (self.router.as_ref(), self.route.as_ref()) {
            (Some(router), Some(r)) => Some((0..router.cells()).map(|c| router.free_time(c, 0) + r.delay[c]).collect()),
            _ => None,
        };
        let mut router = self.router.take();
        let Some(mm) = self.mm.as_mut() else { return };
        mm.access_next += 1;
        let jobs = mm.jobs.clone();
        let homes = mm.homes.clone();
        let shares = mm.shares;
        let mut agg = [[0f64; 3]; 6];
        let mut res_total = 0.;
        let mut rows = Vec::new();
        // Theorem R04.2: parallelize read-only multi-origin car `one_to_all` Dijkstra
        // across homes via Rayon, then fold aggregates sequentially in exact `homes` order.
        let car_arrs: Vec<Vec<f64>> = match (car_cost.as_ref(), router.as_mut()) {
            (Some(cost), Some(rt0)) if homes.len() > 1 && super::active_qim_threads() > 1 && !rt0.ablate_c07 => {
                use rayon::prelude::*;
                let door_node = &mm.net.door_node;
                let node_out = &mm.net.node_out;
                let node_in = &mm.net.node_in;
                let rt_ref: &QimRouter = rt0;
                homes
                    .par_iter()
                    .map_init(
                        || rt_ref.new_scratch(),
                        |scratch, &(o, _residents, a_o)| {
                            let t0 = t + a_o;
                            let node = door_node[o as usize] as usize;
                            let mut best = vec![f64::INFINITY; jobs.len()];
                            for &c in &node_out[node] {
                                let dist = rt_ref.one_to_all_with_scratch(scratch, cost, c as usize, t0);
                                for (k, j) in jobs.iter().enumerate() {
                                    let jn = door_node[j.0 as usize] as usize;
                                    for &ci in &node_in[jn] {
                                        best[k] = best[k].min(dist[ci as usize]);
                                    }
                                }
                            }
                            best
                        },
                    )
                    .collect()
            }
            (Some(cost), Some(rt)) => homes
                .iter()
                .map(|&(o, _residents, a_o)| {
                    let t0 = t + a_o;
                    let node = mm.net.door_node[o as usize] as usize;
                    let mut best = vec![f64::INFINITY; jobs.len()];
                    for &c in &mm.net.node_out[node] {
                        let dist = rt.one_to_all(cost, c as usize, t0);
                        for (k, j) in jobs.iter().enumerate() {
                            let jn = mm.net.door_node[j.0 as usize] as usize;
                            for &ci in &mm.net.node_in[jn] {
                                best[k] = best[k].min(dist[ci as usize]);
                            }
                        }
                    }
                    best
                })
                .collect(),
            _ => vec![vec![f64::NAN; jobs.len()]; homes.len()],
        };
        for (&(o, residents, a_o), car_arr) in homes.iter().zip(car_arrs.iter()) {
            let t0 = t + a_o;
            let tr_all = mm.net.transit_all(o, t0, 7200.);
            let mut c = [vec![0f64; jobs.len()], vec![0f64; jobs.len()], vec![0f64; jobs.len()], vec![0f64; jobs.len()], vec![0f64; jobs.len()]];
            for (k, j) in jobs.iter().enumerate() {
                let e = j.2;
                if j.0 == o {
                    let x = a_o + e;
                    for v in c.iter_mut() {
                        v[k] = x;
                    }
                    continue;
                }
                c[0][k] = a_o + car_arr[k] + e;
                c[1][k] = (tr_all[j.0 as usize] - t) + e;
                c[2][k] = a_o + mm.net.walk_time(o, j.0) + e;
                c[3][k] = a_o + mm.net.bike_time(o, j.0) + e;
                c[4][k] = if mm.net.crow(o, j.0) <= mm.net.walk_max_crow { c[2][k] } else { c[3][k] };
            }
            let ms: Vec<[f64; 3]> = c.iter().map(|v| measures(v, &jobs)).collect();
            // Composite: calendar mode shares (car, bus, noncar by the exogenous walk/bike rule).
            let mut comp = [0f64; 3];
            for k in 0..3 {
                comp[k] = shares[0] * if ms[0][k].is_nan() { 0. } else { ms[0][k] } + shares[1] * ms[1][k] + shares[2] * ms[4][k];
            }
            let all = [ms[0], ms[1], ms[2], ms[3], ms[4], comp];
            for (a, m) in agg.iter_mut().zip(all.iter()) {
                for k in 0..3 {
                    a[k] += residents * if m[k].is_nan() { 0. } else { m[k] };
                }
            }
            res_total += residents;
            rows.push(serde_json::json!({"t": t, "block": mm.net.door_block[o as usize], "residents": residents,
                "car": ms[0], "transit": ms[1], "walk": ms[2], "bike": ms[3], "noncar": ms[4], "composite": comp}));
        }
        let names = ["car", "transit", "walk", "bike", "noncar", "composite"];
        let mut city = serde_json::Map::new();
        for (k, n) in names.iter().enumerate() {
            city.insert(n.to_string(), serde_json::json!(agg[k].iter().map(|x| x / res_total.max(1.)).collect::<Vec<_>>()));
        }
        mm.access_rows.push(serde_json::json!({"t": t, "resident_weighted_mean": city, "blocks": rows}));
        self.router = router;
    }

    /// Realized door-to-door costs of completed outward trips of every mode by (origin door,
    /// destination door), realized accessibility over the observed destinations, the rows for the
    /// D08 accessibility compiler and the route-cost verification of car trips.
    pub(crate) fn mm_realized(&self) -> serde_json::Value {
        let Some(mm) = self.mm.as_ref() else { return serde_json::Value::Null };
        let mut od: BTreeMap<(u32, u32), [f64; 2]> = BTreeMap::new();
        let mut by_mode = [[0f64; 2]; 5];
        let mut block: BTreeMap<u32, [f64; 4]> = BTreeMap::new();
        let mut add = |o: u32, d: u32, m: usize, persons: f64, start: f64, end: f64| {
            if o == u32::MAX || d == u32::MAX || !(end >= start) {
                return;
            }
            let e = od.entry((o, d)).or_insert([0.; 2]);
            e[0] += persons;
            e[1] += persons * (end - start);
            by_mode[m][0] += persons;
            by_mode[m][1] += persons * (end - start);
            let b = block.entry(o).or_insert([0., 0., f64::INFINITY, f64::NEG_INFINITY]);
            b[0] += persons;
            b[1] += persons * (end - start);
            b[2] = b[2].min(start);
            b[3] = b[3].max(end);
        };
        for v in &self.vtrips {
            if v.mode == 0 && v.complete.is_finite() && self.legs[v.leg as usize].2.is_none() {
                let (o, d) = mm.leg_doors[v.leg as usize];
                add(o, d, 0, v.occupants as f64, v.release, v.complete);
            }
        }
        for it in &self.itrips {
            if it.complete.is_finite() && self.legs[it.leg as usize].2.is_none() {
                let (o, d) = mm.leg_doors[it.leg as usize];
                add(o, d, 1, it.persons as f64, it.release, it.complete);
            }
        }
        for tr in &mm.trips {
            if tr.status == ST_DONE && self.legs[tr.leg as usize].2.is_none() {
                let m = match tr.mode { MODE_TRANSIT => 2, MODE_WALK => 3, _ => 4 };
                add(tr.origin, tr.dest, m, 1., tr.release, tr.complete);
            }
        }
        // Unconditional realized reach: per (origin, destination) the requested outward persons and
        // those completed within each budget; a trip not completed (unreachable, stranded, still on
        // its way) counts as not reached, never as cost 0.
        let mut reach: BTreeMap<(u32, u32), [f64; 3]> = BTreeMap::new();
        let mut put = |o: u32, d: u32, persons: f64, cost: f64| {
            if o == u32::MAX || d == u32::MAX {
                return;
            }
            let e = reach.entry((o, d)).or_insert([0.; 3]);
            e[0] += persons;
            for (k, b) in ACCESS_BUDGETS.iter().enumerate() {
                if cost.is_finite() && cost <= *b {
                    e[1 + k] += persons;
                }
            }
        };
        for v in self.vtrips.iter().filter(|v| v.mode == 0 && self.legs[v.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[v.leg as usize];
            put(o, d, v.occupants as f64, v.complete - v.release);
        }
        for it in self.itrips.iter().filter(|it| self.legs[it.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[it.leg as usize];
            put(o, d, it.persons as f64, it.complete - it.release);
        }
        for tr in mm.trips.iter().filter(|t| self.legs[t.leg as usize].2.is_none()) {
            put(tr.origin, tr.dest, 1., if tr.status == ST_DONE { tr.complete - tr.release } else { f64::INFINITY });
        }
        let total_jobs: f64 = mm.jobs.iter().map(|j| j.1).sum();
        let job_of: HashMap<u32, f64> = mm.jobs.iter().map(|j| (j.0, j.1)).collect();
        let mut rows = Vec::new();
        let mut d08 = Vec::new();
        for &(o, residents, _) in &mm.homes {
            let (mut cum, mut ex, mut cov) = ([0f64; 2], 0f64, 0f64);
            for (&(_, d), v) in od.range((o, 0)..=(o, u32::MAX)) {
                let Some(&opp) = job_of.get(&d) else { continue };
                let c = v[1] / v[0];
                cov += opp;
                for (k, b) in ACCESS_BUDGETS.iter().enumerate() {
                    if c <= *b {
                        cum[k] += opp;
                    }
                }
                ex += opp * (-c / ACCESS_TAU).exp();
            }
            let mut unc = [0f64; 2];
            for (&(_, d), v) in reach.range((o, 0)..=(o, u32::MAX)) {
                let Some(&opp) = job_of.get(&d) else { continue };
                for k in 0..2 {
                    unc[k] += opp * v[1 + k] / v[0];
                }
            }
            rows.push(serde_json::json!({"block": mm.net.door_block[o as usize], "residents": residents, "realized": [cum[0], cum[1], ex],
                "observed_opportunity_share": if total_jobs > 0. { cov / total_jobs } else { 0. },
                "realized_unconditional": unc}));
            if let Some(b) = block.get(&o) {
                d08.push(serde_json::json!({"block": mm.net.door_block[o as usize], "persons": b[0], "mean_s": b[1] / b[0], "start_s": b[2], "end_s": b[3]}));
            }
        }
        // Route cost verification: manifest free route cost (the router's comparison cost), the car
        // class free traversal and the realized road time (offer to exit) of completed car trips.
        let mut verify = serde_json::Value::Null;
        if let Some(router) = self.router.as_ref() {
            let ext = self.road_state.extra_routes.clone();
            let mut by_hour: BTreeMap<i64, Vec<(f64, f64, f64)>> = BTreeMap::new();
            for v in self.vtrips.iter().filter(|v| v.mode == 0 && v.exit.is_finite()) {
                let p = self.road.qim_path_ext(&ext, v.tag);
                let mf: f64 = p.iter().map(|&c| router.free[c]).sum();
                let cf: f64 = p.iter().map(|&c| router.free_time(c, 0)).sum();
                by_hour.entry((v.offered / 3600.).floor() as i64).or_default().push((mf, cf, v.exit - v.offered));
            }
            let mut hours = Vec::new();
            for (h, x) in by_hour {
                let r1: Vec<f64> = x.iter().map(|v| v.2 / v.1).collect();
                let r2: Vec<f64> = x.iter().map(|v| v.2 / v.0).collect();
                let r3: Vec<f64> = x.iter().map(|v| v.1 / v.0).collect();
                hours.push(serde_json::json!({"hour": h, "trips": x.len(), "realized_over_class_free": quantiles(r1),
                    "realized_over_manifest_free": quantiles(r2), "class_free_over_manifest_free": quantiles(r3)}));
            }
            verify = serde_json::json!({"definition": "manifest free = sum of route_costs (length / link speed); class free = sum of length / min(car class speed, link speed); realized = road exit - offer (includes source queueing and intersection service)", "by_offer_hour": hours});
        }
        let mode_names = ["car", "intrazonal", "transit", "walk", "bike"];
        let mut modes = serde_json::Map::new();
        for (k, n) in mode_names.iter().enumerate() {
            modes.insert(n.to_string(), serde_json::json!({"persons": by_mode[k][0], "mean_door_to_door_s": if by_mode[k][0] > 0. { by_mode[k][1] / by_mode[k][0] } else { f64::NAN }}));
        }
        serde_json::json!({"definition": "completed outward trips only; realized door-to-door = completion - release (access, waiting, riding, egress); unobserved destinations are excluded and reported as coverage, never cost 0; realized_unconditional = sum over requested destinations of jobs x share of the requested outward persons completed within the budget (not completed = not reached)",
            "budgets_s": ACCESS_BUDGETS, "tau_s": ACCESS_TAU, "opportunities": "jobs of the work target by block",
            "outward_by_mode": modes, "blocks": rows, "d08_rows": d08, "route_cost_verification": verify})
    }

    /// Full-denominator realized accessibility of the completed day (qim-access-full-v1). Every
    /// requested outward person-leg counts once at its origin block door with its fate at the end
    /// of the run: completed (door-to-door cost = completion - release, every mode), unreachable
    /// (no legal path, stop, line or service at release), unfinished (released, not completed:
    /// stranded, waiting, on board, walking, on the road) or model-unsupported (no representation).
    /// Measures over all requested persons of the origin: completion probability, completion
    /// within each budget, mean of exp(-cost/tau) with 0 for every person not completed (and its
    /// standard error), the full-denominator median cost (the ceil(r/2)-th smallest cost with every
    /// person not completed ranked last; null when fewer than half completed), and the survivor
    /// mean over completed persons (the legacy D08 input). A block without a request has no
    /// observation; it is not an inaccessible block. OD rows keep the requested pairs only.
    pub(crate) fn mm_full_access(&self, include_car_clusters: bool, observe_choice: bool, observe_dest: bool) -> serde_json::Value {
        let Some(mm) = self.mm.as_ref() else { return serde_json::Value::Null };
        let end = self.road_state.t;
        let tau = ACCESS_TAU;
        // Per origin door: completed costs (one entry per person) and
        // [requested, unreachable, stranded, other unfinished, unsupported].
        let mut costs: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        let mut cnt: BTreeMap<u32, [f64; 5]> = BTreeMap::new();
        // Per requested (origin, destination): [requested, completed, within b0, within b1, sum cost, sum exp].
        let mut od: BTreeMap<(u32, u32), [f64; 6]> = BTreeMap::new();
        let mut hours = vec![[0f64; 24]; 5];
        // Optional fixed-size observer; no per-person or OD-hour materialization.
        let mut choice = (observe_choice && mm.purposes.len() <= 255).then(|| vec![[[0.; 3]; 24]; mm.purposes.len()]);
        // Sparse purpose-specific OD census: no dense O*D*purpose tensor, no per-person copies.
        let mut destination = (observe_dest && mm.purposes.len() <= 255)
            .then(HashMap::<(u32,u32,u8),[f64;3]>::new);
        let mut clusters = include_car_clusters.then(BTreeMap::<u32, CarTripScoreClusters>::new);
        let mut add = |leg: usize, o: u32, d: u32, m: usize, members: u32, release: f64, complete: f64, fate: u8| {
            let persons = f64::from(members);
            let mut score = 0.0;
            let c = cnt.entry(o).or_insert([0.; 5]);
            c[0] += persons;
            if (1..=4).contains(&fate) {
                c[fate as usize] += persons;
            }
            let e = od.entry((o, d)).or_insert([0.; 6]);
            e[0] += persons;
            if let Some(destination) = &mut destination {
                let x=destination.entry((o,d,mm.leg_purpose[leg])).or_default();
                x[0]+=persons;
                if fate==0 {
                    x[1]+=persons;
                    x[2]+=persons*(complete-release);
                }
            }
            if m < 5 && release.is_finite() {
                let hour = ((release / 3600.).floor().max(0.) as usize).min(23);
                hours[m][hour] += persons;
                if let Some(choice) = &mut choice {
                    let x = &mut choice[mm.leg_purpose[leg] as usize][hour];
                    x[0] += persons;
                    if fate == 0 {
                        x[1] += persons;
                        x[2] += persons * (complete - release);
                    }
                }
            }
            if fate == 0 {
                let x = complete - release;
                let v = costs.entry(o).or_default();
                for _ in 0..members {
                    v.push(x);
                }
                e[1] += persons;
                if x <= ACCESS_BUDGETS[0] {
                    e[2] += persons;
                }
                if x <= ACCESS_BUDGETS[1] {
                    e[3] += persons;
                }
                e[4] += persons * x;
                score = (-x / tau).exp();
                e[5] += persons * score;
            }
            if let Some(clusters) = &mut clusters {
                clusters.entry(o).or_default().add(members, m == 0, score);
            }
        };
        let done = |c: f64| c.is_finite() && c <= end + 1e-9;
        for v in self.vtrips.iter().filter(|v| v.mode == 0 && self.legs[v.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[v.leg as usize];
            add(v.leg as usize, o, d, 0, u32::from(v.occupants), v.release, v.complete, if done(v.complete) { 0 } else { 3 });
        }
        for it in self.itrips.iter().filter(|it| self.legs[it.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[it.leg as usize];
            add(it.leg as usize, o, d, 1, u32::from(it.persons), it.release, it.complete, if done(it.complete) { 0 } else { 3 });
        }
        for tr in mm.trips.iter().filter(|t| self.legs[t.leg as usize].2.is_none()) {
            let m = match tr.mode { MODE_TRANSIT => 2, MODE_WALK => 3, _ => 4 };
            let fate = match tr.status {
                ST_DONE if done(tr.complete) => 0,
                ST_UNREACHABLE => 1,
                ST_STRANDED => 2,
                _ => 3,
            };
            add(tr.leg as usize, tr.origin, tr.dest, m, 1, tr.release, tr.complete, fate);
        }
        let mut uns: Vec<(u32, u32)> = mm.leg_persons.iter().map(|(&l, &c)| (l, c)).collect();
        uns.sort_unstable();
        for (l, c) in uns {
            let (md, o, d, _, _) = mm.leg_mm[l as usize];
            if md == MODE_UNSUPPORTED && self.legs[l as usize].2.is_none() {
                add(l as usize, o, d, 5, c, f64::NAN, f64::NAN, 4);
            }
        }
        let name = |o: u32| if o == u32::MAX { "no_door".to_string() } else { mm.net.door_block[o as usize].clone() };
        let total_jobs: f64 = mm.jobs.iter().map(|j| j.1).sum();
        let job_of: HashMap<u32, f64> = mm.jobs.iter().map(|j| (j.0, j.1)).collect();
        let mut rows = Vec::new();
        for &(o, residents, _) in &mm.homes {
            let c = cnt.get(&o).copied().unwrap_or([0.; 5]);
            let r = c[0];
            if r <= 0. {
                rows.push(serde_json::json!({"block": name(o), "door": o, "residents": residents, "requested": 0., "no_observation": true}));
                continue;
            }
            // Every accumulator follows the same sorted binary64 sequence as the separate sums.
            let v: &[f64] = match costs.get_mut(&o) {
                Some(costs) => {
                    costs.sort_by(f64::total_cmp);
                    costs
                }
                None => &[],
            };
            let k = v.len() as f64;
            let mut within = [0.; ACCESS_BUDGETS.len()];
            // f64::sum uses negative zero as the additive identity.
            let (mut e1, mut e2, mut cost_sum) = (-0.0, -0.0, -0.0);
            for &x in v {
                for (count, &budget) in within.iter_mut().zip(ACCESS_BUDGETS.iter()) {
                    *count += (x <= budget) as u8 as f64;
                }
                e1 += (-x / tau).exp();
                e2 += (-2. * x / tau).exp();
                cost_sum += x;
            }
            let imp = e1 / r;
            let var = (e2 / r - imp * imp).max(0.);
            let mid = ((r / 2.).ceil() as usize).max(1);
            let median = if v.len() >= mid { Some(v[mid - 1]) } else { None };
            let cov: f64 = od.range((o, 0)..=(o, u32::MAX)).filter(|(_, x)| x[0] > 0.).map(|(&(_, d), _)| job_of.get(&d).copied().unwrap_or(0.)).sum();
            let mut row = serde_json::json!({"block": name(o), "door": o, "residents": residents, "requested": r, "completed": k,
                "unreachable": c[1], "stranded": c[2], "unfinished": c[2] + c[3], "unsupported": c[4],
                "within_budget": within, "completion_probability": k / r,
                "budget_probability": within.iter().map(|w| w / r).collect::<Vec<_>>(),
                "impedance_mean": imp, "impedance_se": (var / r).sqrt(), "median_full_s": median,
                "conditional_mean_s": if k > 0. { Some(cost_sum / k) } else { None },
                "requested_opportunity_coverage": if total_jobs > 0. { cov / total_jobs } else { 0. }, "no_observation": false});
            if let Some(clusters) = &clusters {
                let groups = &clusters[&o];
                row["car_trip_cluster"] = serde_json::json!({
                    "groups": groups.groups,
                    "multi_occupant_car_trips": groups.shared_car_trips,
                    "impedance_se_cr0": groups.cr0_se(imp, r),
                });
            }
            rows.push(row);
        }
        let mut tot = [0f64; 6];
        for (o, c) in &cnt {
            tot[0] += c[0];
            tot[1] += costs.get(o).map_or(0., |v| v.len() as f64);
            for j in 1..5 {
                tot[j + 1] += c[j];
            }
        }
        let od_rows: Vec<serde_json::Value> = od.iter().filter(|(_, x)| x[0] > 0.)
            .map(|(&(o, d), x)| serde_json::json!([name(o), name(d), x[0], x[1], x[2], x[3], x[4], x[5]])).collect();
        let hnames = ["car", "intrazonal", "transit", "walk", "bike"];
        let mut hrs = serde_json::Map::new();
        for (k, n) in hnames.iter().enumerate() {
            hrs.insert(n.to_string(), serde_json::json!(hours[k].to_vec()));
        }
        let mut report = serde_json::json!({"schema": "qim_access_full_v1", "end_s": end, "budgets_s": ACCESS_BUDGETS, "tau_s": tau,
            "opportunities": "jobs by destination block (support of every purpose)", "total_opportunities": total_jobs,
            "totals": {"requested": tot[0], "completed": tot[1], "unreachable": tot[2], "stranded": tot[3],
                "unfinished": tot[3] + tot[4], "unsupported": tot[5]},
            "rows": rows, "od_columns": ["origin", "destination", "requested", "completed", "within_b0", "within_b1", "sum_cost_s", "sum_exp"],
            "od": od_rows, "requests_by_release_hour": hrs});
        if let Some(choice) = choice {
            let by_purpose: BTreeMap<_, _> = mm.purposes.iter().cloned().zip(choice).collect();
            report["choice_by_purpose_hour"] = serde_json::json!(by_purpose);
        }
        if let Some(destination) = destination {
            let mut entries: Vec<_> = destination.into_iter().filter(|(_,v)|v[0]>0.).collect();
            entries.sort_unstable_by_key(|r|r.0);
            let rows: Vec<_> = entries.into_iter().map(|((o,d,g),v)|serde_json::json!([
                name(o),name(d),mm.purposes[g as usize],v[0],v[1],v[2]
            ])).collect();
            report["choice_by_purpose_od"] = serde_json::json!(rows);
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn car_trip_cluster_cr0_matches_grouped_scores() {
        // Three people sharing a completed car; two sharing an unfinished car;
        // two singleton noncar requests have the same score but no shared car.
        let mut stats = CarTripScoreClusters::default();
        stats.add(3, true, 0.5);
        stats.add(2, true, 0.0);
        stats.add(2, false, 1.0);
        stats.add(0, false, 0.0);
        let mu = 0.5;
        assert_eq!(stats.groups, 4);
        assert_eq!(stats.shared_car_trips, 2);
        let scores = [3.0_f64 * (0.5 - mu), 2.0 * (0.0 - mu), 1.0 - mu, 1.0 - mu];
        let expected = scores.iter().map(|x| x*x).sum::<f64>().sqrt() / 7.0;
        assert!((stats.cr0_se(mu, 7.0) - expected).abs() < 1e-15);
        let mut flat = CarTripScoreClusters::default();
        flat.add(3, true, 0.125);
        flat.add(2, false, 0.125);
        assert_eq!(flat.cr0_se(0.125, 5.0), 0.0);
    }

    /// Six nodes on a line (100 s walking per edge); doors at nodes 0 and 5; stops at nodes 1..4.
    /// Line A: stops 1 -> 2 (60 s), departures 100 and 400. Line B: stops 2 -> 4 (120 s), departure
    /// 200. Line C: stops 1 -> 4 (500 s), departure 90 (slower than A then B).
    fn net() -> MmNet {
        let nn = 6;
        let mut walk_adj = vec![Vec::new(); nn];
        for i in 0..5u32 {
            walk_adj[i as usize].push((i + 1, 100.));
            walk_adj[i as usize + 1].push((i, 100.));
        }
        let door_node = vec![0u32, 5];
        let walk_door: Vec<Vec<f32>> = door_node.iter().map(|&n| dijkstra(&walk_adj, n)).collect();
        let stop_nodes = vec![1u32, 2, 3, 4];
        let ns = stop_nodes.len();
        let stop_walk: Vec<Vec<(u32, f32)>> = (0..ns as u32).map(|i| vec![(i, 0f32)]).collect();
        let door_stops = vec![vec![(0u32, 100f32), (1, 200.)], vec![(3u32, 100f32), (2, 200.)]];
        let mk = |id: &str, stops: Vec<u32>, sched: Vec<f64>, runs: Vec<u32>| MmLine {
            id: id.into(), stops, tags: vec![0], leg_m: vec![100.], dep: vec![0., sched[1]], sched, capacity: 2, dwell: 0., board: 0., alight: 0., runs, detour: vec![None], closed: vec![Vec::new()],
        };
        let lines = vec![mk("A", vec![0, 1], vec![0., 60.], vec![0, 1]), mk("B", vec![1, 3], vec![0., 120.], vec![2]), mk("C", vec![0, 3], vec![0., 500.], vec![3])];
        let run_line = vec![0u32, 0, 1, 2];
        let run_dep = vec![100., 400., 200., 90.];
        let mut conns = Vec::new();
        for (r, (&l, &t0)) in run_line.iter().zip(&run_dep).enumerate() {
            let line = &lines[l as usize];
            conns.push(Conn { dep: t0, arr: t0 + line.sched[1], from: line.stops[0], to: line.stops[1], run: r as u32, pos: 0 });
        }
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)));
        MmNet {
            identity: "test".into(), service: "test".into(), xy: (0..nn).map(|i| [i as f64 * 140., 0.]).collect(), door_node, door_block: vec!["a".into(), "b".into()],
            block_door: HashMap::new(), walk_door, bike_from: vec![vec![0.; nn]; 2], bike_to: vec![vec![0.; nn]; 2], lines, run_line, run_dep, stop_nodes, stop_walk, door_stops,
            conns, walk_max_crow: 1500., access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns],
            rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns], abest: vec![0.; ns], astamp: vec![0; ns], egress_w: vec![0.; ns],
            estamp: vec![0; ns], trip_in: vec![0; 4], tstamp: vec![0; 4], stamp: 0, node_out: vec![Vec::new(); nn], node_in: vec![Vec::new(); nn],
        }
    }

    /// Review finding (multimodal round): stops O1 = 0, F = 1, S2 = 2, O2 = 3, X = 4; line A
    /// O1 -> F (dep 100, arr 500), optional line B O2 -> X (dep 50, arr 200); walks F -> S2 100 s
    /// and X -> F 100 s; the destination door is 50 s from S2. With B, F is first reached on foot
    /// from X (300 s); the itinerary A + walk F -> S2 must still be found and extracted.
    fn walk_after_walk_net(with_b: bool) -> MmNet {
        let ns = 5usize;
        let mk = |id: &str, stops: Vec<u32>, sched: Vec<f64>, runs: Vec<u32>| MmLine {
            id: id.into(), stops, tags: vec![0], leg_m: vec![100.], dep: vec![0., sched[1]], sched, capacity: 2, dwell: 0., board: 0., alight: 0., runs, detour: vec![None], closed: vec![Vec::new()],
        };
        let mut lines = vec![mk("A", vec![0, 1], vec![0., 400.], vec![0])];
        let (mut run_line, mut run_dep) = (vec![0u32], vec![100.]);
        if with_b {
            lines.push(mk("B", vec![3, 4], vec![0., 150.], vec![1]));
            run_line.push(1);
            run_dep.push(50.);
        }
        let mut conns = Vec::new();
        for (r, (&l, &t0)) in run_line.iter().zip(&run_dep).enumerate() {
            let line = &lines[l as usize];
            conns.push(Conn { dep: t0, arr: t0 + line.sched[1], from: line.stops[0], to: line.stops[1], run: r as u32, pos: 0 });
        }
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)));
        let mut stop_walk: Vec<Vec<(u32, f32)>> = (0..ns as u32).map(|i| vec![(i, 0f32)]).collect();
        stop_walk[1].push((2, 100.));
        stop_walk[4].push((1, 100.));
        let nr = run_line.len();
        MmNet {
            identity: "test".into(), service: "test".into(), xy: vec![[0., 0.]; ns], door_node: vec![0, 2], door_block: vec!["o".into(), "d".into()],
            block_door: HashMap::new(), walk_door: vec![vec![0.; ns]; 2], bike_from: vec![vec![0.; ns]; 2], bike_to: vec![vec![0.; ns]; 2], lines, run_line, run_dep,
            stop_nodes: (0..ns as u32).collect(), stop_walk, door_stops: vec![vec![(0, 0.), (3, 0.)], vec![(2, 50.)]], conns, walk_max_crow: 1500., access_max: 900.,
            transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns],
            abest: vec![0.; ns], astamp: vec![0; ns],
            egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns], node_in: vec![Vec::new(); ns],
        }
    }

    #[test]
    fn itinerary_with_a_walk_after_a_ride_survives_a_better_walk_label() {
        for with_b in [false, true] {
            let mut n = walk_after_walk_net(with_b);
            let p = n.plan(&[(0, 100.), (3, 50.)], 1, 50., None).unwrap_or_else(|| panic!("itinerary lost (line B present: {with_b})"));
            assert_eq!(p.rides, vec![(0, 0, 1, 50.)], "line B present: {with_b}");
            assert_eq!(p.walk_last, 150.);
            assert!((p.arrival - 650.).abs() < 1e-9);
        }
    }

    /// Two stops S = 0 and T = 1, one-stop lines S -> T: `lines` = (ride time, departures); the
    /// destination door (index 1) is `egress` s from T; door 0 is at S.
    fn two_stop_net(lines: &[(f64, Vec<f64>)], egress: f32) -> MmNet {
        let ns = 2usize;
        let (mut ls, mut run_line, mut run_dep) = (Vec::new(), Vec::new(), Vec::new());
        for (i, (ride, deps)) in lines.iter().enumerate() {
            let runs: Vec<u32> = (0..deps.len()).map(|k| (run_line.len() + k) as u32).collect();
            for &t in deps {
                run_line.push(i as u32);
                run_dep.push(t);
            }
            ls.push(MmLine {
                id: format!("L{i}"), stops: vec![0, 1], tags: vec![0], leg_m: vec![100.], dep: vec![0., *ride], sched: vec![0., *ride],
                capacity: 2, dwell: 0., board: 0., alight: 0., runs, detour: vec![None], closed: vec![Vec::new()],
            });
        }
        let mut conns: Vec<Conn> = run_line
            .iter()
            .zip(&run_dep)
            .enumerate()
            .map(|(r, (&l, &t0))| Conn { dep: t0, arr: t0 + ls[l as usize].sched[1], from: 0, to: 1, run: r as u32, pos: 0 })
            .collect();
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)));
        let nr = run_line.len();
        MmNet {
            identity: "test".into(), service: "test".into(), xy: vec![[0., 0.]; ns], door_node: vec![0, 1], door_block: vec!["o".into(), "d".into()],
            block_door: HashMap::new(), walk_door: vec![vec![0.; ns]; 2], bike_from: vec![vec![0.; ns]; 2], bike_to: vec![vec![0.; ns]; 2], lines: ls, run_line, run_dep,
            stop_nodes: vec![0, 1], stop_walk: vec![vec![(0, 0.)], vec![(1, 0.)]], door_stops: vec![vec![(0, 0.)], vec![(1, egress)]], conns, walk_max_crow: 1500.,
            access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns],
            rstamp: vec![0; ns], abest: vec![0.; ns], astamp: vec![0; ns], egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns],
            node_in: vec![Vec::new(); ns],
        }
    }

    /// Second review (multimodal round): line L0 leaves S at 100 (ride 100 s), line L1 at 150 (ride
    /// 200 s); the door is 50 s from T. A person replanning at S at 100 after L0's run has left must
    /// take L1 (arrival 400), not the departed run (arrival 250).
    #[test]
    fn replan_at_a_stop_skips_runs_that_already_left_it() {
        let mut n = two_stop_net(&[(100., vec![100.]), (200., vec![150.])], 50.);
        let free = n.plan(&[(0, 100.)], 1, 100., None).expect("itinerary");
        assert_eq!((free.rides[0].0, free.arrival), (0, 250.));
        let passed = |r: u32, _k: u16| r == 0;
        let p = n.plan(&[(0, 100.)], 1, 100., Some((0, &passed))).expect("the later line remains");
        assert_eq!((p.rides[0].0, p.arrival), (1, 400.));
        let both = |_r: u32, _k: u16| true;
        assert!(n.plan(&[(0, 100.)], 1, 100., Some((0, &both))).is_none(), "every run has left");
    }

    /// Second review: a ride ending at a stop first reached on foot from the origin (its earliest
    /// label is the access walk) still ends an itinerary there: sources S at 50 and T at 100, line
    /// S -> T at 60 (ride 100 s), the door 60 s from T: arrival 220 after one ride.
    #[test]
    fn egress_at_a_stop_with_an_access_label() {
        let mut n = two_stop_net(&[(100., vec![60.])], 60.);
        let p = n.plan(&[(0, 50.), (1, 100.)], 1, 0., None).expect("itinerary");
        assert_eq!(p.rides, vec![(0, 0, 1, 50.)]);
        assert_eq!(p.walk_last, 60.);
        assert!((p.arrival - 220.).abs() < 1e-9);
        // one-to-all from door 0 (S at 0 s walk) at 0: ride at 60 -> T at 160, door 1 at 220
        let all = n.transit_all(0, 0., 7200.);
        assert!((all[1] - 220.).abs() < 1e-9, "one-to-all {}", all[1]);
    }

    #[test]
    fn timetable_plan_transfer_egress_and_no_service() {
        let mut n = net();
        let src: Vec<(u32, f64)> = n.door_stops[0].iter().map(|&(s, w)| (s, w as f64)).collect();
        // Walk 100 s to stop 1, A at 100 -> 160 at stop 2, B at 200 -> 320 at stop 4, walk 100 s.
        let p = n.plan(&src, 1, 0., None).expect("itinerary");
        assert_eq!(p.rides, vec![(0, 0, 1, 100.), (1, 0, 1, 0.)]);
        assert_eq!(p.walk_last, 100.);
        assert!((p.arrival - 420.).abs() < 1e-9);
        // After A's last useful run and B's only run: no itinerary (C left at 90).
        let late: Vec<(u32, f64)> = n.door_stops[0].iter().map(|&(s, w)| (s, 300. + w as f64)).collect();
        assert!(n.plan(&late, 1, 300., None).is_none());
        // Before A, C (dep 90) is reachable only if at stop 1 by 90: from t=-20 the walk ends at 80.
        let early: Vec<(u32, f64)> = n.door_stops[0].iter().map(|&(s, w)| (s, -20. + w as f64)).collect();
        let q = n.plan(&early, 1, -20., None).expect("itinerary");
        // C arrives at stop 4 at 590 (walk to door 690); A+B gives 420: the earlier arrival wins.
        assert!((q.arrival - 420.).abs() < 1e-9);
        // One-to-all: door 1 at 420 s; door 0 itself only by riding A to stop 2 and walking back.
        let all = n.transit_all(0, 0., 7200.);
        assert!((all[1] - 420.).abs() < 1e-9 && (all[0] - 360.).abs() < 1e-9);
    }
}

impl<'a> QimEngine<'a> {
    /// Person-trip table of the multimodal layer (one row per created person trip):
    /// id, leg, parent leg (-1 outward), mode, purpose, origin block, destination block, release,
    /// access, egress, status, reason, completion, wait, denied, replans, rides in the final plan,
    /// planned arrival at the destination door node.
    pub(crate) fn mm_trips_csv(&self) -> String {
        let Some(mm) = self.mm.as_ref() else { return String::new() };
        const STATUS: [&str; 7] = ["pending", "moving", "waiting", "onboard", "completed", "unreachable", "stranded"];
        let mut s = String::from("id,leg,parent,mode,purpose,origin,destination,release,access,egress,status,reason,complete,wait,denied,replans,rides,planned_arrival\n");
        let block = |d: u32| if d == u32::MAX { "" } else { mm.net.door_block[d as usize].as_str() };
        for (i, t) in mm.trips.iter().enumerate() {
            let parent = self.legs[t.leg as usize].2.map_or(-1i64, |p| p as i64);
            let purpose = mm.purposes.get(mm.leg_purpose[t.leg as usize] as usize).map_or("", |x| x.trim_matches('"'));
            s.push_str(&format!(
                "{i},{},{parent},{},{purpose},{},{},{:.3},{:.3},{:.3},{},{},{:.3},{:.3},{},{},{},{:.3}\n",
                t.leg, MODE_NAMES[t.mode as usize], block(t.origin), block(t.dest), t.release, t.access, t.egress,
                STATUS[t.status as usize], REASONS[t.reason as usize], t.complete, t.wait, t.denied, t.replans, t.plan.len(), t.sched_arr
            ));
        }
        s
    }

    /// Complete per-request transit cause export (outward + paired return requests, 1 row per request).
    pub(crate) fn mm_trip_causes_json(&self, binding: &serde_json::Value) -> CoreResult<serde_json::Value> {
        let Some(mm) = self.mm.as_ref() else {
            return Err(bad("METROFLOW_QIM_TRIP_CAUSES requires multimodal layer"));
        };
        let obs_vec = mm
            .cause_obs
            .as_ref()
            .ok_or_else(|| bad("trip cause side-table not initialized"))?;
        let block = |d: u32| -> &str {
            if d == u32::MAX { "" } else { mm.net.door_block[d as usize].as_str() }
        };
        let nearest_stop_walk = |d: u32| -> f64 {
            if d == u32::MAX {
                return f64::INFINITY;
            }
            mm.net
                .stop_nodes
                .iter()
                .map(|&sn| mm.net.walk_door[d as usize][sn as usize] as f64)
                .fold(f64::INFINITY, f64::min)
        };
        let line_id = |li: u32| -> serde_json::Value {
            mm.net
                .lines
                .get(li as usize)
                .map_or(serde_json::Value::Null, |l| serde_json::json!(l.id))
        };
        let opt_f = |x: f64| -> serde_json::Value {
            if x.is_finite() { serde_json::json!(x) } else { serde_json::Value::Null }
        };
        let opt_u = |x: u32| -> serde_json::Value {
            if x == u32::MAX { serde_json::Value::Null } else { serde_json::json!(x) }
        };
        let missed_str = |m: u8| -> &'static str {
            match m {
                1 => "queued_when_last_run_left",
                2 => "arrived_after_last_run_left",
                _ => "none",
            }
        };

        let mut rows = Vec::with_capacity(mm.requested[MODE_TRANSIT as usize] as usize);
        for (i, t) in mm.trips.iter().enumerate() {
            if t.mode != MODE_TRANSIT {
                continue;
            }
            let obs = obs_vec[i];
            let parent_leg = self.legs[t.leg as usize].2;
            let (direction, req_id, out_leg) = match parent_leg {
                None => ("outward", format!("out:{}:{}", t.leg, obs.outward_slot), t.leg),
                Some(p) => ("return", format!("ret:{}:{}:{}", p, t.leg, obs.outward_slot), p as u32),
            };
            let terminal = match (t.status, t.reason) {
                (ST_DONE, _) => "completed",
                (ST_UNREACHABLE, _) => "unreachable_outward",
                (ST_STRANDED, R_NO_ITINERARY_LEFT) => "stranded_no_itinerary_left",
                (ST_STRANDED, R_REPLAN_LIMIT) => "stranded_replan_limit",
                (ST_STRANDED, _) => "stranded_other",
                (ST_WAITING, _) => "waiting_end",
                (ST_ONBOARD, _) => "on_board_end",
                (ST_MOVING, _) => "walking_end",
                _ => "pending_end",
            };
            let purpose = mm
                .purposes
                .get(mm.leg_purpose[t.leg as usize] as usize)
                .map_or("", |x| x.trim_matches('"'));
            let ow = nearest_stop_walk(t.origin);
            let dw = nearest_stop_walk(t.dest);
            rows.push(serde_json::json!({
                "request_id": req_id,
                "direction": direction,
                "outward_leg": out_leg,
                "leg": t.leg,
                "outward_slot": obs.outward_slot,
                "return_slot": if parent_leg.is_some() { serde_json::json!(obs.return_slot) } else { serde_json::Value::Null },
                "trip_id": i,
                "parent_trip_id": if obs.parent_trip_id >= 0 { serde_json::json!(obs.parent_trip_id) } else { serde_json::Value::Null },
                "purpose": purpose,
                "origin_door": opt_u(t.origin),
                "dest_door": opt_u(t.dest),
                "origin_block": block(t.origin),
                "dest_block": block(t.dest),
                "origin_nearest_stop_walk_s": opt_f(ow),
                "dest_nearest_stop_walk_s": opt_f(dw),
                "origin_gt_900s": ow > mm.net.access_max,
                "dest_gt_900s": dw > mm.net.access_max,
                "release_s": opt_f(t.release),
                "complete_s": opt_f(t.complete),
                "wait_s": t.wait,
                "terminal_status": terminal,
                "reason": REASONS[t.reason as usize],
                "denied_total": t.denied,
                "replans": t.replans,
                "rides_planned": t.plan.len(),
                "first_denied_t_s": opt_f(obs.first_denied_t),
                "first_denied_line": line_id(obs.first_denied_line),
                "first_denied_stop_pos": if obs.first_denied_line == u32::MAX { serde_json::Value::Null } else { serde_json::json!(obs.first_denied_pos) },
                "first_denied_stop_node": opt_u(obs.first_denied_stop),
                "first_denied_run": opt_u(obs.first_denied_run),
                "last_run_missed_mode": missed_str(obs.missed_mode),
                "last_run_t_s": opt_f(obs.last_run_t),
                "last_run_line": line_id(obs.last_run_line),
                "last_run_stop_pos": if obs.last_run_line == u32::MAX { serde_json::Value::Null } else { serde_json::json!(obs.last_run_pos) },
                "last_run_stop_node": opt_u(obs.last_run_stop),
                "last_run_id": opt_u(obs.last_run_id),
                "replan_fail_t_s": opt_f(obs.replan_fail_t),
                "replan_fail_line": line_id(obs.replan_fail_line),
                "replan_fail_stop_pos": if obs.replan_fail_line == u32::MAX { serde_json::Value::Null } else { serde_json::json!(obs.replan_fail_pos) },
                "replan_fail_stop_node": opt_u(obs.replan_fail_stop),
                "replan_fail_ride_idx": if obs.replan_fail_line == u32::MAX { serde_json::Value::Null } else { serde_json::json!(obs.replan_fail_ride_idx) },
            }));
            if parent_leg.is_none() && t.status != ST_DONE {
                for &child in &self.children[t.leg as usize] {
                    let (cmd, cod, cdd, _, _) = mm.leg_mm[child as usize];
                    if cmd != MODE_TRANSIT {
                        continue;
                    }
                    let terminal_ret = if t.status == ST_UNREACHABLE {
                        "unreachable_paired_return"
                    } else {
                        "uncreated_return_of_unfinished_outward"
                    };
                    let cow = nearest_stop_walk(cod);
                    let cdw = nearest_stop_walk(cdd);
                    let cpurp = mm
                        .purposes
                        .get(mm.leg_purpose[child as usize] as usize)
                        .map_or("", |x| x.trim_matches('"'));
                    rows.push(serde_json::json!({
                        "request_id": format!("ret:{}:{}:{}", t.leg, child, obs.outward_slot),
                        "direction": "return",
                        "outward_leg": t.leg,
                        "leg": child,
                        "outward_slot": obs.outward_slot,
                        "return_slot": serde_json::Value::Null,
                        "trip_id": serde_json::Value::Null,
                        "parent_trip_id": i,
                        "purpose": cpurp,
                        "origin_door": opt_u(cod),
                        "dest_door": opt_u(cdd),
                        "origin_block": block(cod),
                        "dest_block": block(cdd),
                        "origin_nearest_stop_walk_s": opt_f(cow),
                        "dest_nearest_stop_walk_s": opt_f(cdw),
                        "origin_gt_900s": cow > mm.net.access_max,
                        "dest_gt_900s": cdw > mm.net.access_max,
                        "release_s": serde_json::Value::Null,
                        "complete_s": serde_json::Value::Null,
                        "wait_s": 0.0,
                        "terminal_status": terminal_ret,
                        "reason": REASONS[t.reason as usize],
                        "denied_total": 0,
                        "replans": 0,
                        "rides_planned": 0,
                        "first_denied_t_s": serde_json::Value::Null,
                        "first_denied_line": serde_json::Value::Null,
                        "first_denied_stop_pos": serde_json::Value::Null,
                        "first_denied_stop_node": serde_json::Value::Null,
                        "first_denied_run": serde_json::Value::Null,
                        "last_run_missed_mode": "none",
                        "last_run_t_s": serde_json::Value::Null,
                        "last_run_line": serde_json::Value::Null,
                        "last_run_stop_pos": serde_json::Value::Null,
                        "last_run_stop_node": serde_json::Value::Null,
                        "last_run_id": serde_json::Value::Null,
                        "replan_fail_t_s": serde_json::Value::Null,
                        "replan_fail_line": serde_json::Value::Null,
                        "replan_fail_stop_pos": serde_json::Value::Null,
                        "replan_fail_stop_node": serde_json::Value::Null,
                        "replan_fail_ride_idx": serde_json::Value::Null,
                    }));
                }
            }
        }
        if rows.len() as u64 != mm.requested[MODE_TRANSIT as usize] {
            return Err(bad(format!(
                "trip cause export count {} != transit requested {}",
                rows.len(),
                mm.requested[MODE_TRANSIT as usize]
            )));
        }
        Ok(serde_json::json!({
            "schema": "metroflow_qim_trip_causes_v1",
            "binding": binding,
            "access_walk_max_s": mm.net.access_max,
            "requested_transit": mm.requested[MODE_TRANSIT as usize],
            "requests": rows,
        }))
    }
}

impl<'a> QimEngine<'a> {
    /// Totals of the multimodal person ledger for the engine's top-level report: [requested
    /// (walk, bike, transit), released, completed, unreachable (decided and implied returns),
    /// model-unsupported requested, runs started, runs completed, boardings, alightings].
    pub(crate) fn mm_ledger_totals(&self) -> Option<[u64; 9]> {
        let mm = self.mm.as_ref()?;
        let req = mm.requested[0] + mm.requested[1] + mm.requested[2];
        let rel = mm.trips.iter().filter(|x| x.mode != MODE_UNSUPPORTED && x.status != ST_PENDING).count() as u64;
        let done = mm.trips.iter().filter(|x| x.status == ST_DONE).count() as u64;
        let decided = mm.trips.iter().filter(|x| x.status == ST_UNREACHABLE).count() as u64;
        let implied: u64 = mm
            .trips
            .iter()
            .filter(|x| x.status == ST_UNREACHABLE && self.legs[x.leg as usize].2.is_none())
            .map(|x| self.children[x.leg as usize].iter().filter(|&&c| mm.leg_mm[c as usize].0 < MODE_UNSUPPORTED).count() as u64)
            .sum();
        let runs_done = mm.runs.iter().filter(|r| r.done).count() as u64;
        Some([req, rel, done, decided + implied, mm.requested[3], mm.counters[8], runs_done, mm.counters[0], mm.counters[1]])
    }

    /// Persons by state at the current time (restart census): on board, waiting at a stop (of which
    /// at a transfer stop, after at least one ride), walking or cycling, completed; runs active.
    pub(crate) fn mm_census(&self) -> serde_json::Value {
        let Some(mm) = self.mm.as_ref() else { return serde_json::Value::Null };
        let c = |s: u8| mm.trips.iter().filter(|t| t.status == s).count();
        let transfer_wait = mm.trips.iter().filter(|t| t.status == ST_WAITING && t.k > 0).count();
        let active = mm.runs.iter().filter(|r| (r.next > 0 || (self.cfg.live_transfers && r.open_at.is_finite())) && !r.done).count();
        let mut census = serde_json::json!({"on_board": c(ST_ONBOARD), "waiting": c(ST_WAITING), "waiting_at_transfer": transfer_wait,
            "walking_or_cycling": c(ST_MOVING), "completed": c(ST_DONE), "runs_active": active});
        if self.cfg.live_transfers { census["open_visits"] = serde_json::json!(mm.runs.iter().filter(|r| r.open_at.is_finite()).count()); }
        census
    }
}
