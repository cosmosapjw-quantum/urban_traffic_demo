//! G09 authored activity laboratory; physical state is owned by headless P1.
use crate::{
    akm_d07::g07::{access_score, AccessScore},
    causal::{Channel, DecisionObservation, Information, Key, Observation, Prior, Report},
    causal_routing::{Boundary, Decision, Link, Preference, Routing},
    core_error::CoreResult,
    lagged_growth::{Accessibility, Block, Entry, Growth, GrowthState, Site},
};
use metroflow_headless::marked_transport::{
    g09::{self as road, Fleet, FleetReport, Release},
    TICKS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
fn core<T>(x: CoreResult<T>) -> Result<T> {
    x.map_err(|e| e.to_string())
}
fn digest(x: &[u8]) -> String {
    format!("{:x}", Sha256::digest(x))
}
const SCENARIO: &str = "akm2-g09-bidirectional-activity-90-v0";
const H: u64 = 1000;
const END: u64 = 1800;
const SLOW: u64 = 3600;
const DWELL: u64 = 60 * TICKS;
const SEATS: usize = 8;
const INITIAL: usize = 90;
const INFLOW: u64 = 12;
const THRESHOLD: f64 = 120.;
const OUT: [u64; 3] = [60, 140, 240];
const HOME: [u64; 3] = [440, 600, 760];
const G06_SHA: &str = "f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175";
const G08_SHA: &str = "fb235eef34cade199862140db4edafb1f53ba3dbf0a5433142299bf78931e201";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    Paired,
    OutOnly,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InfoArm {
    Wide,
    Narrow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Car,
    Bus,
    Noncar,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub service: Service,
    pub information: InfoArm,
    pub step_ticks: u64,
    pub seed: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub request_tick: u64,
    pub unsupported: Option<String>,
    pub carrier: Option<u64>,
    pub dispatch_tick: Option<u64>,
    pub done_tick: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: u64,
    pub mode: Mode,
    pub initial_away: bool,
    pub out: Leg,
    pub home: Leg,
}
fn mode(id: u64) -> Mode {
    match id % 6 {
        0..=2 => Mode::Car,
        3 | 4 => Mode::Bus,
        _ => Mode::Noncar,
    }
}
fn person(id: u64, away: bool, service: Service) -> Person {
    let m = mode(id);
    let base = if away {
        Some("PRIOR_AWAY")
    } else if m == Mode::Noncar {
        Some("NONCAR_UNSUPPORTED")
    } else {
        None
    };
    let leg = |t: u64, unsupported: Option<&str>| Leg {
        request_tick: t * TICKS,
        unsupported: unsupported.map(str::to_owned),
        carrier: None,
        dispatch_tick: None,
        done_tick: None,
    };
    let home = base
        .or_else(|| (m == Mode::Bus && service == Service::OutOnly).then_some("NO_RETURN_SERVICE"));
    Person {
        id,
        mode: m,
        initial_away: away,
        out: leg(2 * id, base),
        home: leg(400 + 2 * id, home),
    }
}
fn leg(p: &Person, back: bool) -> &Leg {
    if back {
        &p.home
    } else {
        &p.out
    }
}
fn leg_mut(p: &mut Person, back: bool) -> &mut Leg {
    if back {
        &mut p.home
    } else {
        &mut p.out
    }
}
fn eligible(p: &Person, back: bool) -> Option<u64> {
    let x = leg(p, back);
    if x.unsupported.is_some() || x.carrier.is_some() {
        return None;
    }
    if back {
        Some(x.request_tick.max(p.out.done_tick?.checked_add(DWELL)?))
    } else {
        Some(x.request_tick)
    }
}
fn candidates(ps: &[Person], m: Mode, back: bool, t: u64, cap: usize) -> Vec<u64> {
    let mut xs = ps
        .iter()
        .filter(|p| p.mode == m)
        .filter_map(|p| eligible(p, back).map(|r| (r, p.id)))
        .filter(|&(r, _)| r <= t)
        .collect::<Vec<_>>();
    xs.sort();
    xs.truncate(cap);
    xs.into_iter().map(|(_, id)| id).collect()
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dispatch {
    pub carrier: u64,
    pub back: bool,
    pub mode: Mode,
    pub tick: u64,
    pub route: u8,
    pub speed: u64,
    pub seats: usize,
    pub riders: Vec<u64>,
    pub done_tick: Option<u64>,
    pub route_decision: Option<RouteChoice>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteChoice {
    pub snapshot: DecisionObservation,
    pub decision: Decision,
    pub rank: f64,
}
fn assign(ps: &mut [Person], d: &Dispatch) -> Result<()> {
    let class = if d.mode == Mode::Car {
        0
    } else if d.mode == Mode::Bus {
        1
    } else {
        return Err("noncar physical dispatch".into());
    };
    if (class == 0 && d.seats != 1)
        || (class == 1 && d.seats != SEATS)
        || d.riders.len() > d.seats
        || d.riders.iter().collect::<BTreeSet<_>>().len() != d.riders.len()
    {
        return Err("seat or duplicate rider".into());
    }
    for &id in &d.riders {
        let p = ps.get(id as usize).ok_or("missing rider")?;
        if p.id != id || p.mode != d.mode || eligible(p, d.back).is_none_or(|t| t > d.tick) {
            return Err("ineligible passenger".into());
        }
    }
    for &id in &d.riders {
        let l = leg_mut(&mut ps[id as usize], d.back);
        l.carrier = Some(d.carrier);
        l.dispatch_tick = Some(d.tick);
    }
    Ok(())
}
fn arrive(ps: &mut [Person], d: &mut Dispatch, t: u64) -> Result<()> {
    if d.done_tick.is_some() || t < d.tick {
        return Err("duplicate or early carrier arrival".into());
    }
    for &id in &d.riders {
        let p = &ps[id as usize];
        let l = leg(p, d.back);
        if l.carrier != Some(d.carrier)
            || l.done_tick.is_some()
            || (d.back && p.out.done_tick.is_none_or(|x| d.tick < x + DWELL))
        {
            return Err("invalid rider completion or parent".into());
        }
    }
    for &id in &d.riders {
        leg_mut(&mut ps[id as usize], d.back).done_tick = Some(t);
    }
    d.done_tick = Some(t);
    Ok(())
}
fn reason(p: &Person, back: bool) -> &str {
    let l = leg(p, back);
    if l.done_tick.is_some() {
        "COMPLETED"
    } else if let Some(r) = &l.unsupported {
        r
    } else if l.carrier.is_some() {
        "CARRIER_NOT_COMPLETED"
    } else if back && p.out.done_tick.is_none() {
        "PARENT_NOT_COMPLETED"
    } else if p.mode == Mode::Bus {
        "NO_SEAT_OR_MISSED_SLOT"
    } else {
        "NOT_DISPATCHED"
    }
}
fn is_away(p: &Person) -> bool {
    p.initial_away || p.out.done_tick.is_some() && p.home.done_tick.is_none()
}
fn score(ps: &[Person], h: u64) -> Result<AccessScore> {
    let mut births = vec![];
    let mut done = vec![];
    for p in ps {
        for l in [&p.out, &p.home] {
            if l.unsupported.is_none() {
                births.push((l.request_tick / TICKS) as u32);
                done.push(
                    l.done_tick
                        .filter(|&t| t < h * TICKS)
                        .map(|t| t as f64 / TICKS as f64),
                );
            }
        }
    }
    core(access_score(2 * ps.len(), &births, &done, h as u32))
}
#[cfg(test)]
mod service_tests {
    use super::*;
    #[test]
    fn parent_completion_not_boarding_enables_return() {
        let mut ps = (0..9)
            .map(|i| person(i, false, Service::Paired))
            .collect::<Vec<_>>();
        let mut d = Dispatch {
            carrier: 10000,
            back: false,
            mode: Mode::Bus,
            tick: 60 * TICKS,
            route: 0,
            speed: 7,
            seats: 8,
            riders: vec![3, 4],
            done_tick: None,
            route_decision: None,
        };
        assign(&mut ps, &d).unwrap();
        assert_eq!(eligible(&ps[3], true), None);
        arrive(&mut ps, &mut d, 400 * TICKS).unwrap();
        assert_eq!(eligible(&ps[3], true), Some(460 * TICKS));
        assert!(candidates(&ps, Mode::Bus, true, 440 * TICKS, 8).is_empty());
        assert_eq!(candidates(&ps, Mode::Bus, true, 600 * TICKS, 8), vec![3, 4]);
        assert!(is_away(&ps[3]));
        assert_eq!(
            person(3, true, Service::Paired).out.unsupported.as_deref(),
            Some("PRIOR_AWAY")
        );
    }
    #[test]
    fn one_bus_is_not_eight_vehicles_and_no_double_boarding() {
        let mut ps = (0..30)
            .map(|i| person(i, false, Service::Paired))
            .collect::<Vec<_>>();
        let riders = candidates(&ps, Mode::Bus, false, 60 * TICKS, 8);
        assert_eq!(riders.len(), 8);
        let d = Dispatch {
            carrier: 10000,
            back: false,
            mode: Mode::Bus,
            tick: 60 * TICKS,
            route: 0,
            speed: 7,
            seats: 8,
            riders,
            done_tick: None,
            route_decision: None,
        };
        assign(&mut ps, &d).unwrap();
        assert!(assign(&mut ps, &d).is_err());
        assert_eq!(candidates(&ps, Mode::Bus, false, 60 * TICKS, 8).len(), 2);
    }
}

const MEASURE: &str = "completed G09 car link passage";
fn key(i: usize) -> Key {
    Key {
        kind: "link".into(),
        id: road::IDS[i].into(),
        class: "car".into(),
    }
}
fn xy(node: &str) -> Result<[f64; 2]> {
    road::XY
        .iter()
        .find(|x| x.0 == node)
        .map(|x| x.1)
        .ok_or_else(|| "unknown authored node".into())
}
fn routing() -> Result<Routing> {
    let links = (0..12)
        .map(|i| Link {
            id: road::IDS[i].into(),
            tail: road::TAIL[i].into(),
            head: road::HEAD[i].into(),
            length_m: road::LENGTH[i] as f64,
            toll_units: 0.,
        })
        .collect();
    let turns = road::PATHS
        .iter()
        .flat_map(|p| {
            p.windows(2)
                .map(|w| (road::IDS[w[0]].to_owned(), road::IDS[w[1]].to_owned()))
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    core(Routing::new(links, turns, SCENARIO, 2, 256, 256, 64, 2))
}
fn info(arm: InfoArm) -> Result<Information> {
    let priors = (0..12)
        .map(|i| Prior {
            key: key(i),
            seconds: road::LENGTH[i] as f64 / 10. + 4.,
            version: "G09-prior-v0".into(),
            measure: MEASURE.into(),
        })
        .collect();
    core(Information::new(
        priors,
        vec![Channel {
            id: "server".into(),
            kind: "server".into(),
            coverage: (0..12).map(key).collect(),
            radius_m: if arm == InfoArm::Wide { 1000. } else { 120. },
            latency_s: 40.,
            propagation_mps: 10.,
            max_age_s: 80.,
        }],
        128,
    ))
}
fn rank(id: u64, seed: u64) -> f64 {
    let mut x = id.wrapping_add(seed).wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 11) as f64 / 9007199254740992.
}
fn route_choice(
    model: &Routing,
    info: &Information,
    state: &crate::causal::InfoState,
    id: u64,
    back: bool,
    t: u64,
    seed: u64,
) -> Result<(u8, RouteChoice)> {
    let (o, d, base) = if back { ("d", "s", 2) } else { ("s", "d", 0) };
    let snap = core(info.observe(state, xy(o)?, "origin"))?;
    let baseline = road::PATHS[base]
        .iter()
        .map(|&i| road::IDS[i].to_owned())
        .collect::<Vec<_>>();
    let pref = Preference {
        class: "car".into(),
        purpose: "work".into(),
        time_weight: 1.,
        distance_s_per_m: 0.,
        money_s_per_unit: 0.,
        logit_scale_s: 12.,
        path_size_beta: 1.,
    };
    let (_, dec) = core(model.decide(
        &model.initial(),
        &snap,
        &Boundary {
            time_s: t as f64 / TICKS as f64,
            node: o.into(),
            incoming: None,
        },
        &pref,
        d,
        None,
        &baseline,
    ))?;
    let u = rank(id, seed);
    let mut c = 0.;
    let mut chosen = dec.alternatives.last().ok_or("no legal source path")?;
    for a in &dec.alternatives {
        c += a.probability;
        if u < c {
            chosen = a;
            break;
        }
    }
    let path = road::PATHS
        .iter()
        .position(|p| {
            p.iter()
                .map(|&i| road::IDS[i])
                .eq(chosen.commitment.links.iter().map(String::as_str))
        })
        .ok_or("invalid selected path")?;
    if path / 2 != usize::from(back) {
        return Err("route direction mismatch".into());
    }
    Ok((
        path as u8,
        RouteChoice {
            snapshot: snap,
            decision: dec,
            rank: u,
        },
    ))
}
fn reports(fleet: &Fleet, cursor: usize, t: u64, graph_id: &str) -> Result<Vec<Report>> {
    if cursor > fleet.passages().len() {
        return Err("publication cursor".into());
    }
    let mut out = vec![];
    for i in 0..12 {
        let ps = fleet.passages()[cursor..]
            .iter()
            .filter(|p| p.edge == i && p.mark.class == 0)
            .collect::<Vec<_>>();
        if ps.is_empty() {
            continue;
        }
        if ps.iter().any(|p| p.exited >= t || p.exited < p.entered) {
            return Err("unobserved passage".into());
        }
        let count = ps.len();
        let seconds = ps
            .iter()
            .map(|p| (p.exited - p.entered) as f64 / TICKS as f64)
            .sum::<f64>()
            / count as f64;
        out.push(Report {
            channel: "server".into(),
            observation: Observation {
                key: key(i),
                seconds,
                stamp_s: t as f64 / TICKS as f64,
                start_s: ps.iter().map(|p| p.entered).min().unwrap() as f64 / TICKS as f64,
                end_s: ps.iter().map(|p| p.exited).max().unwrap() as f64 / TICKS as f64,
                mass_veh: count as f64,
                sensor_xy: xy(road::HEAD[i])?,
                source: "completed_G09_car_passage".into(),
                version: graph_id.into(),
                population: format!("G09:{i}:{t}:{count}"),
                measure: MEASURE.into(),
            },
        });
    }
    Ok(out)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub config: Config,
    pub population: usize,
    pub persons: Vec<Person>,
    pub dispatches: Vec<Dispatch>,
    pub reports: Vec<Report>,
    pub fleet: FleetReport,
    pub access: AccessScore,
    pub final_access: AccessScore,
    pub final_away: Vec<u64>,
    pub completed_chains: usize,
    pub bus_completed_chains: usize,
    pub leg_status: BTreeMap<String, usize>,
    pub mode_completed: BTreeMap<String, usize>,
}
pub fn window(cfg: Config, population: usize, away: &BTreeSet<u64>) -> Result<Window> {
    if !(1..=114).contains(&population)
        || away.iter().any(|&i| i >= population as u64)
        || !matches!(cfg.step_ticks, 1 | 4 | 8)
    {
        return Err("authored window domain".into());
    }
    let mut ps = (0..population as u64)
        .map(|i| person(i, away.contains(&i), cfg.service))
        .collect::<Vec<_>>();
    let mut fleet = Fleet::new(cfg.step_ticks)?;
    let model = routing()?;
    let info = info(cfg.information)?;
    let mut state = info.initial();
    let mut cursor = 0;
    let mut all_reports = vec![];
    let mut ds = Vec::<Dispatch>::new();
    let mut by_id = BTreeMap::new();
    let mut cutoff = None;
    for t in (0..END * TICKS).step_by(cfg.step_ticks as usize) {
        if t == H * TICKS {
            cutoff = Some(score(&ps, H)?);
        }
        let mut releases = vec![];
        if t % TICKS == 0 {
            let mut incoming = vec![];
            if t % (20 * TICKS) == 0 {
                incoming = reports(&fleet, cursor, t, &model.graph_id)?;
                cursor = fleet.passages().len();
                all_reports.extend(incoming.clone());
            }
            state = core(info.advance(&state, t as f64 / TICKS as f64, &incoming))?;
            for back in [false, true] {
                let ids = candidates(&ps, Mode::Car, back, t, 1);
                if let Some(&id) = ids.first() {
                    let carrier = 2 * id + u64::from(back);
                    let (route, choice) =
                        route_choice(&model, &info, &state, carrier, back, t, cfg.seed)?;
                    let speed = if id % 2 == 0 { 5 } else { 15 };
                    let d = Dispatch {
                        carrier,
                        back,
                        mode: Mode::Car,
                        tick: t,
                        route,
                        speed,
                        seats: 1,
                        riders: ids,
                        done_tick: None,
                        route_decision: Some(choice),
                    };
                    assign(&mut ps, &d)?;
                    releases.push(Release {
                        id: carrier,
                        route,
                        class: 0,
                        speed,
                    });
                    if by_id.insert(carrier, ds.len()).is_some() {
                        return Err("duplicate car dispatch".into());
                    }
                    ds.push(d);
                }
                let slots = if back { &HOME } else { &OUT };
                if (!back || cfg.service == Service::Paired) && slots.contains(&(t / TICKS)) {
                    let i = slots.iter().position(|s| *s == t / TICKS).unwrap();
                    let carrier = 10000 + i as u64 + 3 * u64::from(back);
                    let route = if back { 2 } else { 0 };
                    let riders = candidates(&ps, Mode::Bus, back, t, SEATS);
                    let d = Dispatch {
                        carrier,
                        back,
                        mode: Mode::Bus,
                        tick: t,
                        route,
                        speed: 7,
                        seats: SEATS,
                        riders,
                        done_tick: None,
                        route_decision: None,
                    };
                    assign(&mut ps, &d)?;
                    releases.push(Release {
                        id: carrier,
                        route,
                        class: 1,
                        speed: 7,
                    });
                    if by_id.insert(carrier, ds.len()).is_some() {
                        return Err("duplicate bus dispatch".into());
                    }
                    ds.push(d);
                }
            }
        }
        for a in fleet.step(t, &releases)? {
            let i = *by_id.get(&a.id).ok_or("missing dispatch for arrival")?;
            arrive(&mut ps, &mut ds[i], a.tick)?;
        }
    }
    let report = fleet.report()?;
    let access = cutoff.ok_or("cutoff absent")?;
    if access != score(&ps, H)? {
        return Err("future completion changed observed prefix".into());
    }
    let final_access = score(&ps, END)?;
    let mut leg_status = BTreeMap::new();
    let mut mode_completed = BTreeMap::new();
    for p in &ps {
        for back in [false, true] {
            *leg_status.entry(reason(p, back).to_owned()).or_default() += 1;
            if leg(p, back).done_tick.is_some() {
                *mode_completed.entry(format!("{:?}", p.mode)).or_default() += 1;
            }
        }
    }
    if leg_status.values().sum::<usize>() != 2 * population
        || final_access.completed != mode_completed.values().sum::<usize>()
        || report.carriers.len() != ds.len()
    {
        return Err("activity/carrier ledger mismatch".into());
    }
    for c in &report.carriers {
        let d = &ds[*by_id.get(&c.id).ok_or("orphan carrier")?];
        if c.done != d.done_tick
            || c.mark.birth != d.tick
            || c.mark.route != d.route
            || c.mark.speed != d.speed
            || c.mark.class != if d.mode == Mode::Car { 0 } else { 1 }
        {
            return Err("physical/dispatch identity mismatch".into());
        }
    }
    let final_away = ps
        .iter()
        .filter(|p| is_away(p))
        .map(|p| p.id)
        .collect::<Vec<_>>();
    let completed_chains = ps
        .iter()
        .filter(|p| p.out.done_tick.is_some() && p.home.done_tick.is_some())
        .count();
    let bus_completed_chains = ps
        .iter()
        .filter(|p| p.mode == Mode::Bus && p.out.done_tick.is_some() && p.home.done_tick.is_some())
        .count();
    Ok(Window {
        config: cfg,
        population,
        persons: ps,
        dispatches: ds,
        reports: all_reports,
        fleet: report,
        access,
        final_access,
        final_away,
        completed_chains,
        bus_completed_chains,
        leg_status,
        mode_completed,
    })
}
fn growth() -> Result<Growth> {
    core(Growth::new(
        SCENARIO,
        vec![Block {
            id: "home".into(),
            residents: INITIAL as u64,
            housing_capacity: INITIAL as u64,
        }],
        vec![Entry {
            id: "home-entry".into(),
            block: "home".into(),
            city_identity: SCENARIO.into(),
            node: "s".into(),
            construction_length_m: 25.,
            capacity_veh_s: 1.,
        }],
        vec![Site {
            block: "home".into(),
            entry_id: "home-entry".into(),
            added_capacity: 24,
            priority: 0,
        }],
        25.,
        SLOW as f64,
        THRESHOLD,
    ))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Epoch {
    pub index: usize,
    pub city_identity: String,
    pub before: GrowthState,
    pub after: Option<GrowthState>,
    pub observed: Accessibility,
    pub window: Window,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub config: Config,
    pub status: String,
    pub error: Option<String>,
    pub epochs: Vec<Epoch>,
    pub final_growth: GrowthState,
    pub final_away: Vec<u64>,
    pub cumulative_requested: usize,
    pub cumulative_completed: usize,
    pub cumulative_unmet: usize,
}
fn case(c: Config) -> Result<Case> {
    let g = growth()?;
    let mut s = g.initial();
    let mut away = BTreeSet::new();
    let mut epochs = vec![];
    let mut error = None;
    let (mut requested, mut completed) = (0, 0);
    for index in 0..3 {
        let city = core(g.materialized_identity(&s))?;
        let pop = s.allocations.iter().sum::<u64>() as usize;
        let w = match window(c, pop, &away) {
            Ok(x) => x,
            Err(e) => {
                error = Some(format!("epoch {index}: {e}"));
                break;
            }
        };
        requested += 2 * pop;
        completed += w.final_access.completed;
        // Hash only the real cutoff population, structural support, actual completed prefix.
        let prefix = w
            .persons
            .iter()
            .flat_map(|p| {
                [&p.out, &p.home].into_iter().map(move |l| {
                    (
                        p.id,
                        l.request_tick,
                        &l.unsupported,
                        l.done_tick.filter(|&x| x < H * TICKS),
                    )
                })
            })
            .collect::<Vec<_>>();
        let source = digest(
            &serde_json::to_vec(&(c, index, &prefix, &w.access)).map_err(|e| e.to_string())?,
        );
        let observed = Accessibility {
            city_identity: city.clone(),
            stamp_s: (index as u64 * SLOW + H) as f64,
            costs: w
                .access
                .effective_cost_s
                .map(|v| vec![("home".into(), v)])
                .unwrap_or_default(),
            source_version: format!("G09-realized-person-leg-v0:{source}"),
        };
        let drained = w.fleet.drained && w.fleet.credit_drained;
        let next = if index < 2 && drained {
            Some(core(g.advance(
                &s,
                &observed,
                ((index + 1) as u64 * SLOW) as f64,
                INFLOW,
                &[],
            ))?)
        } else {
            None
        };
        away = w.final_away.iter().copied().collect();
        epochs.push(Epoch {
            index,
            city_identity: city,
            before: s.clone(),
            after: next.clone(),
            observed,
            window: w,
        });
        if !drained {
            error = Some(format!("epoch {index}: live carrier or credit, no reset"));
            break;
        }
        if let Some(n) = next {
            s = n;
        }
    }
    core(g.check(&s))?;
    Ok(Case {
        config: c,
        status: if error.is_none() && epochs.len() == 3 {
            "EXECUTED_FOR_RESEARCH"
        } else {
            "PARTIAL_RESEARCH"
        }
        .into(),
        error,
        epochs,
        final_growth: s,
        final_away: away.into_iter().collect(),
        cumulative_requested: requested,
        cumulative_completed: completed,
        cumulative_unmet: requested - completed,
    })
}
pub fn execute(g06: &[u8], g08: &[u8]) -> Result<Value> {
    if digest(g06) != G06_SHA || digest(g08) != G08_SHA {
        return Err("predecessor SHA mismatch".into());
    }
    let service: Value = serde_json::from_slice(g06).map_err(|e| e.to_string())?;
    let decision: Value = serde_json::from_slice(g08).map_err(|e| e.to_string())?;
    if service["schema"] != "metroflow_akm2_g06_v0"
        || service["original_v03"] != "BLOCKED_UNCHANGED"
        || decision["selected_identity"] != road::IDENTITY
        || decision["selected_candidate"] != "P1"
    {
        return Err("predecessor semantic identity mismatch".into());
    }
    let mut cases = vec![];
    for service in [Service::Paired, Service::OutOnly] {
        for information in [InfoArm::Wide, InfoArm::Narrow] {
            for step_ticks in [8, 4, 1] {
                let c = Config {
                    service,
                    information,
                    step_ticks,
                    seed: 7,
                };
                match case(c) {
                    Ok(x) => cases.push(json!({"status":x.status,"config":c,"case":x})),
                    Err(e) => cases.push(json!({"status":"BLOCKED","config":c,"error":e})),
                }
            }
        }
    }
    let reached = cases
        .iter()
        .filter(|x| x["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g09_v0","model_identity":road::IDENTITY,"scenario_identity":SCENARIO,
        "scope":"authored whole-carrier pulsed gates, actual car/bus and parent obligations, causal source routing and prior-epoch growth; not original city or release",
        "status":if reached==12{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "cases_reached":reached,"cases":cases,"constants":{"initial":INITIAL,"inflow":INFLOW,"cutoff_s":H,"end_s":END,"slow_s":SLOW,
            "dwell_s":DWELL/TICKS,"seats":SEATS,"growth_threshold_s":THRESHOLD,"ticks_per_s":TICKS,"out_departures_s":OUT,"home_departures_s":HOME},
        "original_service_sha256":G06_SHA,"selection_sha256":G08_SHA,"original_all_mode_bound":service["original_all_mode_bound"],
        "original_unsupported_legs":service["source_unsupported_legs_native"],"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]
    fn real_bus_arrival_drives_riders_and_shared_road() {
        let c = Config {
            service: Service::Paired,
            information: InfoArm::Wide,
            step_ticks: 8,
            seed: 7,
        };
        let w = window(c, 90, &BTreeSet::new()).unwrap();
        assert!(w.fleet.drained && w.fleet.credit_drained && w.fleet.shared_class_ticks > 0);
        assert_eq!(
            w.dispatches.iter().filter(|d| d.mode == Mode::Bus).count(),
            6
        );
        assert!(w.bus_completed_chains > 0 && w.bus_completed_chains <= 24);
        assert_eq!(w.leg_status.values().sum::<usize>(), 180);
        for p in &w.persons {
            if let Some(t) = p.home.done_tick {
                assert!(p.home.dispatch_tick.unwrap() >= p.out.done_tick.unwrap() + DWELL);
                assert!(t >= p.home.dispatch_tick.unwrap());
            }
        }
        assert!(w
            .dispatches
            .iter()
            .filter_map(|d| d.route_decision.as_ref())
            .any(|d| d.snapshot.costs.iter().any(|x| x.is_delivered())));
    }
    #[test]
    fn no_return_service_keeps_away_residents_across_slow_updates() {
        let c = Config {
            service: Service::OutOnly,
            information: InfoArm::Narrow,
            step_ticks: 8,
            seed: 7,
        };
        let r = case(c).unwrap();
        assert_eq!(r.status, "EXECUTED_FOR_RESEARCH");
        assert_eq!(r.epochs.len(), 3);
        assert!(r.epochs[0].after.is_some() && r.epochs[1].after.is_some());
        let first = &r.epochs[0].window;
        assert!(!first.final_away.is_empty());
        for &i in &first.final_away {
            let p = &r.epochs[1].window.persons[i as usize];
            assert!(p.initial_away && p.out.carrier.is_none() && p.home.carrier.is_none());
            assert!(r.final_away.contains(&i));
        }
        assert!(r.epochs.iter().all(|e| e.window.bus_completed_chains == 0));
        assert_eq!(
            r.cumulative_requested,
            r.cumulative_completed + r.cumulative_unmet
        );
        assert_eq!(
            r.final_growth.allocations.iter().sum::<u64>() + r.final_growth.pending_increment,
            114
        );
    }
    #[test]
    fn refuse_wrong_original_and_candidate_identity() {
        assert!(execute(b"{}", b"{}").is_err());
    }
}
