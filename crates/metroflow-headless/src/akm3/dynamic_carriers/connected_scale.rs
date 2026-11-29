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
    };
    let mut residents = Vec::with_capacity(n);
    let mut bus_groups = BTreeMap::<(usize, usize, Purpose), Vec<usize>>::new();
    let mut used_bus = 0;
    for (purpose, p) in [
        (Purpose::Work, n * 40 / 100),
        (Purpose::School, n * 5 / 100),
        (Purpose::Service, n * 15 / 100),
    ] {
        let car = p * 60 / 100;
        let bus = if purpose == Purpose::Service {
            n * 15 / 100 - used_bus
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
                let (dep, back) = person_times(id, purpose)?;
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
            let (dep, back) = person_times(id, purpose)?;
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
    p.check()?;
    Ok(p)
}
impl Plan {
    fn check(&self) -> Result<()> {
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
        if counts
            != BTreeMap::from([
                (Mode::Car, n * 36 / 100),
                (Mode::Bus, n * 15 / 100),
                (Mode::Walk, n * 9 / 100),
                (Mode::Stationary, n * 40 / 100),
            ])
            || purpose
                != BTreeMap::from([
                    (Purpose::Work, n * 40 / 100),
                    (Purpose::School, n * 5 / 100),
                    (Purpose::Service, n * 15 / 100),
                    (Purpose::Stationary, n * 40 / 100),
                ])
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
