//! K07 mesoscopic footprint flow and indivisible carrier manifests.
use crate::akm3::finite_volume::{Delay, HistoryMode, RankLaw, BASE_TICKS, RANK_PER_M};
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
/// Separate source-derived weighted lattice; absent for all historical K07–K10 inputs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WeightedLaw {
    pub rank_per_m: u64,
    pub link_laws: Vec<RankLaw>,
    pub run_ranks: Vec<u64>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weighted: Option<WeightedLaw>,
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
    fn rank(&self, i: usize) -> u64 {
        self.weighted
            .as_ref()
            .map_or_else(|| self.trips[i].class.rank(), |w| w.run_ranks[i])
    }
    fn make_delay(&self, i: usize) -> Result<Delay> {
        if let Some(w) = &self.weighted {
            Delay::from_rank_law(w.link_laws[i])
        } else {
            Delay::new(
                self.edges[i].length_m,
                1,
                self.step,
                (self.horizon / self.step) as usize,
                HistoryMode::Ring,
            )
        }
    }
    fn check(&self) -> Result<()> {
        if !matches!(self.step, 1 | 2 | 4)
            || self.horizon == 0
            || self.horizon % self.step != 0
            || self.horizon / self.step
                > if self.weighted.is_some() {
                    1_500_000
                } else {
                    1_000_000
                }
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
        if let Some(w) = &self.weighted {
            if w.rank_per_m != Q
                || w.link_laws.len() != self.edges.len()
                || w.run_ranks.len() != self.trips.len()
                || w.run_ranks.contains(&0)
            {
                return Err("weighted lattice shape".into());
            }
            let total = sum(w.run_ranks.iter().copied())?;
            for law in &w.link_laws {
                law.check()?;
                total
                    .checked_add(law.k)
                    .ok_or("weighted cumulative overflow bound")?;
            }
        }
        for (i, e) in self.edges.iter().enumerate() {
            if e.from >= self.stops.len() || e.to >= self.stops.len() || e.from == e.to {
                return Err("edge endpoint".into());
            }
            self.make_delay(i)?;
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
                    || l.access_out % self.step != 0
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct State {
    input_sha: String,
    tick: u64,
    cursor: usize,
    ds: Vec<Delay>,
    queues: Vec<VecDeque<Span>>,
    pending: Vec<VecDeque<Span>>,
    runs: Vec<RunState>,
    people: Vec<PersonState>,
    cargo: Vec<CargoState>,
    vehicles: Vec<Vehicle>,
    events: Vec<Event>,
}
struct Scratch {
    budget: Vec<(u64, u64)>,
    send: Vec<u64>,
    recv: Vec<u64>,
    enter: Vec<u64>,
    leave: Vec<u64>,
    staged: Vec<VecDeque<Span>>,
    departures: Vec<usize>,
    arrivals: Vec<usize>,
    manifest: Option<manifest_index::ManifestIndex>,
    fused_budgets: bool,
    simd_budgets: bool,
}
impl Scratch {
    fn new(n: usize) -> Self {
        Self {
            budget: vec![(0, 0); n],
            send: vec![0; n],
            recv: vec![0; n],
            enter: vec![0; n],
            leave: vec![0; n],
            staged: vec![VecDeque::new(); n],
            departures: Vec::new(),
            arrivals: Vec::new(),
            manifest: None,
            fused_budgets: false,
            simd_budgets: false,
        }
    }
}
impl State {
    fn new(input: &Input) -> Result<Self> {
        input.check()?;
        let n = input.edges.len();
        let ds = (0..n).map(|i| input.make_delay(i)).collect::<Result<_>>()?;
        let mut vs = vec![
            Vehicle {
                at: None,
                active: None,
                ready: 0
            };
            input.vehicle_ids.len()
        ];
        for i in order(input) {
            let r = &input.trips[i];
            if vs[r.vehicle].at.is_none() {
                vs[r.vehicle].at = Some(r.from);
            }
        }
        let people = input
            .people
            .iter()
            .map(|p| {
                Ok(PersonState {
                    leg: 0,
                    ride: 0,
                    phase: Phase::Waiting {
                        ready: p.legs[0]
                            .release
                            .checked_add(p.legs[0].access_in)
                            .ok_or("initial access overflow")?
                            .saturating_sub(input.absolute_start),
                    },
                    completed: vec![],
                })
            })
            .collect::<Result<_>>()?;
        let s = Self {
            input_sha: sha(input)?,
            tick: 0,
            cursor: 0,
            ds,
            queues: vec![VecDeque::new(); n],
            pending: vec![VecDeque::new(); n],
            runs: vec![RunState::default(); input.trips.len()],
            people,
            cargo: vec![CargoState::Waiting; input.cargo.len()],
            vehicles: vs,
            events: vec![],
        };
        s.validate(input)?;
        Ok(s)
    }
    fn event(&mut self, tick: u64, kind: Kind, run: usize, owner: Option<usize>) {
        self.events.push(Event {
            tick,
            kind,
            run,
            owner,
        });
    }
    fn settle(&mut self, input: &Input) -> Result<()> {
        for i in 0..self.people.len() {
            self.settle_one(input, i)?;
        }
        Ok(())
    }
    fn settle_indexed(
        &mut self,
        input: &Input,
        index: &mut manifest_index::ManifestIndex,
    ) -> Result<()> {
        for i in index.take_due(self.tick)? {
            if self.people[i].phase != (Phase::Egress { due: self.tick }) {
                return Err("indexed egress mismatch".into());
            }
            self.settle_one(input, i)?;
        }
        Ok(())
    }
    fn settle_one(&mut self, input: &Input, i: usize) -> Result<()> {
        let t = self.tick;
        let p = &input.people[i];
        let st = &mut self.people[i];
        if let Phase::Egress { due } = st.phase {
            if due > t {
                return Ok(());
            }
            if due != t {
                return Err("missed egress clock".into());
            }
            let r = *p.legs[st.leg].rides.last().ok_or("empty completed leg")?;
            st.completed.push(t);
            st.leg += 1;
            st.ride = 0;
            if st.leg == p.legs.len() {
                st.phase = Phase::Done;
            } else {
                let l = &p.legs[st.leg];
                let abs = t
                    .checked_add(input.absolute_start)
                    .ok_or("absolute clock overflow")?;
                st.phase = Phase::Waiting {
                    ready: next_ready(l.release, abs, l.dwell_before, l.access_in)?
                        .checked_sub(input.absolute_start)
                        .ok_or("relative readiness underflow")?,
                };
            }
            self.event(t, Kind::LegComplete, r, Some(i));
        }
        Ok(())
    }
    fn dispatch(
        &mut self,
        input: &Input,
        r: usize,
        mut index: Option<&mut manifest_index::ManifestIndex>,
        controlled: bool,
    ) -> Result<()> {
        let trip = &input.trips[r];
        let t = self.tick;
        if (!controlled && trip.depart != t) || self.runs[r].status != RunStatus::Planned {
            return Err("duplicate or wrong departure".into());
        }
        if !trip.enabled {
            self.runs[r].status = RunStatus::Disabled;
            self.event(t, Kind::Disabled, r, None);
            return Ok(());
        }
        let v = self.vehicles[trip.vehicle];
        if v.at != Some(trip.from) || v.active.is_some() || v.ready > t {
            if controlled {
                return Err("controlled dispatch vehicle not ready".into());
            }
            self.runs[r].status = RunStatus::Cancelled;
            self.event(t, Kind::Cancelled, r, None);
            return Ok(());
        }
        self.vehicles[trip.vehicle] = Vehicle {
            at: None,
            active: Some(r),
            ready: 0,
        };
        self.runs[r].status = RunStatus::Active;
        self.runs[r].actual_depart = Some(t);
        self.event(t, Kind::Dispatch, r, None);
        let mut seats = trip.seats_q;
        let n = index
            .as_ref()
            .map_or(self.people.len(), |x| x.riders[r].len());
        if let Some(x) = index.as_deref_mut() {
            x.work.rider_checks += n as u64;
        }
        for j in 0..n {
            let i = index.as_ref().map_or(j, |x| x.riders[r][j]);
            let st = &mut self.people[i];
            let p = &input.people[i];
            if let Phase::Waiting { ready } = st.phase {
                if ready <= t && p.legs[st.leg].rides[st.ride] == r && p.q <= seats {
                    seats -= p.q;
                    st.phase = Phase::On { run: r };
                    self.runs[r].boarded.push(i);
                    self.event(t, Kind::Board, r, Some(i));
                }
            }
        }
        let mut cargo = trip.cargo_g;
        let abs = t
            .checked_add(input.absolute_start)
            .ok_or("cargo clock overflow")?;
        let n = index
            .as_ref()
            .map_or(self.cargo.len(), |x| x.cargo[r].len());
        if let Some(x) = index.as_deref_mut() {
            x.work.cargo_checks += n as u64;
        }
        for j in 0..n {
            let i = index.as_ref().map_or(j, |x| x.cargo[r][j]);
            let c = &input.cargo[i];
            if self.cargo[i] == CargoState::Waiting
                && c.run == r
                && c.ready <= abs
                && c.grams <= cargo
            {
                cargo -= c.grams;
                self.cargo[i] = CargoState::On { run: r };
                self.runs[r].loaded.push(i);
                self.event(t, Kind::Load, r, Some(i));
            }
        }
        append(
            &mut self.pending[trip.path[0]],
            Span {
                owner: r,
                lo: 0,
                hi: input.rank(r),
            },
            Representation::Compact,
        )?;
        Ok(())
    }
    fn arrive(
        &mut self,
        input: &Input,
        r: usize,
        mut index: Option<&mut manifest_index::ManifestIndex>,
    ) -> Result<()> {
        let t = self.tick;
        let trip = &input.trips[r];
        let st = &mut self.runs[r];
        if st.status != RunStatus::Active
            || !terminal(st.delivered, input.rank(r))?
            || self.vehicles[trip.vehicle].active != Some(r)
        {
            return Err("premature or duplicate carrier arrival".into());
        }
        st.status = RunStatus::Done;
        st.actual_arrival = Some(t);
        self.vehicles[trip.vehicle] = Vehicle {
            at: Some(trip.to),
            active: None,
            ready: t.checked_add(CHANGE).ok_or("turnaround overflow")?,
        };
        let ps = st.boarded.clone();
        let cs = st.loaded.clone();
        self.event(t, Kind::Arrive, r, None);
        for i in ps {
            let st = &mut self.people[i];
            let l = &input.people[i].legs[st.leg];
            if st.phase != (Phase::On { run: r }) || l.rides[st.ride] != r {
                return Err("person manifest mismatch".into());
            }
            st.ride += 1;
            if st.ride == l.rides.len() {
                let due = t.checked_add(l.access_out).ok_or("egress overflow")?;
                st.phase = Phase::Egress { due };
                if let Some(x) = index.as_deref_mut() {
                    x.insert_due(due, i);
                }
            } else {
                st.phase = Phase::Waiting {
                    ready: t.checked_add(CHANGE).ok_or("transfer overflow")?,
                };
            }
            self.event(t, Kind::Alight, r, Some(i));
        }
        for i in cs {
            if self.cargo[i] != (CargoState::On { run: r }) {
                return Err("cargo manifest mismatch".into());
            }
            self.cargo[i] = CargoState::Delivered { tick: t };
            self.event(t, Kind::Deliver, r, Some(i));
        }
        Ok(())
    }
    fn step(
        &mut self,
        input: &Input,
        calendar: &[usize],
        mode: CalendarMode,
        s: &mut Scratch,
        w: &mut Work,
    ) -> Result<()> {
        self.step_inner(input, calendar, mode, s, w, None, &[])
    }
    fn step_inner(
        &mut self,
        input: &Input,
        calendar: &[usize],
        mode: CalendarMode,
        s: &mut Scratch,
        w: &mut Work,
        mut routed: Option<&mut routed::Session<'_>>,
        controlled: &[usize],
    ) -> Result<()> {
        if let Some(index) = s.manifest.as_mut() {
            self.settle_indexed(input, index)?;
        } else {
            self.settle(input)?;
        }
        let t = self.tick;
        let end = t.checked_add(input.step).ok_or("tick overflow")?;
        if end > input.horizon {
            return Err("past horizon".into());
        }
        departures(
            input,
            calendar,
            &mut self.cursor,
            t,
            mode,
            &mut s.departures,
            w,
        )?;
        for &r in &s.departures {
            self.dispatch(input, r, s.manifest.as_mut(), false)?;
        }
        for &r in controlled {
            self.dispatch(input, r, s.manifest.as_mut(), true)?;
        }
        let n = self.ds.len();
        s.arrivals.clear();
        if s.simd_budgets {
            budget_simd::fill(&self.ds, &mut s.budget, true)?;
        }
        for i in 0..n {
            if !s.simd_budgets {
                s.budget[i] = self.ds[i].budgets()?;
            }
            (s.send[i], s.recv[i]) = s.budget[i];
            s.enter[i] = 0;
            s.leave[i] = 0;
            if !s.staged[i].is_empty() {
                return Err("staging leak".into());
            }
        }
        for x in &input.incidents {
            if x.from <= t && t < x.until {
                s.recv[x.edge] = 0;
            }
        }
        // Physical directed edges share one old-state receiving budget. Staged pieces never send this step.
        for i in 0..n {
            while s.send[i] > 0 {
                let p = *self.queues[i].front().ok_or("eligible rank missing")?;
                if let Some(r) = routed.as_deref_mut() {
                    r.consider(input, p, i, t, self.runs[p.owner].delivered)?;
                }
                let path = if let Some(r) = routed.as_deref() {
                    &r.paths[p.owner]
                } else {
                    &input.trips[p.owner].path
                };
                let pos = path
                    .iter()
                    .position(|&x| x == i)
                    .ok_or("owner route mismatch")?;
                let dest = path.get(pos + 1).copied();
                let mut q = s.send[i].min(p.len());
                if let Some(j) = dest {
                    q = q.min(s.recv[j]);
                }
                if q == 0 {
                    break;
                }
                let p = take(&mut self.queues[i], q)?;
                s.send[i] -= q;
                s.leave[i] += q;
                w.transfer_operations += 1;
                if let Some(r) = routed.as_deref_mut() {
                    r.exit(input, p, i, end)?;
                }
                if let Some(j) = dest {
                    if let Some(r) = routed.as_deref_mut() {
                        r.enter(input, p, j, end)?;
                    }
                    s.recv[j] -= q;
                    s.enter[j] += q;
                    append(&mut s.staged[j], p, Representation::Compact)?;
                } else {
                    let st = &mut self.runs[p.owner];
                    if p.lo != st.delivered || st.status != RunStatus::Active {
                        return Err("nonprefix terminal rank".into());
                    }
                    st.delivered = p.hi;
                    if terminal(st.delivered, input.rank(p.owner))? {
                        s.arrivals.push(p.owner);
                    }
                }
            }
        }
        for i in 0..n {
            while let Some(p) = self.pending[i].front().copied() {
                let q = s.recv[i].min(p.len());
                if q == 0 {
                    break;
                }
                let p = take(&mut self.pending[i], q)?;
                s.recv[i] -= q;
                s.enter[i] += q;
                w.transfer_operations += 1;
                if let Some(r) = routed.as_deref_mut() {
                    r.enter(input, p, i, end)?;
                }
                append(&mut s.staged[i], p, Representation::Compact)?;
            }
        }
        for i in 0..n {
            while let Some(p) = s.staged[i].pop_front() {
                append(&mut self.queues[i], p, Representation::Compact)?;
            }
            if s.fused_budgets {
                self.ds[i].commit_from_old_budget(s.enter[i], s.leave[i], s.budget[i])?;
            } else {
                self.ds[i].commit(s.enter[i], s.leave[i])?;
            }
        }
        w.peak_queue_slots = w.peak_queue_slots.max(
            self.queues
                .iter()
                .chain(self.pending.iter())
                .chain(s.staged.iter())
                .map(|q| q.capacity())
                .sum(),
        );
        if self.queues.iter().any(|q| {
            let mut classes = 0u8;
            for p in q {
                classes |= 1u8 << (input.trips[p.owner].class as u8);
            }
            classes.count_ones() > 1
        }) {
            w.mixed_class_steps += 1;
        }
        self.tick = end;
        if let Some(r) = routed.as_deref_mut() {
            r.publish(input)?;
        }
        for &r in &s.arrivals {
            self.arrive(input, r, s.manifest.as_mut())?;
        }
        w.steps += 1;
        Ok(())
    }
    fn validate(&self, input: &Input) -> Result<()> {
        self.validate_against(input, &sha(input)?)
    }
    // The caller may reuse the digest of the exact immutable input that was
    // validated at session initialization. Never accept an external digest.
    fn validate_against(&self, input: &Input, identity: &str) -> Result<()> {
        self.validate_calendar(input, identity, input.trips.len())
    }
    fn validate_calendar(&self, input: &Input, identity: &str, fixed_prefix: usize) -> Result<()> {
        if fixed_prefix > input.trips.len()
            || self.input_sha != identity
            || self.tick > input.horizon
            || self.tick % input.step != 0
            || self.ds.len() != input.edges.len()
            || self.queues.len() != self.ds.len()
            || self.pending.len() != self.ds.len()
            || self.runs.len() != input.trips.len()
            || self.people.len() != input.people.len()
            || self.cargo.len() != input.cargo.len()
            || self.vehicles.len() != input.vehicle_ids.len()
        {
            return Err("state identity/shape/clock".into());
        }
        if self.cursor
            != input.trips[..fixed_prefix]
                .iter()
                .filter(|r| r.depart < self.tick)
                .count()
        {
            return Err("checkpoint departure cursor".into());
        }
        let mut intervals = vec![Vec::<(usize, usize, u64, u64)>::new(); self.runs.len()];
        for (i, ((d, q), p)) in self
            .ds
            .iter()
            .zip(&self.queues)
            .zip(&self.pending)
            .enumerate()
        {
            if let Some(w) = &input.weighted {
                d.validate_rank_law(
                    w.link_laws[i],
                    (input.horizon / input.step) as usize,
                    (self.tick / input.step) as usize,
                )?;
            } else {
                d.validate_ring(
                    input.edges[i].length_m,
                    1,
                    input.step,
                    (input.horizon / input.step) as usize,
                    (self.tick / input.step) as usize,
                )?;
            }
            for (queue, pending) in [(q, false), (p, true)] {
                let mut prior: Option<Span> = None;
                for (ordinal, &x) in queue.iter().enumerate() {
                    let r = input.trips.get(x.owner).ok_or("unknown rank owner")?;
                    if x.lo >= x.hi
                        || x.hi > input.rank(x.owner)
                        || self.runs[x.owner].status != RunStatus::Active
                        || if pending {
                            r.path[0] != i
                        } else {
                            !r.path.contains(&i)
                        }
                    {
                        return Err("rank interval placement".into());
                    }
                    if prior.is_some_and(|y| y.owner == x.owner && y.hi == x.lo) {
                        return Err("noncanonical adjacent spans".into());
                    }
                    let pos = if pending {
                        0
                    } else {
                        r.path
                            .iter()
                            .position(|&e| e == i)
                            .ok_or("rank route position")?
                            + 1
                    };
                    intervals[x.owner].push((pos, ordinal, x.lo, x.hi));
                    prior = Some(x);
                }
            }
            // Check range before subtraction, including malformed restored state.
            if sum(q.iter().map(|x| x.hi - x.lo))? != d.occupied() {
                return Err("road queue/rank mismatch".into());
            }
        }
        let mut live_people = vec![None; self.people.len()];
        let mut live_cargo = vec![None; self.cargo.len()];
        let mut active = vec![None; self.vehicles.len()];
        for (i, r) in self.runs.iter().enumerate() {
            let p = &input.trips[i];
            let rank = input.rank(i);
            if r.delivered > rank {
                return Err("delivered rank".into());
            }
            let controlled = i >= fixed_prefix;
            let fired = if controlled {
                r.actual_depart.is_some()
            } else {
                p.depart < self.tick
            };
            if controlled && matches!(r.status, RunStatus::Disabled | RunStatus::Cancelled) {
                return Err("invalid controlled run status".into());
            }
            if fired == (r.status == RunStatus::Planned) {
                return Err("run clock/status".into());
            }
            match r.status {
                RunStatus::Active | RunStatus::Done => {
                    if !p.enabled
                        || if controlled {
                            !r.actual_depart
                                .is_some_and(|t| t < self.tick && t % input.step == 0)
                        } else {
                            r.actual_depart != Some(p.depart)
                        }
                    {
                        return Err("run dispatch identity".into());
                    }
                    intervals[i].sort_unstable_by_key(|&(pos, ordinal, _, _)| {
                        (std::cmp::Reverse(pos), ordinal)
                    });
                    let mut next = r.delivered;
                    for &(_, _, lo, hi) in &intervals[i] {
                        if lo != next || hi <= lo {
                            return Err("ordered rank partition gap/overlap".into());
                        }
                        next = hi;
                    }
                    if next != rank {
                        return Err("ordered rank partition".into());
                    }
                    if r.status == RunStatus::Done {
                        if !terminal(r.delivered, rank)?
                            || !r
                                .actual_arrival
                                .is_some_and(|a| a > r.actual_depart.unwrap() && a <= self.tick)
                        {
                            return Err("invalid completed carrier".into());
                        }
                    } else {
                        if r.delivered == rank
                            || r.actual_arrival.is_some()
                            || active[p.vehicle].replace(i).is_some()
                        {
                            return Err("active fleet mismatch".into());
                        }
                    }
                }
                _ => {
                    if r.delivered != 0
                        || !intervals[i].is_empty()
                        || r.actual_depart.is_some()
                        || r.actual_arrival.is_some()
                        || !r.boarded.is_empty()
                        || !r.loaded.is_empty()
                    {
                        return Err("undispatched rank/manifest".into());
                    }
                }
            }
            let mut ids = BTreeSet::new();
            let mut mass = 0u64;
            for &j in &r.boarded {
                let o = input.people.get(j).ok_or("unknown rider")?;
                if !ids.insert(j) || !o.legs.iter().any(|l| l.rides.contains(&i)) {
                    return Err("duplicate or wrong rider".into());
                }
                mass = mass.checked_add(o.q).ok_or("seat overflow")?;
                if r.status == RunStatus::Active && live_people[j].replace(i).is_some() {
                    return Err("double boarding".into());
                }
            }
            if mass > p.seats_q {
                return Err("seat capacity".into());
            }
            ids.clear();
            let mut mass = 0u64;
            for &j in &r.loaded {
                let o = input.cargo.get(j).ok_or("unknown cargo")?;
                if !ids.insert(j) || o.run != i {
                    return Err("duplicate or wrong cargo".into());
                }
                mass = mass.checked_add(o.grams).ok_or("cargo overflow")?;
                if r.status == RunStatus::Active && live_cargo[j].replace(i).is_some() {
                    return Err("double cargo load".into());
                }
            }
            if mass > p.cargo_g {
                return Err("cargo capacity".into());
            }
        }
        for (i, v) in self.vehicles.iter().enumerate() {
            if v.active != active[i]
                || v.at.is_some() == v.active.is_some()
                || v.at.is_some_and(|x| x >= input.stops.len())
            {
                return Err("vehicle exclusive location".into());
            }
        }
        for (i, p) in self.people.iter().enumerate() {
            let o = &input.people[i];
            if p.completed.len() != p.leg
                || p.leg > o.legs.len()
                || p.completed.windows(2).any(|x| x[0] >= x[1])
                || p.completed.iter().any(|&t| t > self.tick)
            {
                return Err("leg completion ledger".into());
            }
            for (j, (l, &t)) in o.legs.iter().zip(&p.completed).enumerate() {
                let first = &self.runs[l.rides[0]];
                let ready = if j == 0 {
                    l.release
                        .checked_add(l.access_in)
                        .ok_or("access overflow")?
                        .saturating_sub(input.absolute_start)
                } else {
                    next_ready(
                        l.release,
                        p.completed[j - 1]
                            .checked_add(input.absolute_start)
                            .ok_or("clock overflow")?,
                        l.dwell_before,
                        l.access_in,
                    )?
                    .checked_sub(input.absolute_start)
                    .ok_or("ready underflow")?
                };
                if first.actual_depart.is_none_or(|d| d < ready)
                    || l.rides.iter().any(|&r| {
                        self.runs[r].status != RunStatus::Done || !self.runs[r].boarded.contains(&i)
                    })
                    || l.rides.windows(2).any(|r| {
                        self.runs[r[0]]
                            .actual_arrival
                            .and_then(|a| a.checked_add(CHANGE))
                            .zip(self.runs[r[1]].actual_depart)
                            .is_none_or(|(a, d)| d < a)
                    })
                {
                    return Err("completed leg lacks causal ride manifest".into());
                }
                let r = &self.runs[*l.rides.last().unwrap()];
                if !r
                    .actual_arrival
                    .is_some_and(|a| a.checked_add(l.access_out) == Some(t))
                {
                    return Err("leg credited without actual final ride".into());
                }
            }
            match p.phase {
                Phase::Done => {
                    if p.leg != o.legs.len() || live_people[i].is_some() {
                        return Err("done person state".into());
                    }
                }
                Phase::On { run } => {
                    if live_people[i] != Some(run)
                        || o.legs.get(p.leg).and_then(|l| l.rides.get(p.ride)).copied() != Some(run)
                    {
                        return Err("inflight person state".into());
                    }
                }
                Phase::Waiting { .. } => {
                    if live_people[i].is_some()
                        || o.legs
                            .get(p.leg)
                            .and_then(|l| l.rides.get(p.ride))
                            .is_none()
                    {
                        return Err("waiting person state".into());
                    }
                }
                Phase::Egress { due } => {
                    if live_people[i].is_some()
                        || due < self.tick
                        || o.legs.get(p.leg).is_none_or(|l| l.rides.len() != p.ride)
                    {
                        return Err("egress person state".into());
                    }
                }
            }
        }
        for (i, c) in self.cargo.iter().enumerate() {
            match *c {
                CargoState::On { run } => {
                    if live_cargo[i] != Some(run) || input.cargo[i].run != run {
                        return Err("inflight cargo".into());
                    }
                }
                CargoState::Waiting => {
                    if live_cargo[i].is_some() {
                        return Err("waiting cargo loaded".into());
                    }
                }
                CargoState::Delivered { tick } => {
                    if live_cargo[i].is_some()
                        || self.runs[input.cargo[i].run].actual_arrival != Some(tick)
                        || !self.runs[input.cargo[i].run].loaded.contains(&i)
                    {
                        return Err("cargo credited without actual arrival".into());
                    }
                }
            }
        }
        if self.events.windows(2).any(|e| e[0].tick > e[1].tick)
            || self
                .events
                .iter()
                .any(|e| e.tick > self.tick || e.run >= self.runs.len())
        {
            return Err("event order".into());
        }
        Ok(())
    }
}
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    time::Instant,
};
#[derive(Serialize, Deserialize)]
struct Envelope {
    schema: String,
    input_sha: String,
    payload_sha: String,
    payload: String,
}
fn hash_bytes(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn save(s: &State, input: &Input, path: &Path) -> Result<u64> {
    s.validate(input)?;
    let b = serde_json::to_vec(s).map_err(|e| e.to_string())?;
    let envelope = Envelope {
        schema: ID.into(),
        input_sha: sha(input)?,
        payload_sha: hash_bytes(&b),
        payload: String::from_utf8(b).map_err(|e| e.to_string())?,
    };
    let raw = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
    if raw.len() > 64 * 1024 * 1024 {
        return Err("checkpoint size limit".into());
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    f.write_all(&raw)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .and_then(|f| f.sync_all())
    .map_err(|e| e.to_string())?;
    Ok(raw.len() as u64)
}
fn load(input: &Input, path: &Path) -> Result<State> {
    input.check()?;
    let mut raw = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.len() > 64 * 1024 * 1024 {
        return Err("checkpoint size limit".into());
    }
    let e: Envelope = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if e.schema != ID
        || e.input_sha != sha(input)?
        || e.payload_sha != hash_bytes(e.payload.as_bytes())
    {
        return Err("checkpoint identity/digest".into());
    }
    let s: State = serde_json::from_str(&e.payload).map_err(|e| e.to_string())?;
    s.validate(input)?;
    Ok(s)
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModeLedger {
    pub owner_q: u64,
    pub waiting_q: u64,
    pub onboard_q: u64,
    pub egress_q: u64,
    pub done_q: u64,
    pub requested_leg_q: u64,
    pub completed_leg_q: u64,
    pub completed_chain_q: u64,
}
fn add(x: &mut u64, v: u64) -> Result<()> {
    *x = x.checked_add(v).ok_or("ledger overflow")?;
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Physical {
    pub tick: u64,
    pub input_sha: String,
    pub state_sha: String,
    pub runs: Vec<RunState>,
    pub people: Vec<PersonState>,
    pub cargo: Vec<CargoState>,
    pub vehicles: Vec<Vehicle>,
    pub events: Vec<Event>,
    pub road_totals: Vec<[u64; 2]>,
    pub queues: Vec<Vec<Span>>,
    pub pending: Vec<Vec<Span>>,
    pub bus: ModeLedger,
    pub car: ModeLedger,
    pub requested_cargo_g: u64,
    pub delivered_cargo_g: u64,
    pub loaded_cargo_g: u64,
    pub waiting_cargo_g: u64,
    pub completed_runs: u64,
    pub active_runs: u64,
    pub cancelled_runs: u64,
    pub disabled_runs: u64,
}
fn physical(input: &Input, s: &State) -> Result<Physical> {
    s.validate(input)?;
    physical_verified(input, s, sha(s)?)
}
// Used only immediately after a successful validation/digest of this same
// immutable state. Retains all ledger assembly and consistency checks.
fn physical_verified(input: &Input, s: &State, digest: String) -> Result<Physical> {
    let (mut bus, mut car) = (ModeLedger::default(), ModeLedger::default());
    for (i, p) in input.people.iter().enumerate() {
        let x = &s.people[i];
        let l = if p.class == Class::Bus {
            &mut bus
        } else {
            &mut car
        };
        add(&mut l.owner_q, p.q)?;
        add(
            match x.phase {
                Phase::Waiting { .. } => &mut l.waiting_q,
                Phase::On { .. } => &mut l.onboard_q,
                Phase::Egress { .. } => &mut l.egress_q,
                Phase::Done => &mut l.done_q,
            },
            p.q,
        )?;
        add(
            &mut l.requested_leg_q,
            p.q.checked_mul(p.legs.len() as u64)
                .ok_or("leg mass overflow")?,
        )?;
        add(
            &mut l.completed_leg_q,
            p.q.checked_mul(x.completed.len() as u64)
                .ok_or("leg mass overflow")?,
        )?;
        add(
            &mut l.completed_chain_q,
            p.q.checked_mul((x.completed.len() / 2) as u64)
                .ok_or("chain mass overflow")?,
        )?;
    }
    for l in [&bus, &car] {
        if sum([l.waiting_q, l.onboard_q, l.egress_q, l.done_q])? != l.owner_q
            || l.completed_leg_q > l.requested_leg_q
        {
            return Err("person stock balance".into());
        }
    }
    let mut g = [0u64; 3];
    for (i, c) in input.cargo.iter().enumerate() {
        add(
            &mut g[match s.cargo[i] {
                CargoState::Waiting => 0,
                CargoState::On { .. } => 1,
                CargoState::Delivered { .. } => 2,
            }],
            c.grams,
        )?;
    }
    let requested = sum(input.cargo.iter().map(|c| c.grams))?;
    if sum(g)? != requested {
        return Err("cargo stock balance".into());
    }
    let count = |status: RunStatus| s.runs.iter().filter(|r| r.status == status).count() as u64;
    Ok(Physical {
        tick: s.tick,
        input_sha: s.input_sha.clone(),
        state_sha: digest,
        runs: s.runs.clone(),
        people: s.people.clone(),
        cargo: s.cargo.clone(),
        vehicles: s.vehicles.clone(),
        events: s.events.clone(),
        road_totals: s.ds.iter().map(|d| [d.now.a, d.now.b]).collect(),
        queues: s
            .queues
            .iter()
            .map(|q| q.iter().copied().collect())
            .collect(),
        pending: s
            .pending
            .iter()
            .map(|q| q.iter().copied().collect())
            .collect(),
        bus,
        car,
        requested_cargo_g: requested,
        delivered_cargo_g: g[2],
        loaded_cargo_g: g[1],
        waiting_cargo_g: g[0],
        completed_runs: count(RunStatus::Done),
        active_runs: count(RunStatus::Active),
        cancelled_runs: count(RunStatus::Cancelled),
        disabled_runs: count(RunStatus::Disabled),
    })
}
#[derive(Debug, Serialize)]
pub struct Run {
    pub input: Input,
    pub physical: Physical,
    pub work: Work,
    pub wall_s: f64,
    pub checkpoint: Option<(u64, u64)>,
}
pub fn execute(
    input: &Input,
    mode: CalendarMode,
    checkpoint: Option<(&Path, u64)>,
    resume: Option<&Path>,
) -> Result<Run> {
    let begin = Instant::now();
    let mut state = if let Some(p) = resume {
        load(input, p)?
    } else {
        State::new(input)?
    };
    if checkpoint.is_some_and(|(_, t)| t <= state.tick || t >= input.horizon || t % input.step != 0)
    {
        return Err("checkpoint time outside execution".into());
    }
    let calendar = order(input);
    let mut s = Scratch::new(input.edges.len());
    let mut work = Work::default();
    let mut cp = None;
    while state.tick < input.horizon {
        state.step(input, &calendar, mode, &mut s, &mut work)?;
        if state.tick % (300 * HZ) == 0 {
            state.validate(input)?;
        }
        if let Some((path, t)) = checkpoint {
            if state.tick == t {
                let bytes = save(&state, input, path)?;
                cp = Some((t, bytes));
            }
        }
    }
    state.settle(input)?;
    let p = physical(input, &state)?;
    Ok(Run {
        input: input.clone(),
        physical: p,
        work,
        wall_s: begin.elapsed().as_secs_f64(),
        checkpoint: cp,
    })
}
pub fn small(name: &str, step: u64) -> Result<Input> {
    let red = matches!(
        name,
        "robust_red" | "tight_red" | "scarce_red" | "outonly_red"
    );
    if !matches!(
        name,
        "robust_clear" | "robust_red" | "tight_clear" | "tight_red" | "scarce_red" | "outonly_red"
    ) {
        return Err("unregistered small arm".into());
    }
    let tight = matches!(name, "tight_clear" | "tight_red");
    let outonly = name == "outonly_red";
    let seats = if name == "scarce_red" { 2 } else { 6 } * Q;
    let stops = ["O", "X", "H", "D", "Z"].map(str::to_owned).to_vec();
    let edges = [
        (0, 1),
        (4, 1),
        (1, 2),
        (2, 3),
        (3, 2),
        (2, 1),
        (1, 0),
        (1, 4),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (from, to))| Edge {
        id: format!("edge-{i}"),
        from,
        to,
        length_m: 20,
        original_length_bits: None,
    })
    .collect::<Vec<_>>();
    let vehicle_ids = ["bus-A", "bus-B", "car", "truck"]
        .map(str::to_owned)
        .to_vec();
    let mut trips = Vec::new();
    let mut cargo = Vec::new();
    let mut incidents = Vec::new();
    for epoch in 0..2 {
        let b = epoch * 260;
        let offset = trips.len();
        let mut push = |id: &str,
                        v: usize,
                        class: Class,
                        path: Vec<usize>,
                        depart: u64,
                        seats_q: u64,
                        cargo_g: u64,
                        enabled: bool| {
            let from = edges[path[0]].from;
            let to = edges[*path.last().unwrap()].to;
            trips.push(Trip {
                id: format!("e{epoch}-{id}"),
                vehicle: v,
                class,
                path,
                from,
                to,
                depart: (b + depart) * HZ,
                seats_q,
                cargo_g,
                enabled,
            });
        };
        push("bus-out-A", 0, Class::Bus, vec![0, 2], 10, seats, 0, true);
        push(
            "bus-out-B",
            1,
            Class::Bus,
            vec![3],
            if tight { 30 } else { 100 },
            seats,
            0,
            true,
        );
        push(
            "bus-home-B",
            1,
            Class::Bus,
            vec![4],
            150,
            seats,
            0,
            !outonly,
        );
        push(
            "bus-home-A",
            0,
            Class::Bus,
            vec![5, 6],
            190,
            seats,
            0,
            !outonly,
        );
        push("car-out", 2, Class::Car, vec![1, 2, 3], 10, Q, 0, true);
        push("car-home", 2, Class::Car, vec![4, 5, 7], 150, Q, 0, true);
        push(
            "truck-out",
            3,
            Class::Truck,
            vec![0, 2, 3],
            10,
            0,
            100_000,
            true,
        );
        push(
            "truck-home",
            3,
            Class::Truck,
            vec![4, 5, 6],
            150,
            0,
            0,
            true,
        );
        cargo.push(Cargo {
            id: format!("cargo-{epoch}"),
            grams: 30_000 + epoch * 10_000,
            run: offset + 6,
            ready: b * HZ,
        });
        if red {
            incidents.push(Incident {
                edge: 2,
                from: (b + 8) * HZ,
                until: (b + 55) * HZ,
            });
        }
    }
    let people = (0..7)
        .map(|i| {
            let mut legs = Vec::new();
            for epoch in 0..2 {
                let o = 8 * epoch;
                let b = 260 * epoch as u64;
                let car = i == 6;
                legs.push(Leg {
                    rides: if car { vec![o + 4] } else { vec![o, o + 1] },
                    release: (b + if i == 5 { 11 } else { 0 }) * HZ,
                    access_in: 0,
                    access_out: HZ,
                    dwell_before: if epoch == 0 { 0 } else { 20 * HZ },
                });
                legs.push(Leg {
                    rides: if car { vec![o + 5] } else { vec![o + 2, o + 3] },
                    release: (b + 140) * HZ,
                    access_in: 0,
                    access_out: HZ,
                    dwell_before: 20 * HZ,
                });
            }
            Person {
                id: format!("person-{i}"),
                class: if i == 6 { Class::Car } else { Class::Bus },
                q: Q,
                legs,
            }
        })
        .collect();
    let x = Input {
        name: name.into(),
        absolute_start: 0,
        horizon: 520 * HZ,
        step,
        stops,
        edges,
        vehicle_ids,
        trips,
        people,
        cargo,
        incidents,
        original_source_sha256: None,
        original_registry_sha256: None,
        original_bus_unassessed_trip_q: 0,
        original_cargo_unassessed_g: 0,
        weighted: None,
    };
    x.check()?;
    Ok(x)
}
#[cfg(test)]
mod run_tests {
    use super::*;
    #[test]
    fn actual_shared_road_and_missed_transfer() {
        let a = execute(
            &small("robust_red", 4).unwrap(),
            CalendarMode::Indexed,
            None,
            None,
        )
        .unwrap();
        let b = execute(
            &small("tight_red", 4).unwrap(),
            CalendarMode::Indexed,
            None,
            None,
        )
        .unwrap();
        assert!(a.physical.bus.completed_chain_q > 0);
        assert!(a.physical.delivered_cargo_g > 0);
        assert!(a.work.mixed_class_steps > 0);
        assert_eq!(b.physical.bus.completed_chain_q, 0);
        let c = execute(
            &small("robust_red", 4).unwrap(),
            CalendarMode::Scan,
            None,
            None,
        )
        .unwrap();
        assert_eq!(a.physical, c.physical);
    }
    #[test]
    fn checkpoint_inflight_exact() {
        let x = small("robust_red", 4).unwrap();
        let path =
            std::env::temp_dir().join(format!("metroflow-k07-test-{}.json", std::process::id()));
        let a = execute(&x, CalendarMode::Indexed, Some((&path, 12 * HZ)), None).unwrap();
        let state = load(&x, &path).unwrap();
        assert!(state.vehicles.iter().any(|x| x.active.is_some()));
        assert!(state
            .people
            .iter()
            .any(|x| matches!(x.phase, Phase::On { .. })));
        let b = execute(&x, CalendarMode::Indexed, None, Some(&path)).unwrap();
        assert_eq!(a.physical, b.physical);
        let wrong = small("robust_clear", 4).unwrap();
        assert!(load(&wrong, &path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}

use crate::service_feasibility as g06;
use serde_json::{json, Value};
const K06_SHA: &str = "a511ba481344f6dcaf27ff6f0517344a80ca4ddc386f942c29d44a76399c5fba";
fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or("expected array".into())
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or("expected string".into())
}
fn int(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("expected integer".into())
}
fn node_id(xs: &mut Vec<String>, s: &str) -> usize {
    if let Some(i) = xs.iter().position(|x| x == s) {
        i
    } else {
        let i = xs.len();
        xs.push(s.into());
        i
    }
}
fn add_valley_trip(
    input: &mut Input,
    s: &g06::Source,
    raw: &Value,
    arcs: &BTreeMap<String, (String, String, f64)>,
    class: Class,
) -> Result<usize> {
    let p = array(&raw["path"])?
        .iter()
        .map(|a| Ok(string(a)?.to_owned()))
        .collect::<Result<Vec<_>>>()?;
    let od = (
        string(&raw["from"])?.to_owned(),
        string(&raw["to"])?.to_owned(),
    );
    // Existing Source checks exact directed endpoints and allowed turns.
    s.path_cost(&od, &p)?;
    let mut path = Vec::new();
    for a in p {
        let (o, d, length) = arcs.get(&a).ok_or("unknown source road arc")?;
        if !length.is_finite() || *length <= 0. || *length > 99990. {
            return Err("original length outside aligned domain".into());
        }
        let from = node_id(&mut input.stops, o);
        let to = node_id(&mut input.stops, d);
        let len = ((*length / 10.).ceil() as u64) * 10;
        let edge = if let Some(i) = input.edges.iter().position(|x| x.id == a) {
            i
        } else {
            let i = input.edges.len();
            input.edges.push(Edge {
                id: a,
                from,
                to,
                length_m: len,
                original_length_bits: Some(length.to_bits()),
            });
            i
        };
        path.push(edge);
    }
    let from = input.edges[path[0]].from;
    let to = input.edges[*path.last().unwrap()].to;
    let vehicle = node_id(&mut input.vehicle_ids, string(&raw["vehicle"])?);
    let r = Trip {
        id: string(&raw["id"])?.to_owned(),
        vehicle,
        class,
        path,
        from,
        to,
        depart: int(&raw["depart"])?
            .checked_sub(input.absolute_start)
            .ok_or("departure before window")?,
        seats_q: int(&raw["seat_q"])?,
        cargo_g: int(&raw["cargo_g"])?,
        enabled: true,
    };
    let i = input.trips.len();
    input.trips.push(r);
    Ok(i)
}
pub fn valley(manifest: &[u8], k06: &[u8]) -> Result<Input> {
    if hash_bytes(k06) != K06_SHA {
        return Err("K06 matrix identity".into());
    }
    let source = g06::read_source(manifest)?;
    let m: Value = serde_json::from_slice(manifest).map_err(|e| e.to_string())?;
    let cert: Value = serde_json::from_slice(k06).map_err(|e| e.to_string())?;
    let arm = &cert["arms"][1];
    if arm["arm"] != "RobustRed" {
        return Err("unexpected K06 registered arm".into());
    }
    let r = &arm["receipt"];
    let registry = &r["registry"];
    let st = &m["static"];
    let ids = array(&st["link_ids"])?;
    let groups = array(&st["groups"])?;
    if ids.len() != groups.len() {
        return Err("source geometry shape".into());
    }
    let lengths = ids
        .iter()
        .zip(groups)
        .map(|(id, g)| {
            Ok((
                string(id)?.to_owned(),
                g[0].as_f64().ok_or("source length")?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut arcs = BTreeMap::new();
    for a in array(&st["route_arcs"])? {
        let id = string(&a[0])?.to_owned();
        arcs.insert(
            id.clone(),
            (
                string(&a[1])?.into(),
                string(&a[2])?.into(),
                *lengths.get(&id).ok_or("source arc geometry")?,
            ),
        );
    }
    let mut input = Input {
        name: "valley_k06_first2_groups_first2_cargo".into(),
        absolute_start: 43200 * HZ,
        horizon: 43200 * HZ,
        step: 4,
        stops: vec![],
        edges: vec![],
        vehicle_ids: vec![],
        trips: vec![],
        people: vec![],
        cargo: vec![],
        incidents: vec![],
        original_source_sha256: Some(g06::SOURCE_SHA.into()),
        original_registry_sha256: Some(string(&r["registry_sha256"])?.into()),
        original_bus_unassessed_trip_q: 0,
        original_cargo_unassessed_g: 0,
        weighted: None,
    };
    let mut selected = BTreeSet::new();
    for (g, a) in array(&registry["groups"])?
        .iter()
        .zip(array(&r["passenger"]["groups"])?)
        .take(2)
    {
        let od = (
            string(&g["od"][0])?.to_owned(),
            string(&g["od"][1])?.to_owned(),
        );
        let mut rides = Vec::new();
        for x in array(&g["connections"])? {
            rides.push(add_valley_trip(&mut input, &source, x, &arcs, Class::Bus)?);
        }
        if rides.len() != 4 {
            return Err("missing fixed K06 round trip".into());
        }
        let cs = source
            .cohorts
            .iter()
            .filter(|c| !c.intrazonal && c.origin == od.0 && c.destination == od.1)
            .collect::<Vec<_>>();
        if sum(cs.iter().map(|c| c.mass_q))? != int(&a["demand_q"])?
            || cs.len() != int(&a["cohort_count"])? as usize
        {
            return Err("source cohort group mismatch".into());
        }
        for c in cs {
            if !selected.insert(c.id) {
                return Err("duplicate selected source cohort".into());
            }
            input.people.push(Person {
                id: format!("c{}", c.id),
                class: Class::Bus,
                q: c.mass_q,
                legs: vec![
                    Leg {
                        rides: rides[..2].to_vec(),
                        release: c.outward[1] * HZ,
                        access_in: c.origin_access_s * HZ,
                        access_out: c.destination_access_s * HZ,
                        dwell_before: 0,
                    },
                    Leg {
                        rides: rides[2..].to_vec(),
                        release: c.home[1] * HZ,
                        access_in: c.destination_access_s * HZ,
                        access_out: c.origin_access_s * HZ,
                        dwell_before: source.dwell_s * HZ,
                    },
                ],
            });
        }
    }
    if input.people.len() != 6 {
        return Err("unexpected selected source cohorts".into());
    }
    // Keep all four K06 freight connections for the first two actual requests.
    for x in array(&registry["freight_connections"])?.iter().take(4) {
        add_valley_trip(&mut input, &source, x, &arcs, Class::Truck)?;
    }
    if input.trips.len() != 12 {
        return Err("subset run count".into());
    }
    for row in array(&r["freight"]["rows"])? {
        if let Some(id) = row["loaded_run"].as_str() {
            if let Some(run) = input.trips.iter().position(|x| x.id == id) {
                let req = &row["request"];
                let grams = int(&req["grams"])?;
                if grams != int(&row["assigned_g"])? {
                    return Err("source cargo allocation mismatch".into());
                }
                input.cargo.push(Cargo {
                    id: string(&req["id"])?.into(),
                    grams,
                    run,
                    ready: 57600 * HZ,
                });
            }
        }
    }
    if input.cargo.len() != 2 || sum(input.cargo.iter().map(|x| x.grams))? != 70400 {
        return Err("subset cargo mass".into());
    }
    // Additional explicitly authored empty car shares the first source path; not counted in original demand.
    let mut bg = input.trips[0].clone();
    bg.id = "authored-empty-background-car".into();
    bg.vehicle = input.vehicle_ids.len();
    bg.class = Class::Car;
    bg.seats_q = 0;
    input.vehicle_ids.push(bg.id.clone());
    input.trips.push(bg);
    let selected_trip = sum(input.people.iter().map(|p| 2 * p.q))?;
    input.original_bus_unassessed_trip_q = (30000 * Q)
        .checked_sub(selected_trip)
        .ok_or("source bus mass")?;
    input.original_cargo_unassessed_g = source
        .cargo_millikg
        .checked_sub(sum(input.cargo.iter().map(|c| c.grams))?)
        .ok_or("source cargo mass")?;
    input.check()?;
    Ok(input)
}
fn stable_run(run: Run) -> Value {
    json!({"input":run.input,"physical":run.physical,"work":run.work,"checkpoint":run.checkpoint})
}
pub fn matrix(manifest: &[u8], k06: &[u8], cpdir: &Path) -> Result<Value> {
    fs::create_dir_all(cpdir).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut configs = vec![
        ("robust_clear", 4),
        ("robust_red", 4),
        ("tight_clear", 4),
        ("tight_red", 4),
        ("scarce_red", 4),
        ("outonly_red", 4),
        ("robust_red", 1),
        ("robust_red", 2),
    ];
    for (name, step) in configs.drain(..) {
        let x = small(name, step)?;
        let checkpoint = if name == "robust_red" && step == 4 {
            Some((cpdir.join("small_inflight.json"), 12 * HZ))
        } else {
            None
        };
        let run = execute(
            &x,
            CalendarMode::Indexed,
            checkpoint.as_ref().map(|(p, t)| (p.as_path(), *t)),
            None,
        )?;
        if let Some((p, _)) = &checkpoint {
            let st = load(&x, p)?;
            if !st.vehicles.iter().any(|x| x.active.is_some())
                || !st
                    .people
                    .iter()
                    .any(|x| matches!(x.phase, Phase::On { .. }))
                || !st.cargo.iter().any(|x| matches!(x, CargoState::On { .. }))
            {
                return Err("checkpoint lacks active manifests".into());
            }
            let other = execute(&x, CalendarMode::Indexed, None, Some(p))?;
            if other.physical != run.physical {
                return Err("small restart mismatch".into());
            }
            fs::write(
                cpdir.join("small_input.json"),
                serde_json::to_vec(&x).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        }
        rows.push(stable_run(run));
    }
    let x = valley(manifest, k06)?;
    let p = cpdir.join("valley_inflight.json");
    let run = execute(&x, CalendarMode::Indexed, Some((&p, HZ)), None)?;
    let st = load(&x, &p)?;
    if !st.vehicles.iter().any(|x| x.active.is_some())
        || !st
            .people
            .iter()
            .any(|x| matches!(x.phase, Phase::On { .. }))
    {
        return Err("Valley checkpoint lacks live riders".into());
    }
    let other = execute(&x, CalendarMode::Indexed, None, Some(&p))?;
    if other.physical != run.physical {
        return Err("Valley restart mismatch".into());
    }
    fs::write(
        cpdir.join("valley_input.json"),
        serde_json::to_vec(&x).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    rows.push(stable_run(run));
    let v = |i: usize, field: &str| rows[i]["physical"]["bus"][field].as_u64().unwrap();
    if !(v(0, "completed_chain_q") > 0
        && v(1, "completed_chain_q") > 0
        && v(2, "completed_chain_q") > 0
        && v(3, "completed_chain_q") == 0
        && v(4, "completed_chain_q") > 0
        && v(4, "completed_chain_q") < v(1, "completed_chain_q")
        && v(5, "completed_chain_q") == 0)
    {
        return Err(format!(
            "registered discrimination failed {:?}",
            (0..6)
                .map(|i| v(i, "completed_chain_q"))
                .collect::<Vec<_>>()
        ));
    }
    if rows
        .iter()
        .any(|r| r["physical"]["delivered_cargo_g"].as_u64().unwrap() == 0)
        || rows[1]["work"]["mixed_class_steps"].as_u64().unwrap() == 0
        || v(8, "completed_chain_q") == 0
    {
        return Err("missing actual shared/bus/cargo witness".into());
    }
    Ok(
        json!({"schema":"metroflow_akm3_k07_matrix_v0","model_identity":ID,"status":"DYNAMIC_CARRIER_MANIFEST_SCOPED","scope":"aligned rank footprint network, authored synthetic lab and original-derived two OD/two cargo subset; actual tail arrivals, no original city run",
 "original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,"quanta_per_person":Q,"base_ticks_per_second":HZ,
 "original_all_mode_scope":{"bus_person_trips":30000,"car_person_trips_unassessed":72000,"noncar_person_trips_unassessed":18000,"cargo_requested_g":1000000},
 "carrier_gate":true,"owner_gate":true,"checkpoint_gate":true,"network_runs":rows.len(),"network_rows":rows}),
    )
}
pub fn summary(raw: &[u8]) -> Result<Value> {
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if m["schema"] != "metroflow_akm3_k07_matrix_v0"
        || m["model_identity"] != ID
        || m["release_accepted"] != false
    {
        return Err("matrix identity".into());
    }
    let mut rows = Vec::new();
    for r in array(&m["network_rows"])? {
        let x = &r["input"];
        let p = &r["physical"];
        rows.push(json!({"name":x["name"],"step":x["step"],"horizon":x["horizon"],"absolute_start":x["absolute_start"],"input_sha":p["input_sha"],"state_sha":p["state_sha"],
  "edges":array(&x["edges"])?.len(),"physical_vehicles":array(&x["vehicle_ids"])?.len(),"run_count":array(&x["trips"])?.len(),"bus":p["bus"],"car":p["car"],"requested_cargo_g":p["requested_cargo_g"],"delivered_cargo_g":p["delivered_cargo_g"],"waiting_cargo_g":p["waiting_cargo_g"],"loaded_cargo_g":p["loaded_cargo_g"],
  "completed_runs":p["completed_runs"],"active_runs":p["active_runs"],"cancelled_runs":p["cancelled_runs"],"disabled_runs":p["disabled_runs"],"mixed_class_steps":r["work"]["mixed_class_steps"],"checkpoint":r["checkpoint"],
  "original_bus_unassessed_trip_q":x["original_bus_unassessed_trip_q"],"original_cargo_unassessed_g":x["original_cargo_unassessed_g"]}));
    }
    Ok(
        json!({"schema":"metroflow_akm3_k07_summary_v0","model_identity":ID,"status":m["status"],"scope":m["scope"],"original_v03":m["original_v03"],"release_accepted":false,"original_transport_ticks":0,
 "owner_gate":m["owner_gate"],"carrier_gate":m["carrier_gate"],"checkpoint_gate":m["checkpoint_gate"],"network_runs":m["network_runs"],"quanta_per_person":Q,"base_ticks_per_second":HZ,"network_rows":rows}),
    )
}
pub fn bench(manifest: &[u8], k06: &[u8]) -> Result<Value> {
    let x = valley(manifest, k06)?;
    let mut trials = Vec::new();
    let mut reference = None;
    for pair in 0..3 {
        for mode in if pair % 2 == 0 {
            [CalendarMode::Scan, CalendarMode::Indexed]
        } else {
            [CalendarMode::Indexed, CalendarMode::Scan]
        } {
            let r = execute(&x, mode, None, None)?;
            let hash = sha(&r.physical)?;
            if let Some(p) = &reference {
                if p != &hash {
                    return Err("same-model calendar mismatch".into());
                }
            } else {
                reference = Some(hash.clone());
            }
            trials.push(json!({"pair":pair,"mode":mode,"wall_s":r.wall_s,"work":r.work,"physical_sha256":hash}));
        }
    }
    Ok(
        json!({"schema":"metroflow_akm3_k07_bench_v0","status":"EXACT_SAME_PHYSICS","same_physics":true,"scope":"actual original-derived two OD and two cargo subset, full model window incl init and final state, excludes source construction and output JSON","trials":trials}),
    )
}

#[cfg(test)]
mod checkpoint_adversarial_tests {
    use super::*;
    fn state_at(input: &Input, end: u64) -> State {
        let mut s = State::new(input).unwrap();
        let mut scratch = Scratch::new(input.edges.len());
        let mut w = Work::default();
        let calendar = order(input);
        while s.tick < end {
            s.step(
                input,
                &calendar,
                CalendarMode::Indexed,
                &mut scratch,
                &mut w,
            )
            .unwrap();
        }
        s
    }
    #[test]
    fn malformed_interval_is_typed_error() {
        let x = small("robust_red", 4).unwrap();
        let mut s = state_at(&x, 12 * HZ);
        let span = s.queues.iter_mut().find_map(|q| q.front_mut()).unwrap();
        span.lo = span.hi + 1;
        assert!(matches!(
            std::panic::catch_unwind(|| s.validate(&x)),
            Ok(Err(_))
        ));
    }
    #[test]
    fn completed_leg_requires_all_ride_manifests() {
        let x = small("robust_red", 4).unwrap();
        let mut s = state_at(&x, x.horizon);
        s.settle(&x).unwrap();
        assert!(!s.people[0].completed.is_empty());
        s.runs[x.people[0].legs[0].rides[0]]
            .boarded
            .retain(|&i| i != 0);
        assert!(s.validate(&x).is_err());
    }
    #[test]
    fn unaligned_egress_rejected_at_input() {
        let mut x = small("robust_red", 4).unwrap();
        x.people[0].legs[0].access_out = 1;
        assert!(x.check().is_err());
    }
}

mod routed;
pub use routed::{execute_routed, execute_routed_indexed, LinkPassage, PassagePolicy, RouteChange, RoutedRun, RoutedAudit};

mod manifest_index;

pub mod connected_scale;

mod budget_simd;

#[cfg(test)]
mod weighted_integration {
    use super::*;
    #[test]
    fn weighted_carriers_preserve_owner_and_old_state_flux() {
        let mut x = small("robust_red", 4).unwrap();
        let a = execute(&x, CalendarMode::Indexed, None, None).unwrap();
        let factor = 17;
        let link_laws = x
            .edges
            .iter()
            .map(|e| {
                let d = Delay::new(
                    e.length_m,
                    1,
                    x.step,
                    (x.horizon / x.step) as usize,
                    HistoryMode::Ring,
                )
                .unwrap();
                RankLaw {
                    f: d.f,
                    b: d.b,
                    c: d.c * factor,
                    k: d.k * factor,
                }
            })
            .collect();
        let run_ranks = x.trips.iter().map(|r| r.class.rank() * factor).collect();
        x.weighted = Some(WeightedLaw {
            rank_per_m: Q,
            link_laws,
            run_ranks,
        });
        let b = execute(&x, CalendarMode::Indexed, None, None).unwrap();
        assert_eq!(a.physical.events, b.physical.events);
        assert_eq!(a.physical.people, b.physical.people);
        assert_eq!(a.physical.cargo, b.physical.cargo);
        for (a, b) in a.physical.road_totals.iter().zip(&b.physical.road_totals) {
            assert_eq!([a[0] * factor, a[1] * factor], *b);
        }
    }
}

pub mod original_preflight;

pub mod akm4_service;
