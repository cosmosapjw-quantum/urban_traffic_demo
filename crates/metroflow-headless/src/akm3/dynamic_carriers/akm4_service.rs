//! AKM4 cycle05: paired direct bus service on the immutable original source.
//! The actual K07 State, rank law, vehicle and person manifest execute both arms.
use super::*;
use crate::service_feasibility as src;
use serde_json::{json, Value};

const CASES: [&str; 3] = [
    "valley_weekday_s7",
    "river_weekday_s17",
    "coastal_weekend_s41",
];
const DAY: u64 = 86400;
const R: u64 = 3600;
const SEATS: u64 = 40 * Q;
const MAX_PAIRS: usize = 12;
const STEP: u64 = 4;
const ID5: &str = "akm4-window-paired-direct-v0";

fn need(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn raw(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| e.to_string())
}
fn jread(path: &Path, expected: &str) -> Result<Value> {
    let b = raw(path)?;
    need(hash_bytes(&b) == expected, "archived evidence SHA mismatch")?;
    serde_json::from_slice(&b).map_err(|e| e.to_string())
}
fn earliest(o: &[(u64, u64, u64, u64)], w: u64, r: u64, h: u64) -> Option<(u64, u64)> {
    if o.is_empty() || r == 0 || w == 0 {
        return None;
    }
    let mut d = 0;
    let mut amax = 0;
    for &(out, _, a, _) in o {
        d = d.max(out.checked_add(a)?);
        amax = amax.max(a);
    }
    let mut e = d.checked_add(r)?.checked_add(5)?;
    for &(_, home, _, b) in o {
        let ready = home
            .max(d.checked_add(r)?.checked_add(b)?.checked_add(w)?)
            .checked_add(b)?;
        e = e.max(ready);
    }
    if e.checked_add(r)?.checked_add(amax)? <= h {
        Some((d, e))
    } else {
        None
    }
}
fn windows(c: &src::Cohort) -> (u64, u64, u64, u64) {
    (
        c.outward[1],
        c.home[1],
        c.origin_access_s,
        c.destination_access_s,
    )
}
fn check_schedule(o: &[src::Cohort], d: u64, e: u64, w: u64) -> bool {
    !o.is_empty()
        && e >= d + R + 5
        && o.iter().all(|p| {
            let (a, b, c, f) = windows(p);
            d >= a + c && e >= b.max(d + R + f + w) + f && e + R + c <= DAY
        })
}
#[derive(Clone, Debug, Serialize)]
struct Pair {
    od: src::Od,
    demand_q: u64,
    selected_q: u64,
    selected: Vec<src::Cohort>,
    outward: Vec<String>,
    home: Vec<String>,
    nominal_cost_s: [f64; 2],
    depart_s: u64,
    return_s: u64,
}
#[derive(Clone, Debug, Serialize)]
struct Original {
    id: String,
    od: src::Od,
    path: Vec<String>,
    depart_s: u64,
    seats_q: u64,
}
#[derive(Clone, Debug, Serialize)]
struct Selection {
    case: String,
    source_sha256: String,
    city_identity: String,
    schedule_identity: String,
    source_cohorts: usize,
    source_bus_q: u64,
    source_noncar_q: u64,
    source_noncar_intra_q: u64,
    dwell_s: u64,
    original: Vec<Original>,
    pairs: Vec<Pair>,
    eligible_group_count: usize,
    examined_groups: usize,
    rejected: BTreeMap<String, usize>,
    selected_q: u64,
    excluded_same_service_q: u64,
    excluded_intrazonal_q: u64,
}
fn vstr(v: &Value) -> Result<&str> {
    v.as_str().ok_or("expected source string".into())
}
fn vu(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("expected source integer".into())
}
fn arr(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or("expected source array".into())
}
fn manifest(root: &Path, case: &str) -> Result<(Vec<u8>, Value, src::Source)> {
    need(CASES.contains(&case), "unregistered case")?;
    let path = root.join(format!(
        "artifacts/akm3_k11_original_preflight_20261130/manifests/{case}.dt10.json"
    ));
    let b = raw(&path)?;
    let s = src::read_registered_source(&b)?;
    let m = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    Ok((b, m, s))
}
fn choose(case: &str, raw: &[u8], s: &src::Source) -> Result<Selection> {
    let mut gs = BTreeMap::<(&str, &str), Vec<&src::Cohort>>::new();
    let mut total = 0;
    let mut intra = 0;
    let mut same = 0;
    for p in &s.cohorts {
        add(&mut total, p.mass_q)?;
        if p.intrazonal {
            add(&mut intra, p.mass_q)?;
            continue;
        }
        let x = s
            .service_nodes
            .get(&p.origin)
            .ok_or("origin service node")?;
        let y = s
            .service_nodes
            .get(&p.destination)
            .ok_or("destination service node")?;
        if p.origin == p.destination || x == y {
            add(&mut same, p.mass_q)?;
            continue;
        }
        gs.entry((&p.origin, &p.destination)).or_default().push(p);
    }
    let ng = gs.len();
    let mut ranked = gs
        .into_iter()
        .map(|(od, ps)| Ok((sum(ps.iter().map(|p| p.mass_q))?, od, ps)))
        .collect::<Result<Vec<_>>>()?;
    ranked.sort_by(|a, b| b.0.min(SEATS).cmp(&a.0.min(SEATS)).then(a.1.cmp(&b.1)));
    let mut pairs = vec![];
    let mut rejected = BTreeMap::<String, usize>::new();
    let mut examined = 0;
    for (demand, (a, b), mut ps) in ranked {
        if pairs.len() == MAX_PAIRS {
            break;
        }
        examined += 1;
        ps.sort_unstable_by_key(|p| p.id);
        let mut take = vec![];
        let mut q = 0;
        for p in ps {
            if p.mass_q > 0 && p.mass_q <= SEATS - q {
                q += p.mass_q;
                take.push(p.clone())
            }
        }
        if take.is_empty() {
            *rejected.entry("NO_WHOLE_OWNER_FIT".into()).or_default() += 1;
            continue;
        }
        let w: Vec<_> = take.iter().map(windows).collect();
        let Some((d, e)) = earliest(&w, s.dwell_s, R, DAY) else {
            *rejected.entry("DAY_WINDOW_INFEASIBLE".into()).or_default() += 1;
            continue;
        };
        need(
            check_schedule(&take, d, e, s.dwell_s),
            "earliest schedule contract",
        )?;
        let od = (a.to_owned(), b.to_owned());
        let rev = (b.to_owned(), a.to_owned());
        let Some(p) = s.path(&od)? else {
            *rejected.entry("NO_FORWARD_LEGAL_PATH".into()).or_default() += 1;
            continue;
        };
        let Some(h) = s.path(&rev)? else {
            *rejected.entry("NO_RETURN_LEGAL_PATH".into()).or_default() += 1;
            continue;
        };
        let c = [s.path_cost(&od, &p)?, s.path_cost(&rev, &h)?];
        if c.iter().any(|&c| c > R as f64) {
            *rejected
                .entry("NOMINAL_COST_EXCEEDS_ALLOWANCE".into())
                .or_default() += 1;
            continue;
        }
        if p.iter().collect::<BTreeSet<_>>().len() != p.len()
            || h.iter().collect::<BTreeSet<_>>().len() != h.len()
        {
            *rejected.entry("REPEATED_ARC".into()).or_default() += 1;
            continue;
        }
        pairs.push(Pair {
            od,
            demand_q: demand,
            selected_q: q,
            selected: take,
            outward: p,
            home: h,
            nominal_cost_s: c,
            depart_s: d,
            return_s: e,
        });
    }
    let mut ids = BTreeSet::new();
    need(
        pairs
            .iter()
            .flat_map(|p| &p.selected)
            .all(|p| ids.insert(p.id)),
        "duplicate selected source owner",
    )?;
    let sq = sum(pairs.iter().map(|p| p.selected_q))?;
    need(
        sq <= total
            && sq <= MAX_PAIRS as u64 * SEATS
            && examined == pairs.len() + rejected.values().sum::<usize>(),
        "source selection partition",
    )?;
    let mut original = vec![];
    let paths = s.original_path_checks()?;
    for row in paths {
        let id = vstr(&row["id"])?;
        let r = s
            .runs
            .iter()
            .find(|r| r.slot.id == id)
            .ok_or("original bus declaration")?;
        let p = arr(&row["path"])?
            .iter()
            .map(|v| Ok(vstr(v)?.to_owned()))
            .collect::<Result<Vec<_>>>()?;
        s.path_cost(&r.od, &p)?;
        original.push(Original {
            id: id.into(),
            od: r.od.clone(),
            path: p,
            depart_s: r.slot.departure_s,
            seats_q: r.slot.capacity_q,
        });
    }
    need(original.len() == 24, "original 24 background runs")?;
    need(total % 5 == 0 && intra % 5 == 0, "original mode lattice")?;
    Ok(Selection {
        case: case.into(),
        source_sha256: hash_bytes(raw),
        city_identity: s.city_identity.clone(),
        schedule_identity: s.schedule_identity.clone(),
        source_cohorts: s.cohorts.len(),
        source_bus_q: total * 2,
        source_noncar_q: total * 6 / 5,
        source_noncar_intra_q: intra * 6 / 5,
        dwell_s: s.dwell_s,
        original,
        pairs,
        eligible_group_count: ng,
        examined_groups: examined,
        rejected,
        selected_q: sq,
        excluded_same_service_q: same * 2,
        excluded_intrazonal_q: intra * 2,
    })
}
struct Graph {
    stops: Vec<String>,
    edges: Vec<Edge>,
    laws: Vec<RankLaw>,
    indices: BTreeMap<String, usize>,
    turns: BTreeSet<(String, String)>,
}
impl Graph {
    fn new(m: &Value, s: &Selection) -> Result<Self> {
        let used: BTreeSet<&str> = s
            .original
            .iter()
            .flat_map(|r| r.path.iter().map(String::as_str))
            .chain(
                s.pairs
                    .iter()
                    .flat_map(|p| p.outward.iter().chain(&p.home).map(String::as_str)),
            )
            .collect();
        let st = &m["static"];
        let mut end = BTreeMap::new();
        let mut nodes = BTreeSet::new();
        for a in arr(&st["route_arcs"])? {
            let id = vstr(&a[0])?;
            if !used.contains(id) {
                continue;
            }
            let o = vstr(&a[1])?.to_owned();
            let d = vstr(&a[2])?.to_owned();
            nodes.insert(o.clone());
            nodes.insert(d.clone());
            need(
                end.insert(id.to_owned(), (o, d)).is_none(),
                "duplicate source arc",
            )?;
        }
        let stops: Vec<_> = nodes.into_iter().collect();
        let node_idx: BTreeMap<_, _> = stops
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i))
            .collect();
        let ids = arr(&st["link_ids"])?;
        let groups = arr(&st["groups"])?;
        need(
            ids.len() == groups.len() && end.len() == used.len(),
            "source graph shape",
        )?;
        let mut edges = vec![];
        let mut laws = vec![];
        let mut indices = BTreeMap::new();
        for (id, g) in ids.iter().zip(groups) {
            let id = vstr(id)?;
            if !used.contains(id) {
                continue;
            }
            let (a, b) = end.get(id).ok_or("missing arc endpoints")?;
            let row: [f64; 6] = serde_json::from_value(g.clone()).map_err(|e| e.to_string())?;
            let law = RankLaw::project(&row, STEP, Q)?;
            need(
                indices.insert(id.to_owned(), edges.len()).is_none(),
                "duplicate geometry",
            )?;
            edges.push(Edge {
                id: id.into(),
                from: node_idx[a],
                to: node_idx[b],
                length_m: row[0].ceil() as u64,
                original_length_bits: Some(row[0].to_bits()),
            });
            laws.push(law);
        }
        need(edges.len() == used.len(), "missing used link")?;
        let turns = arr(&st["allowed_turns"])?
            .iter()
            .map(|x| Ok((vstr(&x[0])?.to_owned(), vstr(&x[1])?.to_owned())))
            .collect::<Result<BTreeSet<_>>>()?;
        Ok(Self {
            stops,
            edges,
            laws,
            indices,
            turns,
        })
    }
    fn path(&self, p: &[String]) -> Result<Vec<usize>> {
        need(
            !p.is_empty() && p.iter().collect::<BTreeSet<_>>().len() == p.len(),
            "empty/repeated path",
        )?;
        for ab in p.windows(2) {
            need(
                self.turns.contains(&(ab[0].clone(), ab[1].clone())),
                "illegal source turn",
            )?;
        }
        p.iter()
            .map(|a| {
                self.indices
                    .get(a)
                    .copied()
                    .ok_or("unknown source path arc".into())
            })
            .collect()
    }
}
fn add_trip(
    x: &mut Input,
    g: &Graph,
    id: String,
    v: usize,
    path: &[String],
    depart: u64,
    seats: u64,
) -> Result<usize> {
    let p = g.path(path)?;
    let from = x.edges[p[0]].from;
    let to = x.edges[*p.last().unwrap()].to;
    need(from != to && depart < DAY, "invalid directed run")?;
    let i = x.trips.len();
    x.trips.push(Trip {
        id,
        vehicle: v,
        class: Class::Bus,
        path: p,
        from,
        to,
        depart: depart * HZ,
        seats_q: seats,
        cargo_g: 0,
        enabled: true,
    });
    x.weighted.as_mut().unwrap().run_ranks.push(12 * Q);
    Ok(i)
}
fn build_input(s: &Selection, g: &Graph, adaptive: bool) -> Result<Input> {
    let mut x = Input {
        name: format!(
            "{ID5}:{}:{}",
            s.case,
            if adaptive { "aligned" } else { "fixed" }
        ),
        absolute_start: 0,
        horizon: DAY * HZ,
        step: STEP,
        stops: g.stops.clone(),
        edges: g.edges.clone(),
        vehicle_ids: vec![],
        trips: vec![],
        people: vec![],
        cargo: vec![],
        incidents: vec![],
        original_source_sha256: Some(s.source_sha256.clone()),
        original_registry_sha256: Some(sha(s)?),
        original_bus_unassessed_trip_q: s.source_bus_q - 2 * s.selected_q,
        original_cargo_unassessed_g: 1_000_000,
        weighted: Some(WeightedLaw {
            rank_per_m: Q,
            link_laws: g.laws.clone(),
            run_ranks: vec![],
        }),
    };
    for r in &s.original {
        let v = x.vehicle_ids.len();
        x.vehicle_ids.push(format!("original-bus:{}", r.id));
        add_trip(&mut x, g, r.id.clone(), v, &r.path, r.depart_s, r.seats_q)?;
    }
    for (j, p) in s.pairs.iter().enumerate() {
        let v = x.vehicle_ids.len();
        x.vehicle_ids.push(format!("akm4-pair-{j}"));
        let (d, e) = if adaptive {
            (p.depart_s, p.return_s)
        } else {
            (43200, 75600)
        };
        let a = add_trip(&mut x, g, format!("akm4-{j}-out"), v, &p.outward, d, SEATS)?;
        let b = add_trip(&mut x, g, format!("akm4-{j}-home"), v, &p.home, e, SEATS)?;
        for z in &p.selected {
            x.people.push(Person {
                id: format!("c{}", z.id),
                class: Class::Bus,
                q: z.mass_q,
                legs: vec![
                    Leg {
                        rides: vec![a],
                        release: z.outward[1] * HZ,
                        access_in: z.origin_access_s * HZ,
                        access_out: z.destination_access_s * HZ,
                        dwell_before: 0,
                    },
                    Leg {
                        rides: vec![b],
                        release: z.home[1] * HZ,
                        access_in: z.destination_access_s * HZ,
                        access_out: z.origin_access_s * HZ,
                        dwell_before: s.dwell_s * HZ,
                    },
                ],
            });
        }
    }
    x.check()?;
    need(
        sum(x.people.iter().map(|p| p.q))? == s.selected_q,
        "input owner mass",
    )?;
    Ok(x)
}
fn setup(root: &Path, case: &str) -> Result<(Selection, Input, Input)> {
    let (raw, m, s) = manifest(root, case)?;
    let sel = choose(case, &raw, &s)?;
    let g = Graph::new(&m, &sel)?;
    let a = build_input(&sel, &g, false)?;
    let b = build_input(&sel, &g, true)?;
    let mut equal = a.clone();
    equal.name = b.name.clone();
    for (x, y) in equal.trips.iter_mut().zip(&b.trips) {
        x.depart = y.depart
    }
    need(equal == b, "arms differ outside departure clock")?;
    for (x, y) in a.trips[..24].iter().zip(&b.trips[..24]) {
        need(x == y, "background changed")?;
    }
    Ok((sel, a, b))
}
fn skip_target(input: &Input, s: &State, cal: &[usize], sc: &Scratch, target: u64) -> Option<u64> {
    if s.queues.iter().any(|q| !q.is_empty())
        || s.pending.iter().any(|q| !q.is_empty())
        || s.runs.iter().any(|r| r.status == RunStatus::Active)
    {
        return None;
    }
    let mut next = target;
    if let Some(&r) = cal.get(s.cursor) {
        next = next.min(input.trips[r].depart)
    }
    if let Some((&due, _)) = sc.manifest.as_ref()?.due.first_key_value() {
        next = next.min(due)
    }
    if next <= s.tick || next % input.step != 0 || (next - s.tick) / input.step < 8 {
        return None;
    }
    Some(next)
}
#[derive(Serialize)]
struct Outcome5 {
    physical: Physical,
    logical_steps: u64,
    executed_steps: u64,
    skipped_steps: u64,
    checkpoint_tick: Option<u64>,
    checkpoint_bytes: Option<u64>,
}
fn execute5(x: &Input, cut: Option<(&Path, u64)>, resume: Option<&Path>) -> Result<Outcome5> {
    let mut s = if let Some(p) = resume {
        load(x, p)?
    } else {
        State::new(x)?
    };
    let start = s.tick;
    let cal = order(x);
    let mut sc = Scratch::new(x.edges.len());
    sc.manifest = Some(manifest_index::ManifestIndex::new(x, &s)?);
    sc.fused_budgets = true;
    let mut work = Work::default();
    let mut executed = 0;
    let mut skipped = 0;
    let mut cp = None;
    let mut cp_bytes = None;
    if let Some((p, t)) = cut {
        need(
            !p.exists() && t > start && t < x.horizon && t % x.step == 0,
            "checkpoint target",
        )?;
    }
    while s.tick < x.horizon {
        let target = cut.map_or(x.horizon, |(_, t)| if s.tick < t { t } else { x.horizon });
        if let Some(next) = skip_target(x, &s, &cal, &sc, target) {
            let n = (next - s.tick) / x.step;
            for d in &mut s.ds {
                d.advance_empty(n as usize)?;
            }
            s.tick = next;
            work.steps += n;
            skipped += n;
        } else {
            s.step(x, &cal, CalendarMode::Indexed, &mut sc, &mut work)?;
            executed += 1;
        }
        if let Some((p, t)) = cut {
            if s.tick == t {
                cp_bytes = Some(save(&s, x, p)?);
                cp = Some(t);
            }
        }
    }
    s.settle_indexed(x, sc.manifest.as_mut().unwrap())?;
    need(
        work.steps == executed + skipped && work.steps == (x.horizon - start) / x.step,
        "logical work partition",
    )?;
    if cut.is_some() {
        need(cp.is_some(), "checkpoint not written")?;
    }
    Ok(Outcome5 {
        physical: physical(x, &s)?,
        logical_steps: work.steps,
        executed_steps: executed,
        skipped_steps: skipped,
        checkpoint_tick: cp,
        checkpoint_bytes: cp_bytes,
    })
}
fn summarize_arm(sel: &Selection, x: &Input, y: &Outcome5) -> Result<Value> {
    let p = &y.physical;
    let mass = sel.selected_q;
    need(
        p.bus.owner_q == mass
            && p.bus.requested_leg_q == 2 * mass
            && p.bus.completed_leg_q <= 2 * mass
            && p.bus.completed_chain_q <= p.bus.completed_leg_q / 2,
        "owner mass or chain",
    )?;
    let mut late = 0;
    let mut planned = 0;
    let mut cancelled = 0;
    let mut missed = 0;
    let mut same = 0;
    let mut max_ride = 0u64;
    let mut group = vec![];
    for (j, g) in sel.pairs.iter().enumerate() {
        let ai = 24 + 2 * j;
        let bi = ai + 1;
        let a = &x.trips[ai];
        let b = &x.trips[bi];
        let ar = &p.runs[ai];
        let br = &p.runs[bi];
        need(
            a.vehicle == b.vehicle && a.to == b.from && a.from == b.to,
            "same carrier return",
        )?;
        same += 1;
        for (r, z) in [(a, ar), (b, br)] {
            if let (Some(d), Some(e)) = (z.actual_depart, z.actual_arrival) {
                need(e >= d && d == r.depart, "carrier clock")?;
                max_ride = max_ride.max(e - d);
                if e - d > R * HZ {
                    late += 1
                }
            }
            if z.status == RunStatus::Cancelled {
                cancelled += 1
            }
        }
        let is_feasible = check_schedule(&g.selected, a.depart / HZ, b.depart / HZ, sel.dwell_s);
        if is_feasible {
            planned += 2 * g.selected_q;
        }
        let mut completed = 0;
        let mut chains = 0;
        let mut out_q = 0;
        let mut home_q = 0;
        for (i, z) in x
            .people
            .iter()
            .enumerate()
            .filter(|(_, z)| z.legs[0].rides[0] == ai)
        {
            let ps = &p.people[i];
            if !ar.boarded.contains(&i) {
                missed += z.q;
            }
            if ps.completed.len() >= 1 {
                out_q += z.q
            }
            if ps.completed.len() == 2 {
                home_q += z.q;
                chains += z.q
            }
            completed += ps.completed.len() as u64 * z.q;
        }
        group.push(json!({"od":g.od,"selected_q":g.selected_q,"outward_depart_s":a.depart/HZ,"return_depart_s":b.depart/HZ,"nominal_feasible":is_feasible,
   "outward_actual_arrival_tick":ar.actual_arrival,"return_actual_arrival_tick":br.actual_arrival,
   "outward_status":ar.status,"return_status":br.status,"completed_q":completed,"chain_q":chains,"outward_completed_q":out_q,"return_completed_q":home_q}));
    }
    need(
        sum(group.iter().map(|g| g["completed_q"].as_u64().unwrap()))? == p.bus.completed_leg_q,
        "group/terminal completion mismatch",
    )?;
    need(
        sum(group.iter().map(|g| g["chain_q"].as_u64().unwrap()))? == p.bus.completed_chain_q,
        "group/terminal chain mismatch",
    )?;
    let c = p.bus.completed_leg_q;
    Ok(
        json!({"source_bus_q":sel.source_bus_q,"selected_leg_q":2*mass,"unselected_leg_q":sel.source_bus_q-2*mass,
 "nominal_feasible_leg_q":planned,"completed_leg_q":c,"selected_incomplete_leg_q":2*mass-c,"source_incomplete_leg_q":sel.source_bus_q-c,
 "complete_chain_q":p.bus.completed_chain_q,"waiting_owner_q":p.bus.waiting_q,"onboard_owner_q":p.bus.onboard_q,"egress_owner_q":p.bus.egress_q,"done_owner_q":p.bus.done_q,
 "outward_unboarded_q":missed,"nominal_allowance_exceeded_runs":late,"cancelled_added_runs":cancelled,"same_vehicle_pairs":same,
 "max_added_ride_s":max_ride as f64/HZ as f64,"groups":group}),
    )
}
fn arm(
    sel: &Selection,
    x: &Input,
    cut: Option<(&Path, u64)>,
    resume: Option<&Path>,
) -> Result<Value> {
    let r = execute5(x, cut, resume)?;
    let summary = summarize_arm(sel, x, &r)?;
    Ok(json!({"input":x,"outcome":r,"summary":summary}))
}
fn matrix(root: &Path) -> Result<Value> {
    let mut rows = vec![];
    for case in CASES {
        let (s, a, b) = setup(root, case)?;
        eprintln!(
            "case {case}, selected pairs {}, owner cohorts {}, links {}",
            s.pairs.len(),
            a.people.len(),
            a.edges.len()
        );
        let z = arm(&s, &a, None, None)?;
        let w = arm(&s, &b, None, None)?;
        let delta = w["summary"]["completed_leg_q"].as_u64().unwrap() as i128
            - z["summary"]["completed_leg_q"].as_u64().unwrap() as i128;
        rows.push(json!({"case":case,"selection":s,"fixed":z,"aligned":w,"completed_delta_q":i64::try_from(delta).map_err(|_|"delta overflow")?}));
    }
    Ok(
        json!({"schema":"akm4_cycle05_paired_bus_matrix_v0","rule":ID5,"scope":"original-source bus-only, K07 actual fixed-path dynamics, original 24 empty background, same selected owner/fleet/path binding; no product or full city acceptance","cases":rows,"release_accepted":false,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}
fn x_audit(root: &Path) -> Result<Value> {
    let p = root
        .join("artifacts/akm3_k14_product_contract_20261130/runs/frontier/initial.recovery.json");
    let z = jread(
        &p,
        "c3ce75f0a79f13f62e820be7d7d4f9f574db2c4d0d5d61b788ffe24b5e75b090",
    )?;
    let r = &z["road_records"];
    let parts = vu(&r["cell_parts"])?;
    let packets = vu(&r["cell_packets"])?;
    need(
        vu(&r["uniform_parts"])? == parts
            && vu(&r["mixed_parts"])? == 0
            && vu(&r["pending_parts"])? == 0
            && packets > 0,
        "old record census",
    )?;
    let c = jread(
        &root.join("artifacts/akm3_k14_product_contract_20261130/runs/frontier/result.json"),
        "848018f8f520c871318c54690f55c776f992cf8c40cb7cfc7e4411db478ab3e7",
    )?;
    need(
        c["failure"]["message"] == "packet state budget",
        "historical failure identity",
    )?;
    Ok(
        json!({"scope":"actual archived original recovery and failure receipts; not fresh decode or packet histogram","old_parts":parts,"old_packets":packets,"old_uniform_parts":parts,"old_pending_parts":0,"old_parts_per_packet":parts as f64/packets as f64,"retained_storage_bytes":r["retained_storage_bytes"],"minimum_reduction_at_rejected_state":1152979,"frontier_advanced":false,"failure":c["failure"]}),
    )
}
pub fn command(a: &[String]) -> Result<Value> {
    match a{
 [c,root] if c=="matrix"=>matrix(Path::new(root)),
 [c,root] if c=="x-audit"=>x_audit(Path::new(root)),
 [c,root,case] if c=="plan"=>{let (s,a,b)=setup(Path::new(root),case)?;Ok(json!({"selection":s,"fixed":a,"aligned":b}))},
 [c,root,case,which] if c=="run"=>{
  let(s,a,b)=setup(Path::new(root),case)?;let x=match which.as_str(){"fixed"=>&a,"aligned"=>&b,_=>return Err("unknown arm".into())};arm(&s,x,None,None)
 },
 [c,root,case,which,cut,path] if c=="checkpoint"=>{
  let(s,a,b)=setup(Path::new(root),case)?;let x=match which.as_str(){"fixed"=>&a,"aligned"=>&b,_=>return Err("unknown arm".into())};
  let t=cut.parse::<u64>().map_err(|_|"invalid checkpoint time")?.checked_mul(HZ).ok_or("checkpoint overflow")?;
  arm(&s,x,Some((Path::new(path),t)),None)
 },
 [c,root,case,which,path] if c=="resume"=>{
  let(s,a,b)=setup(Path::new(root),case)?;let x=match which.as_str(){"fixed"=>&a,"aligned"=>&b,_=>return Err("unknown arm".into())};arm(&s,x,None,Some(Path::new(path)))
 },
 _=>Err("usage: matrix ROOT | x-audit ROOT | plan ROOT CASE | run ROOT CASE fixed|aligned | checkpoint ROOT CASE ARM CUT_S FILE | resume ROOT CASE ARM FILE".into())
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn earliest_common_pair() {
        assert_eq!(
            earliest(&[(10, 30, 2, 3), (12, 25, 1, 4)], 5, 10, 100),
            Some((13, 36))
        );
        assert_eq!(earliest(&[(10, 30, 2, 3), (12, 25, 1, 4)], 5, 10, 40), None);
    }
    #[test]
    fn earliest_invalid_and_overflow() {
        assert_eq!(earliest(&[], 1, 1, 100), None);
        assert_eq!(earliest(&[(u64::MAX, 1, 1, 1)], 1, 1, 100), None);
        assert_eq!(earliest(&[(1, 2, 3, 4)], 0, 1, 100), None);
    }
    #[test]
    fn actual_coastal_same_owner_schedule() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (s, a, b) = setup(&root, CASES[2]).unwrap();
        assert!(!s.pairs.is_empty());
        assert!(s.pairs.len() <= 12);
        assert_eq!(a.people, b.people);
        assert!(s.pairs.iter().all(|p| check_schedule(
            &p.selected,
            p.depart_s,
            p.return_s,
            s.dwell_s
        )));
        assert!(s
            .pairs
            .iter()
            .any(|p| !check_schedule(&p.selected, 43200, 75600, s.dwell_s)));
        assert_eq!(a.trips.len(), 24 + 2 * s.pairs.len());
    }
    #[test]
    fn empty_jump_and_indexed_manifest_match_existing_full_step_reference() {
        for name in ["robust_clear", "scarce_red"] {
            let x = small(name, 4).unwrap();
            let a = execute(&x, CalendarMode::Indexed, None, None).unwrap();
            let b = execute5(&x, None, None).unwrap();
            assert_eq!(a.physical, b.physical, "{name}");
            assert!(b.skipped_steps > 0);
        }
    }
}

pub mod shared;
