//! K09: one connected authored city, exact resident identity and fixed directed paths.
//! All road transport uses the K07 finite-rank and whole-manifest transition.
use super::*;
use serde_json::{json, Value};
const START: u64 = 6 * 3600 * HZ;
const END: u64 = 14 * 3600 * HZ;
const DISTRICTS: usize = 16;
const DWELL: u64 = 3600 * HZ;
const ID: &str = "akm3-k09-connected-owner-window-v0";
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Car,
    Bus,
    Walk,
    Stationary,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Purpose {
    Work,
    School,
    Service,
    Stationary,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub population: usize,
    pub step: u64,
    pub stress: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resident {
    pub id: usize,
    pub home: usize,
    pub destination: Option<usize>,
    pub mode: Mode,
    pub purpose: Purpose,
    pub road_person: Option<usize>,
    pub depart: Option<u64>,
    pub return_requested: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Plan {
    pub config: Config,
    pub road: Input,
    pub residents: Vec<Resident>,
    pub topology_sha256: String,
}
fn secs(t: u64) -> u64 {
    t * HZ
}
fn side(d: usize) -> usize {
    d / 8
}
fn route(h: usize, d: usize) -> Vec<usize> {
    let mut p = vec![2 * h];
    if side(h) != side(d) {
        p.push(32 + side(h));
    }
    p.push(2 * d + 1);
    p
}
fn graph() -> (Vec<String>, Vec<Edge>) {
    let mut stops = (0..DISTRICTS)
        .map(|i| format!("d{i:02}"))
        .collect::<Vec<_>>();
    stops.extend(["H0".into(), "H1".into()]);
    let mut edges = Vec::new();
    for i in 0..DISTRICTS {
        edges.push(Edge {
            id: format!("d{i:02}-hub"),
            from: i,
            to: 16 + side(i),
            length_m: 100,
            original_length_bits: None,
        });
        edges.push(Edge {
            id: format!("hub-d{i:02}"),
            from: 16 + side(i),
            to: i,
            length_m: 100,
            original_length_bits: None,
        });
    }
    edges.push(Edge {
        id: "bridge-01".into(),
        from: 16,
        to: 17,
        length_m: 300,
        original_length_bits: None,
    });
    edges.push(Edge {
        id: "bridge-10".into(),
        from: 17,
        to: 16,
        length_m: 300,
        original_length_bits: None,
    });
    (stops, edges)
}
fn destination(id: usize, h: usize) -> usize {
    let target_side = if (id / 16) % 2 == 0 {
        1 - side(h)
    } else {
        side(h)
    };
    target_side * 8 + ((h % 8 + 1 + (id / 32) % 7) % 8)
}
fn profiles(p: Purpose) -> Result<((u64, u64), (u64, u64))> {
    // Absolute weekday profile bounds copied from pinned native declaration.
    Ok(match p {
        Purpose::Work => ((7 * 3600, 9 * 3600), (17 * 3600, 19 * 3600)),
        Purpose::School => ((8 * 3600, 9 * 3600), (15 * 3600, 16 * 3600)),
        Purpose::Service => ((10 * 3600, 11 * 3600), (13 * 3600, 14 * 3600)),
        Purpose::Stationary => return Err("stationary has no trip profile".into()),
    })
}
fn departure(id: usize, window: (u64, u64), salt: u64) -> u64 {
    // Deterministic whole-second quadrature of authored departure support.
    let mixed = (id as u64)
        .wrapping_mul(2654435761)
        .wrapping_add(salt * 104729);
    secs(window.0 - 6 * 3600 + mixed % (window.1 - window.0))
}
fn person_times(id: usize, purpose: Purpose) -> Result<(u64, u64)> {
    let (a, b) = profiles(purpose)?;
    Ok((departure(id, a, 1), departure(id, b, 2)))
}
fn person_times_for(id: usize, purpose: Purpose, weekend: bool) -> Result<(u64, u64)> {
    if !weekend {
        return person_times(id, purpose);
    }
    let (a, b) = match purpose {
        Purpose::Work => ((9 * 3600, 10 * 3600), (14 * 3600, 15 * 3600)),
        Purpose::School => ((10 * 3600, 11 * 3600), (14 * 3600, 15 * 3600)),
        Purpose::Service => ((10 * 3600, 12 * 3600), (16 * 3600, 18 * 3600)),
        Purpose::Stationary => return Err("stationary has no trip profile".into()),
    };
    Ok((departure(id, a, 1), departure(id, b, 2)))
}
fn push_pair(
    input: &mut Input,
    id: String,
    class: Class,
    h: usize,
    d: usize,
    dep: u64,
    back: u64,
    seats: u64,
    cargo: u64,
) -> usize {
    let v = input.vehicle_ids.len();
    input.vehicle_ids.push(id.clone());
    let r = input.trips.len();
    input.trips.push(Trip {
        id: format!("{id}-out"),
        vehicle: v,
        class,
        path: route(h, d),
        from: h,
        to: d,
        depart: dep,
        seats_q: seats,
        cargo_g: cargo,
        enabled: true,
    });
    input.trips.push(Trip {
        id: format!("{id}-home"),
        vehicle: v,
        class,
        path: route(d, h),
        from: d,
        to: h,
        depart: back,
        seats_q: seats,
        cargo_g: 0,
        enabled: true,
    });
    r
}
fn add_person(input: &mut Input, p: &mut Resident, r: usize, dep: u64, back: u64, class: Class) {
    p.road_person = Some(input.people.len());
    p.depart = Some(dep);
    p.return_requested = Some(back);
    input.people.push(Person {
        id: format!("r{:06}", p.id),
        class,
        q: Q,
        legs: vec![
            Leg {
                rides: vec![r],
                release: START + dep,
                access_in: 0,
                access_out: HZ,
                dwell_before: 0,
            },
            Leg {
                rides: vec![r + 1],
                release: START + back,
                access_in: 0,
                access_out: HZ,
                dwell_before: DWELL,
            },
        ],
    });
}
fn source_freight(raw: &[u8]) -> Result<Vec<(String, u64)>> {
    if hash_bytes(raw) != crate::service_feasibility::SOURCE_SHA {
        return Err("original manifest identity".into());
    }
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let mut cargo = vec![];
    for x in m["calendar"]["freight"]
        .as_array()
        .ok_or("source freight rows")?
    {
        let id = x[0].as_str().ok_or("source freight identity")?.to_owned();
        let g = x[2].as_f64().ok_or("source freight kg")? * 1000.;
        if !g.is_finite() || g <= 0. || (g - g.round()).abs() > 1e-8 || g > 1_000_000. {
            return Err("source cargo not integer gram".into());
        }
        cargo.push((id, g.round() as u64));
    }
    if cargo.len() != 234 || sum(cargo.iter().map(|x| x.1))? != 1_000_000 {
        return Err("source freight census".into());
    }
    Ok(cargo)
}
pub fn build(config: Config, manifest: &[u8]) -> Result<Plan> {
    if !matches!(config.population, 1000 | 10000 | 30000 | 100000) || !matches!(config.step, 2 | 4)
    {
        return Err("unregistered population/time resolution".into());
    }
    let freight = source_freight(manifest)?;
    build_with_freight(config, &freight)
}
fn build_with_freight(config: Config, freight: &[(String, u64)]) -> Result<Plan> {
    build_with_freight_day(config, freight, false)
}
fn build_with_freight_day(
    config: Config,
    freight: &[(String, u64)],
    weekend: bool,
) -> Result<Plan> {
    let n = config.population;
    let (stops, edges) = graph();
    let topology_sha256 = sha(&(&stops, &edges))?;
    let mut input = Input {
        name: format!(
            "k09-authored-n{n}-dt{}-stress{}",
            config.step, config.stress
        ),
        absolute_start: START,
        horizon: END,
        step: config.step,
        stops,
        edges,
        vehicle_ids: vec![],
        trips: vec![],
        people: vec![],
        cargo: vec![],
        incidents: vec![],
        original_source_sha256: Some(crate::service_feasibility::SOURCE_SHA.into()),
        original_registry_sha256: None,
        original_bus_unassessed_trip_q: 30000 * Q,
        original_cargo_unassessed_g: 1_000_000,
        weighted: None,
    };
    let mut residents = Vec::with_capacity(n);
    let mut bus_groups = BTreeMap::<(usize, usize, Purpose), Vec<usize>>::new();
    let mut used_bus = 0;
    let counts = if weekend {
        [
            (Purpose::Work, n / 10),
            (Purpose::School, 0),
            (Purpose::Service, n * 40 / 100),
        ]
    } else {
        [
            (Purpose::Work, n * 40 / 100),
            (Purpose::School, n * 5 / 100),
            (Purpose::Service, n * 15 / 100),
        ]
    };
    let bus_total = if weekend { n / 8 } else { n * 15 / 100 };
    for (purpose, p) in counts {
        let car = p * 60 / 100;
        let bus = if purpose == Purpose::Service {
            bus_total - used_bus
        } else {
            p * 25 / 100
        };
        used_bus += bus;
        for (mode, count) in [
            (Mode::Car, car),
            (Mode::Bus, bus),
            (Mode::Walk, p - car - bus),
        ] {
            for _ in 0..count {
                let id = residents.len();
                let h = id % 16;
                let d = destination(id, h);
                let mut p = Resident {
                    id,
                    home: h,
                    destination: Some(d),
                    mode,
                    purpose,
                    road_person: None,
                    depart: None,
                    return_requested: None,
                };
                let (dep, back) = person_times_for(id, purpose, weekend)?;
                match mode {
                    Mode::Car => {
                        let r = push_pair(
                            &mut input,
                            format!("car-{id:06}"),
                            Class::Car,
                            h,
                            d,
                            dep,
                            back,
                            Q,
                            0,
                        );
                        add_person(&mut input, &mut p, r, dep, back, Class::Car);
                    }
                    Mode::Bus => {
                        bus_groups.entry((h, d, purpose)).or_default().push(id);
                    }
                    Mode::Walk => {
                        p.depart = Some(dep);
                        p.return_requested = Some(back);
                    }
                    Mode::Stationary => unreachable!(),
                }
                residents.push(p);
            }
        }
    }
    for ((h, d, purpose), ids) in bus_groups {
        for batch in ids.chunks(25) {
            let id = batch[0];
            let (dep, back) = person_times_for(id, purpose, weekend)?;
            let r = push_pair(
                &mut input,
                format!("bus-{id:06}"),
                Class::Bus,
                h,
                d,
                dep,
                back,
                25 * Q,
                0,
            );
            for &i in batch {
                add_person(&mut input, &mut residents[i], r, dep, back, Class::Bus);
            }
        }
    }
    while residents.len() < n {
        let id = residents.len();
        residents.push(Resident {
            id,
            home: id % 16,
            destination: None,
            mode: Mode::Stationary,
            purpose: Purpose::Stationary,
            road_person: None,
            depart: None,
            return_requested: None,
        });
    }
    for (i, (id, grams)) in freight.iter().enumerate() {
        let d = 1 + i % 15;
        let window = if i * 5 < freight.len() * 3 {
            (9 * 3600, 10 * 3600)
        } else {
            (15 * 3600, 16 * 3600)
        };
        let dep = departure(i, window, 3);
        let r = push_pair(
            &mut input,
            format!("truck-{i:03}"),
            Class::Truck,
            0,
            d,
            dep,
            dep + secs(3600),
            0,
            1_000_000,
        );
        input.cargo.push(Cargo {
            id: id.clone(),
            grams: *grams,
            run: r,
            ready: START + dep,
        });
    }
    if config.stress {
        for edge in [32, 33] {
            for (a, b) in [(2 * 3600, 3 * 3600), (11 * 3600, 12 * 3600)] {
                input.incidents.push(Incident {
                    edge,
                    from: secs(a),
                    until: secs(b),
                });
            }
        }
    }
    let p = Plan {
        config,
        road: input,
        residents,
        topology_sha256,
    };
    p.check_day(weekend)?;
    Ok(p)
}
impl Plan {
    fn check(&self) -> Result<()> {
        self.check_day(false)
    }
    fn check_day(&self, weekend: bool) -> Result<()> {
        let n = self.config.population;
        self.road.check()?;
        if self.residents.len() != n
            || self.road.edges.len() != 34
            || self.road.stops.len() != 18
            || self.topology_sha256 != sha(&(&self.road.stops, &self.road.edges))?
        {
            return Err("city registry shape".into());
        }
        let mut counts = BTreeMap::<Mode, usize>::new();
        let mut purpose = BTreeMap::<Purpose, usize>::new();
        let mut road_ids = BTreeSet::new();
        for (i, p) in self.residents.iter().enumerate() {
            if i != p.id || p.home != i % 16 {
                return Err("resident identity".into());
            }
            *counts.entry(p.mode).or_default() += 1;
            *purpose.entry(p.purpose).or_default() += 1;
            if p.mode == Mode::Stationary {
                if p.destination.is_some() || p.depart.is_some() || p.road_person.is_some() {
                    return Err("stationary obligations".into());
                }
                continue;
            }
            let d = p.destination.ok_or("missing destination")?;
            if d == p.home || d >= 16 || p.depart.is_none() || p.return_requested.is_none() {
                return Err("resident OD/clock".into());
            }
            if p.mode == Mode::Walk {
                if p.road_person.is_some() {
                    return Err("walk road rank".into());
                }
                continue;
            }
            let j = p.road_person.ok_or("missing road person")?;
            if !road_ids.insert(j) {
                return Err("road owner duplication".into());
            }
            let o = self.road.people.get(j).ok_or("road person identity")?;
            let a = &self.road.trips[o.legs[0].rides[0]];
            let b = &self.road.trips[o.legs[1].rides[0]];
            if o.id != format!("r{:06}", p.id)
                || o.q != Q
                || a.path != route(p.home, d)
                || b.path != route(d, p.home)
                || Some(a.depart) != p.depart
                || Some(b.depart) != p.return_requested
            {
                return Err("road itinerary differs".into());
            }
        }
        let expected_modes = if weekend {
            BTreeMap::from([
                (Mode::Car, n * 30 / 100),
                (Mode::Bus, n / 8),
                (Mode::Walk, n * 75 / 1000),
                (Mode::Stationary, n / 2),
            ])
        } else {
            BTreeMap::from([
                (Mode::Car, n * 36 / 100),
                (Mode::Bus, n * 15 / 100),
                (Mode::Walk, n * 9 / 100),
                (Mode::Stationary, n * 40 / 100),
            ])
        };
        let expected_purpose = if weekend {
            BTreeMap::from([
                (Purpose::Work, n / 10),
                (Purpose::Service, n * 40 / 100),
                (Purpose::Stationary, n / 2),
            ])
        } else {
            BTreeMap::from([
                (Purpose::Work, n * 40 / 100),
                (Purpose::School, n * 5 / 100),
                (Purpose::Service, n * 15 / 100),
                (Purpose::Stationary, n * 40 / 100),
            ])
        };
        if counts != expected_modes
            || purpose != expected_purpose
            || road_ids.len() != self.road.people.len()
        {
            return Err("mode/purpose stock".into());
        }
        // Every district pair has a real directed path in the same graph; no replica.
        for a in 0..16 {
            for b in 0..16 {
                if a != b {
                    let p = route(a, b);
                    if self.road.edges[p[0]].from != a
                        || self.road.edges[*p.last().unwrap()].to != b
                        || p.windows(2)
                            .any(|x| self.road.edges[x[0]].to != self.road.edges[x[1]].from)
                    {
                        return Err("disconnected graph".into());
                    }
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod construction {
    use super::*;
    #[test]
    fn native_registry_all_modes_and_actual_connected_paths() {
        let p = build_with_freight(
            Config {
                population: 1000,
                step: 4,
                stress: false,
            },
            &[("test".into(), 1000)],
        )
        .unwrap();
        assert_eq!(p.residents.len(), 1000);
        assert_eq!(p.road.people.len(), 510);
        assert_eq!(p.road.edges.len(), 34);
        let bridge_users = p
            .road
            .trips
            .iter()
            .filter(|r| r.path.contains(&32))
            .map(|r| r.from)
            .collect::<BTreeSet<_>>();
        assert!(bridge_users.len() > 1);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WalkReceipt {
    pub resident: usize,
    pub outward_start: u64,
    pub outward_arrive: u64,
    pub home_start: u64,
    pub home_arrive: u64,
    pub distance_m: u64,
}
fn walking(p: &Plan) -> Result<Vec<WalkReceipt>> {
    let mut out = Vec::new();
    for r in p.residents.iter().filter(|x| x.mode == Mode::Walk) {
        let d = r.destination.ok_or("walk destination")?;
        let len = route(r.home, d)
            .iter()
            .map(|&i| p.road.edges[i].length_m)
            .sum::<u64>();
        // v=7/5 m/s. Exact integer ceil to dt grid, followed by 1s egress.
        let travel = (len * 5 * HZ).div_ceil(7 * p.config.step) * p.config.step + HZ;
        let a = r.depart.ok_or("walk release")?;
        let b = a + travel;
        let c = r
            .return_requested
            .ok_or("walk return request")?
            .max(b + DWELL);
        out.push(WalkReceipt {
            resident: r.id,
            outward_start: a,
            outward_arrive: b,
            home_start: c,
            home_arrive: c + travel,
            distance_m: len,
        });
    }
    Ok(out)
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModeCount {
    pub residents: u64,
    pub requested_legs: u64,
    pub scheduled_legs_before_cutoff: u64,
    pub completed_legs: u64,
    pub completed_chains: u64,
    pub cross_bridge_completed_legs: u64,
    pub waiting: u64,
    pub moving: u64,
    pub egress: u64,
    pub done: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bridge {
    pub edge: String,
    pub entered_rank: u64,
    pub exited_rank: u64,
    pub gross_cut_upper_rank: u64,
    pub completed_crossing_runs: u64,
    pub completed_crossing_rank: u64,
    pub distinct_completed_origin_districts: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Snapshot {
    pub tick: u64,
    pub absolute_seconds: u64,
    pub final_inclusive: bool,
    pub modes: BTreeMap<Mode, ModeCount>,
    pub stationary: u64,
    pub dispatched_runs: u64,
    pub completed_runs: u64,
    pub active_runs: u64,
    pub cancelled_runs: u64,
    pub planned_runs: u64,
    pub dispatched_rank: u64,
    pub delivered_rank: u64,
    pub live_rank: u64,
    pub pending_rank: u64,
    pub cargo_requested_g: u64,
    pub cargo_waiting_g: u64,
    pub cargo_loaded_g: u64,
    pub cargo_delivered_g: u64,
    pub bridges: Vec<Bridge>,
    pub state_sha256: String,
    pub road_totals: Vec<[u64; 2]>,
}
fn snap(p: &Plan, s: &State, walks: &[WalkReceipt], final_inclusive: bool) -> Result<Snapshot> {
    s.validate(&p.road)?;
    snap_verified(p, s, walks, final_inclusive, sha(s)?)
}
fn snap_verified(
    p: &Plan,
    s: &State,
    walks: &[WalkReceipt],
    final_inclusive: bool,
    digest: String,
) -> Result<Snapshot> {
    let t = s.tick;
    let complete = |a: u64| if final_inclusive { a <= t } else { a < t };
    let mut modes = BTreeMap::<Mode, ModeCount>::new();
    let mut stationary = 0;
    let mut wi = 0;
    for r in &p.residents {
        if r.mode == Mode::Stationary {
            stationary += 1;
            continue;
        }
        let m = modes.entry(r.mode).or_default();
        m.residents += 1;
        m.requested_legs += 2;
        m.scheduled_legs_before_cutoff +=
            u64::from(r.depart.unwrap() < t) + u64::from(r.return_requested.unwrap() < t);
        let legs = if r.mode == Mode::Walk {
            let w = walks.get(wi).ok_or("walk receipt absent")?;
            wi += 1;
            if w.resident != r.id {
                return Err("walk owner mismatch".into());
            }
            let n = u64::from(complete(w.outward_arrive)) + u64::from(complete(w.home_arrive));
            if n == 2 {
                m.done += 1;
            } else if (w.outward_start < t && !complete(w.outward_arrive))
                || (w.home_start < t && !complete(w.home_arrive))
            {
                m.moving += 1;
            } else {
                m.waiting += 1;
            }
            n
        } else {
            let st = &s.people[r.road_person.unwrap()];
            match st.phase {
                Phase::Waiting { .. } => m.waiting += 1,
                Phase::On { .. } => m.moving += 1,
                Phase::Egress { .. } => m.egress += 1,
                Phase::Done => m.done += 1,
            }
            st.completed.len() as u64
        };
        m.completed_legs += legs;
        m.completed_chains += legs / 2;
        if side(r.home) != side(r.destination.unwrap()) {
            m.cross_bridge_completed_legs += legs;
        }
    }
    if wi != walks.len()
        || stationary + modes.values().map(|m| m.residents).sum::<u64>()
            != p.config.population as u64
    {
        return Err("resident snapshot balance".into());
    }
    for m in modes.values() {
        if m.waiting + m.moving + m.egress + m.done != m.residents
            || m.completed_legs > m.scheduled_legs_before_cutoff
            || m.completed_chains != m.done
        {
            return Err("mode snapshot balance".into());
        }
    }
    let mut dispatched_rank = 0;
    let mut delivered_rank = 0;
    let mut dispatched_runs = 0;
    let (mut completed_runs, mut active_runs, mut cancelled_runs, mut planned_runs) = (0, 0, 0, 0);
    for (r, st) in p.road.trips.iter().zip(&s.runs) {
        match st.status {
            RunStatus::Active => active_runs += 1,
            RunStatus::Done => completed_runs += 1,
            RunStatus::Cancelled => cancelled_runs += 1,
            RunStatus::Planned => planned_runs += 1,
            RunStatus::Disabled => return Err("unexpected disabled scale run".into()),
        }
        if st.actual_depart.is_some() {
            dispatched_runs += 1;
            dispatched_rank += r.class.rank();
        }
        delivered_rank += st.delivered;
    }
    let live_rank = sum(s.ds.iter().map(Delay::occupied))?;
    let pending_rank = sum(s.pending.iter().flat_map(|q| q.iter()).map(|x| x.len()))?;
    if dispatched_rank != delivered_rank + live_rank + pending_rank
        || dispatched_runs != completed_runs + active_runs
        || completed_runs + active_runs + cancelled_runs + planned_runs != p.road.trips.len() as u64
    {
        return Err("carrier snapshot partition".into());
    }
    let mut cg = [0; 3];
    for (r, st) in p.road.cargo.iter().zip(&s.cargo) {
        cg[match st {
            CargoState::Waiting => 0,
            CargoState::On { .. } => 1,
            CargoState::Delivered { .. } => 2,
        }] += r.grams;
    }
    let mut bridges = vec![];
    for i in [32usize, 33] {
        let d = &s.ds[i];
        let mut origins = BTreeSet::new();
        let mut runs = 0;
        let mut rank = 0;
        for (r, st) in p.road.trips.iter().zip(&s.runs) {
            if r.path.contains(&i) && st.status == RunStatus::Done {
                runs += 1;
                rank += r.class.rank();
                origins.insert(r.from);
            }
        }
        let closed = p
            .road
            .incidents
            .iter()
            .filter(|x| x.edge == i)
            .map(|x| t.min(x.until).saturating_sub(x.from))
            .sum::<u64>();
        let bound = (t - closed) * 200; // receiving admissions cut with exact closure duration
        if d.now.a > bound || d.now.b > d.now.a || rank > d.now.b {
            return Err("shared directed bridge cut violation".into());
        }
        bridges.push(Bridge {
            edge: p.road.edges[i].id.clone(),
            entered_rank: d.now.a,
            exited_rank: d.now.b,
            gross_cut_upper_rank: bound,
            completed_crossing_runs: runs,
            completed_crossing_rank: rank,
            distinct_completed_origin_districts: origins.len(),
        });
    }
    Ok(Snapshot {
        tick: t,
        absolute_seconds: (p.road.absolute_start + t) / HZ,
        final_inclusive,
        modes,
        stationary,
        dispatched_runs,
        completed_runs,
        active_runs,
        cancelled_runs,
        planned_runs,
        dispatched_rank,
        delivered_rank,
        live_rank,
        pending_rank,
        cargo_requested_g: cg.iter().sum(),
        cargo_waiting_g: cg[0],
        cargo_loaded_g: cg[1],
        cargo_delivered_g: cg[2],
        bridges,
        state_sha256: digest,
        road_totals: s.ds.iter().map(|d| [d.now.a, d.now.b]).collect(),
    })
}
#[derive(Debug, Serialize)]
pub struct Execution {
    pub schema: String,
    pub model_identity: String,
    pub plan: Plan,
    pub physical: Physical,
    pub walks: Vec<WalkReceipt>,
    pub snapshots: Vec<Snapshot>,
    pub work: Work,
    pub index_work: manifest_index::IndexWork,
    pub indexed: bool,
    pub resumed_from: Option<u64>,
    pub checkpoint_bytes: Option<u64>,
    #[serde(skip)]
    pub wall_s: f64,
}
pub fn execute_window(
    p: Plan,
    indexed: bool,
    checkpoint: Option<&Path>,
    resume: Option<&Path>,
) -> Result<Execution> {
    let begin = Instant::now();
    p.check()?;
    let input = &p.road;
    let walks = walking(&p)?;
    let mut state = if let Some(path) = resume {
        load(input, path)?
    } else {
        State::new(input)?
    };
    let resumed_from = resume.map(|_| state.tick);
    let am = secs(4 * 3600);
    let pm = secs(10 * 3600);
    if resumed_from.is_some_and(|t| t != am) {
        return Err("K09 resume must use 10:00 checkpoint".into());
    }
    if checkpoint.is_some() && resume.is_some() {
        return Err("cannot rewrite a resumed checkpoint".into());
    }
    let cal = order(input);
    let mut scratch = Scratch::new(input.edges.len());
    if indexed {
        scratch.manifest = Some(manifest_index::ManifestIndex::new(input, &state)?);
    }
    let mut work = Work::default();
    let mut snapshots = vec![];
    let mut checkpoint_bytes = None;
    while state.tick < input.horizon {
        if state.tick == am || state.tick == pm {
            snapshots.push(snap(&p, &state, &walks, false)?);
            if state.tick == am {
                if let Some(path) = checkpoint {
                    checkpoint_bytes = Some(save(&state, input, path)?);
                }
            }
        }
        state.step(input, &cal, CalendarMode::Indexed, &mut scratch, &mut work)?;
    }
    if let Some(m) = scratch.manifest.as_mut() {
        state.settle_indexed(input, m)?;
    } else {
        state.settle(input)?;
    }
    snapshots.push(snap(&p, &state, &walks, true)?);
    let output = physical(input, &state)?;
    let index_work = if let Some(m) = scratch.manifest {
        m.work
    } else {
        let d = state
            .events
            .iter()
            .filter(|e| e.kind == Kind::Dispatch)
            .count() as u64;
        manifest_index::IndexWork {
            rider_checks: d * input.people.len() as u64,
            cargo_checks: d * input.cargo.len() as u64,
            egress_checks: (work.steps + 1) * input.people.len() as u64,
        }
    };
    Ok(Execution {
        schema: "metroflow_akm3_k09_execution_v0".into(),
        model_identity: ID.into(),
        plan: p,
        physical: output,
        walks,
        snapshots,
        work,
        index_work,
        indexed,
        resumed_from,
        checkpoint_bytes,
        wall_s: begin.elapsed().as_secs_f64(),
    })
}
pub fn receipt(e: &Execution) -> Result<Value> {
    let p = &e.plan;
    let final_state = e.snapshots.last().ok_or("no snapshot")?;
    if final_state.tick != p.road.horizon || final_state.planned_runs != 0 {
        return Err("window incomplete".into());
    }
    let source_districts = final_state
        .bridges
        .iter()
        .all(|x| x.distinct_completed_origin_districts > 1 && x.exited_rank > 0);
    if !source_districts {
        return Err("missing cross-district actual shared bridge witness".into());
    }
    Ok(
        json!({"schema":"metroflow_akm3_k09_summary_v0","model_identity":ID,"status":"CONNECTED_WINDOW_EXECUTED_SCOPED",
 "scope":"one authored connected graph, fixed legal routes and K07 actual road carrier dynamics; independent constant-speed pedestrian paths; not original V03",
 "config":p.config,"topology_sha256":p.topology_sha256,"nodes":p.road.stops.len(),"links":p.road.edges.len(),"districts":16,
 "physical_vehicles":p.road.vehicle_ids.len(),"road_runs":p.road.trips.len(),"road_people":p.road.people.len(),"resident_count":p.residents.len(),
 "source_freight_rows":p.road.cargo.len(),"snapshots":e.snapshots,"work":e.work,"index_work":e.index_work,
 "physical_sha256":e.physical.state_sha,"input_sha256":e.physical.input_sha,"indexed":e.indexed,"resumed_from":e.resumed_from,"checkpoint_bytes":e.checkpoint_bytes,
 "connected_crossing_gate":source_districts,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"original_transport_ticks":0,
 "original_manifest_sha256":p.road.original_source_sha256,"original_unassessed_person_legs":{"car":72000,"bus":30000,"noncar":18000},"original_unassessed_cargo_g":1000000}),
    )
}
#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    fn actual_window_and_walk_stock() {
        let p = build_with_freight(
            Config {
                population: 1000,
                step: 4,
                stress: false,
            },
            &[("test".into(), 1000)],
        )
        .unwrap();
        // Execute complete window; no resampling between AM and PM.
        let e = execute_window(p, true, None, None).unwrap();
        let r = receipt(&e).unwrap();
        assert_eq!(r["resident_count"], 1000);
        assert_eq!(e.snapshots.len(), 3);
        assert_eq!(e.snapshots[2].modes[&Mode::Walk].completed_legs, 180);
        assert_eq!(e.snapshots[2].stationary, 400);
    }
}

mod economy;
pub use economy::{execute_economy, execute_economy_probed, Economy, Options as EconomyOptions};

pub mod coupled_day;
