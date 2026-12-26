//! Dynamic route choice for QIM car trips (qim-engine-v2, spec `routing=dynamic`).
//!
//! Information. The cost of link (cell) l is c_l = f_l + d_l, with f_l the manifest's free
//! route cost (length / link speed, the original router's free time, so that the registry routes
//! stay optimal in free flow) and d_l = max(o_l, r_l / mu_l): o_l is an exponentially weighted mean
//! (weight 1/2 per refresh) of the delays observed by vehicles that left l since the previous
//! refresh (exit time - entry time - the vehicle class's free traversal time on l, i.e. length over
//! the class speed capped by the link speed; zero in free flow; kept while vehicles wait at the
//! stop line and none left), r_l the vehicles waiting at l's stop line now and mu_l the discharge
//! rate of the movement of l's head: the smaller of l's sending rate (capacity factor in force,
//! replica scale, green share) and the receiving rate of the head's next cell. d_l is at least the
//! head's current wait and, when the head's next cell is closed, the time until it reopens. Costs
//! are refreshed every `update_s` seconds from the current and past road state only; no future
//! simulation state is read. Closures (factor 0) are announced schedule information: a path waits
//! at a link's entry and at its exit while the link is closed (the road zeroes both rates);
//! during a closure the queue term uses the nominal factor, so no later window is read before it
//! is in force. With costs frozen between refreshes and closure waits, the arrival time t + c(t) is
//! nondecreasing in t (FIFO), so label setting by arrival time (Dijkstra) gives the
//! time-dependent shortest path exactly. Between refreshes the snapshot
//! function may violate FIFO (a cost may fall by more than the refresh period); such drops are
//! counted and reported, not used.
//!
//! Choice. A car keeps its first link (origin), its last link (destination) and the links it
//! has travelled. At departure, and on entering a link (en route: the turn is taken at the
//! link's downstream intersection, after the driver has seen the link), it is offered the
//! time-dependent shortest remainder that avoids the nodes already visited. It switches only
//! when the expected delay on its planned remainder is at least `abs_gain` and the gain is at
//! least max(`rel_gain` x remaining cost, `abs_gain`); at most `max_switch` en-route switches,
//! `min_gap_s` apart. Ties are broken by arrival time, then link index. Freight tours and buses
//! keep their routes. This is reactive route choice with lagged information, not a dynamic user
//! equilibrium, and demand (departure times, destinations) is fixed.
use super::*;

/// Parameters of dynamic route choice.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoutingSpec {
    pub update_s: f64,
    pub rel_gain: f64,
    pub abs_gain: f64,
    pub max_switch: u32,
    pub min_gap_s: f64,
    pub enroute: bool,
    pub adaptive: Option<MemoryConfig>,
    /// Opt-in causal released-storage spillback-aware damped routing (`route_spillback=causal`).
    pub spillback: bool,
    /// Opt-in upstream candidate en-route mode (`route_spillback=causal_upstream`).
    pub spillback_upstream: bool,
    /// Enable driver-cohort hysteresis/dispersion (`enroute_hyst=on|off`, default `true`).
    pub enroute_hyst: bool,
    /// Enable Gate C per-window global rate cap (`enroute_cap=on|off`, default `true`).
    pub enroute_cap: bool,
    /// Enable departure-time switching (`dep_route=on|off`, default `true`).
    pub dep_route: bool,
}
impl Default for RoutingSpec {
    fn default() -> Self {
        Self {
            update_s: 60.,
            rel_gain: 0.15,
            abs_gain: 60.,
            max_switch: 2,
            min_gap_s: 300.,
            enroute: true,
            adaptive: None,
            spillback: false,
            spillback_upstream: false,
            enroute_hyst: true,
            enroute_cap: true,
            dep_route: true,
        }
    }
}
impl RoutingSpec {
    pub(crate) fn valid(&self) -> bool {
        self.update_s.is_finite()
            && self.update_s > 0.
            && self.rel_gain.is_finite()
            && self.rel_gain >= 0.
            && self.abs_gain.is_finite()
            && self.abs_gain > 0.
            && self.min_gap_s.is_finite()
            && self.min_gap_s >= 0.
            && self.max_switch <= 64
            && self.adaptive.is_none_or(|c| InternalState::new(c).is_ok() && self.max_switch==2 && self.min_gap_s==300.)
            && (!self.spillback || self.adaptive.is_some())
            && (!self.spillback_upstream || self.spillback)
            && ((self.enroute_hyst && self.enroute_cap && self.dep_route) || self.adaptive.is_some())
    }
    pub(crate) fn canonical(&self) -> String {
        format!(
            "routing=dynamic;route_update={};route_rel={};route_abs={};route_max={};route_gap={};enroute={}",
            self.update_s,
            self.rel_gain,
            self.abs_gain,
            self.max_switch,
            self.min_gap_s,
            if self.enroute { "on" } else { "off" }
        ) + &self.adaptive.map_or(String::new(), |c| format!(";adaptive={};activity_tau={};activity_kappa={};info_latency={};policy_seed={}",match c.mode{MemoryMode::Finite=>"finite",MemoryMode::Instant=>"instant",MemoryMode::Frozen=>"frozen"},c.tau_s,c.kappa,c.latency_s,c.seed))
          + if self.spillback_upstream { ";route_spillback=causal_upstream" } else if self.spillback { ";route_spillback=causal" } else { "" }
          + if !self.enroute_hyst { ";enroute_hyst=off" } else { "" }
          + if !self.enroute_cap { ";enroute_cap=off" } else { "" }
          + if !self.dep_route { ";dep_route=off" } else { "" }
    }
    pub(crate) fn identity(&self) -> String {
        format!(
            "+route-dyn-u{}-r{}-a{}-m{}-g{}{}",
            self.update_s,
            self.rel_gain,
            self.abs_gain,
            self.max_switch,
            self.min_gap_s,
            if self.enroute { "" } else { "-departure-only" }
        ) + &self.adaptive.map_or(String::new(), |_|format!("+adaptive-v1-{}", self.canonical()))
          + if self.spillback_upstream { "+spillback-causal-upstream-v1" } else if self.spillback { "+spillback-causal-v1" } else { "" }
          + if !self.enroute_hyst { "+no-hyst" } else { "" }
          + if !self.enroute_cap { "+no-cap" } else { "" }
          + if !self.dep_route { "+no-dep" } else { "" }
    }
    fn wire_flags(&self) -> u64 {
        ((self.max_switch as u64) << 1)
            | self.enroute as u64
            | ((self.spillback as u64) << 16)
            | ((self.spillback_upstream as u64) << 17)
            | ((!self.enroute_hyst as u64) << 18)
            | ((!self.enroute_cap as u64) << 19)
            | ((!self.dep_route as u64) << 20)
    }
}

/// Per-search mutable workspace for `QimRouter` Dijkstra queries.
/// Parallel read-only observers allocate only this lightweight scratch per worker
/// instead of cloning the immutable network tables in `QimRouter`.
#[derive(Default)]
pub(crate) struct QimSearchScratch {
    dist: Vec<f64>,
    pred: Vec<u32>,
    seen: Vec<u32>,
    done: Vec<u32>,
    ban: Vec<u32>,
    heap: BinaryHeap<Reverse<(u64, u32)>>,
    sid: u32,
}

impl QimSearchScratch {
    fn new(cells: usize, nodes: usize) -> Self {
        Self {
            dist: vec![0.; cells],
            pred: vec![u32::MAX; cells],
            seen: vec![0; cells],
            done: vec![0; cells],
            ban: vec![0; nodes],
            heap: BinaryHeap::new(),
            sid: 0,
        }
    }
    fn next_search(&mut self) -> u32 {
        self.sid = self.sid.wrapping_add(1);
        if self.sid == 0 {
            self.seen.iter_mut().for_each(|x| *x = 0);
            self.done.iter_mut().for_each(|x| *x = 0);
            self.ban.iter_mut().for_each(|x| *x = 0);
            self.sid = 1;
        }
        self.sid
    }
}

/// Static routing tables rebuilt from the manifest (cell index = link index).
pub(crate) struct QimRouter {
    pub tail: Vec<u32>,
    pub head: Vec<u32>,
    pub succ: Vec<Vec<u32>>,
    pub free: Vec<f64>,
    pub send: Vec<f64>,
    pub share: Vec<f64>,
    pub windows: Vec<Vec<(f64, f64, f64)>>,
    pub nodes: Vec<String>,
    pub length: Vec<f64>,
    pub vlink: Vec<f64>,
    pub vclass: Vec<f64>,
    pub recv: Vec<f64>,
    pub storage: Vec<f64>,
    pub footprint: Vec<f64>,
    pub(crate) bus_only_from: Option<usize>,
    pub(crate) ablate_c07: bool,
    scratch: QimSearchScratch,
}

impl QimRouter {
    pub(crate) fn from_manifest(m: &serde_json::Value) -> CoreResult<Self> {
        let st = &m["static"];
        let get = |k: &str| st.get(k).cloned().ok_or_else(|| bad(format!("manifest static.{k} missing")));
        let links: Vec<String> = serde_json::from_value(get("link_ids")?).map_err(|e| bad(e.to_string()))?;
        let arcs: Vec<(String, String, String)> = serde_json::from_value(get("route_arcs")?).map_err(|e| bad(e.to_string()))?;
        let costs: Vec<(String, f64)> = serde_json::from_value(get("route_costs")?).map_err(|e| bad(e.to_string()))?;
        let turns: Vec<(String, String)> = serde_json::from_value(get("allowed_turns")?).map_err(|e| bad(e.to_string()))?;
        let groups: Vec<Vec<f64>> = serde_json::from_value(get("groups")?).map_err(|e| bad(e.to_string()))?;
        let signals: Vec<Option<(f64, f64, f64)>> = serde_json::from_value(get("signals")?).map_err(|e| bad(e.to_string()))?;
        let windows: Vec<(usize, f64, f64, f64)> = serde_json::from_value(get("windows")?).map_err(|e| bad(e.to_string()))?;
        let classes: Vec<Vec<f64>> = serde_json::from_value(get("classes")?).map_err(|e| bad(e.to_string()))?;
        let vclass: Vec<f64> = classes.iter().map(|k| k.first().copied().unwrap_or(f64::INFINITY)).collect();
        let footprint: Vec<f64> = classes.iter().map(|k| k.get(12).copied().unwrap_or(0.)).collect();
        let n = links.len();
        if groups.len() != n || signals.len() != n {
            return Err(bad("QIM router: link, group and signal counts differ"));
        }
        let index: HashMap<&str, usize> = links.iter().enumerate().map(|(i, x)| (x.as_str(), i)).collect();
        let mut node_index: HashMap<String, u32> = HashMap::new();
        let mut nodes: Vec<String> = Vec::new();
        let mut node = |s: &str| -> u32 {
            if let Some(&k) = node_index.get(s) {
                return k;
            }
            let k = nodes.len() as u32;
            nodes.push(s.to_string());
            node_index.insert(s.to_string(), k);
            k
        };
        let (mut tail, mut head) = (vec![u32::MAX; n], vec![u32::MAX; n]);
        for (l, a, b) in &arcs {
            let i = *index.get(l.as_str()).ok_or_else(|| bad("QIM router: route arc of an unknown link"))?;
            tail[i] = node(a);
            head[i] = node(b);
        }
        if tail.iter().chain(head.iter()).any(|&x| x == u32::MAX) {
            return Err(bad("QIM router: link without a route arc"));
        }
        let mut free = vec![f64::NAN; n];
        for (l, c) in &costs {
            let i = *index.get(l.as_str()).ok_or_else(|| bad("QIM router: route cost of an unknown link"))?;
            if !(c.is_finite() && *c >= 0.) {
                return Err(bad("QIM router: route cost must be finite and nonnegative"));
            }
            free[i] = *c;
        }
        if free.iter().any(|x| x.is_nan()) {
            return Err(bad("QIM router: link without a route cost"));
        }
        let mut succ = vec![Vec::new(); n];
        for (a, b) in &turns {
            let (i, j) = (
                *index.get(a.as_str()).ok_or_else(|| bad("QIM router: turn from an unknown link"))?,
                *index.get(b.as_str()).ok_or_else(|| bad("QIM router: turn to an unknown link"))?,
            );
            if head[i] != tail[j] {
                return Err(bad("QIM router: allowed turn between links that do not meet"));
            }
            succ[i].push(j as u32);
        }
        for s in succ.iter_mut() {
            s.sort_unstable();
            s.dedup();
        }
        let send: Vec<f64> = groups.iter().map(|g| g[3]).collect();
        let share: Vec<f64> = signals
            .iter()
            .map(|s| s.map_or(1.0, |(c, g, _)| if c > 0. { (g / c).clamp(0., 1.) } else { 1.0 }))
            .collect();
        let mut per = vec![Vec::new(); n];
        for &(c, a, b, f) in &windows {
            if c >= n {
                return Err(bad("QIM router: window of an unknown cell"));
            }
            per[c].push((a, b, f));
        }
        let nn = nodes.len();
        let length: Vec<f64> = groups.iter().map(|g| g[0]).collect();
        let vlink: Vec<f64> = groups.iter().map(|g| g[1]).collect();
        let recv: Vec<f64> = groups.iter().map(|g| g[2]).collect();
        let storage: Vec<f64> = groups.iter().map(|g| g[4]).collect();
        Ok(Self {
            tail,
            head,
            succ,
            free,
            send,
            share,
            windows: per,
            nodes,
            length,
            vlink,
            vclass,
            recv,
            storage,
            footprint,
            bus_only_from: None,
            ablate_c07: super::ablate_c07(),
            scratch: QimSearchScratch::new(n, nn),
        })
    }
    /// Allocate lightweight search-only scratch buffers for a parallel read-only observer
    /// worker that borrows `&QimRouter` without cloning graph tables.
    pub(crate) fn new_scratch(&self) -> QimSearchScratch {
        QimSearchScratch::new(self.free.len(), self.nodes.len())
    }
    pub(crate) fn cells(&self) -> usize {
        self.free.len()
    }
    /// Free traversal time of class k on cell c (class speed capped by the link speed, the road's
    /// free motion); observed delays are measured against it.
    pub(crate) fn free_time(&self, c: usize, k: usize) -> f64 {
        let v = self.vclass.get(k).copied().unwrap_or(f64::INFINITY).min(self.vlink[c]);
        if v > 0. && v.is_finite() { self.length[c] / v } else { self.free[c] }
    }
    /// Capacity factor of cell c at time t (product of the windows in force).
    pub(crate) fn factor(&self, c: usize, t: f64) -> f64 {
        self.windows[c].iter().filter(|w| w.0 <= t && t < w.1).fold(1.0, |a, w| a * w.2)
    }
    /// Waiting time at the upstream end of cell c for a vehicle arriving at t while an
    /// announced closure (factor 0) is in force; 0 when the cell is open.
    pub(crate) fn closure_wait(&self, c: usize, t: f64) -> f64 {
        if self.windows[c].is_empty() {
            return 0.;
        }
        let mut x = t;
        for _ in 0..64 {
            match self.windows[c].iter().filter(|w| w.2 <= 0. && w.0 <= x && x < w.1).map(|w| w.1).fold(None, |m: Option<f64>, e| Some(m.map_or(e, |y| y.max(e)))) {
                Some(e) => x = e,
                None => break,
            }
        }
        x - t
    }
    /// Capacity factor in force at t, or the nominal factor 1 during a closure (no later window is
    /// read before it is in force; the closure itself enters through `closure_wait`).
    fn factor_open(&self, c: usize, t: f64) -> f64 {
        let f = self.factor(c, t);
        if f > 0. { f } else { 1.0 }
    }
    /// Sending rate (vehicles of the replica scale per second) of cell c's approach at t.
    pub(crate) fn mu(&self, c: usize, t: f64, scale: f64) -> f64 {
        self.send[c] * self.factor_open(c, t) * scale * self.share[c]
    }
    /// Receiving rate of cell c at t (replica scale).
    pub(crate) fn receive_rate(&self, c: usize, t: f64, scale: f64) -> f64 {
        self.recv[c] * self.factor_open(c, t) * scale
    }
    /// Entry wait, traversal and exit wait of cell c entered at t: the arrival time at its
    /// downstream end, ready to leave.
    fn through(&self, cost: &[f64], c: usize, t: f64) -> f64 {
        let a = t + self.closure_wait(c, t) + cost[c];
        a + self.closure_wait(c, a)
    }
    /// Arrival time at the downstream end of `path` for a start at its upstream end at t0,
    /// relative to t0, and the delay part of it (closure waits and link delays).
    pub(crate) fn path_cost(&self, cost: &[f64], delay: &[f64], path: &[usize], t0: f64) -> (f64, f64) {
        let (mut t, mut d) = (t0, 0.);
        for &c in path {
            let a = self.through(cost, c, t);
            d += a - t - cost[c] + delay[c];
            t = a;
        }
        (t - t0, d)
    }
    /// Time-dependent shortest path using caller-owned scratch (`&self` borrowable across threads).
    pub(crate) fn td_path_with_scratch(
        &self,
        scratch: &mut QimSearchScratch,
        cost: &[f64],
        start: usize,
        target: usize,
        t0: f64,
        banned: &[u32],
        bound: f64,
    ) -> (Option<(f64, Vec<usize>)>, usize) {
        let sid = scratch.next_search();
        for &b in banned {
            scratch.ban[b as usize] = sid;
        }
        let a0 = self.through(cost, start, t0);
        scratch.dist[start] = a0;
        scratch.pred[start] = u32::MAX;
        scratch.seen[start] = sid;
        if self.ablate_c07 {
            scratch.heap = BinaryHeap::new();
        } else {
            scratch.heap.clear();
        }
        scratch.heap.push(Reverse((a0.to_bits(), start as u32)));
        let mut settled = 0usize;
        while let Some(Reverse((k, u))) = scratch.heap.pop() {
            let u = u as usize;
            if scratch.done[u] == sid {
                continue;
            }
            let du = f64::from_bits(k);
            if du - t0 > bound {
                break;
            }
            scratch.done[u] = sid;
            settled += 1;
            if u == target {
                let mut path = vec![u];
                let mut x = u;
                while scratch.pred[x] != u32::MAX {
                    x = scratch.pred[x] as usize;
                    path.push(x);
                }
                path.reverse();
                return (Some((du - t0, path)), settled);
            }
            for k in 0..self.succ[u].len() {
                let c = self.succ[u][k] as usize;
                if scratch.done[c] == sid || scratch.ban[self.head[c] as usize] == sid {
                    continue;
                }
                let a = self.through(cost, c, du);
                if scratch.seen[c] != sid || a < scratch.dist[c] {
                    scratch.seen[c] = sid;
                    scratch.dist[c] = a;
                    scratch.pred[c] = u as u32;
                    scratch.heap.push(Reverse((a.to_bits(), c as u32)));
                }
            }
        }
        (None, settled)
    }
    /// Time-dependent shortest path from the upstream end of `start` (at t0) to the downstream
    /// end of `target`, avoiding links whose head node is in `banned`, abandoned once every
    /// remaining label exceeds `bound` (relative to t0). Returns (cost, path) and the number of
    /// settled links.
    pub(crate) fn td_path(&mut self, cost: &[f64], start: usize, target: usize, t0: f64, banned: &[u32], bound: f64) -> (Option<(f64, Vec<usize>)>, usize) {
        let mut scratch = std::mem::take(&mut self.scratch);
        let res = self.td_path_with_scratch(&mut scratch, cost, start, target, t0, banned, bound);
        self.scratch = scratch;
        res
    }
    /// One-to-all time-dependent costs using caller-owned scratch (`&self` borrowable across threads).
    pub(crate) fn one_to_all_with_scratch(&self, scratch: &mut QimSearchScratch, cost: &[f64], start: usize, t0: f64) -> Vec<f64> {
        let _ = self.td_path_with_scratch(scratch, cost, start, usize::MAX, t0, &[], f64::INFINITY);
        let sid = scratch.sid;
        (0..self.cells())
            .map(|c| if scratch.done[c] == sid { scratch.dist[c] - t0 } else { f64::INFINITY })
            .collect()
    }
    /// One-to-all time-dependent costs from the upstream end of `start` at t0 to the downstream
    /// end of every cell (infinite when unreachable).
    pub(crate) fn one_to_all(&mut self, cost: &[f64], start: usize, t0: f64) -> Vec<f64> {
        let mut scratch = std::mem::take(&mut self.scratch);
        let res = self.one_to_all_with_scratch(&mut scratch, cost, start, t0);
        self.scratch = scratch;
        res
    }
}

/// Route history of a vehicle trip that changed its route.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TripRoute {
    pub orig_tag: u32,
    pub departure: bool,
    pub enroute: u8,
    pub last_switch: f64,
}

/// Counter names of `RouteState::counters`.
pub(crate) const ROUTE_COUNTERS: [&str; 11] = [
    "cost_refreshes",
    "departure_evaluations",
    "departure_switches",
    "enroute_evaluations",
    "enroute_switches",
    "settled_labels",
    "fifo_snapshot_violations",
    "enroute_blocked_by_limits",
    "routes_created",
    "car_departures_seen",
    "switches_rejected_storage",
];

// A bounded presentation diagnostic. It is deliberately absent from QIMROUT2:
// no decision, cost update, path search or checkpoint consumer reads these records.
const PROBE_HOURS: usize = 24;
const PROBE_PATH_CELLS: usize = 20_000;
#[derive(serde::Serialize)]
struct RouteProbeRecord {
    trip_id: u32,
    decision_time_s: f64,
    information_time_s: f64,
    information_age_s: f64,
    planned_tag: u32,
    selected_tag: u32,
    planned_known_cost_s: f64,
    planned_known_delay_s: f64,
    candidate_known_cost_s: Option<f64>,
    selected_known_cost_s: f64,
    required_gain_s: f64,
    planned_path_cells: Vec<usize>,
    candidate_path_cells: Option<Vec<usize>>,
    planned_path_complete: bool,
    candidate_path_complete: bool,
    decision: &'static str,
    selected_for: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adaptive_context: Option<serde_json::Value>,
}
struct RouteProbeEvent<'a> {
    id: u32,
    t: f64,
    information_t: f64,
    planned_tag: u32,
    selected_tag: u32,
    planned: &'a [usize],
    planned_cost: f64,
    planned_delay: f64,
    candidate: Option<(f64, &'a [usize])>,
    need: f64,
    decision: &'static str,
}
pub(crate) struct RouteProbes {
    started_s: f64,
    evaluations_seen: u64,
    switches_seen: u64,
    outside_day: u64,
    evaluation_hours: [bool; PROBE_HOURS],
    switch_hours: [bool; PROBE_HOURS],
    records: Vec<RouteProbeRecord>,
}
impl RouteProbes {
    fn new(started_s: f64) -> Self {
        Self { started_s, evaluations_seen: 0, switches_seen: 0, outside_day: 0,
            evaluation_hours: [false; PROBE_HOURS], switch_hours: [false; PROBE_HOURS],
            records: Vec::with_capacity(2 * PROBE_HOURS) }
    }
    fn wants(&self, t: f64, switched: bool) -> bool {
        if !t.is_finite() || !(0.0..86400.0).contains(&t) { return false; }
        let h = (t / 3600.).floor() as usize;
        !self.evaluation_hours[h] || (switched && !self.switch_hours[h])
    }
    fn record(&mut self, e: RouteProbeEvent<'_>) {
        self.evaluations_seen += 1;
        let switched = e.decision == "switched";
        self.switches_seen += u64::from(switched);
        if !e.t.is_finite() || !(0.0..86400.0).contains(&e.t) {
            self.outside_day += 1;
            return;
        }
        let h = (e.t / 3600.).floor() as usize;
        let first_evaluation = !self.evaluation_hours[h];
        let first_switch = switched && !self.switch_hours[h];
        if !(first_evaluation || first_switch) { return; }
        self.evaluation_hours[h] = true;
        self.switch_hours[h] |= switched;
        let mut selected_for = Vec::with_capacity(2);
        if first_evaluation { selected_for.push("first_evaluation_in_hour"); }
        if first_switch { selected_for.push("first_switch_in_hour"); }
        let copy = |p: &[usize]| p[..p.len().min(PROBE_PATH_CELLS)].to_vec();
        self.records.push(RouteProbeRecord {
            trip_id: e.id, decision_time_s: e.t, information_time_s: e.information_t,
            information_age_s: e.t - e.information_t, planned_tag: e.planned_tag,
            selected_tag: e.selected_tag, planned_known_cost_s: e.planned_cost,
            planned_known_delay_s: e.planned_delay,
            candidate_known_cost_s: e.candidate.map(|x| x.0),
            selected_known_cost_s: if switched { e.candidate.unwrap().0 } else { e.planned_cost },
            required_gain_s: e.need, planned_path_cells: copy(e.planned),
            candidate_path_cells: e.candidate.map(|x| copy(x.1)),
            planned_path_complete: e.planned.len() <= PROBE_PATH_CELLS,
            candidate_path_complete: e.candidate.map_or(true, |x| x.1.len() <= PROBE_PATH_CELLS),
            decision: e.decision, selected_for, adaptive_context:None,
        });
    }
}

/// Dynamic state of route choice (encoded in the QIM state when active).
pub(crate) struct RouteState {
    pub spec: RoutingSpec,
    pub(super) adaptive: Option<AdaptiveRouter>,
    /// Dynamic choice on; false: costs are kept for exports only and never change a route.
    pub active: bool,
    pub next_update: f64,
    pub last_update: f64,
    pub cost: Vec<f64>,
    pub delay: Vec<f64>,
    pub obs: Vec<f64>,
    pub acc_sum: Vec<f64>,
    pub acc_n: Vec<u32>,
    pub trips: BTreeMap<u32, TripRoute>,
    pub dyn_routes: Vec<(Vec<usize>, usize)>,
    pub index: HashMap<(Vec<usize>, usize), u32>,
    pub static_ext: usize,
    pub counters: [u64; 11],
    pub max_fifo_excess: f64,
    /// Exports: OD snapshot times, the next one, origins, destinations and rows
    /// (t, origin cell, destination cell, cost, free cost).
    pub od_times: Vec<f64>,
    pub od_next: usize,
    pub od_origins: Vec<usize>,
    pub od_dests: Vec<usize>,
    pub od_rows: Vec<(f64, u32, u32, f32, f32)>,
    /// Diagnostic (not state): stop-line delays by movement (from cell, to cell) for the cells in
    /// METROFLOW_QIM_MOVEMENT_CELLS: count, sum and maximum of exit - entry - class free time.
    pub mov_watch: Vec<u32>,
    pub mov_diag: BTreeMap<(u32, u32), [f64; 3]>,
    /// Diagnostics only (never in the state): time each road trip entered its first cell (source
    /// admission), recorded from its first move when a trip table is requested.
    pub src_enter: Option<BTreeMap<u32, f64>>,
    /// Stream-only bounded decision diagnostics, never encoded or used by the model.
    pub probes: Option<RouteProbes>,
    /// Read-only diagnostic (never encoded or read by model): per-60s-bin realized link
    /// delay accumulator for counterfactual single-agent Wardrop regret evaluation.
    /// Map key = (bin_idx_60s, cell_idx) -> (sum_delay_s, count).
    pub link_traj: Option<BTreeMap<(u32, u32), (f64, u32)>>,
    /// Fallback per-60s-bin queue-delay snapshot when a cell is blocked with 0 exits in that bin.
    pub link_traj_queue: Option<BTreeMap<(u32, u32), f64>>,
}

impl<'a> QimEngine<'a> {
    /// Attach route choice (or, with `spec` None, observation only for exports).
    pub(crate) fn attach_routing(&mut self, router: QimRouter, spec: Option<RoutingSpec>, od_times: Vec<f64>) -> CoreResult<()> {
        let n = self.road.qim_cell_count();
        if router.cells() != n {
            return Err(bad("QIM router: cell count differs from the road"));
        }
        if spec.is_some() && (self.road_state.admission != QimAdmission::WholeFootprint || self.road_state.law == QimLaw::V03Bulk) {
            return Err(bad("QIM dynamic routing needs whole-footprint admission and a queue law"));
        }
        if self.cfg.clock_events && spec.as_ref().map_or(false, |r| !self.cfg.clock_anchors || (r.enroute && r.adaptive.is_none())) {
            return Err(bad("QIM event-clock routing is restricted to anchors with enroute=off"));
        }
        if self.cfg.clock_anchors && spec.is_some() {
            if od_times.iter().any(|t| !t.is_finite() || *t < 0.)
                || self.mm.as_ref().map_or(false, |m|
                    m.access_times.iter().any(|t| !t.is_finite() || *t < 0.)
                    || m.access_times.windows(2).any(|w| w[0] > w[1])) {
                return Err(bad("QIM physical routing observers need finite nonnegative ordered times"));
            }
        }
        let ext = self.road_state.extra_routes.clone();
        let mut origins = std::collections::BTreeSet::new();
        let mut dests = std::collections::BTreeSet::new();
        for t in self.leg_tag.iter().flatten() {
            let p = self.road.qim_path_ext(&ext, *t);
            if let (Some(&a), Some(&b)) = (p.first(), p.last()) {
                origins.insert(a);
                dests.insert(b);
            }
        }
        let mut od_times = od_times;
        od_times.sort_by(f64::total_cmp);
        let adaptive = spec.as_ref().and_then(|s|s.adaptive).map(|c|AdaptiveRouter::new(&router,c,spec.as_ref().is_some_and(|s| s.spillback))).transpose()?;
        if adaptive.is_some() {self.road_state.adaptive_free=Some(BTreeMap::new());}
        let track_traj = std::env::var_os("METROFLOW_QIM_LINK_TRAJ").is_some();
        self.route = Some(RouteState {
            adaptive,
            active: spec.is_some(),
            spec: spec.unwrap_or_default(),
            next_update: self.road_state.t,
            last_update: f64::NAN,
            cost: router.free.clone(),
            delay: vec![0.; n],
            obs: vec![0.; n],
            acc_sum: vec![0.; n],
            acc_n: vec![0; n],
            trips: BTreeMap::new(),
            dyn_routes: Vec::new(),
            index: HashMap::new(),
            static_ext: ext.len(),
            counters: [0; 11],
            max_fifo_excess: 0.,
            od_times,
            od_next: 0,
            od_origins: origins.into_iter().collect(),
            od_dests: dests.into_iter().collect(),
            od_rows: Vec::new(),
            mov_watch: std::env::var("METROFLOW_QIM_MOVEMENT_CELLS")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.trim().parse::<u32>().ok()).collect())
                .unwrap_or_default(),
            mov_diag: BTreeMap::new(),
            src_enter: std::env::var("METROFLOW_QIM_TRIP_TABLE").ok().map(|_| BTreeMap::new()),
            probes: None,
            link_traj: track_traj.then(BTreeMap::new),
            link_traj_queue: track_traj.then(BTreeMap::new),
        });
        self.router = Some(router);
        Ok(())
    }

    pub(crate) fn routing_active(&self) -> bool {
        self.route.as_ref().map_or(false, |r| r.active)
    }

    /// Only the newly admitted anchors/departure domain owns a physical routing clock.
    /// Historical dynamic routing and fixed-route diagnostic observers keep their old law.
    pub(crate) fn route_physical_clock(&self) -> bool {
        self.cfg.clock_anchors && self.route.as_ref().map_or(false, |r| r.active && (!r.spec.enroute || r.adaptive.is_some()))
    }

    /// Called after the current boundary phase; every remaining request must be in the future.
    pub(crate) fn route_next_boundary(&self, t: f64, upper: f64) -> CoreResult<f64> {
        let Some(r) = self.route.as_ref().filter(|_| self.route_physical_clock()) else { return Ok(upper) };
        let mut next = upper;
        if let Some(a)=&r.adaptive {
            if let Some((source,_))=a.wire.pending.front(){
                let release=source+r.spec.adaptive.unwrap().latency_s;
                if release<=t{return Err(bad("adaptive release missed physical boundary"));}
                next=next.min(release);
            }
        }
        for at in [Some(r.next_update),r.od_times.get(r.od_next).copied(),
            self.mm.as_ref().and_then(|m|m.access_times.get(m.access_next)).copied()].into_iter().flatten() {
            if !at.is_finite() || at <= t {
                return Err(bad("QIM routing clock did not close at its finite physical boundary"));
            }
            next = next.min(at);
        }
        Ok(next)
    }

    /// Physical routing uses the committed left state at an exactly owned refresh/OD
    /// boundary. Earlier laws retain their reporting-slab update and tolerance.
    pub(crate) fn route_refresh(&mut self, t: f64) -> CoreResult<()> {
        let physical = self.route_physical_clock();
        let scale = self.road_state.scale;
        let ext = self.road_state.extra_routes.clone();
        let road = self.road;
        let (Some(r), Some(router)) = (self.route.as_mut(), self.router.as_mut()) else { return Ok(()) };
        let tolerance = if physical { 0. } else { 1e-9 };
        if t + tolerance >= r.next_update {
            if physical {
                if t != r.next_update {
                    return Err(bad("QIM routing refresh skipped its physical boundary"));
                }
                let next = r.next_update + r.spec.update_s;
                if !next.is_finite() || next <= t {
                    return Err(bad("QIM routing refresh cannot advance its represented clock"));
                }
                r.next_update = next;
            } else {
                let k = ((t + 1e-9 - r.next_update) / r.spec.update_s).floor() + 1.;
                r.next_update += k * r.spec.update_s;
            }
            let elapsed = if r.last_update.is_nan() { f64::INFINITY } else { t - r.last_update };
            for c in 0..router.cells() {
                let q = &self.road_state.cells[c].queue;
                let ready = q.iter().take_while(|a| a.target <= t + tolerance).count();
                let m = r.acc_n[c];
                r.obs[c] = if m > 0 {
                    0.5 * r.obs[c] + 0.5 * r.acc_sum[c] / m as f64
                } else if ready > 0 {
                    r.obs[c]
                } else {
                    0.5 * r.obs[c]
                };
                r.acc_sum[c] = 0.;
                r.acc_n[c] = 0;
                // The head's movement: its current wait, the discharge rate of the movement and an
                // announced closure of its next cell (current state and schedule only).
                let mut mu = router.mu(c, t, scale);
                let (mut head_wait, mut blocked) = (0f64, 0f64);
                if let Some(a) = q.front().filter(|a| a.target <= t + tolerance) {
                    head_wait = t - a.target;
                    if let Some(&j) = road.qim_path_ext(&ext, a.tag).get(a.offset as usize + 1) {
                        mu = mu.min(router.receive_rate(j, t, scale));
                        blocked = router.closure_wait(j, t);
                    }
                }
                let qd = if mu > 0. { ready as f64 / mu } else { 0. };
                let d = r.obs[c].max(qd).max(head_wait).max(blocked);
                let cost = router.free[c] + d;
                if cost < r.cost[c] - elapsed - 1e-9 {
                    r.counters[6] += 1;
                    r.max_fifo_excess = r.max_fifo_excess.max(r.cost[c] - elapsed - cost);
                }
                r.delay[c] = d;
                r.cost[c] = cost;
                if let Some(ltq) = r.link_traj_queue.as_mut() {
                    if d > 0.0 && t >= 0.0 && t < 86400.0 {
                        let bin = (t / 60.0).floor() as u32;
                        let e = ltq.entry((bin, c as u32)).or_insert(0.0);
                        if d > *e {
                            *e = d;
                        }
                    }
                }
            }
            r.last_update = t;
            r.counters[0] += 1;
        }
        while r.od_next < r.od_times.len() && r.od_times[r.od_next] <= t + tolerance {
            if physical && r.od_times[r.od_next] != t {
                return Err(bad("QIM routing OD observer skipped its physical boundary"));
            }
            if r.od_origins.len() > 1 && super::active_qim_threads() > 1 && !router.ablate_c07 {
                use rayon::prelude::*;
                let cost = &r.cost;
                let free = &router.free;
                let od_dests = &r.od_dests;
                let rt_ref: &QimRouter = router;
                let chunks: Vec<Vec<(f64, u32, u32, f32, f32)>> = r
                    .od_origins
                    .par_iter()
                    .map_init(
                        || rt_ref.new_scratch(),
                        |scratch, &o| {
                            let now = rt_ref.one_to_all_with_scratch(scratch, cost, o, t);
                            let ff = rt_ref.one_to_all_with_scratch(scratch, free, o, t);
                            let mut out = Vec::new();
                            for &d in od_dests {
                                if now[d].is_finite() {
                                    out.push((t, o as u32, d as u32, now[d] as f32, ff[d] as f32));
                                }
                            }
                            out
                        },
                    )
                    .collect();
                for chunk in chunks {
                    r.od_rows.extend(chunk);
                }
            } else {
                let mut scratch = std::mem::take(&mut router.scratch);
                let free = &router.free;
                for &o in &r.od_origins {
                    let now = router.one_to_all_with_scratch(&mut scratch, &r.cost, o, t);
                    let ff = router.one_to_all_with_scratch(&mut scratch, free, o, t);
                    for &d in &r.od_dests {
                        if now[d].is_finite() {
                            r.od_rows.push((t, o as u32, d as u32, now[d] as f32, ff[d] as f32));
                        }
                    }
                }
                router.scratch = scratch;
            }
            r.od_next += 1;
        }
        self.adaptive_release(t)?;
        Ok(())
    }

    /// Route tag of `path` with class `class`: the static tag `orig` when the path is the
    /// static route, else an interned dynamic route (appended to the road's route extension).
    fn route_intern(&mut self, path: Vec<usize>, class: usize, orig: u32) -> u32 {
        let same_orig = {
            let ext = &self.road_state.extra_routes;
            self.road.qim_path_ext(ext, orig) == path.as_slice()
                && self.road.qim_class_ext(ext, orig) == class
        };
        if same_orig {
            return orig;
        }
        let base = self.road.qim_route_count();
        let r = self.route.as_mut().expect("routing attached");
        let key = (path, class);
        if let Some(&t) = r.index.get(&key) {
            return t;
        }
        let ext = Arc::make_mut(&mut self.road_state.extra_routes);
        ext.push(key.clone());
        let tag = (base + ext.len() - 1) as u32;
        r.dyn_routes.push(key.clone());
        r.index.insert(key, tag);
        r.counters[8] += 1;
        tag
    }

    /// Enable only a presentation diagnostic, without changing the canonical model state.
    pub(crate) fn enable_route_probes(&mut self) -> CoreResult<()> {
        if !self.route_physical_clock() {
            return Err(bad("decision probes require anchors departure-only dynamic routing"));
        }
        self.route.as_mut().unwrap().probes = Some(RouteProbes::new(self.road_state.t));
        Ok(())
    }

    fn record_route_probe(&mut self, event: RouteProbeEvent<'_>) {
        if let Some(p) = self.route.as_mut().and_then(|r| r.probes.as_mut()) {
            p.record(event);
        }
    }

    /// Departure choice of car trip `id` offered at `te`; may change its route tag.
    pub(crate) fn route_departure(&mut self, id: u32, te: f64) {
        let tag = self.vtrips[id as usize].tag;
        let (Some(r), Some(router)) = (self.route.as_mut(), self.router.as_mut()) else { return };
        r.counters[9] += 1;
        // Theorem R04.2: zero-alloc borrowed-slice early-exit gate before copying path
        // (ablated back to upfront clone when METROFLOW_QIM_ABLATE_C07=1).
        let (cur, delay, class, path) = if router.ablate_c07 {
            let path = self.road.qim_path_ext(&self.road_state.extra_routes, tag).to_vec();
            if path.len() < 2 {
                return;
            }
            let (cur, delay) = router.path_cost(&r.cost, &r.delay, &path, te);
            if delay < r.spec.abs_gain {
                return;
            }
            let class = self.road.qim_class_ext(&self.road_state.extra_routes, tag);
            (cur, delay, class, path)
        } else {
            let path_slice = self.road.qim_path_ext(&self.road_state.extra_routes, tag);
            if path_slice.len() < 2 {
                return;
            }
            let (cur, delay) = router.path_cost(&r.cost, &r.delay, path_slice, te);
            if delay < r.spec.abs_gain {
                return;
            }
            let class = self.road.qim_class_ext(&self.road_state.extra_routes, tag);
            (cur, delay, class, path_slice.to_vec())
        };
        r.counters[1] += 1;
        let need = (r.spec.rel_gain * cur).max(r.spec.abs_gain);
        let information_t = r.last_update;
        macro_rules! record {
            ($candidate:expr, $selected:expr, $decision:expr) => {
                self.record_route_probe(RouteProbeEvent { id, t: te, information_t,
                    planned_tag: tag, selected_tag: $selected, planned: &path,
                    planned_cost: cur, planned_delay: delay, candidate: $candidate,
                    need, decision: $decision });
            };
        }
        let (best, settled) = router.td_path(&r.cost, path[0], *path.last().unwrap(), te, &[], cur - need + 1e-9);
        r.counters[5] += settled as u64;
        let Some((c, p)) = best else {
            record!(None, tag, "kept_no_candidate_within_gain_bound");
            return;
        };
        if !(cur - c >= need - 1e-9) || p == path {
            record!(Some((c, p.as_slice())), tag, "kept_insufficient_gain_or_same_path");
            return;
        }
        if !self.route_fits(&p, class) {
            self.route.as_mut().unwrap().counters[10] += 1;
            record!(Some((c, p.as_slice())), tag, "kept_candidate_storage_rejected");
            return;
        }
        // route_intern consumes p. Copy only when this event could occupy one of the
        // bounded diagnostic slots; unselected events retain no candidate path.
        let probe_candidate = self.route.as_ref().and_then(|r| r.probes.as_ref())
            .filter(|x| x.wants(te, true)).map(|_| p.clone());
        let new_tag = self.route_intern(p, class, tag);
        if new_tag == tag {
            record!(Some((c, probe_candidate.as_deref().unwrap_or(&[]))), tag, "kept_same_interned_route");
            return;
        }
        let r = self.route.as_mut().unwrap();
        r.counters[2] += 1;
        let e = r.trips.entry(id).or_insert(TripRoute { orig_tag: tag, departure: false, enroute: 0, last_switch: f64::NAN });
        e.departure = true;
        e.last_switch = te;
        self.vtrips[id as usize].tag = new_tag;
        record!(Some((c, probe_candidate.as_deref().unwrap_or(&[]))), new_tag, "switched");
    }

    /// Observations (link delays of every move of the step) and en-route choice of cars that
    /// entered a link during the step; switches are applied to the atoms in their new cells.
    pub(crate) fn route_after_step(&mut self, moves: &[QimEvent]) -> CoreResult<()> {
        {
            let ext = &self.road_state.extra_routes;
            let (Some(r), Some(router)) = (self.route.as_mut(), self.router.as_ref()) else { return Ok(()) };
            for e in moves {
                let i = e.from as usize;
                let k = self.road.qim_class_ext(ext, e.atom.tag);
                let free = if r.adaptive.is_some(){
                    *self.road_state.adaptive_passages.get(&e.atom.id).ok_or_else(||bad("missing measured passage"))?
                }else{router.free_time(i,k)};
                let x = (e.end - e.atom.enter - free).max(0.);
                r.acc_sum[i] += x;
                r.acc_n[i] += 1;
                if let Some(lt) = r.link_traj.as_mut() {
                    if e.end >= 0.0 && e.end < 86400.0 {
                        let bin = (e.end / 60.0).floor() as u32;
                        let entry = lt.entry((bin, i as u32)).or_insert((0.0, 0));
                        entry.0 += x;
                        entry.1 += 1;
                    }
                }
                if let Some(se) = r.src_enter.as_mut() {
                    se.entry(e.atom.id).or_insert(e.atom.enter);
                }
                if !r.mov_watch.is_empty() && r.mov_watch.contains(&(i as u32)) {
                    let key = (i as u32, e.to.map_or(u32::MAX, |j| j as u32));
                    let m = r.mov_diag.entry(key).or_insert([0., 0., 0.]);
                    m[0] += 1.;
                    m[1] += x;
                    m[2] = m[2].max(x);
                }
            }
            if r.adaptive.is_some() {return self.adaptive_moves(moves);}
            if !(r.active && r.spec.enroute) {
                return Ok(());
            }
        }
        let mut switches: Vec<(usize, u32, u32)> = Vec::new();
        for e in moves {
            let Some(j) = e.to else { continue };
            let (id, j, tau) = (e.atom.id, j as usize, e.end);
            if self.vtrips[id as usize].mode != 0 {
                continue;
            }
            {
                let r = self.route.as_mut().unwrap();
                let (n, last) = r.trips.get(&id).map_or((0u32, f64::NAN), |tr| (tr.enroute as u32, tr.last_switch));
                if n >= r.spec.max_switch || (tau - last) < r.spec.min_gap_s {
                    r.counters[7] += 1;
                    continue;
                }
            }
            let tag = e.atom.tag;
            let k = e.atom.offset as usize + 1;
            let (cur, class, path) = {
                let ablate = self.router.as_ref().is_some_and(|rt| rt.ablate_c07);
                if ablate {
                    let path = self.road.qim_path_ext(&self.road_state.extra_routes, tag).to_vec();
                    if k + 1 >= path.len() || path[k] != j {
                        continue;
                    }
                    let (r, router) = (self.route.as_mut().unwrap(), self.router.as_mut().unwrap());
                    let (cur, delay) = router.path_cost(&r.cost, &r.delay, &path[k..], tau);
                    if delay < r.spec.abs_gain {
                        continue;
                    }
                    let class = self.road.qim_class_ext(&self.road_state.extra_routes, tag);
                    (cur, class, path)
                } else {
                    let path_slice = self.road.qim_path_ext(&self.road_state.extra_routes, tag);
                    if k + 1 >= path_slice.len() || path_slice[k] != j {
                        continue;
                    }
                    let (r, router) = (self.route.as_mut().unwrap(), self.router.as_mut().unwrap());
                    let (cur, delay) = router.path_cost(&r.cost, &r.delay, &path_slice[k..], tau);
                    if delay < r.spec.abs_gain {
                        continue;
                    }
                    let class = self.road.qim_class_ext(&self.road_state.extra_routes, tag);
                    (cur, class, path_slice.to_vec())
                }
            };
            let (r, router) = (self.route.as_mut().unwrap(), self.router.as_mut().unwrap());
            r.counters[3] += 1;
            let need = (r.spec.rel_gain * cur).max(r.spec.abs_gain);
            let banned: Vec<u32> = path[..=k].iter().map(|&c| router.tail[c]).collect();
            let (best, settled) = router.td_path(&r.cost, j, *path.last().unwrap(), tau, &banned, cur - need + 1e-9);
            r.counters[5] += settled as u64;
            let Some((c, p)) = best else { continue };
            if !(cur - c >= need - 1e-9) || p.as_slice() == &path[k..] {
                continue;
            }
            if !self.route_fits(&p, class) {
                self.route.as_mut().unwrap().counters[10] += 1;
                continue;
            }
            let mut full = path[..k].to_vec();
            full.extend_from_slice(&p);
            let new_tag = self.route_intern(full, class, self.route.as_ref().unwrap().trips.get(&id).map_or(tag, |x| x.orig_tag));
            if new_tag == tag {
                continue;
            }
            let r = self.route.as_mut().unwrap();
            r.counters[4] += 1;
            let tr = r.trips.entry(id).or_insert(TripRoute { orig_tag: tag, departure: false, enroute: 0, last_switch: f64::NAN });
            tr.enroute += 1;
            tr.last_switch = tau;
            switches.push((j, id, new_tag));
        }
        for (j, id, new_tag) in switches {
            let q = &mut self.road_state.cells[j].queue;
            let a = q.iter_mut().rev().find(|a| a.id == id).ok_or_else(|| bad("QIM route switch: atom not found in its cell"))?;
            let old_atom = *a;
            a.tag = new_tag;
            self.vtrips[id as usize].tag = new_tag;
            self.step_scratch.cg_scratch.on_in_place_tag_switch(
                self.road,
                &mut self.road_state,
                j,
                &old_atom,
                new_tag,
            );
        }
        Ok(())
    }

    /// Assumption A5 for a new route: every cell stores at least the class footprint.
    fn route_fits(&self, path: &[usize], class: usize) -> bool {
        let Some(router) = self.router.as_ref() else { return true };
        if self.road_state.law == QimLaw::PointQueue {
            return true;
        }
        let fp = router.footprint.get(class).copied().unwrap_or(0.);
        path.iter().all(|&c| router.storage[c] * self.road_state.scale + 1e-9 >= fp)
    }

    /// Consistency of the route extension with the routing state.
    pub(crate) fn route_check(&self) -> CoreResult<()> {
        if let Some(r) = &self.route {
            if r.active && r.static_ext + r.dyn_routes.len() != self.road_state.extra_routes.len() {
                return Err(bad("QIM routing: route extension and dynamic routes differ"));
            }
            if self.route_physical_clock() {
                let now = self.road_state.t;
                let valid_last = if r.last_update.is_nan() {
                    now == 0. && r.next_update == 0.
                } else {
                    r.last_update.is_finite() && r.last_update >= 0. && r.last_update <= now
                        && (r.last_update + r.spec.update_s).to_bits() == r.next_update.to_bits()
                };
                if !r.next_update.is_finite() || r.next_update < now || !valid_last
                    || r.cost.iter().chain(&r.delay).chain(&r.obs).chain(&r.acc_sum)
                        .any(|x| !x.is_finite() || *x < 0.) {
                    return Err(bad("QIM physical routing checkpoint has invalid clock or cost observations"));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn route_encode(&self, b: &mut Vec<u8>) {
        let Some(r) = self.route.as_ref().filter(|r| r.active) else { return };
        fn f(b: &mut Vec<u8>, x: f64) {
            b.extend_from_slice(&x.to_bits().to_le_bytes())
        }
        fn u(b: &mut Vec<u8>, x: u64) {
            b.extend_from_slice(&x.to_le_bytes())
        }
        b.extend_from_slice(b"QIMROUT2");
        for x in [r.spec.update_s, r.spec.rel_gain, r.spec.abs_gain, r.spec.min_gap_s] {
            f(b, x);
        }
        u(b, r.spec.wire_flags());
        f(b, r.next_update);
        f(b, r.last_update);
        u(b, r.cost.len() as u64);
        for c in 0..r.cost.len() {
            for x in [r.cost[c], r.delay[c], r.obs[c], r.acc_sum[c]] {
                f(b, x);
            }
            u(b, r.acc_n[c] as u64);
        }
        u(b, r.dyn_routes.len() as u64);
        for (p, k) in &r.dyn_routes {
            u(b, *k as u64);
            u(b, p.len() as u64);
            for &c in p {
                u(b, c as u64);
            }
        }
        u(b, r.trips.len() as u64);
        for (id, t) in &r.trips {
            u(b, ((*id as u64) << 32) | t.orig_tag as u64);
            u(b, ((t.departure as u64) << 8) | t.enroute as u64);
            f(b, t.last_switch);
        }
        for x in r.counters {
            u(b, x);
        }
        f(b, r.max_fifo_excess);
        if let Some(a)=&r.adaptive {
            b.extend_from_slice(b"QIMADP01");
            let encoded=serde_json::to_vec(&a.wire).expect("finite canonical adaptive state");
            u(b,encoded.len() as u64);b.extend_from_slice(&encoded);
        }
    }

    /// Decode the routing section; returns the dynamic routes to append to the extension.
    pub(crate) fn route_decode(&mut self, bytes: &[u8], at: &mut usize) -> CoreResult<Vec<(Vec<usize>, usize)>> {
        let nclass = self.router.as_ref().map_or(0, |x| x.vclass.len());
        let Some(r) = self.route.as_mut().filter(|r| r.active) else { return Ok(Vec::new()) };
        let mut i = *at;
        let mut take = || -> CoreResult<u64> {
            let s = bytes.get(i..i + 8).ok_or_else(|| bad("QIM routing state truncated"))?;
            i += 8;
            Ok(u64::from_le_bytes(s.try_into().unwrap()))
        };
        let magic = bytes.get(*at..*at + 8).ok_or_else(|| bad("QIM routing state missing"))?;
        if magic != b"QIMROUT2" {
            return Err(bad("QIM routing state magic"));
        }
        take()?;
        let spec = [f64::from_bits(take()?), f64::from_bits(take()?), f64::from_bits(take()?), f64::from_bits(take()?)];
        let w = take()?;
        if spec[0].to_bits() != r.spec.update_s.to_bits()
            || spec[1].to_bits() != r.spec.rel_gain.to_bits()
            || spec[2].to_bits() != r.spec.abs_gain.to_bits()
            || spec[3].to_bits() != r.spec.min_gap_s.to_bits()
            || w != r.spec.wire_flags()
        {
            return Err(bad("QIM routing state specification differs"));
        }
        r.next_update = f64::from_bits(take()?);
        r.last_update = f64::from_bits(take()?);
        let n = take()? as usize;
        if n != r.cost.len() {
            return Err(bad("QIM routing state cell count"));
        }
        for c in 0..n {
            r.cost[c] = f64::from_bits(take()?);
            r.delay[c] = f64::from_bits(take()?);
            r.obs[c] = f64::from_bits(take()?);
            r.acc_sum[c] = f64::from_bits(take()?);
            r.acc_n[c] = take()? as u32;
        }
        let nd = take()? as usize;
        if nd > 1 << 26 {
            return Err(bad("QIM routing state route bound"));
        }
        let mut dyn_routes = Vec::with_capacity(nd);
        for _ in 0..nd {
            let k = take()? as usize;
            if k >= nclass {
                return Err(bad("QIM routing state route class"));
            }
            let len = take()? as usize;
            if len == 0 || len > n {
                return Err(bad("QIM routing state path length"));
            }
            let mut p = Vec::with_capacity(len);
            for _ in 0..len {
                let c = take()? as usize;
                if c >= n {
                    return Err(bad("QIM routing state path cell"));
                }
                p.push(c);
            }
            dyn_routes.push((p, k));
        }
        let nt = take()? as usize;
        if nt > 1 << 28 {
            return Err(bad("QIM routing state trip bound"));
        }
        r.trips.clear();
        for _ in 0..nt {
            let a = take()?;
            let b = take()?;
            let ls = f64::from_bits(take()?);
            r.trips.insert((a >> 32) as u32, TripRoute { orig_tag: a as u32, departure: (b >> 8) & 1 == 1, enroute: b as u8, last_switch: ls });
        }
        for k in 0..r.counters.len() {
            r.counters[k] = take()?;
        }
        r.max_fifo_excess = f64::from_bits(take()?);
        drop(take);
        if let Some(a)=&mut r.adaptive{
            if bytes.get(i..i+8)!=Some(b"QIMADP01"){return Err(bad("adaptive checkpoint magic"));}
            i+=8;
            let length=u64::from_le_bytes(bytes.get(i..i+8).ok_or_else(||bad("adaptive checkpoint truncated"))?.try_into().unwrap());
            i+=8;
            let end=i.checked_add(usize::try_from(length).map_err(|_|bad("adaptive state length"))?).ok_or_else(||bad("adaptive checkpoint overflows"))?;
            let wire:AdaptiveWire=serde_json::from_slice(bytes.get(i..end).ok_or_else(||bad("adaptive checkpoint truncated"))?).map_err(|e|bad(e.to_string()))?;
            let cfg=r.spec.adaptive.unwrap();
            InternalState::restore(&wire.memory.encode(),&cfg).map_err(bad)?;
            if wire.delays.len()!=n || wire.delays.iter().any(|x|!x.is_finite()||*x<0.) ||
                wire.pending.iter().any(|(s,d)|!s.is_finite()||*s<0.||d.len()!=n||d.iter().any(|x|!x.is_finite()||*x<0.)) ||
                wire.positions.values().any(|p|!p.speed.is_finite()||p.speed<0.||p.offset>=n||p.tag as usize>=self.road.qim_route_count()+r.static_ext+dyn_routes.len()) ||
                (r.spec.spillback && (wire.occ_ratio.len()!=n || wire.free_storage_m.len()!=n || wire.detour_load_m.len()!=n
                    || wire.occ_ratio.iter().any(|x|!x.is_finite()||*x<0.)
                    || wire.free_storage_m.iter().any(|x|!x.is_finite()||*x<0.)
                    || wire.detour_load_m.iter().any(|x|!x.is_finite()||*x<0.))){
                return Err(bad("adaptive checkpoint invalid snapshot, carrier or route"));
            }
            let stored_routes=wire.memory.active_routes().collect::<BTreeMap<_,_>>();
            if stored_routes.len()!=wire.positions.len() || wire.positions.iter().any(|(id,p)| {
                let route=p.tag as usize;
                let len=if route<self.road.qim_route_count(){self.road.qim_route_path(route).len()}
                else if route<self.road.qim_route_count()+r.static_ext{self.road_state.extra_routes[route-self.road.qim_route_count()].0.len()}
                else {dyn_routes[route-self.road.qim_route_count()-r.static_ext].0.len()};
                stored_routes.get(id)!=Some(&p.tag)||p.offset>=len
            }) || wire.pending.iter().zip(wire.pending.iter().skip(1)).any(|(a,b)|a.0>=b.0) ||
                wire.source.is_some_and(|s| !s.is_finite() || s<0. || wire.pending.front().is_some_and(|(t,_)|*t<=s)){
                return Err(bad("adaptive checkpoint stale offset, route or report order"));
            }
            a.wire=wire;i=end;
        }
        let base = self.road.qim_route_count() + r.static_ext;
        r.index.clear();
        for (k, (p, c)) in dyn_routes.iter().enumerate() {
            r.index.insert((p.clone(), *c), (base + k) as u32);
        }
        r.dyn_routes = dyn_routes.clone();
        *at = i;
        Ok(dyn_routes)
    }

    pub(crate) fn route_report(&self) -> serde_json::Value {
        let Some(r) = &self.route else { return serde_json::Value::Null };
        let counters: serde_json::Map<String, serde_json::Value> =
            ROUTE_COUNTERS.iter().zip(r.counters.iter()).map(|(k, v)| (k.to_string(), serde_json::json!(v))).collect();
        let dep = r.trips.values().filter(|t| t.departure).count();
        let enr = r.trips.values().filter(|t| t.enroute > 0).count();
        let cars = self.vtrips.iter().filter(|v| v.mode == 0).count();
        let mut report=serde_json::json!({
            "active": r.active,
            "spec": if r.active { serde_json::json!(r.spec.canonical()) } else { serde_json::json!("fixed (observation only)") },
            "counters": counters,
            "car_trips": cars,
            "trips_switched": r.trips.len(),
            "trips_switched_at_departure": dep,
            "trips_switched_en_route": enr,
            "switch_rate": if cars > 0 { r.trips.len() as f64 / cars as f64 } else { 0. },
            "dynamic_routes": r.dyn_routes.len(),
            "fifo_snapshot_violations": r.counters[6],
            "max_fifo_snapshot_excess_s": r.max_fifo_excess,
            "od_snapshots": r.od_next,
            "od_rows": r.od_rows.len(),
            "information": "costs from current and past road state, refreshed every update_s; announced closures waited out; no future state",
            "adaptive": r.adaptive.as_ref().map(|a|serde_json::json!({"source_time_s":a.wire.source,"pending_snapshots":a.wire.pending.len(),
                "active_contexts":a.wire.positions.len(),"keep_switch_policy_no_path_storage_clock":a.wire.decisions,
                "information_support": if r.spec.spillback { "global causal released delays and cell storage occupancy with per-window detour headroom dispersion" } else { "current link and successors within two legal turns" },
                "spillback_causal": r.spec.spillback,
                "spillback_upstream": r.spec.spillback_upstream,
                "enroute_hyst": r.spec.enroute_hyst,
                "enroute_cap": r.spec.enroute_cap,
                "dep_route": r.spec.dep_route,
                "gate_diag": a.gate_diag.to_json(),
                "seed_consumed": r.spec.spillback})),
            "movement_delays": r.mov_diag.iter().map(|(&(i, j), m)| serde_json::json!({"from": i, "to": if j == u32::MAX { -1 } else { j as i64 },
                "n": m[0], "mean_s": if m[0] > 0. { m[1] / m[0] } else { 0. }, "max_s": m[2]})).collect::<Vec<_>>(),
        });
        if r.adaptive.is_none(){report.as_object_mut().unwrap().remove("adaptive");}
        report
    }

    /// Read-only join of bounded actual decision records with existing trip outcomes.
    /// No instantaneous state is turned into a claim about future travel time.
    pub(crate) fn route_probes_report(&self) -> Option<serde_json::Value> {
        let p = self.route.as_ref()?.probes.as_ref()?;
        let finite = |x: f64| x.is_finite().then_some(x);
        let records: Vec<serde_json::Value> = p.records.iter().map(|r| {
            let v = &self.vtrips[r.trip_id as usize];
            let road_observed = v.exit.is_finite() && v.exit <= self.road_state.t;
            let completion_observed = v.complete.is_finite() && v.complete <= self.road_state.t;
            let road_s = if road_observed { finite(v.exit-v.offered) } else { None };
            let mut row = serde_json::json!(r);
            row["ex_post"] = serde_json::json!({
                "release_s": finite(v.release), "offered_s": finite(v.offered),
                "road_exit_s": if road_observed { finite(v.exit) } else { None },
                "completion_s": if completion_observed { finite(v.complete) } else { None },
                "scheduled_completion_s": finite(v.complete),
                "final_route_tag": v.tag, "road_offer_to_exit_s": road_s,
                "release_to_completion_s": if completion_observed { finite(v.complete-v.release) } else { None },
                "road_prediction_error_s": road_s.map(|x| x-r.selected_known_cost_s),
                "road_exit_observed": road_observed,
                "completion_observed": completion_observed,
                "observation_horizon_s": self.road_state.t,
                "censoring": if road_observed {"road_duration_observed"} else {"right_censored_at_horizon"}
            });
            if r.adaptive_context.is_some() {
                row["ex_post"]["remaining_road_s"]=serde_json::json!(if road_observed {finite(v.exit-r.decision_time_s)}else{None});
                row["ex_post"]["road_prediction_error_s"]=serde_json::json!(if road_observed {finite(v.exit-r.decision_time_s-r.selected_known_cost_s)}else{None});
                if r.adaptive_context.as_ref().unwrap()["source_kind"]=="static_prior" {
                    row["information_time_s"]=serde_json::Value::Null; row["information_age_s"]=serde_json::Value::Null;
                }
            }
            row
        }).collect();
        let adaptive=self.route.as_ref().is_some_and(|r| r.adaptive.is_some());
        Some(serde_json::json!({
            "schema": if adaptive {"metroflow_adaptive_route_probes_v1"}else{"metroflow_qim_route_probes_v1"},
            "diagnostic_only": true, "canonical_checkpoint_history_retained": false,
            "selection": if adaptive {"first actual evaluation and first switch per hour, across car offer and committed link entry"}else{"first actual departure route evaluation and first successful switch in each absolute one-hour stratum [0,86400); one record may satisfy both"},
            "selection_is_population_sample": false,
            "scope": if adaptive {"released finite-support observations and announced schedules; frozen legal turn search followed by finite-response prediction of both suffixes"}else{"actual gain-bounded shortest-path candidates evaluated by the existing deterministic departure policy; no extra searches, refreshes, en-route decisions or inferred probabilities"},
            "coverage": {
                "recording_started_s": p.started_s, "observed_through_s": self.road_state.t,
                "evaluations_seen": p.evaluations_seen, "switches_seen": p.switches_seen,
                "outside_supported_day": p.outside_day, "record_count": records.len(),
                "record_limit": 2*PROBE_HOURS, "hour_width_s": 3600,
                "path_cell_limit_per_path": PROBE_PATH_CELLS,
                "retained_path_cells": p.records.iter().map(|r| r.planned_path_cells.len()
                    +r.candidate_path_cells.as_ref().map_or(0,Vec::len)).sum::<usize>()
            },
            "instantaneous_reference_cost_s": serde_json::Value::Null,
            "instantaneous_reference_cost_unavailable_reason": "not measured; a future realized path cost is not observable at departure, and no shadow snapshot estimator was run",
            "predicted_cost_units": if adaptive {"seconds from decision until road exit under the released snapshot"}else{"seconds of road traversal under the stored information snapshot; separately compare ex-post road offer-to-exit, not door-to-door duration"},
            "records": records
        }))
    }

    /// Read-only diagnostic export of realized 60 s per-cell link delays for counterfactual
    /// single-agent unilateral Wardrop regret computation (never read by simulation state).
    pub(crate) fn link_traj_json(&self) -> serde_json::Value {
        let Some(r) = self.route.as_ref() else {
            return serde_json::json!({"schema": "metroflow_qim_link_traj_v1", "bin_s": 60.0, "bins": 1440, "entries": []});
        };
        let mut merged: BTreeMap<(u32, u32), f64> = BTreeMap::new();
        if let Some(ltq) = r.link_traj_queue.as_ref() {
            for (&k, &d) in ltq {
                if d > 0.0 && d.is_finite() {
                    merged.insert(k, d);
                }
            }
        }
        if let Some(lt) = r.link_traj.as_ref() {
            for (&k, &(sum, n)) in lt {
                if n > 0 {
                    let mean = sum / n as f64;
                    if mean > 0.0 && mean.is_finite() {
                        let e = merged.entry(k).or_insert(0.0);
                        if mean > *e {
                            *e = mean;
                        }
                    }
                }
            }
        }
        let entries: Vec<[f64; 3]> = merged
            .into_iter()
            .filter(|(_, d)| *d > 1e-6)
            .map(|((b, c), d)| [b as f64, c as f64, (d * 1000.0).round() / 1000.0])
            .collect();
        serde_json::json!({
            "schema": "metroflow_qim_link_traj_v1",
            "bin_s": 60.0,
            "bins": 1440,
            "cells": self.road.qim_cell_count(),
            "entries": entries,
        })
    }

    /// Trip table (CSV) for analysis: per vehicle trip the original and final route, switches,
    /// times, free route costs and, per watched cell (bit k), use of the cell by the original and
    /// the final route.
    pub(crate) fn trip_table_csv(&self, watch: &[usize]) -> String {
        let ext = self.road_state.extra_routes.clone();
        let free: Option<&Vec<f64>> = self.router.as_ref().map(|r| &r.free);
        let mask = |p: &[usize]| -> u64 { watch.iter().enumerate().filter(|(_, c)| p.contains(c)).fold(0u64, |m, (k, _)| m | (1u64 << k)) };
        let fc = |p: &[usize]| -> f64 { free.map_or(f64::NAN, |f| p.iter().map(|&c| f[c]).sum()) };
        let mut s = String::from("id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered\n");
        for (id, v) in self.vtrips.iter().enumerate() {
            let tr = self.route.as_ref().and_then(|r| r.trips.get(&(id as u32)).copied());
            let orig = tr.map_or(v.tag, |x| x.orig_tag);
            let po = self.road.qim_path_ext(&ext, orig);
            let pf = self.road.qim_path_ext(&ext, v.tag);
            s.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{}\n",
                id,
                v.mode,
                if v.leg == u32::MAX { -1 } else { v.leg as i64 },
                orig,
                v.tag,
                po.first().copied().unwrap_or(0),
                po.last().copied().unwrap_or(0),
                tr.map_or(0, |x| x.departure as u8),
                tr.map_or(0, |x| x.enroute),
                v.release,
                v.offered,
                v.exit,
                v.complete,
                mask(po),
                mask(pf),
                fc(po),
                fc(pf),
                self.route.as_ref().and_then(|r| r.src_enter.as_ref()).and_then(|m| m.get(&(id as u32)).copied()).unwrap_or(f64::NAN)
            ));
        }
        s
    }

    pub(crate) fn od_csv(&self) -> String {
        let mut s = String::from("t,origin_cell,dest_cell,cost_s,free_s\n");
        if let Some(r) = &self.route {
            for (t, o, d, c, f) in &r.od_rows {
                s.push_str(&format!("{t},{o},{d},{c},{f}\n"));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a: n0->n1; b: n1->n2 (50 s); c: n1->n3; d: n3->n2; e: n2->n4 (destination link).
    /// Paths a,b,e = 65 s and a,c,d,e = 55 s at free flow. `windows` on link c.
    fn router(windows: serde_json::Value) -> QimRouter {
        let m = serde_json::json!({"static": {
            "link_ids": ["a", "b", "c", "d", "e"],
            "route_arcs": [["a", "n0", "n1"], ["b", "n1", "n2"], ["c", "n1", "n3"], ["d", "n3", "n2"], ["e", "n2", "n4"]],
            "route_costs": [["a", 10.0], ["b", 50.0], ["c", 20.0], ["d", 20.0], ["e", 5.0]],
            "allowed_turns": [["a", "b"], ["a", "c"], ["c", "d"], ["b", "e"], ["d", "e"]],
            "groups": [[100.0, 10.0, 1.0, 1.0, 100.0, 1.0], [100.0, 10.0, 1.0, 1.0, 100.0, 1.0], [100.0, 10.0, 1.0, 0.5, 100.0, 1.0],
                       [100.0, 10.0, 1.0, 1.0, 100.0, 1.0], [100.0, 10.0, 1.0, 1.0, 100.0, 1.0]],
            "signals": [null, null, [60.0, 30.0, 0.0], null, null],
            "classes": [[10.0]],
            "windows": windows}});
        QimRouter::from_manifest(&m).unwrap()
    }

    #[test]
    fn td_path_free_flow_congestion_bans_and_discharge_rate() {
        let mut r = router(serde_json::json!([]));
        let free = r.free.clone();
        let (best, _) = r.td_path(&free, 0, 4, 0., &[], f64::INFINITY);
        assert_eq!(best, Some((55.0, vec![0, 2, 3, 4])));
        let mut cost = free.clone();
        cost[2] = 100.;
        assert_eq!(r.td_path(&cost, 0, 4, 0., &[], f64::INFINITY).0, Some((65.0, vec![0, 1, 4])));
        // Node n3 visited before: the remainder avoids it.
        assert_eq!(r.td_path(&free, 0, 4, 0., &[3], f64::INFINITY).0, Some((65.0, vec![0, 1, 4])));
        // Bound: no path within 50 s.
        assert_eq!(r.td_path(&free, 0, 4, 0., &[], 50.).0, None);
        // Repeated searches reuse the scratch arrays and give the same answer.
        for _ in 0..1000 {
            assert_eq!(r.td_path(&free, 0, 4, 0., &[], f64::INFINITY).0, Some((55.0, vec![0, 2, 3, 4])));
        }
        // Discharge rate: send 0.5 veh/s x green share 1/2 x replica scale 2.
        assert!((r.mu(2, 0., 2.) - 0.5).abs() < 1e-12);
        assert_eq!(r.path_cost(&free, &vec![0.; 5], &[0, 2, 3, 4], 7.), (55.0, 0.0));
        // Free traversal of the car class (10 m/s) on a 100 m link of link speed 10 m/s.
        assert!((r.free_time(0, 0) - 10.0).abs() < 1e-12);
    }

    /// An announced closure of link c on [0, 1000) is waited out when it ends before the
    /// alternative would arrive; the arrival time t0 + cost(t0) of the best path is
    /// nondecreasing in the departure time (FIFO), and a reduced-capacity window only changes
    /// the discharge rate.
    #[test]
    fn td_path_closure_wait_is_fifo() {
        let mut r = router(serde_json::json!([[2, 0.0, 1000.0, 0.0], [2, 1000.0, 2000.0, 0.5]]));
        let free = r.free.clone();
        assert_eq!(r.td_path(&free, 0, 4, 0., &[], f64::INFINITY).0, Some((65.0, vec![0, 1, 4])));
        assert_eq!(r.td_path(&free, 0, 4, 985., &[], f64::INFINITY).0, Some((60.0, vec![0, 2, 3, 4])));
        assert_eq!(r.td_path(&free, 0, 4, 990., &[], f64::INFINITY).0, Some((55.0, vec![0, 2, 3, 4])));
        let mut last = f64::NEG_INFINITY;
        let mut t0 = 900.;
        while t0 < 1100. {
            let (c, _) = r.td_path(&free, 0, 4, t0, &[], f64::INFINITY).0.unwrap();
            assert!(t0 + c >= last - 1e-9, "FIFO violated at {t0}");
            last = t0 + c;
            t0 += 0.25;
        }
        assert_eq!(r.closure_wait(2, 500.), 500.);
        assert_eq!(r.closure_wait(2, 1500.), 0.);
        assert!((r.mu(2, 500., 1.) - 0.25).abs() < 1e-12, "closed: nominal rate, the later window is not read");
        assert!((r.mu(2, 1500., 1.) - 0.125).abs() < 1e-12, "window in force");
        assert!((r.factor(2, 1500.) - 0.5).abs() < 1e-12);
        // A closure that starts while the vehicle is on the link holds it at the exit: entering c
        // at 995 s (open) and reaching its end at 1,015 s inside a closure on [1,010, 1,100) costs
        // 85 s more, so the path via b (65 s) wins; entry-only waiting would have taken c (55 s).
        let mut x = router(serde_json::json!([[2, 1010.0, 1100.0, 0.0]]));
        let free = x.free.clone();
        assert_eq!(x.td_path(&free, 0, 4, 985., &[], f64::INFINITY).0, Some((65.0, vec![0, 1, 4])));
        assert_eq!(x.path_cost(&free, &vec![0.; 5], &[0, 2, 3, 4], 985.), (140.0, 85.0));
    }

    #[test]
    fn routing_spec_round_trip() {
        let s = RoutingSpec::default();
        assert!(s.valid());
        assert_eq!(s.canonical(), "routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on");
        let bad = RoutingSpec { abs_gain: 0., ..RoutingSpec::default() };
        assert!(!bad.valid());
    }

    #[test]
    fn q06_heap_reuse_and_parallel_observer_bit_identity() {
        use rayon::prelude::*;
        let mut x = router(serde_json::json!([[2, 1010.0, 1100.0, 0.0]]));
        let free = x.free.clone();
        // Repeated td_path calls reusing persistent heap (including early target return & bound abort)
        let r1 = x.td_path(&free, 0, 4, 985., &[], f64::INFINITY);
        let r2 = x.td_path(&free, 0, 4, 985., &[], 10.0); // aborted by bound
        let r3 = x.td_path(&free, 0, 4, 985., &[], f64::INFINITY);
        assert_eq!(r1, r3, "reused heap must produce bit-identical td_path after bound abort");
        assert!(r2.0.is_none());

        // Parallel zero-copy scratch one_to_all vs sequential one_to_all
        let origins = [0usize, 1, 2, 3, 4];
        let seq: Vec<Vec<u64>> = origins
            .iter()
            .map(|&o| x.one_to_all(&free, o, 985.).into_iter().map(f64::to_bits).collect())
            .collect();
        let x_ref = &x;
        let par: Vec<Vec<u64>> = origins
            .par_iter()
            .map_init(
                || x_ref.new_scratch(),
                |scratch, &o| {
                    x_ref
                        .one_to_all_with_scratch(scratch, &free, o, 985.)
                        .into_iter()
                        .map(f64::to_bits)
                        .collect()
                },
            )
            .collect();
        assert_eq!(par, seq, "parallel zero-copy scratch one_to_all must be bit-identical");
    }
}

#[cfg(test)]
mod route_probe_tests {
    use super::*;
    #[test]
    fn qim_route_probe_strata_are_bounded_and_path_truncation_is_explicit() {
        let mut p = RouteProbes::new(0.);
        let long = vec![0; PROBE_PATH_CELLS+1];
        for h in 0..24 {
            for k in 0..10 {
                let switched = k >= 1;
                p.record(RouteProbeEvent { id: (h*10+k) as u32, t: (h*3600+k) as f64,
                    information_t: (h*3600) as f64, planned_tag: 1, selected_tag: if switched {2} else {1},
                    planned: if h==0 && k==0 {&long} else {&[0,1,3]}, planned_cost: 50.,
                    planned_delay: 20., candidate: switched.then_some((38.,&[0,2,3][..])),
                    need: 10., decision: if switched {"switched"} else {"kept_no_candidate_within_gain_bound"} });
            }
        }
        assert_eq!(p.records.len(),48);
        assert_eq!(p.evaluations_seen,240);
        assert_eq!(p.switches_seen,216);
        assert_eq!(p.records[0].planned_path_cells.len(),PROBE_PATH_CELLS);
        assert!(!p.records[0].planned_path_complete);
        assert!(p.records[1..].iter().all(|x|x.planned_path_complete && x.candidate_path_complete));
        assert!(p.records.chunks(2).enumerate().all(|(h,r)|
            r[0].trip_id==h as u32*10 && r[1].trip_id==h as u32*10+1));
        assert!(!p.wants(86400.,true));
        assert!(!p.wants(-1.,true));
        assert!(!p.wants(f64::NAN,true));
        assert!(!p.wants(1.,true));
    }
}

include!("v1_qim_adaptive_route.rs");
