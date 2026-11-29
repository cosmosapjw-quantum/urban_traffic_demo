//! K06 fixed-chain timetable certificate. All clocks in integer 1/32 s ticks.
use crate::service_feasibility::{Cohort, Result, Q};
use serde::{Deserialize, Serialize};
const HZ: u64 = 32;
const DAY: u64 = 86400 * HZ;
const CHANGE: u64 = 5 * HZ;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Eligible {
    pub id: u64,
    pub mass: u64,
    pub outbound: bool,
    pub full: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cut {
    pub outbound_eligible_q: u64,
    pub full_eligible_q: u64,
    pub outbound_upper_q: u64,
    pub full_cut_q: u64,
    pub assigned: Vec<(u64, u64)>,
}
fn sum(xs: impl IntoIterator<Item = u64>) -> Result<u64> {
    xs.into_iter().try_fold(0u64, |a, b| {
        a.checked_add(b).ok_or_else(|| "mass overflow".into())
    })
}
fn cut(rows: &[Eligible], capacity: [u64; 4]) -> Result<Cut> {
    let out = sum(rows.iter().filter(|x| x.outbound).map(|x| x.mass))?;
    let full = sum(rows.iter().filter(|x| x.full).map(|x| x.mass))?;
    if rows.iter().any(|x| x.full && !x.outbound) {
        return Err("full chain without outward".into());
    }
    let bound = full.min(*capacity.iter().min().unwrap());
    let mut remaining = bound;
    let mut assigned = Vec::new();
    for r in rows.iter().filter(|r| r.full) {
        let x = r.mass.min(remaining);
        if x > 0 {
            assigned.push((r.id, x));
            remaining -= x;
        }
    }
    if remaining != 0 {
        return Err("cut construction incomplete".into());
    }
    Ok(Cut {
        outbound_eligible_q: out,
        full_eligible_q: full,
        outbound_upper_q: out.min(capacity[0]).min(capacity[1]),
        full_cut_q: bound,
        assigned,
    })
}
fn transfer(arrive: u64, depart: u64) -> bool {
    arrive < depart && depart - arrive >= CHANGE
}
#[cfg(test)]
mod cuts {
    use super::*;
    #[test]
    fn fixed_cut_matches_exact_and_out_only() {
        let rows = [
            Eligible {
                id: 1,
                mass: 8,
                outbound: true,
                full: true,
            },
            Eligible {
                id: 2,
                mass: 7,
                outbound: true,
                full: false,
            },
            Eligible {
                id: 3,
                mass: 5,
                outbound: true,
                full: true,
            },
        ];
        let c = cut(&rows, [20, 10, 9, 8]).unwrap();
        assert_eq!(c.full_cut_q, 8);
        assert_eq!(c.assigned, vec![(1, 8)]);
        assert_eq!(c.outbound_upper_q, 10);
        assert_eq!(cut(&rows, [20, 10, 0, 0]).unwrap().full_cut_q, 0);
    }
    #[test]
    fn minimum_change_rejects_too_tight() {
        assert!(!transfer(1000, 1159));
        assert!(transfer(1000, 1160));
        assert!(!transfer(1000, 1000));
    }
}

use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Connection {
    pub id: String,
    pub vehicle: String,
    pub from: String,
    pub to: String,
    pub depart: u64,
    pub scheduled_arrive: u64,
    pub arrive: u64,
    pub seat_q: u64,
    pub cargo_g: u64,
    pub path: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fleet {
    pub vehicle: String,
    pub initial_stop: String,
    pub final_stop: String,
    pub runs: usize,
}
fn validate_fleet(runs: &[Connection]) -> Result<Vec<Fleet>> {
    let mut ids = BTreeSet::new();
    let mut fleets = BTreeMap::<&str, Vec<&Connection>>::new();
    for r in runs {
        if !ids.insert(&r.id)
            || r.id.is_empty()
            || r.vehicle.is_empty()
            || r.from == r.to
            || r.path.is_empty()
            || r.depart >= r.scheduled_arrive
            || r.scheduled_arrive > r.arrive
            || r.arrive > DAY
            || r.seat_q > 0 && r.cargo_g > 0
        {
            return Err("invalid connection identity, time or units".into());
        }
        fleets.entry(&r.vehicle).or_default().push(r);
    }
    let mut out = Vec::new();
    for (vehicle, mut rs) in fleets {
        rs.sort_by_key(|r| (r.depart, &r.id));
        for ab in rs.windows(2) {
            if ab[0].to != ab[1].from || !transfer(ab[0].arrive, ab[1].depart) {
                return Err(format!("fleet discontinuity {vehicle}"));
            }
        }
        out.push(Fleet {
            vehicle: vehicle.into(),
            initial_stop: rs[0].from.clone(),
            final_stop: rs.last().unwrap().to.clone(),
            runs: rs.len(),
        });
    }
    Ok(out)
}
fn connection_pair(a: &Connection, b: &Connection) -> bool {
    a.to == b.from && transfer(a.arrive, b.depart)
}
fn ticks(s: u64) -> Result<u64> {
    s.checked_mul(HZ).ok_or_else(|| "clock overflow".into())
}
fn readiness(
    c: &Cohort,
    rs: &[Connection],
    dwell_s: u64,
) -> Result<(Eligible, Option<u64>, Option<u64>)> {
    if ![2, 4].contains(&rs.len()) || rs[0].from != c.origin || rs[1].to != c.destination {
        return Err("wrong outward path".into());
    }
    let start = ticks(
        c.outward[1]
            .checked_add(c.origin_access_s)
            .ok_or("access overflow")?,
    )?;
    let out_end = rs[1]
        .arrive
        .checked_add(ticks(c.destination_access_s)?)
        .ok_or("arrival overflow")?;
    let outbound = start <= rs[0].depart && connection_pair(&rs[0], &rs[1]) && out_end <= DAY;
    if rs.len() == 2 {
        return Ok((
            Eligible {
                id: c.id,
                mass: c.mass_q,
                outbound,
                full: false,
            },
            outbound.then_some(out_end),
            None,
        ));
    }
    if rs[2].from != c.destination || rs[3].to != c.origin {
        return Err("wrong return path".into());
    }
    let ready = ticks(c.home[1])?
        .max(
            out_end
                .checked_add(ticks(dwell_s)?.max(1))
                .ok_or("parent overflow")?,
        )
        .checked_add(ticks(c.destination_access_s)?)
        .ok_or("return access overflow")?;
    let final_end = rs[3]
        .arrive
        .checked_add(ticks(c.origin_access_s)?)
        .ok_or("final access overflow")?;
    let full = outbound
        && ready <= rs[2].depart
        && rs[2].depart > out_end
        && connection_pair(&rs[2], &rs[3])
        && final_end <= DAY;
    Ok((
        Eligible {
            id: c.id,
            mass: c.mass_q,
            outbound,
            full,
        },
        outbound.then_some(out_end),
        full.then_some(final_end),
    ))
}
#[cfg(test)]
mod event_tests {
    use super::*;
    fn run(id: &str, from: &str, to: &str, dep: u64, arr: u64) -> Connection {
        Connection {
            id: id.into(),
            vehicle: "v".into(),
            from: from.into(),
            to: to.into(),
            depart: dep,
            scheduled_arrive: arr,
            arrive: arr,
            seat_q: Q,
            cargo_g: 0,
            path: vec!["arc".into()],
        }
    }
    #[test]
    fn vehicle_reuse_requires_location_and_turnaround() {
        let a = run("a", "x", "h", 0, 1000);
        let mut b = run("b", "h", "x", 1160, 1500);
        assert_eq!(validate_fleet(&[a.clone(), b.clone()]).unwrap()[0].runs, 2);
        b.depart = 1159;
        assert!(validate_fleet(&[a.clone(), b.clone()]).is_err());
        b.depart = 1160;
        b.from = "z".into();
        assert!(validate_fleet(&[a, b]).is_err());
    }
    #[test]
    fn same_stop_and_strict_lag() {
        let a = run("a", "x", "h", 0, 1000);
        assert!(connection_pair(&a, &run("b", "h", "z", 1160, 1500)));
        assert!(!connection_pair(&a, &run("c", "z", "x", 1160, 1500)));
    }
}

use crate::service_feasibility::Od;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Lookup {
    Scan,
    Indexed,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Work {
    pub inspected: usize,
    pub matched_entries: usize,
}
/// Group only declared ODs; preserve source cohort order.
fn gather<'a>(cs: &'a [Cohort], ods: &[Od], mode: Lookup) -> Result<(Vec<Vec<&'a Cohort>>, Work)> {
    let mut lookup = BTreeMap::<(&str, &str), usize>::new();
    for (j, (o, d)) in ods.iter().enumerate() {
        if lookup.insert((o.as_str(), d.as_str()), j).is_some() {
            return Err("duplicate group".into());
        }
    }
    let mut out = vec![Vec::new(); ods.len()];
    let mut work = Work {
        inspected: 0,
        matched_entries: 0,
    };
    match mode {
        Lookup::Scan => {
            for (j, (o, d)) in ods.iter().enumerate() {
                for c in cs {
                    work.inspected += 1;
                    if !c.intrazonal && &c.origin == o && &c.destination == d {
                        out[j].push(c);
                        work.matched_entries += 1;
                    }
                }
            }
        }
        Lookup::Indexed => {
            for c in cs {
                work.inspected += 1;
                if !c.intrazonal {
                    if let Some(&j) = lookup.get(&(c.origin.as_str(), c.destination.as_str())) {
                        out[j].push(c);
                        work.matched_entries += 1;
                    }
                }
            }
        }
    }
    Ok((out, work))
}
#[cfg(test)]
mod grouping_tests {
    use super::*;
    #[test]
    fn index_preserves_exact_original_cohort_order() {
        let make = |id, origin: &str, destination: &str, intrazonal| Cohort {
            id,
            origin: origin.into(),
            destination: destination.into(),
            purpose: "test".into(),
            mass_q: 1,
            outward: [0, 1],
            home: [2, 3],
            out_ready_s: 1,
            home_ready_s: 3,
            origin_access_s: 0,
            destination_access_s: 0,
            intrazonal,
        };
        let cs = [
            make(0, "a", "b", false),
            make(1, "b", "a", false),
            make(2, "a", "b", true),
            make(3, "a", "b", false),
        ];
        let ods = vec![("a".into(), "b".into()), ("b".into(), "a".into())];
        let (a, aw) = gather(&cs, &ods, Lookup::Scan).unwrap();
        let (b, bw) = gather(&cs, &ods, Lookup::Indexed).unwrap();
        let ids = |x: Vec<Vec<&Cohort>>| {
            x.iter()
                .map(|v| v.iter().map(|r| r.id).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(a), ids(b));
        assert_eq!(aw.inspected, 8);
        assert_eq!(bw.inspected, 4);
        assert_eq!(bw.matched_entries, 3);
    }
}

use crate::akm3::owner_checkpoint as k05;
use crate::service_feasibility::{self as g06, PairedGroup, Source};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Instant;
pub const ID: &str = "akm3-k06-timed-transfer-registry-v0";
const ORIGINAL_CERT: &str = "f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175";
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn json_bytes<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Arm {
    RobustClear,
    RobustRed,
    TightClear,
    TightRed,
    ScarceRed,
    OutOnlyRed,
}
pub const ARMS: [Arm; 6] = [
    Arm::RobustClear,
    Arm::RobustRed,
    Arm::TightClear,
    Arm::TightRed,
    Arm::ScarceRed,
    Arm::OutOnlyRed,
];
impl Arm {
    fn red(self) -> bool {
        !matches!(self, Self::RobustClear | Self::TightClear)
    }
    fn gap(self) -> u64 {
        if matches!(self, Self::TightClear | Self::TightRed) {
            20
        } else {
            60
        }
    }
    fn seats(self) -> u64 {
        if self == Self::ScarceRed {
            5
        } else {
            40
        }
    }
    fn out_only(self) -> bool {
        self == Self::OutOnlyRed
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GroupPaths {
    od: Od,
    hub: String,
    paths: [Vec<String>; 4],
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct FreightRequest {
    id: String,
    destination: String,
    grams: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct FreightChoice {
    request: FreightRequest,
    paths: [Vec<String>; 2],
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct DelayEvidence {
    red: bool,
    completed: usize,
    max_ticks: u64,
    trace_sha256: String,
}
struct Context {
    source: Source,
    paths: Vec<GroupPaths>,
    freight: Vec<FreightRequest>,
    cargo: Vec<FreightChoice>,
    freight_rejected: BTreeMap<String, String>,
    depot: String,
    delays: [DelayEvidence; 2],
    original: Value,
    original_runs: Vec<Value>,
    original_registry_sha256: String,
}
fn str_at(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(|| "expected string".into())
}
fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| "expected array".into())
}
fn split_paths(
    s: &Source,
    g: &PairedGroup,
    arcs: &BTreeMap<String, (String, String)>,
) -> Result<GroupPaths> {
    let candidate = |p: &[String], node: &str| {
        p.iter()
            .take(p.len().saturating_sub(1))
            .position(|a| arcs.get(a).is_some_and(|v| v.1 == node))
            .map(|i| i + 1)
    };
    for (hub, node) in &s.service_nodes {
        if *hub == g.od.0 || *hub == g.od.1 {
            continue;
        }
        if let (Some(i), Some(j)) = (
            candidate(&g.outward.path, node),
            candidate(&g.home.path, node),
        ) {
            let paths = [
                g.outward.path[..i].to_vec(),
                g.outward.path[i..].to_vec(),
                g.home.path[..j].to_vec(),
                g.home.path[j..].to_vec(),
            ];
            let endpoints = [
                (g.od.0.clone(), hub.clone()),
                (hub.clone(), g.od.1.clone()),
                (g.od.1.clone(), hub.clone()),
                (hub.clone(), g.od.0.clone()),
            ];
            if paths
                .iter()
                .zip(endpoints)
                .all(|(p, od)| s.path_cost(&od, p).is_ok_and(|c| c <= 1800.))
            {
                return Ok(GroupPaths {
                    od: g.od.clone(),
                    hub: hub.clone(),
                    paths,
                });
            }
        }
    }
    Err(format!("no common legal transfer hub {:?}", g.od))
}
fn delay(red: bool) -> Result<DelayEvidence> {
    let r = k05::run(
        k05::Scenario::registered(red, 4, 1),
        k05::Representation::Compact,
        1,
        None,
    )?;
    let ts = r
        .physical
        .progress
        .iter()
        .filter_map(|p| p.arrival.zip(p.released))
        .map(|(a, b)| a - b)
        .collect::<Vec<_>>();
    let max = *ts.iter().max().ok_or("no completed K05")?;
    let (want, hash) = if red {
        (
            846,
            "74ced524d13c59258f0710c5fa35c1ed1ef368900757e1a9ab6edee8dda2ef7a",
        )
    } else {
        (
            270,
            "528ae2df055ff1e2aa99956081f4dc40ba2069ed277ffb9b22e37be2081ac7d4",
        )
    };
    if max != want || ts.len() != 46 || r.physical.trace_sha256 != hash {
        return Err("K05 physical source changed".into());
    }
    Ok(DelayEvidence {
        red,
        completed: ts.len(),
        max_ticks: max,
        trace_sha256: r.physical.trace_sha256,
    })
}
fn context(manifest: &[u8], original_raw: &[u8]) -> Result<Context> {
    if sha(original_raw) != ORIGINAL_CERT {
        return Err("historical G06 receipt identity".into());
    }
    let old: Value = serde_json::from_slice(original_raw).map_err(|e| e.to_string())?;
    let source = g06::read_source(manifest)?;
    let original = g06::original_certificate(&source)?;
    let original = serde_json::to_value(original).map_err(|e| e.to_string())?;
    if original != old["original"] {
        return Err("original exact static certificate changed".into());
    }
    let m: Value = serde_json::from_slice(manifest).map_err(|e| e.to_string())?;
    let st = &m["static"];
    let cal = &m["calendar"];
    let mut arcs = BTreeMap::new();
    for a in array(&st["route_arcs"])? {
        arcs.insert(
            str_at(&a[0])?.into(),
            (str_at(&a[1])?.into(), str_at(&a[2])?.into()),
        );
    }
    let alt = g06::alternative_certificate(&source)?;
    let paths = alt
        .selected_groups
        .iter()
        .map(|g| split_paths(&source, g, &arcs))
        .collect::<Result<Vec<_>>>()?;
    let old_ods = array(&old["alternative"]["selected_groups"])?
        .iter()
        .map(|g| serde_json::from_value::<Od>(g["od"].clone()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>>>()?;
    if paths.len() != 12 || paths.iter().map(|g| &g.od).ne(old_ods.iter()) {
        return Err("G06 selected groups changed".into());
    }
    let depot = str_at(&st["depot_block_id"])?.to_owned();
    if source.service_nodes.get(&depot).map(String::as_str) != st["depot_node_or_None"].as_str() {
        return Err("freight depot mismatch".into());
    }
    let mut activity = BTreeMap::<&str, &str>::new();
    for a in array(&st["activities"])? {
        activity.insert(str_at(&a[0])?, str_at(&a[1])?);
    }
    let labels = array(&cal["labels"])?;
    let profile = cal["freight_profile"].as_u64().ok_or("freight profile")? as usize;
    let max_end = array(&cal["profiles"][profile])?
        .iter()
        .map(|x| x[1].as_f64().ok_or("freight window"))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .fold(0., f64::max);
    if max_end > 57600. || max_end != 57600. {
        return Err("freight source window changed".into());
    }
    let mut freight = Vec::new();
    let mut ids = BTreeSet::new();
    for a in array(&cal["freight"])? {
        let id = str_at(&a[0])?.to_string();
        if !ids.insert(id.clone()) {
            return Err("duplicate freight".into());
        }
        let l = a[1].as_u64().ok_or("freight label")? as usize;
        let dest = activity
            .get(str_at(labels.get(l).ok_or("freight label range")?)?)
            .ok_or("freight destination")?;
        let g = a[2].as_f64().ok_or("freight kg")? * 1000.;
        if !g.is_finite() || g <= 0. || (g - g.round()).abs() > 1e-8 || g > 1_000_000. {
            return Err("freight lattice or capacity".into());
        }
        freight.push(FreightRequest {
            id,
            destination: (*dest).to_string(),
            grams: g.round() as u64,
        });
    }
    if freight.len() != 234 || sum(freight.iter().map(|x| x.grams))? != 1_000_000 {
        return Err("freight source total".into());
    }
    let mut ranked = freight.clone();
    ranked.sort_by(|a, b| b.grams.cmp(&a.grams).then(a.id.cmp(&b.id)));
    let mut cargo = Vec::new();
    let mut freight_rejected = BTreeMap::new();
    for r in ranked {
        if cargo.len() == 8 {
            break;
        }
        let a = (depot.clone(), r.destination.clone());
        let b = (r.destination.clone(), depot.clone());
        match (source.path(&a)?, source.path(&b)?) {
            (Some(p), Some(q))
                if source.path_cost(&a, &p)? <= 900. && source.path_cost(&b, &q)? <= 900. =>
            {
                cargo.push(FreightChoice {
                    request: r,
                    paths: [p, q],
                })
            }
            _ => {
                freight_rejected.insert(r.id, "NO_LEGAL_FIXED_SLOT_PATH".into());
            }
        }
    }
    let original_runs = source.original_path_checks()?;
    let original_registry_sha256 = sha(&json_bytes(
        &json!({"manifest_sha256":g06::SOURCE_SHA,"runs":source.runs,"paths":original_runs}),
    )?);
    Ok(Context {
        source,
        paths,
        freight,
        cargo,
        freight_rejected,
        depot,
        delays: [delay(false)?, delay(true)?],
        original,
        original_runs,
        original_registry_sha256,
    })
}
fn conn(
    s: &Source,
    id: String,
    vehicle: String,
    od: Od,
    departure_s: u64,
    ride_s: u64,
    delay: u64,
    seat_q: u64,
    cargo_g: u64,
    path: Vec<String>,
) -> Result<Connection> {
    if s.path_cost(&od, &path)? > ride_s as f64 {
        return Err("nominal path cost exceeds fixed duration".into());
    }
    let depart = ticks(departure_s)?;
    let scheduled_arrive = ticks(departure_s.checked_add(ride_s).ok_or("schedule overflow")?)?;
    let arrive = scheduled_arrive
        .checked_add(delay)
        .ok_or("arrival overflow")?;
    Ok(Connection {
        id,
        vehicle,
        from: od.0,
        to: od.1,
        depart,
        scheduled_arrive,
        arrive,
        seat_q,
        cargo_g,
        path,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GroupRegistry {
    od: Od,
    hub: String,
    connections: Vec<Connection>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Registry {
    schema: String,
    arm: Arm,
    original_registry_sha256: String,
    source_sha256: String,
    delay: DelayEvidence,
    groups: Vec<GroupRegistry>,
    freight_connections: Vec<Connection>,
    fleet: Vec<Fleet>,
}
fn registry(c: &Context, arm: Arm) -> Result<Registry> {
    let d = c.delays[arm.red() as usize].clone();
    let gap = arm.gap();
    let mut groups = Vec::new();
    let mut all = Vec::new();
    for (i, g) in c.paths.iter().enumerate() {
        let prefix = format!("k06-g{:02}", i + 1);
        let endpoints = [
            (g.od.0.clone(), g.hub.clone()),
            (g.hub.clone(), g.od.1.clone()),
            (g.od.1.clone(), g.hub.clone()),
            (g.hub.clone(), g.od.0.clone()),
        ];
        let dep = [43200, 43200 + 1800 + gap, 75600, 75600 + 1800 + gap];
        let mut rs = Vec::new();
        for j in 0..if arm.out_only() { 2 } else { 4 } {
            let vehicle = format!("{prefix}-{}", if j == 0 || j == 3 { "A" } else { "B" });
            rs.push(conn(
                &c.source,
                format!("{prefix}-{j}"),
                vehicle,
                endpoints[j].clone(),
                dep[j],
                1800,
                d.max_ticks,
                arm.seats() * Q,
                0,
                g.paths[j].clone(),
            )?);
        }
        all.extend(rs.iter().cloned());
        groups.push(GroupRegistry {
            od: g.od.clone(),
            hub: g.hub.clone(),
            connections: rs,
        });
    }
    let mut freight_connections = Vec::new();
    for (i, r) in c.cargo.iter().enumerate() {
        let dep = 57660 + 1920 * i as u64;
        let od = (c.depot.clone(), r.request.destination.clone());
        let rev = (od.1.clone(), od.0.clone());
        freight_connections.push(conn(
            &c.source,
            format!("k06-f{i:02}-load"),
            "k06-truck".into(),
            od,
            dep,
            900,
            d.max_ticks,
            0,
            1_000_000,
            r.paths[0].clone(),
        )?);
        freight_connections.push(conn(
            &c.source,
            format!("k06-f{i:02}-return"),
            "k06-truck".into(),
            rev,
            dep + 960,
            900,
            d.max_ticks,
            0,
            0,
            r.paths[1].clone(),
        )?);
    }
    all.extend(freight_connections.iter().cloned());
    let fleet = validate_fleet(&all)?;
    Ok(Registry {
        schema: ID.into(),
        arm,
        original_registry_sha256: c.original_registry_sha256.clone(),
        source_sha256: g06::SOURCE_SHA.into(),
        delay: d,
        groups,
        freight_connections,
        fleet,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Allocation {
    cohort_id: u64,
    mass_q: u64,
    out_arrival_tick: u64,
    home_arrival_tick: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GroupResult {
    od: Od,
    cohort_count: usize,
    demand_q: u64,
    cut: Cut,
    allocations: Vec<Allocation>,
    run_load_q: Vec<(String, u64)>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Passenger {
    groups: Vec<GroupResult>,
    source_cohorts: usize,
    source_trip_q: u64,
    selected_group_mass_q: u64,
    conditional_chain_q: u64,
    conditional_trip_q: u64,
    unallocated_trip_q: u64,
    outbound_relaxed_q: u64,
}
fn passengers(c: &Context, r: &Registry, mode: Lookup) -> Result<(Passenger, Work)> {
    let ods = r.groups.iter().map(|g| g.od.clone()).collect::<Vec<_>>();
    let (groups, work) = gather(&c.source.cohorts, &ods, mode)?;
    let mut out = Vec::new();
    let mut used = BTreeSet::new();
    for (cs, g) in groups.into_iter().zip(&r.groups) {
        let mut ready = Vec::new();
        let mut times = BTreeMap::new();
        let mut capacity = [0; 4];
        for (i, run) in g.connections.iter().enumerate() {
            capacity[i] = run.seat_q;
        }
        for co in &cs {
            let (e, a, b) = readiness(co, &g.connections, c.source.dwell_s)?;
            ready.push(e);
            times.insert(co.id, (a, b));
        }
        let cc = cut(&ready, capacity)?;
        let mut allocations = Vec::new();
        for &(id, mass_q) in &cc.assigned {
            let (a, b) = times.get(&id).ok_or("assigned unknown")?;
            if !used.insert(id) {
                return Err("owner used twice".into());
            }
            allocations.push(Allocation {
                cohort_id: id,
                mass_q,
                out_arrival_tick: a.ok_or("no outward arrival")?,
                home_arrival_tick: b.ok_or("no return arrival")?,
            });
        }
        let demand_q = sum(cs.iter().map(|x| x.mass_q))?;
        if sum(allocations.iter().map(|x| x.mass_q))? != cc.full_cut_q {
            return Err("allocation mass".into());
        }
        let run_load_q = g
            .connections
            .iter()
            .map(|run| (run.id.clone(), cc.full_cut_q))
            .collect();
        out.push(GroupResult {
            od: g.od.clone(),
            cohort_count: cs.len(),
            demand_q,
            cut: cc,
            allocations,
            run_load_q,
        });
    }
    let chain = sum(out.iter().map(|x| x.cut.full_cut_q))?;
    let trip = chain.checked_mul(2).ok_or("trip overflow")?;
    let requested = sum(c.source.cohorts.iter().map(|x| x.mass_q))?
        .checked_mul(2)
        .ok_or("demand overflow")?;
    let selected_group_mass_q = sum(out.iter().map(|x| x.demand_q))?;
    let outbound_relaxed_q = sum(out.iter().map(|x| x.cut.outbound_upper_q))?;
    Ok((
        Passenger {
            groups: out,
            source_cohorts: c.source.cohorts.len(),
            source_trip_q: requested,
            selected_group_mass_q,
            conditional_chain_q: chain,
            conditional_trip_q: trip,
            unallocated_trip_q: requested.checked_sub(trip).ok_or("demand exceeded")?,
            outbound_relaxed_q,
        },
        work,
    ))
}
fn freight_receipt(c: &Context, r: &Registry) -> Result<Value> {
    let mut selected = BTreeMap::new();
    for (i, x) in c.cargo.iter().enumerate() {
        let a = &r.freight_connections[2 * i];
        let b = &r.freight_connections[2 * i + 1];
        if a.from != c.depot
            || a.to != x.request.destination
            || b.from != a.to
            || b.to != c.depot
            || a.cargo_g < x.request.grams
            || b.cargo_g != 0
        {
            return Err("cargo connection ownership".into());
        }
        selected.insert(x.request.id.as_str(), (a, b));
    }
    let mut rows = Vec::new();
    let mut assigned = 0u64;
    for x in &c.freight {
        if let Some((a, b)) = selected.get(x.id.as_str()) {
            assigned = assigned.checked_add(x.grams).ok_or("cargo overflow")?;
            rows.push(json!({"request":x,"status":"CONDITIONAL_SERVICE_NODE_DELIVERY","assigned_g":x.grams,"unassigned_g":0,"loaded_run":a.id,"empty_return_run":b.id,"arrival_tick":a.arrive}));
        } else {
            rows.push(json!({"request":x,"status":c.freight_rejected.get(&x.id).map(String::as_str).unwrap_or("UNSELECTED_LOWER_PRIORITY_NOT_ROUTE_CHECKED"),"assigned_g":0,"unassigned_g":x.grams}));
        }
    }
    let total = sum(c.freight.iter().map(|x| x.grams))?;
    Ok(
        json!({"requested_g":total,"conditional_assigned_g":assigned,"unassigned_g":total-assigned,"source_rows":c.freight.len(),"selected":c.cargo.len(),"physical_trucks":if c.cargo.is_empty(){0}else{1},"scope":"conditional service-node delivery, no doorstep or actual traffic completion","rows":rows}),
    )
}
fn evaluate(c: &Context, r: &Registry, mode: Lookup) -> Result<(Value, Work)> {
    let (p, w) = passengers(c, r, mode)?;
    let fr = freight_receipt(c, r)?;
    let regsha = sha(&json_bytes(r)?);
    Ok((
        json!({"registry":r,"registry_sha256":regsha,"passenger":p,"freight":fr,
  "original_unchanged":true,"original_runs_retained_not_used":c.original_runs.len(),
  "other_modes":{"car_person_trips_unassessed":72000,"noncar_person_trips_unassessed":18000},
  "bus_physical_vehicles":r.fleet.iter().filter(|x|x.vehicle!="k06-truck").count(),
  "conditional_only":true,"actual_completed_trip_q":0,"actual_cargo_delivered_g":0}),
        w,
    ))
}
pub fn matrix(manifest: &[u8], old: &[u8]) -> Result<Value> {
    let c = context(manifest, old)?;
    let mut rows = Vec::new();
    let mut hashes = BTreeSet::new();
    for arm in ARMS {
        let r = registry(&c, arm)?;
        let (a, w) = evaluate(&c, &r, Lookup::Indexed)?;
        let (b, _) = evaluate(&c, &r, Lookup::Scan)?;
        if a != b {
            return Err("indexed allocation differs".into());
        }
        if !hashes.insert(str_at(&a["registry_sha256"])?.to_string()) {
            return Err("registry identity collision".into());
        }
        rows.push(json!({"arm":arm,"receipt":a,"index_work":w,"exact_scan_equal":true}));
    }
    let v = |i: usize| {
        rows[i]["receipt"]["passenger"]["conditional_chain_q"]
            .as_u64()
            .unwrap()
    };
    if !(v(0) > 0
        && v(0) == v(1)
        && v(0) == v(2)
        && v(3) == 0
        && v(4) > 0
        && v(4) < v(1)
        && v(5) == 0)
    {
        return Err(format!(
            "registered discrimination failed: {:?}",
            (0..6).map(v).collect::<Vec<_>>()
        ));
    }
    Ok(
        json!({"schema":"metroflow_akm3_k06_matrix_v0","status":"CONDITIONAL_TIMETABLE_WITNESS_SCOPED","scope":"fixed dedicated schedules and legal Valley paths, K05 stress samples only; not actual Valley dynamics or unrestricted assignment",
 "model_identity":ID,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,"quanta_per_person":Q,"base_ticks_per_second":HZ,
 "original":c.original,"original_registry_sha256":c.original_registry_sha256,"source_sha256":g06::SOURCE_SHA,"k05_delays":c.delays,"arms":rows,"source_cohorts":c.source.cohorts.len(),"source_calendar_legs":c.source.calendar_legs,"native_service_unsupported_legs":610820,"schedule_gate":true,"fleet_gate":true,"cut_gate":true}),
    )
}
pub fn bench(manifest: &[u8], old: &[u8]) -> Result<Value> {
    let c = context(manifest, old)?;
    let r = registry(&c, Arm::RobustRed)?;
    let mut trials = Vec::new();
    let mut reference = None;
    for pair in 0..3 {
        for mode in if pair % 2 == 0 {
            [Lookup::Scan, Lookup::Indexed]
        } else {
            [Lookup::Indexed, Lookup::Scan]
        } {
            let t = Instant::now();
            let (p, w) = passengers(&c, &r, mode)?;
            let sec = t.elapsed().as_secs_f64();
            let digest = sha(&json_bytes(&p)?);
            if let Some(x) = &reference {
                if x != &digest {
                    return Err("benchmark passenger mismatch".into());
                }
            } else {
                reference = Some(digest.clone());
            }
            trials.push(
                json!({"pair":pair,"mode":mode,"wall_s":sec,"work":w,"passenger_sha256":digest}),
            );
        }
    }
    Ok(
        json!({"schema":"metroflow_akm3_k06_bench_v0","status":"EXACT_SAME_ASSIGNMENT","same_assignment":true,"scope":"full source 153036 cohorts, 12 fixed groups; gather+readiness+cut+allocation only, excludes source parse/route generation/serialization","trials":trials}),
    )
}
pub fn summary(raw: &[u8]) -> Result<Value> {
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if m["schema"] != "metroflow_akm3_k06_matrix_v0"
        || m["model_identity"] != ID
        || m["release_accepted"] != false
    {
        return Err("matrix identity".into());
    }
    let rows=array(&m["arms"])?.iter().map(|r|{let a=&r["receipt"];let p=&a["passenger"];let f=&a["freight"];json!({
 "arm":r["arm"],"registry_sha256":a["registry_sha256"],"delay_ticks":a["registry"]["delay"]["max_ticks"],"conditional_chain_q":p["conditional_chain_q"],"conditional_trip_q":p["conditional_trip_q"],"unallocated_trip_q":p["unallocated_trip_q"],"outbound_relaxed_q":p["outbound_relaxed_q"],"source_trip_q":p["source_trip_q"],"conditional_cargo_g":f["conditional_assigned_g"],"unallocated_cargo_g":f["unassigned_g"],"bus_physical_vehicles":a["bus_physical_vehicles"],"physical_trucks":f["physical_trucks"],"bus_connections":a["registry"]["groups"].as_array().unwrap().iter().map(|g|g["connections"].as_array().unwrap().len()).sum::<usize>(),"exact_scan_equal":r["exact_scan_equal"],"actual_completed_trip_q":a["actual_completed_trip_q"]})}).collect::<Vec<_>>();
    Ok(
        json!({"schema":"metroflow_akm3_k06_summary_v0","status":m["status"],"model_identity":ID,"scope":m["scope"],"release_accepted":false,"original_v03":m["original_v03"],"original_transport_ticks":0,"original_parent_aware_fixed_ceiling_q":m["original"]["parent_aware_fixed_ceiling_q"],"original_full_bus_activity_chain_ceiling_q":m["original"]["full_bus_activity_chain_ceiling_q"],"original_registry_sha256":m["original_registry_sha256"],"quanta_per_person":Q,"source_cohorts":m["source_cohorts"],"schedule_gate":m["schedule_gate"],"fleet_gate":m["fleet_gate"],"cut_gate":m["cut_gate"],"arms":rows,"k05_delays":m["k05_delays"]}),
    )
}
#[cfg(test)]
mod full_tests {
    use super::*;
    #[test]
    fn registered_real_source_discriminates() {
        let base = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/akm2_g06_service_certificate_20261129/"
        );
        let raw = std::fs::read(format!("{base}valley-original.manifest.json")).unwrap();
        let old = std::fs::read(format!("{base}C07_service.json")).unwrap();
        let r = matrix(&raw, &old).unwrap();
        assert_eq!(r["source_cohorts"], 153036);
        assert_eq!(r["original"]["full_bus_activity_chain_ceiling_q"], 0);
        assert_eq!(r["original"]["parent_aware_fixed_ceiling_q"], 8988060000u64);
        assert!(
            r["arms"][1]["receipt"]["passenger"]["conditional_chain_q"]
                .as_u64()
                .unwrap()
                > 0
        );
        assert_eq!(
            r["arms"][3]["receipt"]["passenger"]["conditional_chain_q"],
            0
        );
        assert_eq!(
            r["arms"][5]["receipt"]["passenger"]["conditional_chain_q"],
            0
        );
        assert!(
            r["arms"][1]["receipt"]["freight"]["conditional_assigned_g"]
                .as_u64()
                .unwrap()
                > 0
        );
    }
}

/// Reapply the exact G06 ranking and K06 RobustRed timetable construction
/// to a pinned source. No retuning or replacements for split-path failures.
/// The predicted delay fields are metadata only; actual K07 arrivals control boarding.
pub fn transfer_robust_registry(source: &Source, manifest: &Value) -> Result<Value> {
    let mut arcs = BTreeMap::new();
    for a in array(&manifest["static"]["route_arcs"])? {
        arcs.insert(
            str_at(&a[0])?.to_owned(),
            (str_at(&a[1])?.to_owned(), str_at(&a[2])?.to_owned()),
        );
    }
    let alt = g06::alternative_certificate(source)?;
    let mut reasons = BTreeMap::<String, u64>::new();
    for a in &alt.considered_groups {
        *reasons.entry(a.decision.clone()).or_default() += 1;
    }
    let mut groups = Vec::new();
    let mut rejected = Vec::new();
    let d = delay(true)?;
    for (i, a) in alt.selected_groups.iter().enumerate() {
        let g = match split_paths(source, a, &arcs) {
            Ok(g) => g,
            Err(e) => {
                rejected.push(json!({"od":a.od,"reason":e}));
                continue;
            }
        };
        let prefix = format!("k06-g{:02}", i + 1);
        let endpoints = [
            (g.od.0.clone(), g.hub.clone()),
            (g.hub.clone(), g.od.1.clone()),
            (g.od.1.clone(), g.hub.clone()),
            (g.hub.clone(), g.od.0.clone()),
        ];
        let dep = [43200, 45060, 75600, 77460];
        let mut connections = Vec::new();
        for j in 0..4 {
            let vehicle = format!("{prefix}-{}", if j == 0 || j == 3 { "A" } else { "B" });
            connections.push(conn(
                source,
                format!("{prefix}-{j}"),
                vehicle,
                endpoints[j].clone(),
                dep[j],
                1800,
                d.max_ticks,
                40 * Q,
                0,
                g.paths[j].clone(),
            )?);
        }
        groups.push(GroupRegistry {
            od: g.od,
            hub: g.hub,
            connections,
        });
    }
    Ok(
        json!({"schema":"metroflow_akm3_k13_robust_transfer_v0","law":"G06 rank then K06 RobustRed split; no replacements","groups":groups,"positive_interzonal_groups":alt.positive_interzonal_groups,"considered_decisions":reasons,"selected_before_split":alt.selected_groups.len(),"split_rejected":rejected,"delay":d}),
    )
}
