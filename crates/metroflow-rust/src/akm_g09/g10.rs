//! G10 independent authored compact district, same selected P1 and native owners.
use super::*;
use rayon::prelude::*;
const CITY: &str = "akm2-g10-compact-district-v0";
const P0: usize = 48;
const XY: [(&str, [f64; 2]); 6] = [
    ("s", [0., 0.]),
    ("x", [80., 0.]),
    ("u", [110., 20.]),
    ("v", [110., -60.]),
    ("z", [140., 0.]),
    ("d", [180., 0.]),
];
const SPEEDS: [u64; 6] = [5, 7, 9, 11, 13, 15];
const G09_SHA: &str = "17eb86b39183673e474fd8647ba343d57bda24b8e3658fb1fc58ebbe7ab99453";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    Weekday,
    Weekend,
}
impl Profile {
    fn schedule(self) -> (u64, u64, [u64; 3], [u64; 3], Option<(u64, u64)>) {
        match self {
            Self::Weekday => (120, 240, [40, 80, 140], [260, 340, 420], Some((40, 100))),
            Self::Weekend => (240, 300, [60, 150, 260], [340, 460, 580], None),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Velocity {
    Exact,
    Bin2,
    Bin4,
}
impl Velocity {
    fn represent(self, v: u64) -> u64 {
        let b = match self {
            Self::Exact => 1,
            Self::Bin2 => 2,
            Self::Bin4 => 4,
        };
        let low = v / b * b;
        let high = low + b;
        if v - low <= high - v {
            low.max(1)
        } else {
            high
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub profile: Profile,
    pub step_ticks: u64,
    pub segments: usize,
    pub velocity: Velocity,
    pub seed: u64,
}
impl Spec {
    fn valid(self) -> bool {
        matches!(self.step_ticks, 1 | 4 | 8) && matches!(self.segments, 1 | 2 | 4)
    }
    fn baseline(profile: Profile, seed: u64) -> Self {
        Self {
            profile,
            step_ticks: 1,
            segments: 1,
            velocity: Velocity::Exact,
            seed,
        }
    }
    fn config(self) -> Config {
        Config {
            service: Service::Paired,
            information: InfoArm::Wide,
            step_ticks: self.step_ticks,
            seed: self.seed,
        }
    }
}
fn preferred(id: u64) -> u64 {
    SPEEDS[((id / 6 + id % 6) % 6) as usize]
}
fn person_for(i: u64, p: usize, away: bool, profile: Profile) -> Person {
    let mut x = person(i, away, Service::Paired);
    let (span, offset, _, _, _) = profile.schedule();
    let b = span * i / p as u64;
    x.out.request_tick = b * TICKS;
    x.home.request_tick = (offset + b) * TICKS;
    x
}
fn cut_upper(p: usize, h: u64) -> Result<usize> {
    if p == 0 || p % 6 != 0 {
        return Err("cut domain requires population divisible by six".into());
    }
    Ok(2 * ((p / 2).min(h as usize) + (p / 3).min(3 * SEATS)))
}
fn xy_for(node: &str) -> Result<[f64; 2]> {
    XY.iter()
        .find(|x| x.0 == node)
        .map(|x| x.1)
        .ok_or_else(|| "unknown compact node".into())
}
fn routing_for() -> Result<Routing> {
    let links = (0..12)
        .map(|i| Link {
            id: road::IDS[i].into(),
            tail: road::TAIL[i].into(),
            head: road::HEAD[i].into(),
            length_m: road::COMPACT_LENGTH[i] as f64,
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
    core(Routing::new(links, turns, CITY, 2, 256, 256, 64, 2))
}
fn info_for() -> Result<Information> {
    let priors = (0..12)
        .map(|i| Prior {
            key: key(i),
            seconds: road::COMPACT_LENGTH[i] as f64 / 10. + 4.,
            version: "G10-prior-v0".into(),
            measure: MEASURE.into(),
        })
        .collect();
    core(Information::new(
        priors,
        vec![Channel {
            id: "server".into(),
            kind: "server".into(),
            coverage: (0..12).map(key).collect(),
            radius_m: 1000.,
            latency_s: 40.,
            propagation_mps: 10.,
            max_age_s: 80.,
        }],
        128,
    ))
}
fn choose_for(
    model: &Routing,
    info: &Information,
    state: &crate::causal::InfoState,
    id: u64,
    back: bool,
    t: u64,
    seed: u64,
) -> Result<(u8, RouteChoice)> {
    let (o, d, base) = if back { ("d", "s", 2) } else { ("s", "d", 0) };
    let snap = core(info.observe(state, xy_for(o)?, "origin"))?;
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
    let mut chosen = dec.alternatives.last().ok_or("no legal compact path")?;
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
        .ok_or("invalid compact path")?;
    if path / 2 != usize::from(back) {
        return Err("compact direction mismatch".into());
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
fn publications(fleet: &Fleet, cursor: usize, t: u64, graph_id: &str) -> Result<Vec<Report>> {
    let all = fleet.macro_passages();
    if cursor > all.len() {
        return Err("macro report cursor".into());
    }
    let mut out = vec![];
    for i in 0..12 {
        let ps = all[cursor..]
            .iter()
            .filter(|p| p.edge == i && p.mark.class == 0)
            .collect::<Vec<_>>();
        if ps.is_empty() {
            continue;
        }
        if ps.iter().any(|p| p.exited >= t || p.exited < p.entered) {
            return Err("future macro passage".into());
        }
        let n = ps.len();
        let seconds = ps
            .iter()
            .map(|p| (p.exited - p.entered) as f64 / TICKS as f64)
            .sum::<f64>()
            / n as f64;
        out.push(Report {
            channel: "server".into(),
            observation: Observation {
                key: key(i),
                seconds,
                stamp_s: t as f64 / TICKS as f64,
                start_s: ps.iter().map(|p| p.entered).min().unwrap() as f64 / TICKS as f64,
                end_s: ps.iter().map(|p| p.exited).max().unwrap() as f64 / TICKS as f64,
                mass_veh: n as f64,
                sensor_xy: xy_for(road::HEAD[i])?,
                source: "completed_G10_macro_car_passage".into(),
                version: graph_id.into(),
                population: format!("G10:{i}:{t}:{n}"),
                measure: MEASURE.into(),
            },
        });
    }
    Ok(out)
}
#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn independent_profiles_and_speed_bins_and_cut() {
        for i in 0..48 {
            let a = person_for(i, 48, false, Profile::Weekday);
            let b = person_for(i, 48, false, Profile::Weekend);
            assert_eq!(a.out.request_tick, 120 * i / 48 * TICKS);
            assert_eq!(b.home.request_tick, (300 + 240 * i / 48) * TICKS);
            assert_eq!(a.mode, b.mode);
        }
        assert_eq!(
            SPEEDS.map(|x| Velocity::Bin2.represent(x)),
            [4, 6, 8, 10, 12, 14]
        );
        assert_eq!(
            SPEEDS.map(|x| Velocity::Bin4.represent(x)),
            [4, 8, 8, 12, 12, 16]
        );
        assert_eq!(cut_upper(3072, 1000).unwrap(), 2048);
        for i in 0..12 {
            let a = xy_for(road::TAIL[i]).unwrap();
            let b = xy_for(road::HEAD[i]).unwrap();
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) <= road::COMPACT_LENGTH[i] as f64);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldWindow {
    pub spec: Spec,
    pub data: Window,
    pub macro_passages: Vec<road::Passage>,
    pub original_preferred_speed: Vec<(u64, u64)>,
    pub location_ledger_valid: bool,
    pub cutoff_completion_upper: usize,
    pub final_completion_upper: usize,
}
pub fn window_for(spec: Spec, population: usize, away: &BTreeSet<u64>) -> Result<HeldWindow> {
    if !spec.valid()
        || population == 0
        || population > 3072
        || population % 6 != 0
        || away.iter().any(|&i| i >= population as u64)
    {
        return Err("G10 held-out domain".into());
    }
    let cfg = spec.config();
    let (_, _, out, home, incident) = spec.profile.schedule();
    let mut ps = (0..population as u64)
        .map(|i| person_for(i, population, away.contains(&i), spec.profile))
        .collect::<Vec<_>>();
    let mut fleet = Fleet::with_geometry(spec.step_ticks, spec.segments, true, incident)?;
    let model = routing_for()?;
    let info = info_for()?;
    let mut state = info.initial();
    let mut cursor = 0;
    let mut all_reports = vec![];
    let mut ds = Vec::<Dispatch>::new();
    let mut by_id = BTreeMap::new();
    let mut original = vec![];
    let mut cutoff = None;
    for t in (0..END * TICKS).step_by(spec.step_ticks as usize) {
        if t == H * TICKS {
            cutoff = Some(score(&ps, H)?);
        }
        let mut releases = vec![];
        if t % TICKS == 0 {
            let mut incoming = vec![];
            if t % (20 * TICKS) == 0 {
                incoming = publications(&fleet, cursor, t, &model.graph_id)?;
                cursor = fleet.macro_passages().len();
                all_reports.extend(incoming.clone());
            }
            state = core(info.advance(&state, t as f64 / TICKS as f64, &incoming))?;
            for back in [false, true] {
                let ids = candidates(&ps, Mode::Car, back, t, 1);
                if let Some(&id) = ids.first() {
                    let carrier = 2 * id + u64::from(back);
                    let (route, choice) =
                        choose_for(&model, &info, &state, carrier, back, t, spec.seed)?;
                    let v = preferred(id);
                    let speed = spec.velocity.represent(v);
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
                        return Err("duplicate compact car".into());
                    }
                    original.push((carrier, v));
                    ds.push(d);
                }
                let slots = if back { &home } else { &out };
                if let Some(i) = slots.iter().position(|&s| s == t / TICKS) {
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
                        return Err("duplicate compact bus".into());
                    }
                    ds.push(d);
                }
            }
        }
        for a in fleet.step(t, &releases)? {
            let i = *by_id.get(&a.id).ok_or("missing compact dispatch")?;
            arrive(&mut ps, &mut ds[i], a.tick)?;
        }
    }
    let macro_passages = if spec.segments > 1 {
        fleet.macro_passages().to_vec()
    } else {
        vec![]
    };
    let report = fleet.report()?;
    let access = cutoff.ok_or("missing cutoff")?;
    if access != score(&ps, H)? {
        return Err("future completion changed G10 prefix".into());
    }
    let final_access = score(&ps, END)?;
    let upper = cut_upper(population, H)?;
    let final_upper = cut_upper(population, END)?;
    if access.completed > upper || final_access.completed > final_upper {
        return Err("necessary completion cut violated".into());
    }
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
        return Err("G10 activity ledger mismatch".into());
    }
    for c in &report.carriers {
        let d = &ds[*by_id.get(&c.id).ok_or("orphan compact carrier")?];
        if c.done != d.done_tick
            || c.mark.birth != d.tick
            || c.mark.route != d.route
            || c.mark.speed != d.speed
            || c.mark.class != if d.mode == Mode::Car { 0 } else { 1 }
        {
            return Err("G10 physical/dispatch mismatch".into());
        }
    }
    let final_away = ps
        .iter()
        .filter(|p| is_away(p))
        .map(|p| p.id)
        .collect::<Vec<_>>();
    let chains = ps
        .iter()
        .filter(|p| p.out.done_tick.is_some() && p.home.done_tick.is_some())
        .count();
    let bus_chains = ps
        .iter()
        .filter(|p| p.mode == Mode::Bus && p.out.done_tick.is_some() && p.home.done_tick.is_some())
        .count();
    let location_ledger_valid = report.drained;
    let w = Window {
        config: cfg,
        population,
        persons: ps,
        dispatches: ds,
        reports: all_reports,
        fleet: report,
        access,
        final_access,
        final_away,
        completed_chains: chains,
        bus_completed_chains: bus_chains,
        leg_status,
        mode_completed,
    };
    Ok(HeldWindow {
        spec,
        data: w,
        macro_passages,
        original_preferred_speed: original,
        location_ledger_valid,
        cutoff_completion_upper: upper,
        final_completion_upper: final_upper,
    })
}
#[cfg(test)]
mod held_tests {
    use super::*;
    #[test]
    fn actual_compact_weekday_and_weekend() {
        for profile in [Profile::Weekday, Profile::Weekend] {
            let w = window_for(
                Spec {
                    step_ticks: 8,
                    segments: 2,
                    ..Spec::baseline(profile, 19)
                },
                48,
                &BTreeSet::new(),
            )
            .unwrap();
            assert!(w.data.fleet.drained && w.data.fleet.credit_drained);
            assert!(w.data.bus_completed_chains > 0);
            assert_eq!(w.data.fleet.passages.len(), 8 * w.data.fleet.carriers.len());
            assert_eq!(w.macro_passages.len(), 4 * w.data.fleet.carriers.len());
            assert_eq!(w.data.access.requested, 96);
        }
    }
}
