//! K07 mesoscopic footprint flow and indivisible carrier manifests.
use crate::akm3::finite_volume::{Delay, HistoryMode, BASE_TICKS, RANK_PER_M};
use crate::akm3::owner_checkpoint::{append, take, Representation, Span};
use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
const HZ: u64 = BASE_TICKS;
const CHANGE: u64 = 5 * HZ;
const Q: u64 = 16_000_000_000;
pub const ID: &str = "akm3-k07-carrier-manifest-rank-v0";
fn terminal(delivered: u64, rank: u64) -> Result<bool> {
    if delivered > rank || rank == 0 {
        return Err("terminal rank outside domain".into());
    }
    Ok(delivered == rank)
}
fn next_ready(profile: u64, actual: u64, dwell: u64, access: u64) -> Result<u64> {
    profile
        .max(
            actual
                .checked_add(dwell.max(1))
                .ok_or("parent clock overflow")?,
        )
        .checked_add(access)
        .ok_or("access clock overflow".into())
}
#[cfg(test)]
mod terminal_tests {
    use super::*;
    #[test]
    fn partial_rank_cannot_release_manifest() {
        assert!(!terminal(799, 800).unwrap());
        assert!(terminal(800, 800).unwrap());
        assert!(terminal(801, 800).is_err());
    }
    #[test]
    fn readiness_uses_actual_not_prediction() {
        assert_eq!(next_ready(10, 30, 5, 2).unwrap(), 37);
        assert_eq!(next_ready(10, 30, 0, 0).unwrap(), 31);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Class {
    Car,
    Bus,
    Truck,
}
impl Class {
    fn rank(self) -> u64 {
        RANK_PER_M
            * match self {
                Self::Car => 4,
                Self::Bus => 8,
                Self::Truck => 10,
            }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Edge {
    pub id: String,
    pub from: usize,
    pub to: usize,
    pub length_m: u64,
    pub original_length_bits: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Trip {
    pub id: String,
    pub vehicle: usize,
    pub class: Class,
    pub path: Vec<usize>,
    pub from: usize,
    pub to: usize,
    pub depart: u64,
    pub seats_q: u64,
    pub cargo_g: u64,
    pub enabled: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Leg {
    pub rides: Vec<usize>,
    pub release: u64,
    pub access_in: u64,
    pub access_out: u64,
    pub dwell_before: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub class: Class,
    pub q: u64,
    pub legs: Vec<Leg>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cargo {
    pub id: String,
    pub grams: u64,
    pub run: usize,
    pub ready: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Incident {
    pub edge: usize,
    pub from: u64,
    pub until: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    pub absolute_start: u64,
    pub horizon: u64,
    pub step: u64,
    pub stops: Vec<String>,
    pub edges: Vec<Edge>,
    pub vehicle_ids: Vec<String>,
    pub trips: Vec<Trip>,
    pub people: Vec<Person>,
    pub cargo: Vec<Cargo>,
    pub incidents: Vec<Incident>,
    pub original_source_sha256: Option<String>,
    pub original_registry_sha256: Option<String>,
    pub original_bus_unassessed_trip_q: u64,
    pub original_cargo_unassessed_g: u64,
}
fn sha<T: Serialize>(x: &T) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(x).map_err(|e| e.to_string())?)
    ))
}
fn sum(xs: impl IntoIterator<Item = u64>) -> Result<u64> {
    xs.into_iter().try_fold(0u64, |a, b| {
        a.checked_add(b).ok_or("ledger overflow".into())
    })
}
impl Input {
    fn check(&self) -> Result<()> {
        if !matches!(self.step, 1 | 2 | 4)
            || self.horizon == 0
            || self.horizon % self.step != 0
            || self.horizon / self.step > 1_000_000
            || self.stops.is_empty()
            || self.edges.is_empty()
            || self.trips.is_empty()
        {
            return Err("unsupported input clock/shape".into());
        }
        let unique = |xs: Vec<&str>| {
            xs.iter().all(|s| !s.is_empty())
                && xs.iter().copied().collect::<BTreeSet<_>>().len() == xs.len()
        };
        if !unique(self.stops.iter().map(String::as_str).collect())
            || !unique(self.edges.iter().map(|x| x.id.as_str()).collect())
            || !unique(self.vehicle_ids.iter().map(String::as_str).collect())
            || !unique(self.trips.iter().map(|x| x.id.as_str()).collect())
            || !unique(self.people.iter().map(|x| x.id.as_str()).collect())
            || !unique(self.cargo.iter().map(|x| x.id.as_str()).collect())
        {
            return Err("duplicate or empty identity".into());
        }
        for e in &self.edges {
            if e.from >= self.stops.len() || e.to >= self.stops.len() || e.from == e.to {
                return Err("edge endpoint".into());
            }
            Delay::new(
                e.length_m,
                1,
                self.step,
                (self.horizon / self.step) as usize,
                HistoryMode::Ring,
            )?;
        }
        let mut fleet = BTreeMap::<usize, Class>::new();
        for r in &self.trips {
            if r.vehicle >= self.vehicle_ids.len()
                || r.depart >= self.horizon
                || r.depart % self.step != 0
                || r.path.is_empty()
                || r.path.iter().collect::<BTreeSet<_>>().len() != r.path.len()
                || r.path.iter().any(|&i| i >= self.edges.len())
                || r.from != self.edges[r.path[0]].from
                || r.to != self.edges[*r.path.last().unwrap()].to
                || r.path
                    .windows(2)
                    .any(|ab| self.edges[ab[0]].to != self.edges[ab[1]].from)
                || r.from == r.to
            {
                return Err(format!("invalid directed trip {}", r.id));
            }
            if (r.class == Class::Truck && r.seats_q != 0)
                || (r.class != Class::Truck && r.cargo_g != 0)
            {
                return Err("mixed payload units".into());
            }
            if fleet
                .insert(r.vehicle, r.class)
                .is_some_and(|c| c != r.class)
            {
                return Err("fleet class changed".into());
            }
        }
        if fleet.len() != self.vehicle_ids.len() {
            return Err("unbound vehicle".into());
        }
        for p in &self.people {
            if p.q == 0 || p.class == Class::Truck || p.legs.is_empty() || p.legs.len() % 2 != 0 {
                return Err("invalid person plan".into());
            }
            let mut last = None;
            let mut used = BTreeSet::new();
            for l in &p.legs {
                if l.rides.is_empty()
                    || l.rides.iter().any(|&i| {
                        i >= self.trips.len() || !used.insert(i) || self.trips[i].class != p.class
                    })
                {
                    return Err("bad ride identity".into());
                }
                for &i in &l.rides {
                    let r = &self.trips[i];
                    if last.is_some_and(|(to, depart)| to != r.from || depart >= r.depart) {
                        return Err("discontinuous person itinerary".into());
                    }
                    last = Some((r.to, r.depart));
                }
            }
        }
        for c in &self.cargo {
            if c.grams == 0
                || c.run >= self.trips.len()
                || self.trips[c.run].class != Class::Truck
                || c.grams > self.trips[c.run].cargo_g
            {
                return Err("cargo plan".into());
            }
        }
        for i in &self.incidents {
            if i.edge >= self.edges.len()
                || i.from >= i.until
                || i.until > self.horizon
                || i.from % self.step != 0
                || i.until % self.step != 0
            {
                return Err("incident clock".into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RunStatus {
    Planned,
    Disabled,
    Cancelled,
    Active,
    Done,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunState {
    pub status: RunStatus,
    pub delivered: u64,
    pub boarded: Vec<usize>,
    pub loaded: Vec<usize>,
    pub actual_depart: Option<u64>,
    pub actual_arrival: Option<u64>,
}
impl Default for RunState {
    fn default() -> Self {
        Self {
            status: RunStatus::Planned,
            delivered: 0,
            boarded: vec![],
            loaded: vec![],
            actual_depart: None,
            actual_arrival: None,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Phase {
    Waiting { ready: u64 },
    On { run: usize },
    Egress { due: u64 },
    Done,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PersonState {
    pub leg: usize,
    pub ride: usize,
    pub phase: Phase,
    pub completed: Vec<u64>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CargoState {
    Waiting,
    On { run: usize },
    Delivered { tick: u64 },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vehicle {
    pub at: Option<usize>,
    pub active: Option<usize>,
    pub ready: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Dispatch,
    Disabled,
    Cancelled,
    Board,
    Alight,
    LegComplete,
    Load,
    Deliver,
    Arrive,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub tick: u64,
    pub kind: Kind,
    pub run: usize,
    pub owner: Option<usize>,
}
#[cfg(test)]
mod state_tests {
    use super::*;
    #[test]
    fn source_and_parent_strict() {
        assert_eq!(Class::Truck.rank(), 19200);
        assert_eq!(Class::Bus.rank(), 15360);
        assert_eq!(next_ready(0, 100, 0, 0).unwrap(), 101);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CalendarMode {
    Scan,
    Indexed,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Work {
    pub departure_checks: u64,
    pub transfer_operations: u64,
    pub mixed_class_steps: u64,
    pub peak_queue_slots: usize,
    pub steps: u64,
}
fn order(input: &Input) -> Vec<usize> {
    let mut a = (0..input.trips.len()).collect::<Vec<_>>();
    a.sort_by_key(|&i| (input.trips[i].depart, i));
    a
}
fn departures(
    input: &Input,
    order: &[usize],
    cursor: &mut usize,
    t: u64,
    mode: CalendarMode,
    out: &mut Vec<usize>,
    work: &mut Work,
) -> Result<()> {
    out.clear();
    match mode {
        CalendarMode::Scan => {
            for &i in order {
                work.departure_checks += 1;
                if input.trips[i].depart == t {
                    out.push(i);
                }
            }
            *cursor += out.len();
        }
        CalendarMode::Indexed => {
            while *cursor < order.len() {
                work.departure_checks += 1;
                let i = order[*cursor];
                let due = input.trips[i].depart;
                if due > t {
                    break;
                }
                if due < t {
                    return Err("skipped calendar event".into());
                }
                out.push(i);
                *cursor += 1;
            }
        }
    }
    Ok(())
}
