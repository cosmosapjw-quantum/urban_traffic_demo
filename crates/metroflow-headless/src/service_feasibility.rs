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
    let x: Manifest = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let c = x.calendar;
    let s = x.static_data;
    if x.schema != "metroflow_native_declaration_v1"
        || c.city_identity != s.city_identity
        || c.schedule_identity != s.schedule_identity
        || c.config != vec![100000., 0.2, 0., 3600., 1000.]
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
    if source.calendar_legs != 918450
        || source.cohorts.len() != 153036
        || source.runs.len() != 24
        || source.cargo_millikg != 1_000_000
        || mul(2, sum(source.cohorts.iter().map(|x| x.mass_q))?)? != mul(30000, Q)?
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
