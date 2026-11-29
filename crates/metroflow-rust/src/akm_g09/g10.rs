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

fn growth_for() -> Result<Growth> {
    core(Growth::new(
        CITY,
        vec![Block {
            id: "home".into(),
            residents: P0 as u64,
            housing_capacity: P0 as u64,
        }],
        vec![Entry {
            id: "home-entry".into(),
            block: "home".into(),
            city_identity: CITY.into(),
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
struct HeldEpoch {
    index: usize,
    city_identity: String,
    before: GrowthState,
    after: Option<GrowthState>,
    observed: Accessibility,
    window: HeldWindow,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct HeldCase {
    spec: Spec,
    status: String,
    error: Option<String>,
    epochs: Vec<HeldEpoch>,
    final_growth: GrowthState,
    cumulative_requested: usize,
    cumulative_completed: usize,
    cumulative_unmet: usize,
    final_away: Vec<u64>,
}
fn case_for(spec: Spec) -> Result<HeldCase> {
    let g = growth_for()?;
    let mut s = g.initial();
    let mut away = BTreeSet::new();
    let mut epochs = vec![];
    let mut error = None;
    let (mut requested, mut completed) = (0, 0);
    for index in 0..3 {
        let city = core(g.materialized_identity(&s))?;
        let p = s.allocations.iter().sum::<u64>() as usize;
        let w = match window_for(spec, p, &away) {
            Ok(x) => x,
            Err(e) => {
                error = Some(format!("epoch {index}: {e}"));
                break;
            }
        };
        requested += 2 * p;
        completed += w.data.final_access.completed;
        let prefix = w
            .data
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
            &serde_json::to_vec(&(spec, index, &prefix, &w.data.access))
                .map_err(|e| e.to_string())?,
        );
        let observed = Accessibility {
            city_identity: city.clone(),
            stamp_s: (index as u64 * SLOW + H) as f64,
            costs: w
                .data
                .access
                .effective_cost_s
                .map(|x| vec![("home".into(), x)])
                .unwrap_or_default(),
            source_version: format!("G10-realized-person-leg-v0:{source}"),
        };
        let drained = w.data.fleet.drained && w.data.fleet.credit_drained;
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
        if drained {
            away = w.data.final_away.iter().copied().collect();
        }
        epochs.push(HeldEpoch {
            index,
            city_identity: city,
            before: s.clone(),
            after: next.clone(),
            observed,
            window: w,
        });
        if !drained {
            error = Some(format!(
                "epoch {index}: undrained vehicles/credit; no reset or new growth"
            ));
            break;
        }
        if let Some(n) = next {
            s = n;
        }
    }
    core(g.check(&s))?;
    Ok(HeldCase {
        spec,
        status: if error.is_none() && epochs.len() == 3 {
            "EXECUTED_FOR_RESEARCH"
        } else {
            "PARTIAL_RESEARCH"
        }
        .into(),
        error,
        epochs,
        final_growth: s,
        cumulative_requested: requested,
        cumulative_completed: completed,
        cumulative_unmet: requested - completed,
        final_away: away.into_iter().collect(),
    })
}
fn bind(g06: &[u8], g08: &[u8], g09: &[u8]) -> Result<Value> {
    if digest(g06) != G06_SHA || digest(g08) != G08_SHA || digest(g09) != G09_SHA {
        return Err("G10 predecessor SHA mismatch".into());
    }
    let a: Value = serde_json::from_slice(g06).map_err(|e| e.to_string())?;
    let b: Value = serde_json::from_slice(g08).map_err(|e| e.to_string())?;
    let c: Value = serde_json::from_slice(g09).map_err(|e| e.to_string())?;
    if a["original_v03"] != "BLOCKED_UNCHANGED"
        || b["selected_identity"] != road::IDENTITY
        || c["selected_identity"] != road::IDENTITY
        || c["status"] != "INTEGRATED_SCOPED_NOT_RELEASE"
    {
        return Err("G10 predecessor semantics".into());
    }
    Ok(
        json!({"model_identity":road::IDENTITY,"scenario_identity":CITY,"original_service_sha256":G06_SHA,"selection_sha256":G08_SHA,
        "integration_sha256":G09_SHA,"original_all_mode_bound":a["original_all_mode_bound"],
        "original_unsupported_legs":a["source_unsupported_legs_native"],"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}
fn specs(profile: Profile) -> [Spec; 7] {
    let x = Spec::baseline(profile, 19);
    [
        x,
        Spec { step_ticks: 4, ..x },
        Spec { step_ticks: 8, ..x },
        Spec { segments: 2, ..x },
        Spec { segments: 4, ..x },
        Spec {
            velocity: Velocity::Bin2,
            ..x
        },
        Spec {
            velocity: Velocity::Bin4,
            ..x
        },
    ]
}
pub fn heldout(g06: &[u8], g08: &[u8], g09: &[u8]) -> Result<Value> {
    let binding = bind(g06, g08, g09)?;
    let mut cases = vec![];
    for profile in [Profile::Weekday, Profile::Weekend] {
        for spec in specs(profile) {
            match case_for(spec) {
                Ok(x) => cases.push(json!({"status":x.status,"spec":spec,"case":x})),
                Err(e) => cases.push(json!({"status":"BLOCKED","spec":spec,"error":e})),
            }
        }
    }
    let reached = cases
        .iter()
        .filter(|x| x["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g10_heldout_v0","binding":binding,
        "scope":"new compact geometry and synthetic weekday/weekend; same selected P1 mobility; space and velocity sensitivity not common continuum/backend equivalence",
        "status":if reached==14{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},"reached":reached,"cases":cases,
        "constants":{"cutoff_s":H,"end_s":END,"slow_s":SLOW,"initial":P0,"inflow":INFLOW,"threshold_s":THRESHOLD,"dwell_s":DWELL/TICKS,
            "ticks_per_s":TICKS,"seat_capacity":SEATS,"lengths":road::COMPACT_LENGTH,"xy":XY}}),
    )
}
pub fn stress(g06: &[u8], g08: &[u8], g09: &[u8], population: usize) -> Result<Value> {
    let binding = bind(g06, g08, g09)?;
    if ![48, 192, 768, 3072].contains(&population) {
        return Err("stress population not in preregistered ladder".into());
    }
    let spec = Spec {
        step_ticks: 8,
        ..Spec::baseline(Profile::Weekday, 19)
    };
    let result = window_for(spec, population, &BTreeSet::new());
    Ok(match result {
        Ok(w) => {
            json!({"schema":"metroflow_akm2_g10_stress_v0","binding":binding,"population":population,"status":"EXECUTED_FOR_RESEARCH",
            "scope":"fixed corridor/slots/horizon; incomplete state retained; no further epoch","window":w})
        }
        Err(e) => {
            json!({"schema":"metroflow_akm2_g10_stress_v0","binding":binding,"population":population,"status":"BLOCKED","error":e})
        }
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct District {
    index: usize,
    spec: Spec,
    status: String,
    error: Option<String>,
    requested: usize,
    completed: usize,
    cutoff_completed: usize,
    access: f64,
    carriers: usize,
    passages: usize,
    checked_ticks: u64,
    clock_updates: u64,
    peak_rows: usize,
    away: usize,
    drained: bool,
    full_receipt_sha256: Option<String>,
}
fn district(index: usize) -> District {
    let spec = Spec {
        step_ticks: 8,
        ..Spec::baseline(
            if index % 2 == 0 {
                Profile::Weekday
            } else {
                Profile::Weekend
            },
            1000 + index as u64,
        )
    };
    match window_for(spec, P0, &BTreeSet::new()) {
        Ok(w) => {
            let hash = serde_json::to_vec(&w).map(|x| digest(&x));
            let x = &w.data;
            District {
                index,
                spec,
                status: if hash.is_ok() {
                    "EXECUTED_FOR_RESEARCH"
                } else {
                    "BLOCKED"
                }
                .into(),
                error: hash.as_ref().err().map(ToString::to_string),
                requested: 2 * P0,
                completed: x.final_access.completed,
                cutoff_completed: x.access.completed,
                access: x.access.realized,
                carriers: x.fleet.carriers.len(),
                passages: x.fleet.passages.len(),
                checked_ticks: x.fleet.checked_ticks,
                clock_updates: x.fleet.clocks.iter().map(|c| c.updates).sum(),
                peak_rows: x.fleet.peak_rows,
                away: x.final_away.len(),
                drained: x.fleet.drained && x.fleet.credit_drained,
                full_receipt_sha256: hash.ok(),
            }
        }
        Err(e) => District {
            index,
            spec,
            status: "BLOCKED".into(),
            error: Some(e),
            requested: 2 * P0,
            completed: 0,
            cutoff_completed: 0,
            access: 0.,
            carriers: 0,
            passages: 0,
            checked_ticks: 0,
            clock_updates: 0,
            peak_rows: 0,
            away: 0,
            drained: false,
            full_receipt_sha256: None,
        },
    }
}
pub fn scale(g06: &[u8], g08: &[u8], g09: &[u8], count: usize, threads: usize) -> Result<Value> {
    let binding = bind(g06, g08, g09)?;
    if ![1, 16, 128, 512, 2048].contains(&count)
        || !matches!(threads, 1 | 4)
        || threads == 1 && count != 16
    {
        return Err("scale domain".into());
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let rows: Vec<_> = pool.install(|| (0..count).into_par_iter().map(district).collect());
    let reached = rows
        .iter()
        .filter(|x| x.status == "EXECUTED_FOR_RESEARCH")
        .count();
    let complete = reached == count;
    let sum_access = rows
        .iter()
        .map(|x| x.access * x.requested as f64)
        .sum::<f64>();
    Ok(
        json!({"schema":"metroflow_akm2_g10_product_v0","binding":binding,
        "scope":"independent district workload product, each component actually executed; not connected city or synthetic multiplication of one receipt",
        "status":if complete{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "threads":threads,"district_count":count,"districts_reached":reached,"residents":count*P0,"directed_links":count*12,
        "requested":count*2*P0,"completed":complete.then(||rows.iter().map(|x|x.completed).sum::<usize>()),
        "cutoff_completed":complete.then(||rows.iter().map(|x|x.cutoff_completed).sum::<usize>()),
        "access":complete.then(||sum_access/(count*2*P0) as f64),
        "carriers":rows.iter().map(|x|x.carriers).sum::<usize>(),"passages":rows.iter().map(|x|x.passages).sum::<usize>(),
        "checked_ticks":rows.iter().map(|x|x.checked_ticks).sum::<u64>(),"clock_updates":rows.iter().map(|x|x.clock_updates).sum::<u64>(),
        "max_component_peak_rows":rows.iter().map(|x|x.peak_rows).max(),"all_drained":rows.iter().all(|x|x.drained),
        "districts":rows}),
    )
}

#[cfg(test)]
mod matrix_tests {
    use super::*;
    #[test]
    fn held_case_executes_actual_prior_epoch_updates() {
        let c = case_for(Spec {
            step_ticks: 8,
            ..Spec::baseline(Profile::Weekend, 19)
        })
        .unwrap();
        assert_eq!(c.status, "EXECUTED_FOR_RESEARCH");
        assert_eq!(c.epochs.len(), 3);
        assert_eq!(
            c.final_growth.allocations.iter().sum::<u64>() + c.final_growth.pending_increment,
            72
        );
        for e in &c.epochs {
            assert!(e.window.data.fleet.drained && e.window.data.fleet.credit_drained);
            assert_eq!(e.observed.stamp_s, (e.index as u64 * SLOW + H) as f64);
            if let Some(n) = &e.after {
                assert!(n.consumed_access_stamp_s < n.epoch_s);
            }
        }
    }
    #[test]
    fn held_velocity_arms_are_explicit_and_keep_person_ledger() {
        let w = window_for(
            Spec {
                step_ticks: 8,
                velocity: Velocity::Bin4,
                ..Spec::baseline(Profile::Weekday, 19)
            },
            48,
            &BTreeSet::new(),
        )
        .unwrap();
        assert!(w.data.fleet.drained);
        for (id, v) in &w.original_preferred_speed {
            let d = w.data.dispatches.iter().find(|d| d.carrier == *id).unwrap();
            assert_eq!(d.speed, Velocity::Bin4.represent(*v));
        }
        assert!(w
            .data
            .dispatches
            .iter()
            .filter(|d| d.mode == Mode::Bus)
            .all(|d| d.speed == 7));
    }
    #[test]
    fn independent_district_digest_and_source_refusal() {
        let a = district(0);
        let b = district(0);
        assert_eq!(a, b);
        assert!(a.drained && a.full_receipt_sha256.is_some());
        assert!(bind(b"{}", b"{}", b"{}").is_err());
    }
}

fn window_summary(w: &HeldWindow) -> Value {
    let d = &w.data;
    let f = &d.fleet;
    let last = f.samples.last().unwrap();
    let mut groups = BTreeMap::<String, (usize, usize, f64)>::new();
    for p in &d.persons {
        let name = match p.mode {
            Mode::Car => format!("car-v{}", preferred(p.id)),
            Mode::Bus => "bus-v7".into(),
            Mode::Noncar => "noncar".into(),
        };
        for l in [&p.out, &p.home] {
            let x = groups.entry(name.clone()).or_default();
            x.0 += 1;
            if let Some(t) = l.done_tick.filter(|&t| t < H * TICKS) {
                x.1 += 1;
                x.2 += (t - l.request_tick) as f64 / TICKS as f64;
            }
        }
    }
    let mark_groups: Vec<_> = groups
        .into_iter()
        .map(|(id, (n, c, s))| {
            json!({"mark_group":id,"requested":n,"completed_at_cutoff":c,
        "completed_mean_age_s":(c>0).then(||s/c as f64)})
        })
        .collect();
    json!({"spec":w.spec,"population":d.population,"cutoff_completion_upper":w.cutoff_completion_upper,"final_completion_upper":w.final_completion_upper,
        "access":d.access,"final_access":d.final_access,"leg_status":d.leg_status,"completed_chains":d.completed_chains,
        "bus_completed_chains":d.bus_completed_chains,"away_count_if_drained":w.location_ledger_valid.then(||d.final_away.len()),
        "drained":f.drained,"credit_drained":f.credit_drained,"pending_carriers":last.pending,"resident_carriers":last.resident,
        "released_carriers":last.released,"completed_carriers":last.completed,"peak_rows":f.peak_rows,
        "passages":f.passages.len(),"checked_ticks":f.checked_ticks,"clock_updates":f.clocks.iter().map(|c|c.updates).sum::<u64>(),
        "min_u":f.clocks.iter().map(|c|c.min_u).reduce(f64::min),
        "max_end_mobility_deviation":f.clocks.iter().map(|x|(1.-x.p).abs().max((1.-x.u).abs())).fold(0f64,f64::max),
        "mark_groups":mark_groups})
}
fn matched_prefix(a: &HeldWindow, b: &HeldWindow) -> Result<Value> {
    if a.data.population != b.data.population || a.spec.profile != b.spec.profile {
        return Err("unmatched prefix population".into());
    }
    let n = 2 * a.data.population;
    let (mut both, mut only_a, mut only_b, mut gain_count, mut harm_count, mut same) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut bound, mut diff, mut abs_age, mut max_age) = (0f64, 0f64, 0f64, 0f64);
    for (p, q) in a.data.persons.iter().zip(&b.data.persons) {
        if p.id != q.id {
            return Err("owner mismatch".into());
        }
        for (x, y) in [(&p.out, &q.out), (&p.home, &q.home)] {
            if x.request_tick != y.request_tick {
                return Err("request identity mismatch".into());
            }
            let u = x.done_tick.filter(|&t| t < H * TICKS);
            let v = y.done_tick.filter(|&t| t < H * TICKS);
            match (u, v) {
                (Some(c), Some(d)) => {
                    let dx = c.abs_diff(d) as f64 / TICKS as f64;
                    both += 1;
                    bound += (dx / 120.).min(1.);
                    abs_age += dx;
                    max_age = max_age.max(dx);
                }
                (Some(_), None) => {
                    only_a += 1;
                    bound += 1.;
                }
                (None, Some(_)) => {
                    only_b += 1;
                    bound += 1.;
                }
                _ => {}
            }
            let score = |l: &Leg, z: Option<u64>| {
                z.map_or(0., |t| {
                    (-((t - l.request_tick) as f64 / TICKS as f64) / 120.).exp()
                })
            };
            let d = score(y, v) - score(x, u);
            diff += d;
            if d > 0. {
                gain_count += 1;
            } else if d < 0. {
                harm_count += 1;
            } else {
                same += 1;
            }
        }
    }
    let aa = a.data.access.realized;
    let bb = b.data.access.realized;
    let delta = bb - aa;
    if (diff / n as f64 - delta).abs() > 1e-12 || delta.abs() > bound / n as f64 + 1e-12 {
        return Err("score bound violated".into());
    }
    let effective_delta = match (
        a.data.access.effective_cost_s,
        b.data.access.effective_cost_s,
    ) {
        (Some(x), Some(y)) => Some(y - x),
        _ => None,
    };
    let effective_bound = (aa.min(bb) > 0.).then(|| 120. * delta.abs() / aa.min(bb));
    if let (Some(x), Some(y)) = (effective_delta, effective_bound) {
        if x.abs() > y + 1e-10 {
            return Err("effective cost bound".into());
        }
    }
    let ar: BTreeMap<_, _> = a
        .data
        .dispatches
        .iter()
        .filter(|d| d.mode == Mode::Car)
        .map(|d| (d.carrier, d.route))
        .collect();
    let br: BTreeMap<_, _> = b
        .data
        .dispatches
        .iter()
        .filter(|d| d.mode == Mode::Car)
        .map(|d| (d.carrier, d.route))
        .collect();
    let routes = ar
        .iter()
        .filter(|(i, x)| br.get(i).is_some_and(|y| *x != y))
        .count();
    Ok(
        json!({"reference":a.spec,"comparison":b.spec,"population":a.data.population,"requested":n,
        "both_completed":both,"reference_only_completed":only_a,"comparison_only_completed":only_b,
        "mean_abs_common_completed_age_delta_s":(both>0).then(||abs_age/both as f64),"max_abs_common_completed_age_delta_s":max_age,
        "score_gain_legs":gain_count,"score_harm_legs":harm_count,"score_same_legs":same,
        "score_delta":delta,"score_abs_bound":bound/n as f64,"effective_cost_delta_s":effective_delta,
        "effective_cost_abs_bound_s":effective_bound,"matched_car_route_changes":routes}),
    )
}
fn read_file(dir: &std::path::Path, name: &str) -> Result<(Value, String)> {
    let raw = std::fs::read(dir.join(format!("C07_{name}.json"))).map_err(|e| e.to_string())?;
    let v = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    Ok((v, digest(&raw)))
}
fn measured(dir: &std::path::Path, name: &str) -> Result<Value> {
    let exit = std::fs::read_to_string(dir.join(format!("C07_{name}_exit.txt")))
        .map_err(|e| e.to_string())?;
    let raw = std::fs::read_to_string(dir.join(format!("C07_{name}_runtime.log")))
        .map_err(|e| e.to_string())?;
    let get = |needle: &str| {
        raw.lines()
            .find(|x| x.contains(needle))
            .and_then(|x| x.rsplit_once(": ").map(|x| x.1.trim()))
            .ok_or_else(|| format!("missing resource {needle}"))
    };
    let wall = get("Elapsed (wall clock)")?
        .split(':')
        .try_fold(0f64, |a, x| x.parse::<f64>().map(|n| 60. * a + n))
        .map_err(|e| e.to_string())?;
    let rss = get("Maximum resident set size")?
        .parse::<u64>()
        .map_err(|e| e.to_string())?;
    let rc = exit.trim().parse::<i32>().map_err(|e| e.to_string())?;
    Ok(json!({"wall_s":wall,"peak_rss_kib":rss,"exit_code":rc}))
}
pub fn summarize(dir: &std::path::Path) -> Result<Value> {
    let (raw, sha) = read_file(dir, "heldout")?;
    if raw["schema"] != "metroflow_akm2_g10_heldout_v0"
        || raw["reached"] != 14
        || raw["binding"]["model_identity"] != road::IDENTITY
    {
        return Err("G10 heldout summary scope".into());
    }
    let cases = raw["cases"]
        .as_array()
        .ok_or("missing cases")?
        .iter()
        .map(|x| serde_json::from_value::<HeldCase>(x["case"].clone()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>>>()?;
    if cases.len() != 14 || cases.iter().any(|c| c.epochs.len() != 3) {
        return Err("heldout shape".into());
    }
    let mut held = vec![];
    let mut comparisons = vec![];
    for c in &cases {
        held.push(json!({"spec":c.spec,"status":c.status,"epochs":c.epochs.iter().map(|e|json!({"index":e.index,"window":window_summary(&e.window),
            "before":e.before,"after":e.after,"observed":e.observed})).collect::<Vec<_>>(),"final_growth":c.final_growth,
            "cumulative_requested":c.cumulative_requested,"cumulative_completed":c.cumulative_completed,"cumulative_unmet":c.cumulative_unmet,"final_away":c.final_away}));
        let base = Spec::baseline(c.spec.profile, 19);
        if c.spec != base {
            let r = cases
                .iter()
                .find(|x| x.spec == base)
                .ok_or("reference missing")?;
            comparisons.push(matched_prefix(&r.epochs[0].window, &c.epochs[0].window)?);
        }
    }
    let mut stress = vec![];
    for n in [48, 192, 768, 3072] {
        let name = format!("stress_{n}");
        let (r, sha) = read_file(dir, &name)?;
        if r["status"] != "EXECUTED_FOR_RESEARCH"
            || r["population"] != n
            || r["binding"] != raw["binding"]
        {
            return Err("stress scope mismatch".into());
        }
        let w: HeldWindow =
            serde_json::from_value(r["window"].clone()).map_err(|e| e.to_string())?;
        stress.push(json!({"population":n,"source_sha256":sha,"window":window_summary(&w),"resources":measured(dir,&name)?}));
    }
    let mut scale = vec![];
    let mut previous = vec![];
    let mut serial_compare = vec![];
    for n in [1, 16, 128, 512, 2048] {
        let name = format!("scale_{n}");
        let (r, sha) = read_file(dir, &name)?;
        if r["status"] != "EXECUTED_FOR_RESEARCH"
            || r["district_count"] != n
            || r["districts_reached"] != n
            || r["threads"] != 4
            || r["binding"] != raw["binding"]
        {
            return Err("product scope mismatch".into());
        }
        let rows: Vec<District> =
            serde_json::from_value(r["districts"].clone()).map_err(|e| e.to_string())?;
        if rows.len() != n
            || rows[..previous.len()] != previous[..]
            || rows
                .iter()
                .enumerate()
                .any(|(i, d)| d.index != i || !d.drained || d.full_receipt_sha256.is_none())
        {
            return Err("product prefix identity".into());
        }
        if n == 16 {
            serial_compare = rows.clone();
        }
        previous = rows;
        scale.push(json!({"districts":n,"residents":r["residents"],"directed_links":r["directed_links"],"requested":r["requested"],"completed":r["completed"],
            "access":r["access"],"carriers":r["carriers"],"passages":r["passages"],"checked_ticks":r["checked_ticks"],"clock_updates":r["clock_updates"],
            "max_component_peak_rows":r["max_component_peak_rows"],"all_drained":r["all_drained"],"source_sha256":sha,"resources":measured(dir,&name)?}));
    }
    let (serial, ssha) = read_file(dir, "scale_16_serial")?;
    let rows: Vec<District> =
        serde_json::from_value(serial["districts"].clone()).map_err(|e| e.to_string())?;
    if serial["threads"] != 1 || rows != serial_compare {
        return Err("serial/parallel semantic identity".into());
    }
    let grow = cases
        .iter()
        .filter(|c| {
            c.final_growth.allocations.iter().sum::<u64>() == 72
                && c.final_growth.pending_increment == 0
        })
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g10_summary_v0","binding":raw["binding"],"status":"EXECUTED_FOR_RESEARCH",
        "scope":"authored held-out and fixed corridor; product workload only, no connected-city scale or original V03 acceptance",
        "heldout_source_sha256":sha,"heldout_resources":measured(dir,"heldout")?,"heldout_cases":held,"heldout_count":cases.len(),
        "heldout_windows":cases.iter().map(|c|c.epochs.len()).sum::<usize>(),"growth_updates":cases.iter().flat_map(|c|&c.epochs).filter(|e|e.after.is_some()).count(),
        "positive_growth_cases":grow,"refinement_comparisons":comparisons,"stress":stress,"scale":scale,
        "serial_parallel":{"districts":16,"rows_equal":true,"serial_sha256":ssha,"serial_resources":measured(dir,"scale_16_serial")?},
        "scale_prefix_identity":true,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}
