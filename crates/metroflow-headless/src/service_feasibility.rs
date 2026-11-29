//! G06 static service certificate. No transport ticks or production fleet mutation.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub type Result<T> = std::result::Result<T, String>;
pub const Q: u64 = 16_000_000_000;
pub type Od = (String, String);
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Demand {
    pub ready_s: u64,
    pub mass_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Slot {
    pub id: String,
    pub departure_s: u64,
    pub capacity_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Allocation {
    pub id: String,
    pub departure_s: u64,
    pub capacity_q: u64,
    pub served_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cut {
    pub demand_q: u64,
    pub capacity_q: u64,
    pub served_q: u64,
    pub unserved_q: u64,
    pub unused_capacity_q: u64,
    pub cut_after_s: Option<u64>,
    pub cut_early_demand_q: u64,
    pub cut_late_capacity_q: u64,
    pub cut_q: u64,
    pub allocations: Vec<Allocation>,
}
fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or_else(|| "mass overflow".into())
}
fn sum(xs: impl IntoIterator<Item = u64>) -> Result<u64> {
    xs.into_iter().try_fold(0, add)
}
pub fn suffix_certificate(demand: &[Demand], slots: &[Slot]) -> Result<Cut> {
    let mut d = demand.to_vec();
    d.sort_by_key(|x| x.ready_s);
    let mut s = slots.to_vec();
    s.sort_by(|a, b| a.departure_s.cmp(&b.departure_s).then(a.id.cmp(&b.id)));
    if s.iter().map(|x| &x.id).collect::<BTreeSet<_>>().len() != s.len() {
        return Err("duplicate run identity".into());
    }
    let total = sum(d.iter().map(|x| x.mass_q))?;
    let capacity = sum(s.iter().map(|x| x.capacity_q))?;
    let (mut i, mut waiting, mut served, mut last_unused) = (0usize, 0u64, 0u64, None);
    let mut allocations = Vec::new();
    for slot in &s {
        while i < d.len() && d[i].ready_s <= slot.departure_s {
            waiting = add(waiting, d[i].mass_q)?;
            i += 1;
        }
        let n = waiting.min(slot.capacity_q);
        waiting -= n;
        served = add(served, n)?;
        if n < slot.capacity_q {
            last_unused = Some(slot.departure_s);
        }
        allocations.push(Allocation {
            id: slot.id.clone(),
            departure_s: slot.departure_s,
            capacity_q: slot.capacity_q,
            served_q: n,
        });
    }
    let early = if let Some(t) = last_unused {
        sum(d.iter().filter(|x| x.ready_s <= t).map(|x| x.mass_q))?
    } else {
        0
    };
    let late = if let Some(t) = last_unused {
        sum(s.iter().filter(|x| x.departure_s > t).map(|x| x.capacity_q))?
    } else {
        capacity
    };
    let cut = add(early, late)?;
    if cut != served || served > total || served > capacity {
        return Err("cut certificate mismatch".into());
    }
    Ok(Cut {
        demand_q: total,
        capacity_q: capacity,
        served_q: served,
        unserved_q: total - served,
        unused_capacity_q: capacity - served,
        cut_after_s: last_unused,
        cut_early_demand_q: early,
        cut_late_capacity_q: late,
        cut_q: cut,
        allocations,
    })
}
#[cfg(test)]
mod cut_tests {
    use super::*;
    #[test]
    fn suffix_cut_is_constructive_and_sharp() {
        let d = [3, 4, 6]
            .into_iter()
            .enumerate()
            .map(|(i, m)| Demand {
                ready_s: i as u64,
                mass_q: m,
            })
            .collect::<Vec<_>>();
        let s = [4, 3, 2]
            .into_iter()
            .enumerate()
            .map(|(i, m)| Slot {
                id: i.to_string(),
                departure_s: i as u64,
                capacity_q: m,
            })
            .collect::<Vec<_>>();
        let c = suffix_certificate(&d, &s).unwrap();
        assert_eq!((c.served_q, c.cut_q, c.cut_after_s), (8, 8, Some(0)));
        assert_eq!(c.unserved_q, 5);
    }
}

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
pub const SOURCE_SHA: &str = "2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3";
type Profile = Vec<(f64, f64, f64)>;
type Target = (usize, usize, usize, f64, f64, bool, Vec<(usize, f64)>);
type ActivityRow = (
    String,
    String,
    Option<String>,
    Option<String>,
    Vec<(f64, f64)>,
    Vec<(f64, f64)>,
    f64,
);
#[derive(Deserialize)]
struct Calendar {
    config: Vec<f64>,
    homes: Vec<(usize, f64, u64)>,
    targets: Vec<Target>,
    modes: Vec<(usize, usize, f64, f64, bool)>,
    labels: Vec<String>,
    constants: Vec<usize>,
    laws: Vec<(usize, usize, usize, usize)>,
    profiles: Vec<Profile>,
    freight: Vec<(String, usize, f64)>,
    city_identity: String,
    schedule_identity: String,
}
#[derive(Deserialize)]
struct Static {
    activities: Vec<ActivityRow>,
    intrazonal_laws: Vec<(String, Vec<(f64, f64)>)>,
    corridors: Vec<(String, String, String, f64, f64, f64)>,
    corridor_routes: Vec<(String, Vec<String>)>,
    route_arcs: Vec<(String, String, String)>,
    route_costs: Vec<(String, f64)>,
    allowed_turns: Vec<(String, String)>,
    city_identity: String,
    schedule_identity: String,
    identity: String,
}
#[derive(Deserialize)]
struct Manifest {
    schema: String,
    calendar: Calendar,
    #[serde(rename = "static")]
    static_data: Static,
}
#[derive(Clone, Debug)]
struct Activity {
    block: String,
    service: String,
    native_max: f64,
    conservative_max_s: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cohort {
    pub id: u64,
    pub origin: String,
    pub destination: String,
    pub purpose: String,
    pub mass_q: u64,
    pub outward: [u64; 2],
    pub home: [u64; 2],
    pub out_ready_s: u64,
    pub home_ready_s: u64,
    pub origin_access_s: u64,
    pub destination_access_s: u64,
    pub intrazonal: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OriginalRun {
    pub od: Od,
    pub slot: Slot,
}
#[derive(Clone, Debug)]
pub struct Source {
    pub cohorts: Vec<Cohort>,
    pub runs: Vec<OriginalRun>,
    pub noncar_intrazonal_bus_equivalent_q: u64,
    pub noncar_interzonal_legs: u64,
    pub calendar_legs: u64,
    pub cargo_millikg: u64,
    pub dwell_s: u64,
    pub city_identity: String,
    pub schedule_identity: String,
    pub static_identity: String,
    pub service_nodes: BTreeMap<String, String>,
    arcs: BTreeMap<String, (String, String)>,
    costs: BTreeMap<String, f64>,
    turns: BTreeMap<String, Vec<String>>,
    declared_paths: BTreeMap<String, Vec<String>>,
}
fn integer(x: f64) -> Result<u64> {
    if !x.is_finite() || x < 0. || x > 1e12 || x.fract() != 0. {
        return Err("nonintegral frozen declaration".into());
    }
    Ok(x as u64)
}
fn ceil_second(x: f64) -> Result<u64> {
    integer(x.ceil())
}
fn mul(a: u64, b: u64) -> Result<u64> {
    a.checked_mul(b)
        .ok_or_else(|| "mass product overflow".into())
}
fn window(profiles: &[Profile], i: usize) -> Result<[u64; 2]> {
    let p = profiles.get(i).ok_or("missing profile")?;
    if p.len() != 1 || p[0].2 != 1.0 || p[0].0 >= p[0].1 {
        return Err("non-single-window passenger profile".into());
    }
    Ok([integer(p[0].0)?, integer(p[0].1)?])
}
pub fn read_source(raw: &[u8]) -> Result<Source> {
    if format!("{:x}", Sha256::digest(raw)) != SOURCE_SHA {
        return Err("original manifest SHA256 mismatch".into());
    }
    parse_registered(raw, SOURCE_SHA)
}
fn parse_registered(raw: &[u8], identity: &str) -> Result<Source> {
    let (fraction, cohort_count, leg_count, bus_legs) = match identity {
        SOURCE_SHA => (0.2, 153036, 918450, 30000),
        RIVER_SHA => (0.2, 848868, 5093765, 30000),
        COASTAL_SHA => (0.4, 408212, 2449750, 25000),
        _ => return Err("unregistered frozen source SHA".into()),
    };
    let x: Manifest = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let c = x.calendar;
    let s = x.static_data;
    if x.schema != "metroflow_native_declaration_v1"
        || c.city_identity != s.city_identity
        || c.schedule_identity != s.schedule_identity
        || c.config != vec![100000., fraction, 0., 3600., 1000.]
        || c.constants.len() != 8
        || c.constants[0] != 0
    {
        return Err("frozen schema or binding mismatch".into());
    }
    let label = |i: usize| c.labels.get(i).ok_or_else(|| "missing label".to_string());
    let expected = [
        ("\"car\"", 0.6, 1.25, false),
        ("\"bus\"", 0.25, 25., false),
        ("\"noncar\"", 0.15, 1., true),
    ];
    if c.modes.len() != 3 {
        return Err("frozen mode count".into());
    }
    for (m, ex) in c.modes.iter().zip(expected) {
        if label(m.0)?.as_str() != ex.0 || (m.2, m.3, m.4) != (ex.1, ex.2, ex.3) {
            return Err("frozen mode identity".into());
        }
    }
    let mut activities = BTreeMap::new();
    let mut nodes = BTreeMap::new();
    for (name, block, _, service, _, law, max) in s.activities {
        let service = service.ok_or("missing declared service node")?;
        if law.is_empty()
            || !max.is_finite()
            || max < 0.
            || law
                .iter()
                .any(|(t, p)| !t.is_finite() || *t < 0. || !p.is_finite() || *p < 0.)
        {
            return Err("invalid access law".into());
        }
        let bound = law.iter().map(|x| x.0).fold(max, f64::max);
        if let Some(old) = nodes.insert(block.clone(), service.clone()) {
            if old != service {
                return Err("multiple service nodes in one block".into());
            }
        }
        if activities
            .insert(
                name,
                Activity {
                    block,
                    service,
                    native_max: max,
                    conservative_max_s: ceil_second(bound)?,
                },
            )
            .is_some()
        {
            return Err("duplicate activity".into());
        }
    }
    let static_laws: BTreeSet<_> = s.intrazonal_laws.iter().map(|x| x.0.as_str()).collect();
    let mut laws = BTreeSet::new();
    for (h, d, p, l) in &c.laws {
        if *l == 0 || !static_laws.contains(label(*l)?.as_str()) || !laws.insert((*h, *d, *p)) {
            return Err("intrazonal law identity mismatch".into());
        }
    }
    let mut cohorts = Vec::new();
    let mut next_cohort = 0u64;
    let mut intra = 0u64;
    let mut noncar_interzonal_legs = 0u64;
    let mut calendar_legs = 0u64;
    let home_total = sum(c
        .homes
        .iter()
        .map(|x| integer(x.1))
        .collect::<Result<Vec<_>>>()?)?;
    if home_total != 100000 {
        return Err("population factor mismatch".into());
    }
    for &(h, hm, stationary) in &c.homes {
        let home = activities.get(label(h)?).ok_or("missing home activity")?;
        for (purpose, po, pr, total, support, external, ds) in &c.targets {
            if *external || integer(*support)? != 40000 {
                return Err("unsupported factorized domain".into());
            }
            let dest_total = sum(ds
                .iter()
                .map(|x| integer(x.1))
                .collect::<Result<Vec<_>>>()?)?;
            if dest_total != 40000 {
                return Err("destination factor sum mismatch".into());
            }
            let outward = window(&c.profiles, *po)?;
            let back = window(&c.profiles, *pr)?;
            let total = integer(*total)?;
            for &(d, dm) in ds {
                let n = mul(mul(total, integer(hm)?)?, integer(dm)?)?;
                if n == 0 {
                    continue;
                }
                let dest = activities
                    .get(label(d)?)
                    .ok_or("missing destination activity")?;
                if home.service.is_empty() || dest.service.is_empty() {
                    return Err("empty service node".into());
                }
                let intrazonal = laws.contains(&(h, d, *purpose));
                if intrazonal {
                    intra = add(intra, mul(2, n)?)?;
                } else {
                    noncar_interzonal_legs = add(noncar_interzonal_legs, 2)?;
                }
                // Native mode iteration is car, bus, noncar. Cohort identity is
                // incremented for each positive mode and skips stationary IDs.
                let id = add(next_cohort, 1)?;
                cohorts.push(Cohort {
                    id,
                    origin: home.block.clone(),
                    destination: dest.block.clone(),
                    purpose: label(*purpose)?.clone(),
                    mass_q: n,
                    outward,
                    home: back,
                    out_ready_s: ceil_second(outward[1] as f64 + home.native_max)?,
                    home_ready_s: ceil_second(back[1] as f64 + dest.native_max)?,
                    origin_access_s: home.conservative_max_s,
                    destination_access_s: dest.conservative_max_s,
                    intrazonal,
                });
                next_cohort = add(next_cohort, 3)?;
                calendar_legs = add(calendar_legs, 6)?;
            }
        }
        next_cohort = add(next_cohort, stationary)?;
    }
    let freight_count = c.freight.len() as u64;
    let mut cargo = 0u64;
    for (_, _, kg) in c.freight {
        let x = kg * 1000.;
        if !x.is_finite() || x < 0. || (x - x.round()).abs() > 1e-8 {
            return Err("freight lattice mismatch".into());
        }
        cargo = add(cargo, integer(x.round())?)?;
    }
    calendar_legs = add(calendar_legs, freight_count)?;
    let mut runs = Vec::new();
    let mut ids = BTreeSet::new();
    let mut times = BTreeSet::new();
    for (id, o, d, t, seats, _) in s.corridors {
        let dep = integer(t)?;
        let cap = mul(integer(seats)?, Q)?;
        if !nodes.contains_key(&o)
            || !nodes.contains_key(&d)
            || !ids.insert(id.clone())
            || !times.insert((o.clone(), d.clone(), dep))
        {
            return Err("invalid/duplicate frozen service run".into());
        }
        runs.push(OriginalRun {
            od: (o, d),
            slot: Slot {
                id,
                departure_s: dep,
                capacity_q: cap,
            },
        });
    }
    runs.sort_by(|a, b| {
        a.od.cmp(&b.od)
            .then(a.slot.departure_s.cmp(&b.slot.departure_s))
    });
    let mut arcs = BTreeMap::new();
    for (id, o, d) in s.route_arcs {
        if arcs.insert(id, (o, d)).is_some() {
            return Err("duplicate road arc".into());
        }
    }
    let mut costs = BTreeMap::new();
    for (id, cost) in s.route_costs {
        if !cost.is_finite()
            || cost < 0.
            || !arcs.contains_key(&id)
            || costs.insert(id, cost).is_some()
        {
            return Err("invalid road cost".into());
        }
    }
    if costs.len() != arcs.len() {
        return Err("missing arc costs".into());
    }
    let mut turns = BTreeMap::<String, Vec<String>>::new();
    for (a, b) in s.allowed_turns {
        if arcs.get(&a).ok_or("unknown turn arc")?.1 != arcs.get(&b).ok_or("unknown turn arc")?.0 {
            return Err("disconnected turn".into());
        }
        turns.entry(a).or_default().push(b);
    }
    for t in turns.values_mut() {
        t.sort();
        t.dedup();
    }
    let declared_paths = s.corridor_routes.into_iter().collect();
    let source = Source {
        cohorts,
        runs,
        noncar_intrazonal_bus_equivalent_q: intra,
        noncar_interzonal_legs,
        calendar_legs,
        cargo_millikg: cargo,
        dwell_s: integer(c.config[3])?,
        city_identity: c.city_identity,
        schedule_identity: c.schedule_identity,
        static_identity: s.identity,
        service_nodes: nodes,
        arcs,
        costs,
        turns,
        declared_paths,
    };
    if source.calendar_legs != leg_count
        || source.cohorts.len() != cohort_count
        || source.runs.len() != 24
        || source.cargo_millikg != 1_000_000
        || mul(2, sum(source.cohorts.iter().map(|x| x.mass_q))?)? != mul(bus_legs, Q)?
    {
        return Err("original factorized source totals differ".into());
    }
    Ok(source)
}
#[cfg(test)]
fn fixture() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json"
    ))
    .unwrap()
}
#[cfg(test)]
mod source_tests {
    use super::*;
    #[test]
    fn frozen_factorized_source_and_invalid_identity() {
        let raw = fixture();
        let s = read_source(&raw).unwrap();
        assert_eq!(s.cohorts.len(), 153036);
        assert_eq!(
            sum(s.runs.iter().map(|x| x.slot.capacity_q)).unwrap(),
            960 * Q
        );
        assert_eq!(s.noncar_interzonal_legs, 304764);
        let mut bad = raw;
        bad.push(b' ');
        assert!(read_source(&bad).is_err());
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FixedRun {
    pub id: String,
    pub od: Od,
    pub departure_s: u64,
    pub capacity_q: u64,
    pub direct_assigned_q: u64,
    pub outward_assigned_q: u64,
    pub return_assigned_q: u64,
    pub optimistic_served_q: u64,
    pub parent_aware_served_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OdProof {
    pub od: Od,
    pub demand_q: u64,
    pub od_only: Cut,
    pub start_only: Cut,
    pub declared_ready_all_later: Cut,
    pub outward_declared_ready: Cut,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OriginalProof {
    pub bus_person_demand_q: u64,
    pub run_capacity_q: u64,
    pub bus_leg_count: u64,
    pub directed_od_count: usize,
    pub reverse_od_count: usize,
    pub od_compatible_q: u64,
    pub od_incompatible_q: u64,
    pub od_only_ceiling_q: u64,
    pub start_only_ceiling_q: u64,
    pub declared_ready_all_later_ceiling_q: u64,
    pub original_direct_assigned_q: u64,
    pub original_fixed_capacity_ceiling_q: u64,
    pub original_direct_supported_legs: u64,
    pub original_return_assigned_q: u64,
    pub parent_aware_relaxed_ceiling_q: u64,
    pub parent_aware_fixed_ceiling_q: u64,
    pub full_bus_activity_chain_ceiling_q: u64,
    pub return_completion_ceiling_q: u64,
    pub per_od: Vec<OdProof>,
    pub per_run: Vec<FixedRun>,
}
pub fn original_certificate(s: &Source) -> Result<OriginalProof> {
    let mut per_od_slots = BTreeMap::<Od, Vec<Slot>>::new();
    for r in &s.runs {
        per_od_slots
            .entry(r.od.clone())
            .or_default()
            .push(r.slot.clone());
    }
    let reverse = per_od_slots
        .keys()
        .filter(|(o, d)| per_od_slots.contains_key(&(d.clone(), o.clone())))
        .count();
    if reverse != 0 {
        return Err("parent-zero proof does not apply to registry with reverse OD".into());
    }
    // Per compatible OD, build exact aggregated demands for the three
    // nested graphs and the parent-aware outward graph.
    type Batches = [BTreeMap<u64, u64>; 4];
    let mut per_od: BTreeMap<Od, Batches> = per_od_slots
        .keys()
        .cloned()
        .map(|x| (x, std::array::from_fn(|_| BTreeMap::new())))
        .collect();
    let mut fixed = s
        .runs
        .iter()
        .map(|r| {
            (
                r.slot.id.clone(),
                FixedRun {
                    id: r.slot.id.clone(),
                    od: r.od.clone(),
                    departure_s: r.slot.departure_s,
                    capacity_q: r.slot.capacity_q,
                    direct_assigned_q: 0,
                    outward_assigned_q: 0,
                    return_assigned_q: 0,
                    optimistic_served_q: 0,
                    parent_aware_served_q: 0,
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut supported_legs = 0u64;
    let mut compatible = 0u64;
    let demand = mul(2, sum(s.cohorts.iter().map(|x| x.mass_q))?)?;
    for c in &s.cohorts {
        for (od, start, ready, is_return) in [
            (
                (c.origin.clone(), c.destination.clone()),
                c.outward[0],
                c.out_ready_s,
                false,
            ),
            (
                (c.destination.clone(), c.origin.clone()),
                c.home[0],
                c.home_ready_s,
                true,
            ),
        ] {
            let Some(slots) = per_od_slots.get(&od) else {
                continue;
            };
            compatible = add(compatible, c.mass_q)?;
            let a = per_od.get_mut(&od).ok_or("missing OD bins")?;
            for (k, t) in [(0, 0), (1, start), (2, ready)] {
                let n = a[k].entry(t).or_default();
                *n = add(*n, c.mass_q)?;
            }
            if !is_return {
                let n = a[3].entry(ready).or_default();
                *n = add(*n, c.mass_q)?;
            }
            if let Some(first) = slots.iter().find(|r| r.departure_s >= ready) {
                supported_legs = add(supported_legs, 1)?;
                let x = fixed.get_mut(&first.id).ok_or("missing fixed run")?;
                x.direct_assigned_q = add(x.direct_assigned_q, c.mass_q)?;
                if is_return {
                    x.return_assigned_q = add(x.return_assigned_q, c.mass_q)?;
                } else {
                    x.outward_assigned_q = add(x.outward_assigned_q, c.mass_q)?;
                }
            }
        }
    }
    let mut proofs = Vec::new();
    for (od, a) in per_od {
        let slots = &per_od_slots[&od];
        let cert = |k: usize| {
            let batches = a[k]
                .iter()
                .map(|(&ready_s, &mass_q)| Demand { ready_s, mass_q })
                .collect::<Vec<_>>();
            suffix_certificate(&batches, slots)
        };
        let od_only = cert(0)?;
        let start_only = cert(1)?;
        let declared_ready_all_later = cert(2)?;
        let outward_declared_ready = cert(3)?;
        if od_only.served_q < start_only.served_q
            || start_only.served_q < declared_ready_all_later.served_q
            || declared_ready_all_later.served_q < outward_declared_ready.served_q
        {
            return Err("nested graph ceiling order violated".into());
        }
        proofs.push(OdProof {
            od,
            demand_q: od_only.demand_q,
            od_only,
            start_only,
            declared_ready_all_later,
            outward_declared_ready,
        });
    }
    let mut per_run = fixed.into_values().collect::<Vec<_>>();
    per_run.sort_by(|a, b| a.od.cmp(&b.od).then(a.departure_s.cmp(&b.departure_s)));
    for r in &mut per_run {
        r.optimistic_served_q = r.direct_assigned_q.min(r.capacity_q);
        r.parent_aware_served_q = r.outward_assigned_q.min(r.capacity_q);
    }
    let fixed_ceiling = sum(per_run.iter().map(|r| r.optimistic_served_q))?;
    let parent_fixed = sum(per_run.iter().map(|r| r.parent_aware_served_q))?;
    let relaxed = sum(proofs.iter().map(|r| r.declared_ready_all_later.served_q))?;
    let parent_relaxed = sum(proofs.iter().map(|r| r.outward_declared_ready.served_q))?;
    let capacity = sum(per_run.iter().map(|r| r.capacity_q))?;
    if fixed_ceiling > relaxed || parent_fixed > parent_relaxed || compatible > demand {
        return Err("original ceiling consistency".into());
    }
    Ok(OriginalProof {
        bus_person_demand_q: demand,
        run_capacity_q: capacity,
        bus_leg_count: mul(2, s.cohorts.len() as u64)?,
        directed_od_count: per_od_slots.len(),
        reverse_od_count: reverse,
        od_compatible_q: compatible,
        od_incompatible_q: demand - compatible,
        od_only_ceiling_q: sum(proofs.iter().map(|r| r.od_only.served_q))?,
        start_only_ceiling_q: sum(proofs.iter().map(|r| r.start_only.served_q))?,
        declared_ready_all_later_ceiling_q: relaxed,
        original_direct_assigned_q: sum(per_run.iter().map(|r| r.direct_assigned_q))?,
        original_fixed_capacity_ceiling_q: fixed_ceiling,
        original_direct_supported_legs: supported_legs,
        original_return_assigned_q: sum(per_run.iter().map(|r| r.return_assigned_q))?,
        parent_aware_relaxed_ceiling_q: parent_relaxed,
        parent_aware_fixed_ceiling_q: parent_fixed,
        full_bus_activity_chain_ceiling_q: 0,
        return_completion_ceiling_q: 0,
        per_od: proofs,
        per_run,
    })
}
#[cfg(test)]
mod original_tests {
    use super::*;
    #[test]
    fn source_parent_and_temporal_ceiling() {
        let s = read_source(&fixture()).unwrap();
        let p = original_certificate(&s).unwrap();
        assert_eq!(p.bus_person_demand_q, 30000 * Q);
        assert_eq!(p.run_capacity_q, 960 * Q);
        assert_eq!(p.directed_od_count, 4);
        assert_eq!(p.reverse_od_count, 0);
        assert_eq!(p.original_direct_supported_legs, 18);
        assert_eq!(p.return_completion_ceiling_q, 0);
        assert_eq!(p.parent_aware_fixed_ceiling_q, 8_988_060_000);
        assert!(p.original_direct_assigned_q > p.parent_aware_fixed_ceiling_q);
    }
}

const PAIR_LIMIT: usize = 12;
const OUT_DEP: u64 = 43200;
const HOME_DEP: u64 = 75600;
const RIDE: u64 = 3600;
const DAY: u64 = 86400;
const SEATS_Q: u64 = 40 * Q;

impl Source {
    /// Exact declared directed-arc/turn topology, with stored nominal cost.
    /// Cost is a route metric, not a guarantee of realized travel time.
    pub fn path_cost(&self, od: &Od, path: &[String]) -> Result<f64> {
        let o = self
            .service_nodes
            .get(&od.0)
            .ok_or("missing source service node")?;
        let d = self
            .service_nodes
            .get(&od.1)
            .ok_or("missing destination service node")?;
        let first = path.first().ok_or("empty road path")?;
        let last = path.last().ok_or("empty road path")?;
        if &self.arcs.get(first).ok_or("unknown first arc")?.0 != o
            || &self.arcs.get(last).ok_or("unknown last arc")?.1 != d
        {
            return Err("route endpoint mismatch".into());
        }
        for p in path.windows(2) {
            let a = self.arcs.get(&p[0]).ok_or("unknown arc")?;
            let b = self.arcs.get(&p[1]).ok_or("unknown arc")?;
            if a.1 != b.0
                || !self
                    .turns
                    .get(&p[0])
                    .is_some_and(|x| x.binary_search(&p[1]).is_ok())
            {
                return Err("illegal road turn".into());
            }
        }
        let mut cost = 0.;
        for arc in path {
            cost += *self.costs.get(arc).ok_or("missing route cost")?;
        }
        if !cost.is_finite() {
            return Err("nonfinite route cost".into());
        }
        Ok(cost)
    }
    pub fn original_path_checks(&self) -> Result<Vec<Value>> {
        if self.declared_paths.len() != self.runs.len() {
            return Err("original path/run count mismatch".into());
        }
        self.runs.iter().map(|r|{
            let path=self.declared_paths.get(&r.slot.id).ok_or("missing original run path")?;
            Ok(json!({"id":r.slot.id,"od":r.od,"path":path,"nominal_cost_s":self.path_cost(&r.od,path)?}))
        }).collect()
    }
    /// Deterministic shortest-hop path in the graph of legal directed arcs.
    /// Lexicographic order is inherited from BTreeMap and sorted turn lists.
    pub fn path(&self, od: &Od) -> Result<Option<Vec<String>>> {
        let o = self
            .service_nodes
            .get(&od.0)
            .ok_or("missing source service node")?;
        let d = self
            .service_nodes
            .get(&od.1)
            .ok_or("missing destination service node")?;
        if o == d {
            return Ok(None);
        }
        let mut todo = VecDeque::new();
        let mut pred = BTreeMap::<String, Option<String>>::new();
        for (id, (a, _)) in &self.arcs {
            if a == o {
                todo.push_back(id.clone());
                pred.insert(id.clone(), None);
            }
        }
        while let Some(id) = todo.pop_front() {
            if &self.arcs[&id].1 == d {
                let mut path = vec![id.clone()];
                let mut key = id;
                while let Some(parent) = pred[&key].clone() {
                    key = parent;
                    path.push(key.clone());
                }
                path.reverse();
                self.path_cost(od, &path)?;
                return Ok(Some(path));
            }
            if let Some(turns) = self.turns.get(&id) {
                for j in turns {
                    if !pred.contains_key(j) {
                        pred.insert(j.clone(), Some(id.clone()));
                        todo.push_back(j.clone());
                    }
                }
            }
        }
        Ok(None)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PairedAllocation {
    pub cohort_id: u64,
    pub outward_leg: String,
    pub return_leg: String,
    pub mass_q: u64,
    pub purpose: String,
    pub out_ready_s: u64,
    pub out_complete_s: u64,
    pub return_ready_s: u64,
    pub return_complete_s: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PairedRun {
    pub id: String,
    pub od: Od,
    pub departure_s: u64,
    pub scheduled_ride_s: u64,
    pub capacity_q: u64,
    pub path: Vec<String>,
    pub nominal_cost_s: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PairedGroup {
    pub od: Od,
    pub demand_q: u64,
    pub matched_pair_q: u64,
    pub outward: PairedRun,
    pub home: PairedRun,
    pub allocations: Vec<PairedAllocation>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Considered {
    pub od: Od,
    pub demand_q: u64,
    pub reward_upper_q: u64,
    pub decision: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Alternative {
    pub scenario_identity: String,
    pub scope: String,
    pub declared_original_runs: usize,
    pub original_run_ids_unused_in_witness: Vec<String>,
    pub added_runs: usize,
    pub total_declared_runs: usize,
    pub added_seat_capacity_q: u64,
    pub positive_interzonal_groups: usize,
    pub considered_groups: Vec<Considered>,
    pub selected_groups: Vec<PairedGroup>,
    pub full_activity_chain_mass_q: u64,
    pub conditional_bus_completed_trip_q: u64,
    pub unallocated_bus_trip_q: u64,
    pub unused_added_seat_capacity_q: u64,
    pub same_bus_demand_q: u64,
}
fn paired_times(c: &Cohort, dwell: u64) -> Result<[u64; 4]> {
    let out_ready = add(c.outward[1], c.origin_access_s)?;
    let out_complete = add(add(OUT_DEP, RIDE)?, c.destination_access_s)?;
    let home_ready = add(
        c.home[1].max(add(out_complete, dwell)?),
        c.destination_access_s,
    )?;
    let home_complete = add(add(HOME_DEP, RIDE)?, c.origin_access_s)?;
    Ok([out_ready, out_complete, home_ready, home_complete])
}
pub fn alternative_certificate(s: &Source) -> Result<Alternative> {
    let mut groups = BTreeMap::<Od, Vec<&Cohort>>::new();
    for c in &s.cohorts {
        if !c.intrazonal && c.origin != c.destination {
            groups
                .entry((c.origin.clone(), c.destination.clone()))
                .or_default()
                .push(c);
        }
    }
    let count = groups.len();
    let mut ranked = groups
        .into_iter()
        .map(|(od, cs)| Ok((sum(cs.iter().map(|c| c.mass_q))?, od, cs)))
        .collect::<Result<Vec<_>>>()?;
    ranked.sort_by(|a, b| b.0.min(SEATS_Q).cmp(&a.0.min(SEATS_Q)).then(a.1.cmp(&b.1)));
    let mut selected = Vec::new();
    let mut considered = Vec::new();
    for (demand, od, cs) in ranked {
        if selected.len() == PAIR_LIMIT {
            break;
        }
        let reward = mul(2, demand.min(SEATS_Q))?;
        let times = cs
            .iter()
            .map(|c| paired_times(c, s.dwell_s))
            .collect::<Result<Vec<_>>>()?;
        let mut record = Considered {
            od: od.clone(),
            demand_q: demand,
            reward_upper_q: reward,
            decision: String::new(),
        };
        if times
            .iter()
            .any(|x| x[0] > OUT_DEP || x[2] > HOME_DEP || x[3] > DAY)
        {
            record.decision = "TIME_WINDOW_NOT_ADMITTED".into();
            considered.push(record);
            continue;
        }
        let reverse = (od.1.clone(), od.0.clone());
        let Some(forward_path) = s.path(&od)? else {
            record.decision = "NO_FORWARD_LEGAL_PATH".into();
            considered.push(record);
            continue;
        };
        let Some(reverse_path) = s.path(&reverse)? else {
            record.decision = "NO_RETURN_LEGAL_PATH".into();
            considered.push(record);
            continue;
        };
        let forward_cost = s.path_cost(&od, &forward_path)?;
        let reverse_cost = s.path_cost(&reverse, &reverse_path)?;
        if forward_cost > RIDE as f64 || reverse_cost > RIDE as f64 {
            record.decision = "NOMINAL_ROUTE_COST_EXCEEDS_AUTHORED_DURATION".into();
            considered.push(record);
            continue;
        }
        let id = format!("g06-paired-{:02}", selected.len() + 1);
        let matched = demand.min(SEATS_Q);
        let mut left = matched;
        let mut allocation = Vec::new();
        for (c, t) in cs.iter().zip(times) {
            if left == 0 {
                break;
            }
            let mass = left.min(c.mass_q);
            left -= mass;
            allocation.push(PairedAllocation {
                cohort_id: c.id,
                outward_leg: format!("c{}:out", c.id),
                return_leg: format!("c{}:home", c.id),
                mass_q: mass,
                purpose: c.purpose.clone(),
                out_ready_s: t[0],
                out_complete_s: t[1],
                return_ready_s: t[2],
                return_complete_s: t[3],
            });
        }
        if left != 0 {
            return Err("paired allocation mass missing".into());
        }
        selected.push(PairedGroup {
            od: od.clone(),
            demand_q: demand,
            matched_pair_q: matched,
            outward: PairedRun {
                id: format!("{id}:out"),
                od: od.clone(),
                departure_s: OUT_DEP,
                scheduled_ride_s: RIDE,
                capacity_q: SEATS_Q,
                path: forward_path,
                nominal_cost_s: forward_cost,
            },
            home: PairedRun {
                id: format!("{id}:home"),
                od: reverse,
                departure_s: HOME_DEP,
                scheduled_ride_s: RIDE,
                capacity_q: SEATS_Q,
                path: reverse_path,
                nominal_cost_s: reverse_cost,
            },
            allocations: allocation,
        });
        record.decision = "ADMITTED".into();
        considered.push(record);
    }
    let mass = sum(selected.iter().map(|x| x.matched_pair_q))?;
    let complete = mul(2, mass)?;
    let demand = mul(2, sum(s.cohorts.iter().map(|x| x.mass_q))?)?;
    let added = selected.len() * 2;
    let seats = mul(added as u64, SEATS_Q)?;
    if complete > demand || complete > seats {
        return Err("paired allocation bound".into());
    }
    Ok(Alternative{scenario_identity:"akm2-g06-paired-service-24-v0".into(),
        scope:"authored dedicated noninteracting carriers with fixed scheduled ride times; same original demand, original runs unused in this witness, no road simulation or release credit".into(),
        declared_original_runs:s.runs.len(),original_run_ids_unused_in_witness:s.runs.iter().map(|r|r.slot.id.clone()).collect(),
        added_runs:added,total_declared_runs:s.runs.len()+added,added_seat_capacity_q:seats,
        positive_interzonal_groups:count,considered_groups:considered,selected_groups:selected,
        full_activity_chain_mass_q:mass,conditional_bus_completed_trip_q:complete,
        unallocated_bus_trip_q:demand-complete,unused_added_seat_capacity_q:seats-complete,same_bus_demand_q:demand})
}

fn close(a: f64, b: f64) -> Result<()> {
    if a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-7 {
        Ok(())
    } else {
        Err(format!("native support comparison differs: {a} vs {b}"))
    }
}
fn num(v: &Value, p: &str) -> Result<f64> {
    v.pointer(p)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("missing native numeric field {p}"))
}
fn persons(q: u64) -> f64 {
    q as f64 / Q as f64
}
pub fn receipt(manifest: &[u8], native_raw: &[u8]) -> Result<Value> {
    let s = read_source(manifest)?;
    let native: Value = serde_json::from_slice(native_raw).map_err(|e| e.to_string())?;
    if native["schema"] != "akm_d09_support_v1"
        || native["status"] != "EXECUTED_FOR_REVIEW"
        || native["manifest_sha256"] != SOURCE_SHA
        || native["executable_sha256"]
            != "45490cf4c73867f96a221bf99a2f8c8354e08935a5a4eb700f4c1dafc38e035a"
        || native["calendar_legs"] != s.calendar_legs
        || native["unsupported_legs"] != 610820
    {
        return Err("native census identity or schema mismatch".into());
    }
    let original = original_certificate(&s)?;
    let paths = s.original_path_checks()?;
    let alt = alternative_certificate(&s)?;
    let bus = persons(original.bus_person_demand_q);
    let bus_ceiling = persons(original.parent_aware_fixed_ceiling_q);
    let car = 12. * bus / 5.;
    let noncar = 3. * bus / 5.;
    let noncar_ceiling = 3. * persons(s.noncar_intrazonal_bus_equivalent_q) / 5.;
    let mut direct_bus = 0.;
    let mut direct_bus_loss = 0.;
    let mut direct_car_loss = 0.;
    let mut direct_noncar_loss = 0.;
    let mut freight_veh = 0.;
    let mut freight_kg = 0.;
    let mut direct_bus_zero_legs = 0.;
    for g in native["groups"].as_array().ok_or("native groups missing")? {
        match g["mode"].as_str() {
            Some("\"bus\"") => {
                direct_bus += num(g, "/amounts/0")?;
                direct_bus_loss += num(g, "/direct_uncompleted_lower_bound/0")?;
                direct_bus_zero_legs += num(g, "/zero_direct_support_legs")?;
            }
            Some("\"car\"") => direct_car_loss += num(g, "/direct_uncompleted_lower_bound/0")?,
            Some("\"noncar\"") => {
                direct_noncar_loss += num(g, "/direct_uncompleted_lower_bound/0")?
            }
            Some("\"freight\"") => {
                freight_veh += num(g, "/amounts/1")? - num(g, "/direct_uncompleted_lower_bound/1")?;
                freight_kg += num(g, "/amounts/2")? - num(g, "/direct_uncompleted_lower_bound/2")?;
            }
            _ => return Err("unknown native mode".into()),
        }
    }
    close(direct_bus, bus)?;
    close(
        direct_bus - direct_bus_loss,
        persons(original.original_direct_assigned_q),
    )?;
    close(
        direct_bus_zero_legs,
        (original.bus_leg_count - original.original_direct_supported_legs) as f64,
    )?;
    close(direct_car_loss, 0.)?;
    close(direct_noncar_loss, noncar - noncar_ceiling)?;
    let terminal = native["windows"]
        .as_array()
        .and_then(|x| x.last())
        .ok_or("native terminal window")?;
    close(num(terminal, "/time_s")?, DAY as f64)?;
    let cargo = s.cargo_millikg as f64 / 1000.;
    let requested = [
        car + bus + noncar,
        car / 1.25 + bus / 25. + cargo / 1000.,
        cargo,
    ];
    let ceiling = [
        car + bus_ceiling + noncar_ceiling,
        car / 1.25 + bus_ceiling / 25. + freight_veh,
        freight_kg,
    ];
    let unmet: [f64; 3] = std::array::from_fn(|i| requested[i] - ceiling[i]);
    for i in 0..3 {
        close(requested[i], num(terminal, &format!("/requested/{i}"))?)?;
        close(
            ceiling[i],
            num(terminal, &format!("/optimistic_completion_ceiling/{i}"))?,
        )?;
        close(
            unmet[i],
            num(terminal, &format!("/uncompleted_lower_bound/{i}"))?,
        )?;
    }
    Ok(
        json!({"schema":"metroflow_akm2_g06_v0","model_identity":"akm2-g06-static-service-certificate-v0",
        "status":"VERIFIED_SCOPED","scope":"static original service upper bound and separate authored paired-service feasible allocation; no transport tick, no product release",
        "manifest_sha256":SOURCE_SHA,"native_census_sha256":format!("{:x}",Sha256::digest(native_raw)),
        "city_identity":s.city_identity,"schedule_identity":s.schedule_identity,"static_identity":s.static_identity,
        "quanta_per_person":Q,"calendar_legs":s.calendar_legs,"source_unsupported_legs_native":native["unsupported_legs"],
        "original":original,"original_route_checks":paths,"alternative":alt,
        "original_all_mode_bound":{"requested":requested,"optimistic_completion_ceiling":ceiling,"uncompleted_lower_bound":unmet,
            "units":["person-trip","vehicle-equivalent intent","kg cargo"],"car_person_requested":car,"bus_person_requested":bus,
            "noncar_person_requested":noncar,"car_person_ceiling":car,"bus_person_ceiling":bus_ceiling,
            "noncar_person_ceiling":noncar_ceiling,"freight_vehicle_ceiling":freight_veh,"freight_cargo_ceiling_kg":freight_kg,
            "scope":"capacity/parent necessary upper bound, not realized completion"},
        "alternative_unassessed_other_modes":{"car_person_requested":car,"car_vehicle_equivalent_requested":car/1.25,
            "noncar_person_requested":noncar,"noncar_vehicle_equivalent_requested":0.,
            "freight_cargo_requested_kg":cargo,"freight_vehicle_equivalent_requested":cargo/1000.,
            "status":"UNCHANGED_DEMAND_NOT_ASSIGNED_BY_THIS_CERTIFICATE"},
        "alternative_bus_intent_ledger":{"requested_person_trips":bus,
            "conditional_assigned_person_trips":persons(alt.conditional_bus_completed_trip_q),
            "unallocated_person_trips":persons(alt.unallocated_bus_trip_q),
            "requested_vehicle_equivalent":bus/25.,
            "conditional_assigned_vehicle_equivalent":persons(alt.conditional_bus_completed_trip_q)/25.,
            "unallocated_vehicle_equivalent":persons(alt.unallocated_bus_trip_q)/25.,
            "physical_runs_are_separate":true},
        "native_support_reproduced":true,"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}

#[cfg(test)]
mod paired_tests {
    use super::*;
    #[test]
    fn alternate_paired_mass_and_legal_paths() {
        let s = read_source(&fixture()).unwrap();
        assert_eq!(s.original_path_checks().unwrap().len(), 24);
        let a = alternative_certificate(&s).unwrap();
        assert_eq!(a.added_runs, 24);
        assert_eq!(a.total_declared_runs, 48);
        assert_eq!(a.selected_groups.len(), 12);
        assert_eq!(
            a.conditional_bus_completed_trip_q,
            2 * a.full_activity_chain_mass_q
        );
        assert_eq!(
            a.same_bus_demand_q,
            a.conditional_bus_completed_trip_q + a.unallocated_bus_trip_q
        );
        assert!(a.full_activity_chain_mass_q > 0);
        let mut seen = BTreeSet::new();
        for g in a.selected_groups {
            assert_eq!(
                g.matched_pair_q,
                sum(g.allocations.iter().map(|x| x.mass_q)).unwrap()
            );
            assert!(
                g.matched_pair_q <= g.outward.capacity_q && g.matched_pair_q <= g.home.capacity_q
            );
            assert!(s.path_cost(&g.outward.od, &g.outward.path).unwrap() <= RIDE as f64);
            assert!(s.path_cost(&g.home.od, &g.home.path).unwrap() <= RIDE as f64);
            for x in g.allocations {
                assert!(seen.insert(x.cohort_id));
                assert!(
                    x.out_ready_s <= OUT_DEP
                        && x.return_ready_s <= HOME_DEP
                        && x.return_complete_s <= DAY
                );
                assert!(x.return_ready_s >= x.out_complete_s + s.dwell_s);
            }
        }
    }
    #[test]
    fn exact_cut_edge_cases() {
        let empty = suffix_certificate(
            &[Demand {
                ready_s: 99,
                mass_q: 5,
            }],
            &[],
        )
        .unwrap();
        assert_eq!((empty.served_q, empty.cut_q), (0, 0));
        let s = vec![
            Slot {
                id: "a".into(),
                departure_s: 10,
                capacity_q: 2,
            },
            Slot {
                id: "b".into(),
                departure_s: 10,
                capacity_q: 3,
            },
        ];
        let d = vec![
            Demand {
                ready_s: 10,
                mass_q: 4,
            },
            Demand {
                ready_s: 11,
                mass_q: 9,
            },
        ];
        let x = suffix_certificate(&d, &s).unwrap();
        assert_eq!((x.served_q, x.cut_q, x.unserved_q), (4, 4, 9));
        assert!(suffix_certificate(&d, &[s[0].clone(), s[0].clone()]).is_err());
        assert!(suffix_certificate(
            &[
                Demand {
                    ready_s: 0,
                    mass_q: u64::MAX
                },
                Demand {
                    ready_s: 0,
                    mass_q: 1
                }
            ],
            &s
        )
        .is_err());
    }
    #[test]
    fn malformed_native_census_refused() {
        let raw = fixture();
        assert!(receipt(&raw, b"{}").is_err());
    }
}

/// Deterministic diagnostic report from the native certificate, not a new scenario.
pub fn summarize(raw: &[u8]) -> Result<Value> {
    let r: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if r["schema"] != "metroflow_akm2_g06_v0"
        || r["model_identity"] != "akm2-g06-static-service-certificate-v0"
        || r["status"] != "VERIFIED_SCOPED"
        || r["manifest_sha256"] != SOURCE_SHA
        || r["quanta_per_person"] != Q
    {
        return Err("summary receipt identity mismatch".into());
    }
    let o: OriginalProof =
        serde_json::from_value(r["original"].clone()).map_err(|e| e.to_string())?;
    let a: Alternative =
        serde_json::from_value(r["alternative"].clone()).map_err(|e| e.to_string())?;
    let stages = [
        ("demand", o.bus_person_demand_q),
        (
            "aggregate_seats",
            o.run_capacity_q.min(o.bus_person_demand_q),
        ),
        ("od_only", o.od_only_ceiling_q),
        ("profile_start_only", o.start_only_ceiling_q),
        (
            "declared_ready_all_later",
            o.declared_ready_all_later_ceiling_q,
        ),
        (
            "native_fixed_assignment",
            o.original_fixed_capacity_ceiling_q,
        ),
        ("native_parent_aware", o.parent_aware_fixed_ceiling_q),
    ];
    let mut losses = Vec::new();
    for w in stages.windows(2) {
        let loss = w[0].1.checked_sub(w[1].1).ok_or("nested ceiling order")?;
        losses.push(
            json!({"from":w[0].0,"to":w[1].0,"loss_q":loss,"loss_person_trips":persons(loss)}),
        );
    }
    let unmet = o.bus_person_demand_q - o.parent_aware_fixed_ceiling_q;
    let recovered = sum(losses.iter().map(|x| x["loss_q"].as_u64().unwrap()))?;
    if unmet != recovered {
        return Err("telescoping loss mismatch".into());
    }
    let assigned_runs = o.per_run.iter().filter(|x| x.direct_assigned_q > 0).count();
    let binding = o
        .per_run
        .iter()
        .filter(|x| x.direct_assigned_q > x.capacity_q)
        .count();
    let mut prefix = Vec::new();
    let mut running = 0u64;
    for (i, g) in a.selected_groups.iter().enumerate() {
        running = add(running, g.matched_pair_q)?;
        if [1, 2, 4, 8, 12].contains(&(i + 1)) {
            prefix.push(json!({"pair_budget":i+1,"optimal_activity_mass_q_under_restricted_contract":running,
                "conditional_trip_mass_q":mul(2,running)?,"conditional_trip_persons":persons(mul(2,running)?)}));
        }
    }
    let mut min_out_slack = u64::MAX;
    let mut min_return_slack = u64::MAX;
    let mut min_day_slack = u64::MAX;
    let mut max_nominal_cost = 0f64;
    let mut cohorts = 0;
    for g in &a.selected_groups {
        max_nominal_cost = max_nominal_cost
            .max(g.outward.nominal_cost_s)
            .max(g.home.nominal_cost_s);
        for p in &g.allocations {
            min_out_slack = min_out_slack.min(
                g.outward
                    .departure_s
                    .checked_sub(p.out_ready_s)
                    .ok_or("negative outward slack")?,
            );
            min_return_slack = min_return_slack.min(
                g.home
                    .departure_s
                    .checked_sub(p.return_ready_s)
                    .ok_or("negative return slack")?,
            );
            min_day_slack = min_day_slack.min(
                DAY.checked_sub(p.return_complete_s)
                    .ok_or("negative end-of-day slack")?,
            );
            cohorts += 1;
        }
    }
    Ok(
        json!({"schema":"metroflow_akm2_g06_summary_v0","source_sha256":format!("{:x}",Sha256::digest(raw)),
        "scope":"telescoping nested static upper bounds, separate authored paired certificate; not measured traffic completion",
        "quanta_per_person":Q,
        "ceiling_stages":stages.iter().map(|(id,q)|json!({"id":id,"mass_q":q,"person_trips":persons(*q)})).collect::<Vec<_>>(),
        "nonoverlapping_loss_decomposition":losses,"bus_uncompleted_lower_bound_person":persons(unmet),
        "original_direct_supported_leg_count":o.original_direct_supported_legs,
        "original_assigned_runs":assigned_runs,"original_capacity_binding_runs":binding,
        "original_direct_seat_utilization_fraction":o.original_fixed_capacity_ceiling_q as f64/o.run_capacity_q as f64,
        "original_parent_aware_seat_utilization_upper_fraction":o.parent_aware_fixed_ceiling_q as f64/o.run_capacity_q as f64,
        "original_full_chain_ceiling_person":persons(o.full_bus_activity_chain_ceiling_q),
        "alternative_pair_prefix_values":prefix,"alternative_assigned_cohort_count":cohorts,
        "alternative_added_seat_utilization_fraction":a.conditional_bus_completed_trip_q as f64/a.added_seat_capacity_q as f64,
        "alternative_unallocated_person_trips":persons(a.unallocated_bus_trip_q),
        "alternative_min_outward_slack_s":min_out_slack,"alternative_min_return_slack_s":min_return_slack,
        "alternative_min_end_of_day_slack_s":min_day_slack,"alternative_max_nominal_route_cost_s":max_nominal_cost,
        "alternative_prefix_scope":"mathematical prefixes of the same one authored scenario, not additional executed service scenarios"}),
    )
}

/// Source-specific byte identities, not interchangeable city labels.
pub const RIVER_SHA: &str = "dfea9809dd226bf655fd2151959605b35bffa8c7179d5c1010bfc813fd2edb1f";
pub const COASTAL_SHA: &str = "dd7c954a970a740111beac441dfb840505fe25b4f8eb5300727a3aede4b4392a";
pub fn read_registered_source(raw: &[u8]) -> Result<Source> {
    let h = format!("{:x}", Sha256::digest(raw));
    parse_registered(raw, &h)
}
#[cfg(test)]
mod heldout_source_tests {
    use super::*;
    #[test]
    fn original_sources_keep_distinct_exact_census() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../artifacts/akm3_k11_original_preflight_20261130/manifests");
        for (name, cohorts, legs, bus) in [
            ("river_weekday_s17", 848868, 5093765, 30000),
            ("coastal_weekend_s41", 408212, 2449750, 25000),
        ] {
            let raw = std::fs::read(root.join(format!("{name}.dt10.json"))).unwrap();
            let s = read_registered_source(&raw).unwrap();
            assert_eq!(s.cohorts.len(), cohorts);
            assert_eq!(s.calendar_legs, legs);
            assert_eq!(
                2 * sum(s.cohorts.iter().map(|x| x.mass_q)).unwrap(),
                bus * Q
            );
            assert_eq!(s.cargo_millikg, 1000000);
            assert_eq!(s.runs.len(), 24);
            assert!(read_source(&raw).is_err());
            let mut bad = raw;
            bad.push(b' ');
            assert!(read_registered_source(&bad).is_err());
        }
    }
}
