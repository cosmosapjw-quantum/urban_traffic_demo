//! QIM engine, research identity `qim-engine-v0` (child module of `v1_engine`).
//!
//! Builds the ORIGINAL native V03 engine from an unchanged manifest (same calendar
//! compilation, router, route registry, access/egress laws, profiles, service runs and
//! freight sources), then replaces the two representation choices identified by the
//! QIM audit as the structural cause of unbounded state growth:
//!   1. fractional cohort legs released as continuous mass  ->  integer persons and
//!      vehicles obtained by deterministic hierarchical systematic sampling;
//!   2. infinitely divisible FIFO packets with inherited event intervals  ->
//!      indivisible road atoms (`v1_road::v1_qim_road`).
//! The original engine object is used only as an immutable registry; its dynamic state
//! is never advanced, so the original acceptance lane is untouched.
use super::*;
use crate::v1_road::v1_qim_road::{QimAtom, QimEvent, QimLaw, QimRoadState, QimTickStats, QIM_ROAD_ID};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const QIM_ENGINE_ID: &str = "qim-engine-v0";
const GOLD: f64 = 0.618_033_988_749_894_9;
const PLASTIC: f64 = 0.754_877_666_246_692_7;
const SILVER: f64 = 0.414_213_562_373_095_1;
const NAN: f64 = f64::NAN;

fn frac(x: f64) -> f64 {
    x - x.floor()
}
/// Deterministic systematic integerization: item i receives
/// floor(C_i + 1/2) - floor(C_{i-1} + 1/2) where C is the running sum of masses.
/// Every contiguous block keeps its total within +-1 and the grand total within 1/2.
pub(crate) fn systematic(masses: &[f64]) -> Vec<u32> {
    let mut out = Vec::with_capacity(masses.len());
    let mut acc = 0.0f64;
    let mut comp = 0.0f64;
    let mut prev = 0.5f64.floor();
    for &m in masses {
        let m = if m.is_finite() && m > 0. { m } else { 0. };
        // Kahan-compensated running sum keeps the 1/2 offset rounding stable.
        let y = m - comp;
        let t = acc + y;
        comp = (t - acc) - y;
        acc = t;
        let now = (acc + 0.5).floor();
        out.push((now - prev).max(0.) as u32);
        prev = now;
    }
    out
}
/// Inverse of the original release fraction (windows sorted by start, cumulative
/// weights, the same ordering as the original `birth_between`).
pub(crate) fn inv_profile(profile: &[(f64, f64, f64)], u: f64) -> f64 {
    let mut w: Vec<(f64, f64, f64)> = profile.to_vec();
    w.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = w.iter().map(|x| x.2).sum();
    let u = u.clamp(0., 1.) * total;
    let mut acc = 0.;
    for (a, b, p) in &w {
        if *p <= 0. {
            continue;
        }
        if u <= acc + p {
            return a + (u - acc) / p * (b - a);
        }
        acc += p;
    }
    w.last().map(|x| x.1).unwrap_or(0.)
}
fn law_pick(law: &[(f64, f64)], u: f64) -> f64 {
    if law.is_empty() {
        return 0.;
    }
    let mut acc = 0.;
    for (d, w) in law {
        acc += w;
        if u < acc {
            return *d;
        }
    }
    law.last().unwrap().0
}
fn time_key(t: f64) -> u64 {
    // Non-negative finite times only; bit order equals numeric order.
    t.max(0.).to_bits()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum Ev {
    Offer = 0,
    Arrive = 1,
    Internal = 2,
    BusDepart = 3,
    FreightRelease = 4,
    BusGroupArrive = 5,
}
impl Ev {
    fn from(x: u8) -> Self {
        match x {
            0 => Ev::Offer,
            1 => Ev::Arrive,
            2 => Ev::Internal,
            3 => Ev::BusDepart,
            4 => Ev::FreightRelease,
            _ => Ev::BusGroupArrive,
        }
    }
}

/// One road vehicle trip (one road atom lifetime).
#[derive(Clone, Copy, Debug)]
struct VTrip {
    tag: u32,
    leg: u32,
    /// 0 car, 1 freight, 2 bus
    mode: u8,
    vehicle: u32,
    occupants: u16,
    release: f64,
    offered: f64,
    exit: f64,
    complete: f64,
    egress: f64,
    cargo: f64,
    run: u32,
}
/// Internal (no road) person trip.
#[derive(Clone, Copy, Debug)]
struct ITrip {
    leg: u32,
    persons: u16,
    release: f64,
    complete: f64,
}
#[derive(Clone, Copy, Debug)]
struct BusGroup {
    run: u32,
    leg: u32,
    persons: u32,
    boarded: u32,
    ready: f64,
    completed: u32,
}

pub(crate) struct QimEngine<'a> {
    road: &'a V1Road,
    dt: f64,
    // immutable registries
    legs: Vec<SharedJourneyLeg>,
    amounts: Vec<[f64; 3]>,
    children: Vec<Vec<u32>>,
    leg_tag: Vec<Option<u32>>,
    bus_runs: Vec<(u32, f64, f64)>, // tag, departure, capacity
    groups_by_run: Vec<Vec<u32>>,
    group_egress: Vec<SharedLaw>,
    freight_src: Vec<(u32, f64, u32, f64, SharedLaw)>, // tag, release, trucks, cargo kg, egress law
    // dynamic state
    road_state: QimRoadState,
    vtrips: Vec<VTrip>,
    itrips: Vec<ITrip>,
    bus_groups: Vec<BusGroup>,
    leg_completed: Vec<u32>,
    leg_completion_times: Vec<Vec<f64>>,
    leg_vehicles: Vec<u32>,
    heap: BinaryHeap<Reverse<(u64, u64, u8, u32)>>,
    seq: u64,
    // ledgers (integers)
    persons_requested: [u64; 4],
    persons_released: [u64; 4],
    persons_completed: [u64; 4],
    persons_unsupported: [u64; 4],
    vehicles_offered: [u64; 3],
    vehicles_completed: [u64; 3],
    cargo_requested: f64,
    cargo_delivered: f64,
    pub(crate) series: Vec<[f64; 9]>,
    integerization: serde_json::Value,
}

impl<'a> QimEngine<'a> {
    fn schedule(&mut self, t: f64, ev: Ev, id: u32) {
        self.seq += 1;
        self.heap.push(Reverse((time_key(t), self.seq, ev as u8, id)));
    }

    pub(crate) fn new(engine: &'a NativeWholeEngine, law: QimLaw) -> CoreResult<Self> {
        let road = &engine.road;
        let dt = engine.step;
        let legs: Vec<SharedJourneyLeg> = engine.journey.legs().to_vec();
        let amounts = engine.amounts.clone();
        let n = legs.len();
        let tag_index: HashMap<&str, u32> = engine.tags.iter().enumerate().map(|(i, t)| (t.as_str(), i as u32)).collect();
        let mut children: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (i, l) in legs.iter().enumerate() {
            if let Some(p) = l.2 {
                if p < n {
                    children[p].push(i as u32);
                }
            }
        }
        let leg_tag: Vec<Option<u32>> = legs
            .iter()
            .map(|l| if l.5 == 1 { tag_index.get(l.0.as_str()).copied() } else { None })
            .collect();
        let (buses, people, freight, _cars) = engine.service.qim_export();
        let (bus_meta, freight_meta) = engine.journey.qim_service_meta();
        let mut bus_runs = Vec::new();
        for b in &buses {
            let tag = *tag_index
                .get(format!("bus:{}:0", b.0).as_str())
                .ok_or_else(|| bad("QIM bus route tag missing"))?;
            bus_runs.push((tag, b.1[0], b.2));
        }
        let mut groups_by_run = vec![Vec::new(); buses.len()];
        let group_mass: Vec<f64> = people.iter().map(|p| p.4).collect();
        let group_persons = systematic(&group_mass);
        let mut bus_groups = Vec::new();
        let mut group_egress = Vec::new();
        for (k, p) in people.iter().enumerate() {
            let leg = bus_meta.get(k).map(|m| m.0 as u32).unwrap_or(u32::MAX);
            groups_by_run[p.0].push(k as u32);
            bus_groups.push(BusGroup { run: p.0 as u32, leg, persons: group_persons[k], boarded: 0, ready: p.3, completed: 0 });
            group_egress.push(bus_meta.get(k).map(|m| m.5.clone()).unwrap_or_else(|| Arc::new(vec![(0., 1.)])));
        }
        let truck_mass: Vec<f64> = freight.iter().map(|f| f.2).collect();
        let mut trucks = systematic(&truck_mass);
        let mut freight_src = Vec::new();
        let mut cargo_requested = 0.;
        for (f, src) in freight.iter().enumerate() {
            let tag = *tag_index
                .get(format!("freight:{}", src.0).as_str())
                .ok_or_else(|| bad("QIM freight route tag missing"))?;
            let cargo = engine.freight_cargo.get(f).copied().unwrap_or(0.);
            let need = (cargo / 2000.).ceil() as u32;
            if trucks[f] < need {
                trucks[f] = need;
            }
            cargo_requested += cargo;
            let law = freight_meta.get(f).map(|m| m.3.clone()).unwrap_or_else(|| Arc::new(vec![(0., 1.)]));
            freight_src.push((tag, src.1, trucks[f], cargo, law));
        }
        let mut s = Self {
            road,
            dt,
            legs,
            amounts,
            children,
            leg_tag,
            bus_runs,
            groups_by_run,
            group_egress,
            freight_src,
            road_state: road.qim_blank_law(0., law),
            vtrips: Vec::new(),
            itrips: Vec::new(),
            bus_groups,
            leg_completed: vec![0; n],
            leg_completion_times: vec![Vec::new(); n],
            leg_vehicles: vec![0; n],
            heap: BinaryHeap::new(),
            seq: 0,
            persons_requested: [0; 4],
            persons_released: [0; 4],
            persons_completed: [0; 4],
            persons_unsupported: [0; 4],
            vehicles_offered: [0; 3],
            vehicles_completed: [0; 3],
            cargo_requested,
            cargo_delivered: 0.,
            series: Vec::new(),
            integerization: serde_json::Value::Null,
        };
        s.integerize(&freight)?;
        Ok(s)
    }

    /// Hierarchical systematic sampling of outward legs, in calendar order
    /// (home -> purpose -> destination -> mode). Return trips are created causally.
    fn integerize(&mut self, freight: &[crate::v1_journey::Source]) -> CoreResult<()> {
        let n = self.legs.len();
        // Car outward legs with a physical route: integer vehicles.
        let car_out: Vec<usize> = (0..n)
            .filter(|&l| self.legs[l].2.is_none() && self.legs[l].5 == 1 && self.leg_tag[l].is_some())
            .collect();
        let veh = systematic(&car_out.iter().map(|&l| self.amounts[l][1]).collect::<Vec<_>>());
        let mut occ_extra_mass = Vec::new();
        let mut fluid_car_persons = 0.;
        let mut fluid_car_vehicles = 0.;
        for (idx, &l) in car_out.iter().enumerate() {
            fluid_car_persons += self.amounts[l][0];
            fluid_car_vehicles += self.amounts[l][1];
            let occupancy = if self.amounts[l][1] > 0. { self.amounts[l][0] / self.amounts[l][1] } else { 1. };
            for _ in 0..veh[idx] {
                occ_extra_mass.push((occupancy - 1.).max(0.));
            }
        }
        let extra = systematic(&occ_extra_mass);
        let mut vehicle_counter = 0u32;
        let mut extra_iter = extra.into_iter();
        let mut car_persons_int = 0u64;
        let mut car_return_persons = 0u64;
        for (idx, &l) in car_out.iter().enumerate() {
            let v = veh[idx];
            self.leg_vehicles[l] = v;
            let phi = frac((l as f64 + 1.) * GOLD);
            let psi = frac((l as f64 + 1.) * PLASTIC);
            let chi = frac((l as f64 + 1.) * SILVER);
            let profile = self.legs[l].4.clone();
            let access = self.legs[l].6.clone();
            let egress = self.legs[l].7.clone();
            for k in 0..v {
                let occupants = 1 + extra_iter.next().unwrap_or(0) as u16;
                car_persons_int += occupants as u64;
                car_return_persons += occupants as u64 * self.children[l].len() as u64;
                let u = (k as f64 + phi) / v as f64;
                let release = inv_profile(&profile, u);
                let a = law_pick(&access, frac((k as f64 + psi) / v as f64));
                let e = law_pick(&egress, frac((k as f64 + chi) / v as f64));
                let id = self.vtrips.len() as u32;
                self.vtrips.push(VTrip {
                    tag: self.leg_tag[l].unwrap(),
                    leg: l as u32,
                    mode: 0,
                    vehicle: vehicle_counter,
                    occupants,
                    release,
                    offered: NAN,
                    exit: NAN,
                    complete: NAN,
                    egress: e,
                    cargo: 0.,
                    run: u32::MAX,
                });
                vehicle_counter += 1;
                self.schedule(release + a, Ev::Offer, id);
            }
        }
        // Internal outward legs: integer persons.
        let int_out: Vec<usize> = (0..n).filter(|&l| self.legs[l].2.is_none() && self.legs[l].5 == 2).collect();
        let per = systematic(&int_out.iter().map(|&l| self.amounts[l][0]).collect::<Vec<_>>());
        let mut internal_persons = 0u64;
        let mut internal_return = 0u64;
        for (idx, &l) in int_out.iter().enumerate() {
            let c = per[idx];
            let phi = frac((l as f64 + 1.) * GOLD);
            let psi = frac((l as f64 + 1.) * PLASTIC);
            let profile = self.legs[l].4.clone();
            let law = self.legs[l].6.clone();
            for k in 0..c {
                let u = (k as f64 + phi) / c as f64;
                let release = inv_profile(&profile, u);
                let d = law_pick(&law, frac((k as f64 + psi) / c as f64));
                let id = self.itrips.len() as u32;
                self.itrips.push(ITrip { leg: l as u32, persons: 1, release, complete: NAN });
                internal_persons += 1;
                self.persons_released[1] += 1;
                self.schedule(release + d, Ev::Internal, id);
            }
            internal_return += c as u64 * self.children[l].len() as u64;
            self.leg_vehicles[l] = c;
        }
        // Unsupported outward legs (kind 0 or unrouted, not assigned to a service).
        let bus_legs: std::collections::HashSet<u32> = self.bus_groups.iter().map(|g| g.leg).collect();
        let uns_out: Vec<usize> = (0..n)
            .filter(|&l| {
                self.legs[l].2.is_none()
                    && (self.legs[l].5 == 0 || (self.legs[l].5 == 1 && self.leg_tag[l].is_none()))
                    && !bus_legs.contains(&(l as u32))
                    && self.amounts[l][2] == 0.
            })
            .collect();
        let uns = systematic(&uns_out.iter().map(|&l| self.amounts[l][0]).collect::<Vec<_>>());
        let unsupported_persons: u64 = uns.iter().map(|&x| x as u64).sum();
        let unsupported_return: u64 = uns_out.iter().zip(&uns).map(|(&l, &c)| c as u64 * self.children[l].len() as u64).sum();
        let bus_persons: u64 = self.bus_groups.iter().map(|g| g.persons as u64).sum();
        self.persons_requested[0] = car_persons_int + car_return_persons;
        self.persons_requested[1] = internal_persons + internal_return;
        self.persons_requested[2] = bus_persons;
        self.persons_requested[3] = unsupported_persons + unsupported_return;
        self.persons_unsupported[3] = self.persons_requested[3];
        for f in 0..self.freight_src.len() {
            let rel = self.freight_src[f].1;
            self.schedule(rel, Ev::FreightRelease, f as u32);
        }
        for b in 0..self.bus_runs.len() {
            let dep = self.bus_runs[b].1;
            self.schedule(dep, Ev::BusDepart, b as u32);
        }
        let int_fluid: f64 = int_out.iter().map(|&l| self.amounts[l][0]).sum();
        let uns_fluid: f64 = uns_out.iter().map(|&l| self.amounts[l][0]).sum();
        let freight_fluid: f64 = freight.iter().map(|f| f.2).sum();
        self.integerization = serde_json::json!({
            "method": "hierarchical systematic sampling, offset 1/2, calendar leg order; golden/plastic/silver per-leg phases",
            "car_outward_legs": car_out.len(),
            "car_vehicle_mass_fluid": fluid_car_vehicles,
            "car_vehicles_integer": vehicle_counter,
            "car_person_mass_fluid": fluid_car_persons,
            "car_persons_integer": car_persons_int,
            "internal_outward_legs": int_out.len(),
            "internal_person_mass_fluid": int_fluid,
            "internal_persons_integer": internal_persons,
            "bus_groups": self.bus_groups.len(),
            "bus_persons_integer": bus_persons,
            "freight_sources": self.freight_src.len(),
            "freight_vehicle_mass_fluid": freight_fluid,
            "freight_trucks_integer": self.freight_src.iter().map(|f| f.2 as u64).sum::<u64>(),
            "cargo_requested_kg": self.cargo_requested,
            "unsupported_outward_legs": uns_out.len(),
            "unsupported_person_mass_fluid": uns_fluid,
            "unsupported_persons_integer": unsupported_persons,
        });
        Ok(())
    }

    fn spawn_returns(&mut self, leg: usize, completion: f64, occupants: u16, vehicle: u32) {
        let slot = self.leg_completed[leg];
        self.leg_completed[leg] += 1;
        self.leg_completion_times[leg].push(completion);
        let total = self.leg_vehicles[leg].max(1);
        for ci in 0..self.children[leg].len() {
            let r = self.children[leg][ci] as usize;
            let (dwell, kind, profile, origin_law, destination_law) = {
                let c = &self.legs[r];
                (c.3, c.5, c.4.clone(), c.6.clone(), c.7.clone())
            };
            let phi = frac((r as f64 + 1.) * GOLD);
            let psi = frac((r as f64 + 1.) * PLASTIC);
            let chi = frac((r as f64 + 1.) * SILVER);
            let u = ((slot as f64 + phi) / total as f64).min(1.);
            let release = inv_profile(&profile, u).max(completion + dwell);
            match (kind, self.leg_tag[r]) {
                (1, Some(tag)) => {
                    let a = law_pick(&origin_law, frac((slot as f64 + psi) / total as f64));
                    let e = law_pick(&destination_law, frac((slot as f64 + chi) / total as f64));
                    let id = self.vtrips.len() as u32;
                    self.vtrips.push(VTrip {
                        tag,
                        leg: r as u32,
                        mode: 0,
                        vehicle,
                        occupants,
                        release,
                        offered: NAN,
                        exit: NAN,
                        complete: NAN,
                        egress: e,
                        cargo: 0.,
                        run: u32::MAX,
                    });
                    self.schedule(release + a, Ev::Offer, id);
                }
                (2, _) => {
                    let d = law_pick(&origin_law, frac((slot as f64 + psi) / total as f64));
                    let id = self.itrips.len() as u32;
                    self.itrips.push(ITrip { leg: r as u32, persons: occupants, release, complete: NAN });
                    self.persons_released[1] += occupants as u64;
                    self.schedule(release + d, Ev::Internal, id);
                }
                _ => {
                    self.persons_unsupported[0] += occupants as u64;
                }
            }
        }
    }

    fn bus_eligible(&self, g: &BusGroup, t: f64) -> u32 {
        if g.ready > t + 1e-10 {
            return 0;
        }
        let leg = g.leg as usize;
        let avail = match self.legs.get(leg).and_then(|l| l.2) {
            None => g.persons,
            Some(p) => {
                let dwell = self.legs[leg].3;
                let done = self
                    .leg_completion_times
                    .get(p)
                    .map(|v| v.iter().filter(|&&c| c + dwell <= t + 1e-10).count())
                    .unwrap_or(0) as u32;
                done.min(g.persons)
            }
        };
        avail.saturating_sub(g.boarded)
    }

    /// Advance to `end_s` (aligned with the step).
    pub(crate) fn advance(&mut self, end_s: f64, wall: &mut f64) -> CoreResult<()> {
        while self.road_state.t < end_s - 1e-9 {
            let t = self.road_state.t;
            let started = Instant::now();
            let mut offers: Vec<QimAtom> = Vec::new();
            let mut due: Vec<(u8, u32)> = Vec::new();
            while let Some(&Reverse((k, _, ev, id))) = self.heap.peek() {
                if f64::from_bits(k) > t + 1e-10 {
                    break;
                }
                self.heap.pop();
                due.push((ev, id));
            }
            for (ev, id) in due {
                match Ev::from(ev) {
                    Ev::Offer => {
                        let v = &mut self.vtrips[id as usize];
                        v.offered = t;
                        offers.push(QimAtom { id, tag: v.tag, offset: 0, mass: 1.0, birth: v.release.min(t), target: t, enter: t });
                        self.vehicles_offered[v.mode as usize] += 1;
                        if v.mode == 0 {
                            self.persons_released[0] += v.occupants as u64;
                        }
                    }
                    Ev::Arrive => {
                        let v = self.vtrips[id as usize];
                        self.vehicles_completed[v.mode as usize] += 1;
                        match v.mode {
                            0 => {
                                self.persons_completed[0] += v.occupants as u64;
                                self.spawn_returns(v.leg as usize, v.complete, v.occupants, v.vehicle);
                            }
                            1 => {
                                self.cargo_delivered += v.cargo;
                            }
                            _ => {}
                        }
                    }
                    Ev::Internal => {
                        let it = &mut self.itrips[id as usize];
                        it.complete = t;
                        let (leg, persons) = (it.leg as usize, it.persons);
                        self.persons_completed[1] += persons as u64;
                        if self.legs[leg].2.is_none() {
                            self.spawn_returns(leg, t, persons, u32::MAX);
                        }
                    }
                    Ev::FreightRelease => {
                        let (tag, _, trucks, cargo, law) = self.freight_src[id as usize].clone();
                        let phase = frac((id as f64 + 1.) * SILVER);
                        for k in 0..trucks {
                            let e = law_pick(&law, frac((k as f64 + phase) / trucks.max(1) as f64));
                            let vid = self.vtrips.len() as u32;
                            self.vtrips.push(VTrip {
                                tag,
                                leg: id,
                                mode: 1,
                                vehicle: u32::MAX,
                                occupants: 0,
                                release: t,
                                offered: t,
                                exit: NAN,
                                complete: NAN,
                                egress: e,
                                cargo: cargo / trucks.max(1) as f64,
                                run: u32::MAX,
                            });
                            offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: t, target: t, enter: t });
                            self.vehicles_offered[1] += 1;
                        }
                    }
                    Ev::BusDepart => {
                        let (tag, _, capacity) = self.bus_runs[id as usize];
                        let mut load = 0u32;
                        let groups = self.groups_by_run[id as usize].clone();
                        for gk in groups {
                            let g = self.bus_groups[gk as usize];
                            let room = (capacity.floor().max(0.) as u32).saturating_sub(load);
                            let take = self.bus_eligible(&g, t).min(room);
                            if take > 0 {
                                self.bus_groups[gk as usize].boarded += take;
                                load += take;
                            }
                        }
                        self.persons_released[2] += load as u64;
                        let vid = self.vtrips.len() as u32;
                        self.vtrips.push(VTrip {
                            tag,
                            leg: u32::MAX,
                            mode: 2,
                            vehicle: id,
                            occupants: load.min(u16::MAX as u32) as u16,
                            release: t,
                            offered: t,
                            exit: NAN,
                            complete: NAN,
                            egress: 0.,
                            cargo: 0.,
                            run: id,
                        });
                        offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: t, target: t, enter: t });
                        self.vehicles_offered[2] += 1;
                    }
                    Ev::BusGroupArrive => {
                        let g = self.bus_groups[id as usize];
                        let done = g.boarded - g.completed;
                        self.bus_groups[id as usize].completed = g.boarded;
                        self.persons_completed[2] += done as u64;
                        if (g.leg as usize) < self.legs.len() && self.legs[g.leg as usize].2.is_none() {
                            for _ in 0..done {
                                self.leg_completion_times[g.leg as usize].push(t);
                            }
                        }
                    }
                }
            }
            let mut sinks: Vec<QimEvent> = Vec::new();
            let stats: QimTickStats = self.road.qim_step(&mut self.road_state, self.dt, offers, &mut |e| {
                if e.to.is_none() {
                    sinks.push(e)
                }
            })?;
            for e in sinks {
                let id = e.atom.id as usize;
                self.vtrips[id].exit = e.end;
                let v = self.vtrips[id];
                if v.mode == 2 {
                    for gk in self.groups_by_run[v.run as usize].clone() {
                        let g = self.bus_groups[gk as usize];
                        if g.boarded > g.completed {
                            let law = self.group_egress[gk as usize].clone();
                            let d = law_pick(&law, frac((gk as f64 + 1.) * SILVER));
                            self.schedule(e.end + d, Ev::BusGroupArrive, gk);
                        }
                    }
                    self.vtrips[id].complete = e.end;
                    self.schedule(e.end, Ev::Arrive, id as u32);
                } else {
                    let c = e.end + v.egress;
                    self.vtrips[id].complete = c;
                    self.schedule(c, Ev::Arrive, id as u32);
                }
            }
            let secs = started.elapsed().as_secs_f64();
            *wall += secs;
            self.series.push([
                self.road_state.t,
                stats.atoms_on_road as f64,
                stats.atoms_pending as f64,
                stats.transfers as f64,
                stats.sinks as f64,
                stats.admissions as f64,
                stats.node_iteration_max as f64,
                stats.node_iterations as f64,
                secs,
            ]);
        }
        Ok(())
    }

    pub(crate) fn check(&self) -> CoreResult<()> {
        self.road.qim_check(&self.road_state)?;
        let on_road: usize = self.road_state.cells.iter().map(|c| c.queue.len() + c.pending.len()).sum();
        let offered: u64 = self.vehicles_offered.iter().sum();
        let exited = self.vtrips.iter().filter(|v| !v.exit.is_nan()).count() as u64;
        if offered != exited + on_road as u64 {
            return Err(bad("QIM vehicle ledger: offered != exited + on road"));
        }
        Ok(())
    }

    /// Canonical little-endian encoding of the complete dynamic state.
    pub(crate) fn encode(&self) -> Vec<u8> {
        fn f(b: &mut Vec<u8>, x: f64) {
            b.extend_from_slice(&x.to_bits().to_le_bytes())
        }
        fn u(b: &mut Vec<u8>, x: u64) {
            b.extend_from_slice(&x.to_le_bytes())
        }
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(b"QIMSTAT2");
        u(&mut b, if self.road_state.law == QimLaw::V03Bulk { 0 } else { 1 });
        f(&mut b, self.road_state.t);
        for x in self.road_state.totals {
            f(&mut b, x);
        }
        for l in &self.road_state.ledger {
            for x in l {
                f(&mut b, *x);
            }
        }
        u(&mut b, self.road_state.cells.len() as u64);
        for c in &self.road_state.cells {
            f(&mut b, c.x);
            f(&mut b, c.speed);
            for l in c.latent {
                f(&mut b, l.unwrap_or(-1.));
            }
            for x in c.counters {
                f(&mut b, x);
            }
            f(&mut b, c.credit);
            f(&mut b, c.head_start.unwrap_or(-1.));
            f(&mut b, c.pending_credit);
            for q in [&c.queue, &c.pending] {
                u(&mut b, q.len() as u64);
                for a in q {
                    u(&mut b, ((a.id as u64) << 32) | a.tag as u64);
                    u(&mut b, a.offset as u64);
                    f(&mut b, a.mass);
                    f(&mut b, a.birth);
                    f(&mut b, a.target);
                    f(&mut b, a.enter);
                }
            }
        }
        u(&mut b, self.vtrips.len() as u64);
        for v in &self.vtrips {
            u(&mut b, ((v.tag as u64) << 32) | v.leg as u64);
            u(&mut b, ((v.vehicle as u64) << 32) | ((v.occupants as u64) << 8) | v.mode as u64);
            for x in [v.release, v.offered, v.exit, v.complete, v.egress, v.cargo] {
                f(&mut b, x);
            }
            u(&mut b, v.run as u64);
        }
        u(&mut b, self.itrips.len() as u64);
        for it in &self.itrips {
            u(&mut b, ((it.leg as u64) << 16) | it.persons as u64);
            f(&mut b, it.release);
            f(&mut b, it.complete);
        }
        for g in &self.bus_groups {
            u(&mut b, ((g.boarded as u64) << 32) | g.completed as u64);
        }
        for x in &self.leg_completed {
            u(&mut b, *x as u64);
        }
        for times in &self.leg_completion_times {
            u(&mut b, times.len() as u64);
            for &x in times {
                f(&mut b, x);
            }
        }
        let mut heap: Vec<_> = self.heap.iter().map(|r| r.0).collect();
        heap.sort();
        u(&mut b, heap.len() as u64);
        for (k, s, e, id) in heap {
            u(&mut b, k);
            u(&mut b, s);
            u(&mut b, ((e as u64) << 32) | id as u64);
        }
        u(&mut b, self.seq);
        for arr in [
            &self.persons_requested[..],
            &self.persons_released[..],
            &self.persons_completed[..],
            &self.persons_unsupported[..],
            &self.vehicles_offered[..],
            &self.vehicles_completed[..],
        ] {
            for x in arr {
                u(&mut b, *x);
            }
        }
        f(&mut b, self.cargo_delivered);
        b
    }

    /// Inverse of `encode` on an engine built from the same manifest and law. Every
    /// dynamic field is replaced; immutable registries are rebuilt deterministically.
    pub(crate) fn decode(&mut self, bytes: &[u8]) -> CoreResult<()> {
        struct R<'b> { b: &'b [u8], i: usize }
        impl<'b> R<'b> {
            fn u(&mut self) -> CoreResult<u64> {
                let s = self.b.get(self.i..self.i + 8).ok_or_else(|| bad("QIM state truncated"))?;
                self.i += 8;
                Ok(u64::from_le_bytes(s.try_into().unwrap()))
            }
            fn f(&mut self) -> CoreResult<f64> { Ok(f64::from_bits(self.u()?)) }
            fn len(&mut self, max: usize) -> CoreResult<usize> {
                let n = self.u()? as usize;
                if n > max { return Err(bad("QIM state length bound")); }
                Ok(n)
            }
        }
        if bytes.get(..8) != Some(b"QIMSTAT2") { return Err(bad("QIM state magic")); }
        let mut r = R { b: bytes, i: 8 };
        let law = if r.u()? == 0 { QimLaw::V03Bulk } else { QimLaw::SpatialQueue };
        if law != self.road_state.law { return Err(bad("QIM state law differs from engine")); }
        let mut rs = self.road.qim_blank_law(0., law);
        rs.t = r.f()?;
        for x in rs.totals.iter_mut() { *x = r.f()?; }
        for l in rs.ledger.iter_mut() { for x in l.iter_mut() { *x = r.f()?; } }
        let ncell = r.len(1 << 24)?;
        if ncell != rs.cells.len() { return Err(bad("QIM state cell count")); }
        let lim = 1usize << 28;
        for c in rs.cells.iter_mut() {
            c.x = r.f()?;
            c.speed = r.f()?;
            for l in c.latent.iter_mut() { let v = r.f()?; *l = if v == -1. { None } else { Some(v) }; }
            for x in c.counters.iter_mut() { *x = r.f()?; }
            c.credit = r.f()?;
            let hs = r.f()?; c.head_start = if hs == -1. { None } else { Some(hs) };
            c.pending_credit = r.f()?;
            for which in 0..2 {
                let n = r.len(lim)?;
                let mut q = std::collections::VecDeque::with_capacity(n);
                for _ in 0..n {
                    let w = r.u()?;
                    let offset = r.u()? as u32;
                    let mass = r.f()?; let birth = r.f()?; let target = r.f()?; let enter = r.f()?;
                    q.push_back(QimAtom { id: (w >> 32) as u32, tag: w as u32, offset, mass, birth, target, enter });
                }
                if which == 0 { c.queue = q } else { c.pending = q }
            }
        }
        let nv = r.len(lim)?;
        let mut vtrips = Vec::with_capacity(nv);
        for _ in 0..nv {
            let w0 = r.u()?; let w1 = r.u()?;
            let (release, offered, exit, complete, egress, cargo) = (r.f()?, r.f()?, r.f()?, r.f()?, r.f()?, r.f()?);
            let run = r.u()? as u32;
            vtrips.push(VTrip { tag: (w0 >> 32) as u32, leg: w0 as u32, mode: (w1 & 0xff) as u8, vehicle: (w1 >> 32) as u32,
                occupants: ((w1 >> 8) & 0xffff) as u16, release, offered, exit, complete, egress, cargo, run });
        }
        let ni = r.len(lim)?;
        let mut itrips = Vec::with_capacity(ni);
        for _ in 0..ni {
            let w = r.u()?;
            let (release, complete) = (r.f()?, r.f()?);
            itrips.push(ITrip { leg: (w >> 16) as u32, persons: (w & 0xffff) as u16, release, complete });
        }
        for g in self.bus_groups.iter_mut() { let w = r.u()?; g.boarded = (w >> 32) as u32; g.completed = w as u32; }
        for x in self.leg_completed.iter_mut() { *x = r.u()? as u32; }
        for times in self.leg_completion_times.iter_mut() {
            let n = r.len(lim)?;
            times.clear();
            for _ in 0..n { times.push(r.f()?); }
        }
        let nh = r.len(lim)?;
        let mut heap = BinaryHeap::with_capacity(nh);
        for _ in 0..nh {
            let k = r.u()?; let sq = r.u()?; let w = r.u()?;
            heap.push(Reverse((k, sq, (w >> 32) as u8, w as u32)));
        }
        self.seq = r.u()?;
        for arr in [&mut self.persons_requested[..], &mut self.persons_released[..], &mut self.persons_completed[..], &mut self.persons_unsupported[..]] {
            for x in arr.iter_mut() { *x = r.u()?; }
        }
        for arr in [&mut self.vehicles_offered[..], &mut self.vehicles_completed[..]] {
            for x in arr.iter_mut() { *x = r.u()?; }
        }
        self.cargo_delivered = r.f()?;
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }
        self.road_state = rs;
        self.vtrips = vtrips;
        self.itrips = itrips;
        self.heap = heap;
        self.series.clear();
        self.check()?;
        Ok(())
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        let mut out_tt = Vec::new();
        let mut ret_tt = Vec::new();
        let mut road_tt = Vec::new();
        for v in &self.vtrips {
            if v.mode == 0 && !v.complete.is_nan() && v.complete <= self.road_state.t {
                let tt = v.complete - v.release;
                if self.legs[v.leg as usize].2.is_none() {
                    out_tt.push(tt)
                } else {
                    ret_tt.push(tt)
                }
                if !v.exit.is_nan() {
                    road_tt.push(v.exit - v.offered);
                }
            }
        }
        fn summary(mut x: Vec<f64>) -> serde_json::Value {
            if x.is_empty() {
                return serde_json::json!({"count":0});
            }
            x.sort_by(|a, b| a.total_cmp(b));
            let q = |p: f64| x[((p * (x.len() - 1) as f64).round() as usize).min(x.len() - 1)];
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            serde_json::json!({"count":x.len(),"mean":mean,"p50":q(0.5),"p95":q(0.95),"max":x[x.len()-1]})
        }
        let on_road: usize = self.road_state.cells.iter().map(|c| c.queue.len()).sum();
        let pending: usize = self.road_state.cells.iter().map(|c| c.pending.len()).sum();
        serde_json::json!({
            "model_identity": format!("{QIM_ENGINE_ID}+{QIM_ROAD_ID}+{}", self.road_state.law.id()),
            "road_law": self.road_state.law.id(),
            "time_s": self.road_state.t,
            "integerization": self.integerization,
            "persons": {
                "modes": ["car","internal","bus","unsupported_outward_tree"],
                "requested": self.persons_requested,
                "released": self.persons_released,
                "completed": self.persons_completed,
                "unsupported": self.persons_unsupported,
            },
            "vehicles": {"modes":["car","freight","bus"],"offered": self.vehicles_offered, "completed": self.vehicles_completed,
                "on_road": on_road, "pending_entry": pending, "trips_created": self.vtrips.len()},
            "cargo_kg": {"requested": self.cargo_requested, "delivered": self.cargo_delivered},
            "car_travel_time_s": {"outward_release_to_completion": summary(out_tt), "return_release_to_completion": summary(ret_tt),
                "road_offer_to_exit": summary(road_tt)},
            "road_ledger_by_class": self.road_state.ledger,
            "road_totals": self.road_state.totals,
        })
    }

    pub(crate) fn hourly(&self) -> serde_json::Value {
        let mut rows = Vec::new();
        let mut h = 0usize;
        let mut acc = [0f64; 9];
        let mut cnt = 0usize;
        let emit = |rows: &mut Vec<serde_json::Value>, h: usize, acc: &[f64; 9]| {
            rows.push(serde_json::json!({"hour":h,"max_atoms_on_road":acc[1],"max_pending":acc[2],"transfers":acc[3],
                "sinks":acc[4],"admissions":acc[5],"max_node_iterations":acc[6],"node_iterations":acc[7],"wall_s":acc[8]}));
        };
        for r in &self.series {
            let hour = ((r[0] - 1e-9) / 3600.).floor().max(0.) as usize;
            if hour != h && cnt > 0 {
                emit(&mut rows, h, &acc);
                acc = [0.; 9];
                cnt = 0;
            }
            h = hour;
            cnt += 1;
            acc[1] = acc[1].max(r[1]);
            acc[2] = acc[2].max(r[2]);
            acc[3] += r[3];
            acc[4] += r[4];
            acc[5] += r[5];
            acc[6] = acc[6].max(r[6]);
            acc[7] += r[7];
            acc[8] += r[8];
        }
        if cnt > 0 {
            emit(&mut rows, h, &acc);
        }
        serde_json::Value::Array(rows)
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

/// Run the QIM identity from t=0 to `end_s` on an unchanged original manifest.
/// `digest_at` lists times at which the canonical dynamic-state digest is recorded.
pub fn run_qim_native(manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str) -> CoreResult<serde_json::Value> {
    let law = parse_law(law)?;
    let build_started = Instant::now();
    let (engine, calendar_legs, calendar_totals) = build_native_input(manifest, 1)?;
    let original_build_s = build_started.elapsed().as_secs_f64();
    let init_started = Instant::now();
    let mut q = QimEngine::new(&engine, law)?;
    let init_s = init_started.elapsed().as_secs_f64();
    let dt = q.dt;
    let steps = end_s / dt;
    if !steps.is_finite() || (steps - steps.round()).abs() > 1e-9 || end_s <= 0. {
        return Err(bad("QIM horizon must align with the fixed step"));
    }
    let mut wall = 0.;
    let mut digests = Vec::new();
    let mut checkpoints = digest_at.to_vec();
    checkpoints.sort_by(|a, b| a.total_cmp(b));
    for &c in checkpoints.iter().filter(|&&c| c > 0. && c < end_s) {
        q.advance(c, &mut wall)?;
        q.check()?;
        let bytes = q.encode();
        let rs = &q.road_state;
        digests.push(serde_json::json!({"time_s": c, "state_bytes": bytes.len(), "sha256": sha256_hex(&bytes),
            "jam_census": q.road.qim_jam_census(rs),
            "cells": {"mass": rs.cells.iter().map(|x| x.queue.len()).collect::<Vec<_>>(),
                "entered": rs.cells.iter().map(|x| x.counters[0]).collect::<Vec<_>>(),
                "exited": rs.cells.iter().map(|x| x.counters[1]).collect::<Vec<_>>(),
                "speed": rs.cells.iter().map(|x| x.speed).collect::<Vec<_>>(),
                "pending": rs.cells.iter().map(|x| x.pending.len()).collect::<Vec<_>>()},
            "totals": rs.totals, "ledger": rs.ledger}));
    }
    q.advance(end_s, &mut wall)?;
    let check_started = Instant::now();
    q.check()?;
    let bytes = q.encode();
    let encode_check_s = check_started.elapsed().as_secs_f64();
    digests.push(serde_json::json!({"time_s": end_s, "state_bytes": bytes.len(), "sha256": sha256_hex(&bytes),
        "jam_census": q.road.qim_jam_census(&q.road_state)}));
    let mut report = q.report();
    report["original_identity"] = serde_json::json!(engine.identity);
    report["calendar_legs"] = serde_json::json!(calendar_legs);
    report["calendar_totals_fluid"] = serde_json::json!([calendar_totals.0, calendar_totals.1, calendar_totals.2]);
    report["unique_paths"] = serde_json::json!(engine.unique_paths);
    report["timing_s"] = serde_json::json!({"original_registry_build": original_build_s, "qim_integerize": init_s,
        "simulation": wall, "final_check_encode": encode_check_s});
    report["state_digests"] = serde_json::Value::Array(digests);
    report["hourly"] = q.hourly();
    // Per-minute series: [t, atoms_on_road, pending, transfers, sinks, admissions, max node iterations].
    report["series_per_minute"] = serde_json::Value::Array(
        q.series
            .iter()
            .filter(|r| ((r[0] / 60.).round() * 60. - r[0]).abs() < 1e-6)
            .map(|r| serde_json::json!([r[0], r[1], r[2], r[3], r[4], r[5], r[6]]))
            .collect(),
    );
    report["max_atoms_on_road"] = serde_json::json!(q.series.iter().map(|r| r[1] as u64).max().unwrap_or(0));
    report["max_node_iterations_per_step"] = serde_json::json!(q.series.iter().map(|r| r[6] as u64).max().unwrap_or(0));
    report["steps"] = serde_json::json!(q.series.len());
    report["step_s"] = serde_json::json!(dt);
    Ok(report)
}

fn parse_law(law: &str) -> CoreResult<QimLaw> {
    match law {
        "v03-bulk" | "" => Ok(QimLaw::V03Bulk),
        "spatial-queue" => Ok(QimLaw::SpatialQueue),
        _ => Err(bad("QIM law must be v03-bulk or spatial-queue")),
    }
}

/// Save the canonical dynamic state at `at_s` to `path` (fresh-process restart input).
pub fn qim_save_state(manifest: serde_json::Value, at_s: f64, law: &str, path: &str) -> CoreResult<serde_json::Value> {
    let (engine, _, _) = build_native_input(manifest, 1)?;
    let mut q = QimEngine::new(&engine, parse_law(law)?)?;
    let mut wall = 0.;
    q.advance(at_s, &mut wall)?;
    q.check()?;
    let bytes = q.encode();
    std::fs::write(path, &bytes).map_err(|e| bad(e.to_string()))?;
    Ok(serde_json::json!({"time_s": at_s, "state_bytes": bytes.len(), "sha256": sha256_hex(&bytes), "simulation_s": wall}))
}

/// Fresh-process resume: rebuild registries from the manifest, decode the saved state,
/// verify its digest round trip, then advance to `end_s`.
pub fn qim_resume_state(manifest: serde_json::Value, path: &str, end_s: f64, law: &str) -> CoreResult<serde_json::Value> {
    let (engine, _, _) = build_native_input(manifest, 1)?;
    let mut q = QimEngine::new(&engine, parse_law(law)?)?;
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    q.decode(&bytes)?;
    let reencoded = q.encode();
    if reencoded != bytes {
        return Err(bad("QIM decode/encode round trip differs"));
    }
    let start = q.road_state.t;
    let mut wall = 0.;
    q.advance(end_s, &mut wall)?;
    q.check()?;
    let out = q.encode();
    let mut report = q.report();
    report["resumed_from_s"] = serde_json::json!(start);
    report["resumed_state_sha256"] = serde_json::json!(sha256_hex(&bytes));
    report["state_digests"] = serde_json::json!([{"time_s": end_s, "state_bytes": out.len(), "sha256": sha256_hex(&out)}]);
    report["timing_s"] = serde_json::json!({"simulation": wall});
    Ok(report)
}
