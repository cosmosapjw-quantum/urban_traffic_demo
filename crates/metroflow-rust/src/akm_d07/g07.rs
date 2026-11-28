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
