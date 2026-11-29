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
