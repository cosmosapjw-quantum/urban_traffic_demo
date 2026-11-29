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
