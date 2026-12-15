//! G07 finite-information and realized accessibility, reusing D07 physics.
use super::*;
use crate::lagged_growth::{
    compile_accessibility, Accessibility, Block, Entry, Growth, GrowthState, Site,
};

const SCALE: f64 = 120.;
const CUTOFF: u32 = 600;
const END: u32 = 1800;
const SLOW: f64 = 3600.;
const CITY: &str = "AKM2-G07-authored-one-way-activity-v0";
const JOBS: u64 = 300;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccessScore {
    pub requested: usize,
    pub supported: usize,
    pub unavailable: usize,
    pub completed: usize,
    pub unfinished_supported: usize,
    pub cutoff_s: u32,
    pub conditional_mean_s: Option<f64>,
    pub realized: f64,
    pub eventual_upper: f64,
    pub effective_cost_s: Option<f64>,
    pub restricted_exposure_veh_s: f64,
}
pub fn access_score(
    requested: usize,
    births: &[u32],
    done: &[Option<f64>],
    h: u32,
) -> CoreResult<AccessScore> {
    if requested == 0
        || births.len() > requested
        || births.len() != done.len()
        || births.iter().any(|&b| b >= h)
    {
        return Err(bad("invalid activity score population or cutoff"));
    }
    let (mut completed, mut age, mut realized, mut tail, mut exposure) = (0usize, 0., 0., 0., 0.);
    for (&b, &d) in births.iter().zip(done) {
        let b = b as f64;
        if d.is_some_and(|t| !t.is_finite() || t < b) {
            return Err(bad("invalid completion time"));
        }
        match d.filter(|&t| t <= h as f64) {
            Some(t) => {
                let a = t - b;
                completed += 1;
                age += a;
                exposure += a;
                realized += (-a / SCALE).exp();
            }
            None => {
                let a = h as f64 - b;
                exposure += a;
                tail += (-a / SCALE).exp();
            }
        }
    }
    let n = requested as f64;
    let a = realized / n;
    let upper = (realized + tail) / n;
    let fraction = completed as f64 / n;
    let mean = (completed > 0).then(|| age / completed as f64);
    if a > fraction + 1e-12
        || upper > births.len() as f64 / n + 1e-12
        || mean.is_some_and(|m| a + 1e-12 < fraction * (-m / SCALE).exp())
    {
        return Err(bad("access score bound"));
    }
    Ok(AccessScore {
        requested,
        supported: births.len(),
        unavailable: requested - births.len(),
        completed,
        unfinished_supported: births.len() - completed,
        cutoff_s: h,
        conditional_mean_s: mean,
        realized: a,
        eventual_upper: upper,
        effective_cost_s: (a > 0.).then(|| -SCALE * a.ln()),
        restricted_exposure_veh_s: exposure,
    })
}
#[cfg(test)]
mod access_tests {
    use super::*;
    #[test]
    fn completion_conditioning_reverses_ranking() {
        let a = access_score(2, &[0, 0], &[Some(30.), None], 100).unwrap();
        let b = access_score(2, &[0, 0], &[Some(80.), Some(80.)], 100).unwrap();
        assert!(a.conditional_mean_s.unwrap() < b.conditional_mean_s.unwrap());
        assert!(a.realized < b.realized);
        assert!(a.effective_cost_s.unwrap() > b.effective_cost_s.unwrap());
        assert_eq!(a.restricted_exposure_veh_s, 130.);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InformationArm {
    Wide,
    Narrow,
    Fast,
    ShortMemory,
}
impl InformationArm {
    fn parameters(self) -> (f64, f64, f64) {
        match self {
            Self::Wide => (1000., 40., 80.),
            Self::Narrow => (120., 40., 80.),
            Self::Fast => (1000., 0., 80.),
            Self::ShortMemory => (1000., 40., 60.),
        }
    }
}
const ARMS: [InformationArm; 4] = [
    InformationArm::Wide,
    InformationArm::Narrow,
    InformationArm::Fast,
    InformationArm::ShortMemory,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FastConfig {
    pub bypass: bool,
    pub incident: bool,
    pub reroute: bool,
    pub information: InformationArm,
    pub seed: u64,
}
fn xy(node: &str) -> CoreResult<[f64; 2]> {
    match node {
        "s" => Ok([0., 0.]),
        "x" => Ok([150., 0.]),
        "u" => Ok([200., 30.]),
        "v" => Ok([200., -80.]),
        "z" => Ok([250., 0.]),
        "d" => Ok([330., 0.]),
        _ => Err(bad("unknown sensor/observer node")),
    }
}
fn spatial_information(a: InformationArm) -> CoreResult<Information> {
    let (r, l, age) = a.parameters();
    let priors = (0..E)
        .map(|i| Prior {
            key: key(i),
            seconds: L[i] / U + 4.,
            version: "D07-prior-v1".into(),
            measure: MEASURE.into(),
        })
        .collect();
    let channels = vec![Channel {
        id: "server".into(),
        kind: "server".into(),
        coverage: (0..E).map(key).collect(),
        radius_m: r,
        latency_s: l,
        propagation_mps: 10.,
        max_age_s: age,
    }];
    Information::new(priors, channels, 128)
}
fn delivered(
    info: &Information,
    st: &crate::causal::InfoState,
    g: &Graph,
    node: &str,
    decision: &str,
) -> CoreResult<DecisionObservation> {
    let mut o = info.observe(st, xy(node)?, decision)?;
    o.costs.retain(|c| g.installed[idx(&c.key.id).unwrap()]);
    o.coverage_fraction =
        o.costs.iter().filter(|c| c.is_delivered()).count() as f64 / o.costs.len() as f64;
    Ok(o)
}
fn publications(w: &World, c: FastConfig) -> CoreResult<Vec<Report>> {
    let t = w.time as f64;
    if w.cursor > w.physical.passages.len() {
        return Err(bad("invalid observation cursor"));
    }
    let mut count = [0usize; E];
    let mut sum = [0.; E];
    let mut start = [t; E];
    for p in &w.physical.passages[w.cursor..] {
        if p.exited > t || p.exited < p.entered {
            return Err(bad("future passage"));
        }
        count[p.link] += 1;
        sum[p.link] += p.exited - p.entered;
        start[p.link] = start[p.link].min(p.entered);
    }
    let mut out = vec![];
    if (420. ..540.).contains(&t) {
        return Ok(out);
    }
    for i in 0..E {
        if !w.graph.installed[i] {
            continue;
        }
        let affected = if c.incident && no_entry(i, t) {
            w.owners
                .iter()
                .filter(|o| {
                    o.phase == 1
                        && o.route.as_ref().is_some_and(|r| {
                            r.links.get(r.position + 1).is_some_and(|x| x == IDS[i])
                                && o.distance >= L[idx(&r.links[r.position]).unwrap()]
                        })
                })
                .count()
        } else {
            0
        };
        let (seconds, mass, source, from, sensor) = if affected > 0 {
            (f64::INFINITY, affected, "observed_no_entry", t, TAIL[i])
        } else if count[i] > 0 {
            (
                sum[i] / count[i] as f64,
                count[i],
                "completed_link_passage",
                start[i],
                HEAD[i],
            )
        } else {
            continue;
        };
        out.push(Report {
            channel: "server".into(),
            observation: Observation {
                key: key(i),
                seconds,
                stamp_s: t,
                start_s: from,
                end_s: t,
                mass_veh: mass as f64,
                sensor_xy: xy(sensor)?,
                source: source.into(),
                version: w.graph.id.clone(),
                population: format!("G07:{i}:{}:{mass}", w.time),
                measure: MEASURE.into(),
            },
        });
    }
    Ok(out)
}
#[cfg(test)]
mod spatial_tests {
    use super::*;
    #[test]
    fn finite_radius_latency_and_expiry_discriminate_locations() {
        for i in 0..E {
            let a = xy(TAIL[i]).unwrap();
            let b = xy(HEAD[i]).unwrap();
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) <= L[i] + 1e-10);
        }
        let r = Report {
            channel: "server".into(),
            observation: Observation {
                key: key(1),
                seconds: 55.,
                stamp_s: 20.,
                start_s: 10.,
                end_s: 20.,
                mass_veh: 1.,
                sensor_xy: xy("u").unwrap(),
                source: "test".into(),
                version: "v1".into(),
                population: "one".into(),
                measure: MEASURE.into(),
            },
        };
        let g = Graph::new().unwrap();
        let wide = spatial_information(InformationArm::Wide).unwrap();
        let narrow = spatial_information(InformationArm::Narrow).unwrap();
        let get = |info: &Information, t, node: &str| {
            let st = info.advance(&info.initial(), t, &[r.clone()]).unwrap();
            delivered(info, &st, &g, node, "origin")
                .unwrap()
                .costs
                .into_iter()
                .find(|c| c.key == key(1))
                .unwrap()
        };
        assert!(!get(&wide, 60., "s").is_delivered());
        assert!(get(&wide, 81., "s").is_delivered());
        assert!(!get(&narrow, 81., "s").is_delivered());
        assert!(get(&narrow, 81., "x").is_delivered());
        assert!(!get(&wide, 101., "x").is_delivered());
        let short = spatial_information(InformationArm::ShortMemory).unwrap();
        assert!(!get(&short, 81., "s").is_delivered());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct BoundaryObservation {
    node: String,
    owners: Vec<usize>,
    snapshot: DecisionObservation,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Medium {
    time_s: u32,
    graph_id: String,
    installed: [bool; E],
    published: Vec<Report>,
    origin: DecisionObservation,
    source: Decision,
    boundaries: Vec<BoundaryObservation>,
}
fn medium(w: &mut World, c: FastConfig, info: &Information) -> CoreResult<Medium> {
    let t = w.time as f64;
    let model = route_model(w.graph.installed, w.graph.version)?;
    let published = publications(w, c)?;
    w.cursor = w.physical.passages.len();
    let old = info.advance(&info.initial(), t, &w.reports)?;
    let st = info.advance(&old, t, &published)?;
    w.reports = st.reports().to_vec();
    let origin = delivered(info, &st, &w.graph, "s", "origin")?;
    let (_, decision) = model.decide(
        &model.initial(),
        &origin,
        &Boundary {
            time_s: t,
            node: "s".into(),
            incoming: None,
        },
        &pref(),
        "d",
        None,
        &[
            "approach".into(),
            "bridge".into(),
            "upper_exit".into(),
            "exit".into(),
        ],
    )?;
    let mut boundaries = vec![];
    if c.reroute {
        // One snapshot per actual ready boundary position, not one global view
        // passed to every traveler. Prefix/partial crossing protected by old operator.
        for node in ["x", "u", "v", "z"] {
            let ids: Vec<_> = w
                .owners
                .iter()
                .filter(|o| {
                    o.phase == 1
                        && o.cross == 0.
                        && o.last_reroute.is_none_or(|s| t - s >= 40.)
                        && o.route.as_ref().is_some_and(|r| {
                            let i = idx(&r.links[r.position]).unwrap();
                            HEAD[i] == node && o.distance >= L[i] && r.position + 1 < r.links.len()
                        })
                })
                .map(|o| o.id)
                .collect();
            if ids.is_empty() {
                continue;
            }
            let obs = delivered(info, &st, &w.graph, node, "en_route")?;
            for &i in &ids {
                if let Some(r) = try_reroute(&w.graph, &model, &mut w.owners[i], &obs, t)? {
                    w.reroutes.push(r);
                }
            }
            boundaries.push(BoundaryObservation {
                node: node.into(),
                owners: ids,
                snapshot: obs,
            });
        }
    }
    for o in w.owners.iter_mut().filter(|x| x.route.is_none()) {
        choose(&w.graph, o, &decision, c.seed)?;
    }
    w.source = Some(decision.clone());
    Ok(Medium {
        time_s: w.time,
        graph_id: w.graph.id.clone(),
        installed: w.graph.installed,
        published,
        origin,
        source: decision,
        boundaries,
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FastRun {
    config: FastConfig,
    requested: usize,
    births: Vec<u32>,
    done: Vec<Option<f64>>,
    access: AccessScore,
    final_access: AccessScore,
    cutoff_sample: Sample,
    final_sample: Sample,
    physical: Physical,
    owners: Vec<Owner>,
    graph_events: Vec<GraphEvent>,
    reroutes: Vec<Reroute>,
    samples: Vec<Sample>,
    medium: Vec<Medium>,
}
fn births_for(p: usize) -> CoreResult<Vec<u32>> {
    let n = (p * 5 / 6).min(JOBS as usize);
    if n == 0 || n > MAX {
        return Err(bad("activity support outside laboratory"));
    }
    Ok((0..n as u32).map(|i| CUTOFF * i / n as u32).collect())
}
pub fn fast(c: FastConfig, requested: usize) -> CoreResult<FastRun> {
    if !(1..=360).contains(&requested) {
        return Err(bad("G07 bounded activity population"));
    }
    let births = births_for(requested)?;
    // Legacy World.config.reroute is not the new policy; only private
    // storage/physical checks and operators are shared. No legacy wire emitted.
    let mut w = World::new(Config {
        interarrival_s: 4,
        bypass: c.bypass,
        reroute: false,
        seed: c.seed,
    })?;
    let info = spatial_information(c.information)?;
    let mut log = vec![];
    let mut cutoff = None;
    w.check_schedule(Some(&births))?;
    while w.time < END {
        let t = w.time;
        if c.bypass && t == 300 {
            w.graph_events
                .push(w.graph.edit(&mut w.owners, t as f64, BYPASS, true)?);
        }
        if c.bypass && t == 540 && w.graph.installed[BYPASS] {
            w.graph_events
                .push(w.graph.edit(&mut w.owners, t as f64, BYPASS, false)?);
        }
        if t % 20 == 0 {
            log.push(medium(&mut w, c, &info)?);
        }
        if births.binary_search(&t).is_ok() {
            let mut o = initial_owner(w.owners.len(), t as f64);
            choose(
                &w.graph,
                &mut o,
                w.source
                    .as_ref()
                    .ok_or_else(|| bad("source decision absent"))?,
                c.seed,
            )?;
            w.owners.push(o);
        }
        physical_step_with_incident(
            &w.graph,
            &mut w.owners,
            &mut w.physical,
            t as f64,
            c.incident,
        )?;
        w.time += 1;
        if w.time % 60 == 0 {
            w.samples.push(w.sample()?);
        }
        if w.time == CUTOFF {
            let done: Vec<_> = w.owners.iter().map(|o| o.done).collect();
            let score = access_score(requested, &births, &done, CUTOFF)?;
            let sample = w.sample()?;
            if score.completed != sample.completed
                || score.unfinished_supported != sample.pending + sample.on_road
                || score.restricted_exposure_veh_s != w.physical.stock_integral
            {
                return Err(bad("online cutoff ledger"));
            }
            cutoff = Some((score, sample));
        }
    }
    if c.bypass && w.graph.installed[BYPASS] {
        w.graph_events
            .push(w.graph.edit(&mut w.owners, END as f64, BYPASS, false)?);
    }
    w.check_schedule(Some(&births))?;
    let (access, cutoff_sample) = cutoff.ok_or_else(|| bad("cutoff absent"))?;
    let done: Vec<_> = w.owners.iter().map(|o| o.done).collect();
    let final_access = access_score(requested, &births, &done, END)?;
    let final_sample = w.sample()?;
    if access != access_score(requested, &births, &done, CUTOFF)?
        || final_access.restricted_exposure_veh_s != w.physical.stock_integral
        || final_sample.completed + final_sample.pending + final_sample.on_road != births.len()
    {
        return Err(bad("final activity and online cutoff differ"));
    }
    Ok(FastRun {
        config: c,
        requested,
        births,
        done,
        access,
        final_access,
        cutoff_sample,
        final_sample,
        physical: w.physical,
        owners: w.owners,
        graph_events: w.graph_events,
        reroutes: w.reroutes,
        samples: w.samples,
        medium: log,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrowthMetric {
    ConditionalMean,
    RealizedEffective,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SlowConfig {
    information: InformationArm,
    metric: GrowthMetric,
}
const INITIAL: u64 = 180;
const INFLOW: u64 = 25;
const ADD: u64 = 50;
const LIMIT: f64 = 100.;
fn growth() -> CoreResult<Growth> {
    Growth::new(
        CITY,
        vec![Block {
            id: "home".into(),
            residents: INITIAL,
            housing_capacity: INITIAL,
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
            added_capacity: ADD,
            priority: 0,
        }],
        25.,
        SLOW,
        LIMIT,
    )
}
fn access_for_growth(
    city: &str,
    index: usize,
    f: &FastRun,
    metric: GrowthMetric,
) -> CoreResult<Accessibility> {
    let offset = index as f64 * SLOW;
    let stamp = offset + CUTOFF as f64;
    // Identity depends only on the observed prefix, not future completed ages.
    let cutoff_done: Vec<_> = f
        .done
        .iter()
        .map(|x| x.filter(|t| *t <= CUTOFF as f64))
        .collect();
    let digest = hash(
        &serde_json::to_vec(&(f.config, f.requested, &f.births, &cutoff_done, &f.access))
            .map_err(|e| CoreError::value(e.to_string()))?,
    );
    let rows: Vec<_> = f
        .births
        .iter()
        .zip(&cutoff_done)
        .enumerate()
        .filter_map(|(id, (&birth, &done))| {
            done.map(|d| {
                (
                    "home".into(),
                    Observation {
                        key: Key {
                            kind: "route".into(),
                            id: "home-to-job".into(),
                            class: "car".into(),
                        },
                        seconds: d - birth as f64,
                        stamp_s: stamp,
                        start_s: offset + birth as f64,
                        end_s: offset + d,
                        mass_veh: 1.,
                        sensor_xy: [0., 0.],
                        source: "completed_G07_owner".into(),
                        version: digest.clone(),
                        population: format!("G07-epoch-{index}-owner-{id}"),
                        measure: "completed birth-to-sink mean seconds".into(),
                    },
                )
            })
        })
        .collect();
    let conditional = compile_accessibility(city, &rows, stamp)?;
    if rows.len() != f.access.completed {
        return Err(bad("growth completed population mismatch"));
    }
    match (f.access.conditional_mean_s, conditional.costs.as_slice()) {
        (None, []) => {}
        (Some(m), [(block, x)]) if block == "home" && (*x - m).abs() < 1e-10 => {}
        _ => return Err(bad("growth conditional mean mismatch")),
    }
    match metric {
        GrowthMetric::ConditionalMean => Ok(conditional),
        GrowthMetric::RealizedEffective => Ok(Accessibility {
            city_identity: city.into(),
            stamp_s: stamp,
            costs: f
                .access
                .effective_cost_s
                .map(|x| vec![("home".into(), x)])
                .unwrap_or_default(),
            source_version: format!("G07-realized-access-v0:{digest}"),
        }),
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SlowEpoch {
    index: usize,
    start_s: f64,
    city_identity: String,
    growth_before: GrowthState,
    growth_after: Option<GrowthState>,
    requested: usize,
    supported: usize,
    unavailable: usize,
    traffic: FastRun,
    access_used: Accessibility,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SlowRun {
    config: SlowConfig,
    status: String,
    error: Option<String>,
    epochs: Vec<SlowEpoch>,
    growth: GrowthState,
    cumulative_requested: usize,
    cumulative_supported: usize,
    cumulative_unavailable: usize,
    cumulative_completed: usize,
}
fn slow(c: SlowConfig) -> CoreResult<SlowRun> {
    let g = growth()?;
    let mut s = g.initial();
    let mut epochs = vec![];
    let mut error = None;
    let (mut requested, mut supported, mut unavailable, mut completed) = (0, 0, 0, 0);
    for i in 0..3 {
        let city = g.materialized_identity(&s)?;
        let p = s.allocations.iter().sum::<u64>() as usize;
        if p + s.pending_increment as usize
            != (s.original_residents + s.requested_increment) as usize
        {
            return Err(bad("resident ledger"));
        }
        let cfg = FastConfig {
            bypass: true,
            incident: true,
            reroute: true,
            information: c.information,
            seed: 7,
        };
        let tr = match fast(cfg, p) {
            Ok(x) => x,
            Err(e) => {
                error = Some(format!("fast epoch {i}: {e:?}"));
                break;
            }
        };
        let score = access_for_growth(&city, i, &tr, c.metric)?;
        let drained = tr.final_sample.completed == tr.births.len()
            && tr.final_sample.pending == 0
            && tr.final_sample.on_road == 0;
        let after = if i < 2 && drained {
            Some(g.advance(&s, &score, (i + 1) as f64 * SLOW, INFLOW, &[])?)
        } else {
            None
        };
        requested += p;
        supported += tr.births.len();
        unavailable += p - tr.births.len();
        completed += tr.final_sample.completed;
        epochs.push(SlowEpoch {
            index: i,
            start_s: i as f64 * SLOW,
            city_identity: city,
            growth_before: s.clone(),
            growth_after: after.clone(),
            requested: p,
            supported: tr.births.len(),
            unavailable: p - tr.births.len(),
            traffic: tr,
            access_used: score,
        });
        if !drained {
            error = Some(format!(
                "undrained road-supported epoch {i}; no stock reset"
            ));
            break;
        }
        if let Some(next) = after {
            s = next;
        }
    }
    g.check(&s)?;
    if requested != supported + unavailable || completed > supported {
        return Err(bad("cumulative activity ledger"));
    }
    Ok(SlowRun {
        config: c,
        status: if error.is_none() && epochs.len() == 3 {
            "EXECUTED_FOR_RESEARCH"
        } else {
            "PARTIAL_RESEARCH"
        }
        .into(),
        error,
        epochs,
        growth: s,
        cumulative_requested: requested,
        cumulative_supported: supported,
        cumulative_unavailable: unavailable,
        cumulative_completed: completed,
    })
}

pub fn execute() -> CoreResult<serde_json::Value> {
    use serde_json::json;
    let mut cases = vec![];
    for bypass in [false, true] {
        for incident in [false, true] {
            for reroute in [false, true] {
                for information in ARMS {
                    let c = FastConfig {
                        bypass,
                        incident,
                        reroute,
                        information,
                        seed: 7,
                    };
                    match fast(c, INITIAL as usize) {
                        Ok(r) => {
                            cases.push(json!({"status":"EXECUTED_FOR_RESEARCH","config":c,"run":r}))
                        }
                        Err(e) => cases
                            .push(json!({"status":"BLOCKED","config":c,"error":format!("{e:?}")})),
                    }
                }
            }
        }
    }
    let mut slow_cases = vec![];
    for information in [InformationArm::Wide, InformationArm::Narrow] {
        for metric in [
            GrowthMetric::ConditionalMean,
            GrowthMetric::RealizedEffective,
        ] {
            let c = SlowConfig {
                information,
                metric,
            };
            match slow(c) {
                Ok(r) => slow_cases.push(json!({"status":r.status,"config":c,"run":r})),
                Err(e) => {
                    slow_cases.push(json!({"status":"BLOCKED","config":c,"error":format!("{e:?}")}))
                }
            }
        }
    }
    let reached = cases
        .iter()
        .filter(|r| r["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    let slow_reached = slow_cases
        .iter()
        .filter(|r| r["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g07_v0","model_identity":"akm2-g07-finite-information-luti-v0",
        "scope":"bounded authored D07 owner transport with spatial causal information and G06-inspired separate unavailable activity; existing Growth stock owner; not original city, multimodal service or release",
        "status":if reached==32&&slow_reached==4{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "fast_cases_reached":reached,"slow_cases_reached":slow_reached,
        "constants":{"cutoff_s":CUTOFF,"end_s":END,"scale_s":SCALE,"slow_epoch_s":SLOW,"growth_threshold_s":LIMIT,
            "initial_residents":INITIAL,"external_increment":INFLOW,"housing_add":ADD,"jobs":JOBS,"propagation_mps":10.},
        "fast":cases,"slow":slow_cases,"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}

#[cfg(test)]
mod science_tests {
    use super::*;
    #[test]
    fn observed_prefix_is_independent_of_future_completion() {
        let b = [0, 50, 90];
        let a = access_score(4, &b, &[Some(60.), None, None], 100).unwrap();
        let z = access_score(4, &b, &[Some(60.), Some(101.), Some(150.)], 100).unwrap();
        assert_eq!(a, z);
        assert_eq!(a.unavailable, 1);
        assert_eq!(a.unfinished_supported, 2);
        let final_score = access_score(4, &b, &[Some(60.), Some(101.), Some(150.)], 200).unwrap();
        assert!(a.realized <= final_score.realized && final_score.realized <= a.eventual_upper);
        assert!(access_score(2, &[0, 50, 90], &[None, None, None], 100).is_err());
        let none = access_score(3, &[0, 50], &[None, None], 100).unwrap();
        assert_eq!(none.conditional_mean_s, None);
        assert_eq!(none.effective_cost_s, None);
    }
    #[test]
    fn fast_physical_and_owner_ledger() {
        let c = FastConfig {
            bypass: true,
            incident: true,
            reroute: true,
            information: InformationArm::Narrow,
            seed: 7,
        };
        let r = fast(c, 180).unwrap();
        assert_eq!(r.births.len(), 150);
        assert_eq!(r.access.requested, 180);
        assert_eq!(r.access.unavailable, 30);
        assert_eq!(r.access.completed + r.access.unfinished_supported, 150);
        assert_eq!(
            r.final_sample.completed + r.final_sample.pending + r.final_sample.on_road,
            150
        );
        assert!(r.physical.peak_storage <= 1. + 1e-8);
        assert!(r
            .medium
            .iter()
            .all(|m| m.origin.costs.iter().all(|c| !c.is_delivered())));
        assert!(r.medium.iter().flat_map(|m| &m.boundaries).any(|b| b
            .snapshot
            .costs
            .iter()
            .any(|c| c.is_delivered())));
    }
    #[test]
    fn strict_growth_lag_and_distinct_estimands() {
        let c = FastConfig {
            bypass: true,
            incident: true,
            reroute: true,
            information: InformationArm::Wide,
            seed: 7,
        };
        let r = fast(c, 180).unwrap();
        let g = growth().unwrap();
        let init = g.initial();
        let city = g.materialized_identity(&init).unwrap();
        let obs = access_for_growth(&city, 0, &r, GrowthMetric::ConditionalMean).unwrap();
        let eff = access_for_growth(&city, 0, &r, GrowthMetric::RealizedEffective).unwrap();
        assert_eq!(obs.stamp_s, 600.);
        assert_eq!(eff.stamp_s, 600.);
        assert_eq!(eff.costs[0].1, r.access.effective_cost_s.unwrap());
        assert_eq!(obs.costs[0].1, r.access.conditional_mean_s.unwrap());
        let mut future = obs.clone();
        future.stamp_s = 3600.;
        assert!(g.advance(&init, &future, 3600., 25, &[]).is_err());
        let n = g.advance(&init, &obs, 3600., 25, &[]).unwrap();
        assert_eq!(n.allocations.iter().sum::<u64>() + n.pending_increment, 205);
        assert!(g.advance(&n, &obs, 7200., 25, &[]).is_err());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Paired {
    cutoff_s: u32,
    better: usize,
    worse: usize,
    same: usize,
    gain_veh_s: f64,
    harm_veh_s: f64,
    net_delta_veh_s: f64,
    max_harm_s: f64,
    max_gain_s: f64,
    reference_completed: usize,
    comparison_completed: usize,
    reference_only_completed: usize,
    comparison_only_completed: usize,
}
fn paired(a: &FastRun, b: &FastRun, h: u32) -> CoreResult<Paired> {
    if a.births != b.births || a.requested != b.requested || a.config.seed != b.config.seed {
        return Err(bad("unmatched owner population"));
    }
    let (mut better, mut worse, mut same, mut ac, mut bc, mut ao, mut bo) = (0, 0, 0, 0, 0, 0, 0);
    let (mut gain, mut harm, mut max_harm, mut max_gain) = (0f64, 0f64, 0f64, 0f64);
    for ((&birth, &x), &y) in a.births.iter().zip(&a.done).zip(&b.done) {
        let ca = x.is_some_and(|x| x <= h as f64);
        let cb = y.is_some_and(|x| x <= h as f64);
        ac += usize::from(ca);
        bc += usize::from(cb);
        ao += usize::from(ca && !cb);
        bo += usize::from(cb && !ca);
        let age = |d: Option<f64>| d.unwrap_or(h as f64).min(h as f64) - birth as f64;
        let delta = age(y) - age(x);
        if delta < 0. {
            better += 1;
            gain -= delta;
            max_gain = max_gain.max(-delta);
        } else if delta > 0. {
            worse += 1;
            harm += delta;
            max_harm = max_harm.max(delta);
        } else {
            same += 1;
        }
    }
    let net = harm - gain;
    let aa = access_score(a.requested, &a.births, &a.done, h)?;
    let bb = access_score(b.requested, &b.births, &b.done, h)?;
    if net != bb.restricted_exposure_veh_s - aa.restricted_exposure_veh_s
        || better + worse + same != a.births.len()
    {
        return Err(bad("paired exposure mismatch"));
    }
    Ok(Paired {
        cutoff_s: h,
        better,
        worse,
        same,
        gain_veh_s: gain,
        harm_veh_s: harm,
        net_delta_veh_s: net,
        max_harm_s: max_harm,
        max_gain_s: max_gain,
        reference_completed: ac,
        comparison_completed: bc,
        reference_only_completed: ao,
        comparison_only_completed: bo,
    })
}
fn coverage(r: &FastRun) -> serde_json::Value {
    use serde_json::json;
    let origin: Vec<_> = r
        .medium
        .iter()
        .filter(|m| m.time_s < CUTOFF)
        .map(|m| &m.origin)
        .collect();
    let boundaries: Vec<_> = r
        .medium
        .iter()
        .filter(|m| m.time_s < CUTOFF)
        .flat_map(|m| m.boundaries.iter().map(|b| &b.snapshot))
        .collect();
    let totals = |xs: Vec<&DecisionObservation>| {
        let n = xs.iter().map(|x| x.costs.len()).sum::<usize>();
        let got = xs
            .iter()
            .flat_map(|x| &x.costs)
            .filter(|x| x.is_delivered())
            .count();
        json!({"snapshots":xs.len(),"key_slots":n,"delivered":got,"fraction":(n>0).then(||got as f64/n as f64)})
    };
    json!({"origin":totals(origin),"boundary":totals(boundaries)})
}
pub fn summarize(raw: &[u8]) -> CoreResult<serde_json::Value> {
    use serde_json::{json, Value};
    let data: Value = serde_json::from_slice(raw).map_err(|e| CoreError::value(e.to_string()))?;
    if data["schema"] != "metroflow_akm2_g07_v0"
        || data["model_identity"] != "akm2-g07-finite-information-luti-v0"
        || data["status"] != "EXECUTED_FOR_RESEARCH"
        || data["fast_cases_reached"] != 32
        || data["slow_cases_reached"] != 4
    {
        return Err(bad("summary requires completed matrix"));
    }
    let runs: Vec<FastRun> = data["fast"]
        .as_array()
        .ok_or_else(|| bad("fast cases absent"))?
        .iter()
        .map(|r| {
            serde_json::from_value(r["run"].clone()).map_err(|e| CoreError::value(e.to_string()))
        })
        .collect::<CoreResult<_>>()?;
    if runs.len() != 32 {
        return Err(bad("matrix size"));
    }
    let lookup = |cfg: FastConfig| -> CoreResult<&FastRun> {
        let x: Vec<_> = runs.iter().filter(|r| r.config == cfg).collect();
        if x.len() != 1 {
            return Err(bad("missing or ambiguous case"));
        }
        Ok(x[0])
    };
    let mut comparisons = vec![];
    let mut push_pair = |kind: &str, a: &FastRun, b: &FastRun| -> CoreResult<()> {
        comparisons.push(json!({"kind":kind,"reference":a.config,"comparison":b.config,
            "restricted_600":paired(a,b,CUTOFF)?,"restricted_1800":paired(a,b,END)?,
            "access_delta":b.access.realized-a.access.realized,
            "effective_cost_delta_s":match (a.access.effective_cost_s,b.access.effective_cost_s){(Some(x),Some(y))=>Some(y-x),_=>None},
            "all_road_supported_drained":a.final_access.unfinished_supported==0&&b.final_access.unfinished_supported==0}));
        Ok(())
    };
    for a in &runs {
        let c = a.config;
        if !c.bypass {
            push_pair("bypass", a, lookup(FastConfig { bypass: true, ..c })?)?;
        }
        if !c.incident {
            push_pair(
                "incident",
                a,
                lookup(FastConfig {
                    incident: true,
                    ..c
                })?,
            )?;
        }
        if !c.reroute {
            push_pair("reroute", a, lookup(FastConfig { reroute: true, ..c })?)?;
        }
        if c.information == InformationArm::Wide {
            for arm in [
                InformationArm::Narrow,
                InformationArm::Fast,
                InformationArm::ShortMemory,
            ] {
                let kind = match arm {
                    InformationArm::Narrow => "radius",
                    InformationArm::Fast => "latency",
                    _ => "age",
                };
                push_pair(
                    kind,
                    a,
                    lookup(FastConfig {
                        information: arm,
                        ..c
                    })?,
                )?;
            }
        }
    }
    if comparisons.len() != 72 {
        return Err(bad("paired comparison cardinality"));
    }
    let fast_rows:Vec<_>=runs.iter().map(|r|json!({"config":r.config,"access":r.access,"final_access":r.final_access,
        "coverage":coverage(r),"reroutes":r.reroutes.len(),"peak_storage":r.physical.peak_storage,
        "blocked_steps":r.physical.blocked_steps,"cutoff_pending":r.cutoff_sample.pending,"cutoff_on_road":r.cutoff_sample.on_road,
        "conditional_threshold_eligible":r.access.conditional_mean_s.is_some_and(|x|x<=LIMIT),
        "realized_threshold_eligible":r.access.effective_cost_s.is_some_and(|x|x<=LIMIT)})).collect();
    let mut slow_rows = vec![];
    for c in data["slow"].as_array().ok_or_else(|| bad("slow missing"))? {
        let r: SlowRun = serde_json::from_value(c["run"].clone())
            .map_err(|e| CoreError::value(e.to_string()))?;
        slow_rows.push(json!({"config":r.config,"status":r.status,"cumulative_requested":r.cumulative_requested,
            "cumulative_supported":r.cumulative_supported,"cumulative_unavailable":r.cumulative_unavailable,
            "cumulative_completed":r.cumulative_completed,"final_growth":r.growth,
            "epochs":r.epochs.iter().map(|e|json!({"index":e.index,"requested":e.requested,"supported":e.supported,"unavailable":e.unavailable,
                "access":e.traffic.access,"final_access":e.traffic.final_access,"access_used":e.access_used,
                "growth_before":e.growth_before,"growth_after":e.growth_after})).collect::<Vec<_>>()}));
    }
    let mut aggregates = vec![];
    for kind in ["bypass", "incident", "reroute", "radius", "latency", "age"] {
        let x: Vec<_> = comparisons.iter().filter(|x| x["kind"] == kind).collect();
        let net: Vec<_> = x
            .iter()
            .map(|r| r["restricted_1800"]["net_delta_veh_s"].as_f64().unwrap())
            .collect();
        aggregates.push(json!({"kind":kind,"pairs":x.len(),"net_gain_pairs":net.iter().filter(|&&n|n<0.).count(),
            "net_harm_pairs":net.iter().filter(|&&n|n>0.).count(),"net_tie_pairs":net.iter().filter(|&&n|n==0.).count(),
            "owner_better":x.iter().map(|r|r["restricted_1800"]["better"].as_u64().unwrap()).sum::<u64>(),
            "owner_worse":x.iter().map(|r|r["restricted_1800"]["worse"].as_u64().unwrap()).sum::<u64>(),
            "owner_same":x.iter().map(|r|r["restricted_1800"]["same"].as_u64().unwrap()).sum::<u64>()}));
    }
    Ok(
        json!({"schema":"metroflow_akm2_g07_summary_v0","source_sha256":hash(raw),
        "scope":"matched synthetic owner comparisons and authored slow policy outcomes, not empirical causality or original-city acceptance",
        "fast_count":runs.len(),"slow_count":slow_rows.len(),"comparisons":comparisons,"aggregate_comparisons":aggregates,
        "fast":fast_rows,"slow":slow_rows,"threshold_disagreement_fast_count":fast_rows.iter().filter(|r|r["conditional_threshold_eligible"]!=r["realized_threshold_eligible"]).count(),
        "all_fast_road_supported_drained":runs.iter().all(|r|r.final_access.unfinished_supported==0)}),
    )
}
